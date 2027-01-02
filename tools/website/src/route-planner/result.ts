// What the runs of a way say about it: how many survive, what they kill, how much health is left where, and in which step one died.

import type { Death, Run } from "../build-editor/runs";
import { plain } from "../site/words";
import type { AsBot, Point, Step } from "./way";

/** The bot says it so when the player has died: gw-json and gw-engine. */
const DIED = "the player died";

export const isDead = (run: Run) => (run.error?.includes(DIED) ?? false) || (run.members[0]?.deaths ?? 0) > 0;
/** The way was gone to its end. */
export const isThrough = (run: Run) => run.error === null && !isDead(run);

/** How many foes the way is after on all its maps, or `null` if it never says whom: then nobody expects it to kill the whole map. */
export function wantedBy(steps: readonly Step[], run: Run): number | null {
  const says = steps.some((it) => it.parts.some((part) => part.do === "pull" || part.do === "fight"));
  // Those of a map that the run did not come to are only among the ones that are left
  return says ? killedIn(run) + run.left : null;
}

/** Of those that it is after. Others can die on the way too. */
export const killedIn = (run: Run) => run.foes.filter((it) => !it.aside && it.died !== null).length;

/** "mantids", if all that the way is after are called so, and otherwise "foes". */
export function nameOfWanted(run: Run): string {
  const names = [...new Set(run.foes.filter((it) => !it.aside).map((it) => run.kinds[it.kind]?.name ?? ""))].map((it) => it.toLowerCase().split(/\s+/));
  const [first, ...others] = names;
  const shared = first?.filter((word) => /^[a-z]{3,}$/.test(word) && others.every((it) => it.includes(word)));
  const word = names.length === 1 && first ? first.at(-1)! : shared?.at(-1);
  return word && /^[a-z]+$/.test(word) ? (word.endsWith("s") ? word : `${word}s`) : "foes";
}

/** The step in which something happened. Nothing if it was before the first one. */
export function stepAt(run: Run, time: number, stepOf: AsBot["stepOf"]): number | undefined {
  const begun = run.actions.filter(([t]) => t <= time).at(-1);
  return begun && stepOf[begun[1]];
}

/** When the run began each step, in milliseconds. Those that it never came to are missing. */
export function beginsOf(run: Run, stepOf: AsBot["stepOf"]): Map<number, number> {
  const all = new Map<number, number>();
  for (const [t, action] of run.actions) {
    const step = stepOf[action];
    if (step !== undefined && !all.has(step)) all.set(step, t);
  }
  return all;
}

export interface Ended {
  /** From 0 on. */
  step: number | undefined;
  time: number;
  /** What killed the player, if something did. */
  death: Death | null;
  /** What the bot said, without the number of the action. */
  why: string;
  /** Foes that it was after and that were still alive. */
  left: number;
}

/** How a run ended that did not come through. */
export function endOf(run: Run, stepOf: AsBot["stepOf"]): Ended | null {
  if (isThrough(run)) return null;
  const death = run.fights.flatMap((it) => it.deaths).find((it) => it.member === 0) ?? null;
  const [, number, why] = /^action (\d+) (?:\(.*?\) )?failed: (.*)$/s.exec(run.error ?? "") ?? [];
  const time = death?.t ?? run.actions.at(-1)?.[0] ?? run.seconds * 1_000;
  return { step: number ? stepOf[Number(number)] : stepAt(run, time, stepOf), time, death, why: plain(why ?? run.error ?? "the player died"), left: run.left };
}

const middle = <T>(all: readonly T[], of: (one: T) => number): T | undefined => all.toSorted((a, b) => of(a) - of(b))[Math.floor((all.length - 1) / 2)];

/** The one that is shown as an example: of those that came through, the one in the middle by its time. */
export const usualRun = (runs: readonly Run[]): Run | undefined => {
  const good = runs.filter(isThrough);
  return middle(good.length > 0 ? good : runs, (it) => it.seconds);
};

export interface Health {
  /** Milliseconds between two values. */
  every: number;
  /** Percent, of the usual run. */
  usual: number[];
  least: number[];
  most: number[];
}

/** The health of the player over the time. The least and the most are of the runs that came through, for as long as the usual one took. */
export function healthOf(runs: readonly Run[]): Health | null {
  const usual = usualRun(runs);
  if (!usual) return null;
  const good = runs.filter(isThrough);
  const all = good.length > 0 ? good : [usual];
  const at = (run: Run, look: number) => run.looks.health[look]?.[0];
  const own = usual.looks.health.map((_, look) => at(usual, look)!);
  const others = own.map((_, look) => all.map((it) => at(it, look)).filter((it) => it !== undefined));
  return { every: usual.looks.every, usual: own, least: others.map((it) => Math.min(...it)), most: others.map((it) => Math.max(...it)) };
}

export type Level = "good" | "fair" | "bad";
/** Below a quarter, one more hit can be the last. */
export const levelOf = (percent: number): Level => (percent >= 60 ? "good" : percent >= 25 ? "fair" : "bad");

export interface Piece {
  level: Level;
  points: Point[];
}

/** On which of the maps of its way a run was at some time: 0 is the first one. */
export const legAt = ({ maps }: Pick<Run, "maps">, time: number): number => Math.max(0, maps.findLastIndex(([came]) => came <= time));

/** The way of a run on one of its maps in pieces, each with the health that the player had there. Neighbors share a point, so that nothing is
 * missing in between. */
export function pieces(run: Pick<Run, "maps" | "looks">, leg = 0): Piece[] {
  const { looks } = run;
  const all: Piece[] = [];
  looks.at.forEach(([x, y], look) => {
    if (legAt(run, look * looks.every) !== leg) return;
    const level = levelOf(looks.health[look]?.[0] ?? 0);
    const last = all.at(-1);
    if (last?.level === level) last.points.push([x, y]);
    else {
      last?.points.push([x, y]);
      all.push({ level, points: [[x, y]] });
    }
  });
  return all;
}

export interface Verdict {
  runs: number;
  /** Came to the end of the way. */
  through: number;
  dead: number;
  wanted: number | null;
  /** Came through and killed all that the way is after. */
  complete: number;
  /** Seconds of those that came through: the fastest and the slowest. */
  seconds: [least: number, most: number] | null;
  /** Of what the way is after, of all runs, for an hour without breaks and loading. */
  inAnHour: number;
  /** The lowest health of a run that came through. */
  lowest: number | null;
}

export function verdictOf(steps: readonly Step[], runs: readonly Run[]): Verdict | null {
  const [first] = runs;
  if (!first) return null;
  const good = runs.filter(isThrough);
  const wanted = wantedBy(steps, first);
  const sum = (all: number[]) => all.reduce((a, b) => a + b, 0);
  const seconds = good.map((it) => it.seconds);
  return {
    runs: runs.length,
    through: good.length,
    dead: runs.filter(isDead).length,
    wanted,
    complete: good.filter((it) => wanted !== null && killedIn(it) >= wanted).length,
    seconds: good.length > 0 ? [Math.min(...seconds), Math.max(...seconds)] : null,
    inAnHour: (3_600 * sum(runs.map(killedIn))) / Math.max(1, sum(runs.map((it) => it.seconds))),
    lowest: good.length > 0 ? Math.min(...good.flatMap((it) => it.looks.health.map((own) => own[0] ?? 0))) : null,
  };
}

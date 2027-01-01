// Why a run of a puzzle fight was lost. The simulation goes on after the party was dead once, but here that is the end.

import type { Game } from "../build-editor/numbers";
import { isStranded, type Run } from "../build-editor/runs";
import { clock } from "../site/words";

/** What is there the most often, and how often. */
function mostOf<T>(all: readonly T[]): [T, number] | null {
  const times = new Map<T, number>();
  for (const it of all) times.set(it, (times.get(it) ?? 0) + 1);
  return [...times].sort(([, a], [, b]) => b - a)[0] ?? null;
}

export function whyLost(game: Game, run: Pick<Run, "shrines" | "mission" | "seconds" | "error" | "looks" | "fights" | "members">): string[] {
  const { shrines, mission, seconds, fights, members } = run;
  const end = shrines[0]?.[0] ?? (mission?.lost ? mission.lost.at * 1_000 : Infinity);
  const isAlone = members.length === 1;
  const how = shrines[0]
    ? `${isAlone ? "You were" : "The whole party was"} dead after ${clock(end / 1_000)}.`
    : mission?.lost
      ? `The mission was lost after ${clock(mission.lost.at)}, because ${mission.lost.why}.`
      : isStranded(run)
        ? "You died, and none of the heroes who were still alive can resurrect."
        : `The boss was still alive after ${clock(seconds)}.`;
  const deaths = fights.flatMap((it) => it.deaths).filter((it) => it.t <= end && it.by !== null);
  const killer = mostOf(deaths.map((it) => it.by!));
  if (!killer) return [how];
  const [name, times] = killer;
  const [skill] = mostOf(deaths.filter((it) => it.by === name).map((it) => it.skill))!;
  const with_ = skill === 0 ? "plain attacks" : game.skillName(skill);
  return [how, deaths.length === 1 ? `${name} did it with ${with_}.` : `${name} killed ${times} of ${deaths.length} who died, mostly with ${with_}.`];
}

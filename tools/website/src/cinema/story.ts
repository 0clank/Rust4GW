// What happens in a film, in the order of the time: for the subtitles, the marks below the picture, and the camera.

import { capital } from "../site/words";
import type { Cast } from "./cast";
import type { Film } from "./film";

export interface Moment {
  t: number;
  is: "boss" | "boss-died" | "ally-died" | "member-died" | "revived" | "door" | "goal" | "won" | "lost" | "shrine";
  text: string;
  /** Whom the camera can show, or the plane of a door. */
  who?: number;
  plane?: number;
}

/** A fight, or some that follow each other so closely that nobody would walk in between. */
export interface Scene {
  from: number;
  to: number;
}

/** Milliseconds before and after a fight that belong to it. */
const [BEFORE, AFTER] = [2_500, 2_000];
/** Doors that open in the same moment are told together. */
const TOGETHER = 1_500;

/** When the film is over. The party can wait for a while after a mission was lost. */
export function endOfFilm({ run }: Film): number {
  const { mission, seconds } = run;
  const end = mission?.won ?? mission?.lost?.at;
  return Math.max(1_000, end == null ? seconds * 1_000 : Math.min(seconds, end + 4) * 1_000);
}

export function scenesOf({ run }: Film): Scene[] {
  const scenes: Scene[] = [];
  for (const { from, to } of run.fights) {
    const last = scenes.at(-1);
    if (last && from - BEFORE <= last.to) last.to = Math.max(last.to, to + AFTER);
    else scenes.push({ from: Math.max(0, from - BEFORE), to: to + AFTER });
  }
  return scenes;
}

export function momentsOf(film: Film, cast: Cast): Moment[] {
  const { run, film: own } = film;
  const all: Moment[] = [];
  for (const actor of cast.everybody) {
    const { id, name, isBoss, side } = actor;
    if (!name) continue;
    const first = actor.awake[0]?.[0];
    if (isBoss && side === "foe" && first !== undefined) all.push({ t: first, is: "boss", text: name, who: id });
    const isTold = isBoss || side === "party" || (side === "ally" && actor.who.side === "summoned" && isSomebody(name));
    if (!isTold) continue;
    const { health } = actor.who;
    for (const [at, [t, percent]] of health.entries()) {
      const before = health[at - 1]?.[1] ?? 100;
      if (percent <= 0 && before > 0) {
        const is = side === "foe" ? "boss-died" : side === "party" ? "member-died" : "ally-died";
        all.push({ t, is, text: `${name} ${side === "foe" ? "falls" : "died"}.`, who: id });
      } else if (percent > 0 && before <= 0 && side === "party") all.push({ t, is: "revived", text: `${name} is back.`, who: id });
    }
  }
  // Those that are closed when the party comes to a map did not close then
  const came = new Set(run.maps.map(([t]) => t));
  const starts = own.doors.filter(([t]) => t === 0 || [...came].some((it) => Math.abs(it - t) < TOGETHER));
  let last = -Infinity;
  for (const [t, plane, isClosed] of own.doors.filter((it) => !starts.includes(it))) {
    if (t - last < TOGETHER) continue;
    last = t;
    all.push({ t, is: "door", text: isClosed ? "A gate closes." : "A gate opens.", plane });
  }
  for (const [t] of run.shrines) all.push({ t, is: "shrine", text: "The party is back at a shrine." });
  for (const { name, reached } of run.mission?.goals ?? []) if (reached !== null) all.push({ t: reached * 1_000, is: "goal", text: `Goal reached: ${name}.` });
  if (run.mission?.won != null) all.push({ t: run.mission.won * 1_000, is: "won", text: `The mission is won. ${capital(run.mission.reward ?? "")}` });
  else if (run.mission?.lost) all.push({ t: run.mission.lost.at * 1_000, is: "lost", text: `The mission is lost, because ${run.mission.lost.why}.` });
  return all.sort((a, b) => a.t - b.t);
}

/** Guards and peasants die by the dozen, and only the important ones are worth a word. */
const isSomebody = (name: string) => !/\b(?:guard|peasant|soldier|citizen|student|refugee|villager|warrior|ranger|monk|ritualist)s?\b/i.test(name);

/** Damage in each of so many parts of the film: that of the party, and that to it. */
export function curveOf({ run }: Film, end: number, parts: number): { dealt: number[]; taken: number[] } {
  const [dealt, taken] = [new Array<number>(parts).fill(0), new Array<number>(parts).fill(0)];
  const isMember = (id: number) => id >= 1 && id <= run.members.length;
  for (const [t, , target, , points] of run.details.hurt) {
    const at = Math.min(parts - 1, Math.floor((t / end) * parts));
    if (isMember(target)) taken[at]! += points;
    else dealt[at]! += points;
  }
  return { dealt, taken };
}

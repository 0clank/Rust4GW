// Everybody in a film: where each one is at a time, what it does, and how it feels.

import type { Details, End } from "../build-editor/events";
import type { Film, Somebody } from "./film";

export type Side = "party" | "ally" | "foe" | "people";
export type Shape = "warrior" | "ranger" | "monk" | "necromancer" | "mesmer" | "elementalist" | "assassin" | "ritualist" | "paragon" | "dervish" | "nobody" | "spirit" | "minion";

const PROFESSIONS = ["nobody", "warrior", "ranger", "monk", "necromancer", "mesmer", "elementalist", "assassin", "ritualist", "paragon", "dervish"] as const;

export interface Cast {
  everybody: Actor[];
  /** By its number. */
  of: Map<number, Actor>;
  party: Actor[];
}

export interface Spot {
  x: number;
  y: number;
  plane: number;
  /** Units in a second, and in which direction. */
  speed: number;
  heading: number;
  /** Units since the start. */
  walked: number;
}
export const nowhere = (): Spot => ({ x: 0, y: 0, plane: 0, speed: 0, heading: 0, walked: 0 });

export interface Casting {
  from: number;
  to: number;
  target: number;
  skill: number;
  end: End;
}

/** Nobody walks so fast. Whoever does it was brought there by a skill, a shrine or an exit. */
const JUMP = 1_500;
/** Slower than this is standing: a film may be a few units off. */
const STANDING = 25;
/** An attack is seen for this long, from its beginning. */
const STRIKE = 700;
/** So long somebody looks at the one it had last to do with. */
const LOOKS = 4_000;

/** The place of the last one that is not later, or -1. The list is in the order of the times. */
export function lastBefore<T extends readonly [number, ...unknown[]]>(list: readonly T[], now: number): number {
  let [low, high] = [0, list.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (list[middle]![0] <= now) low = middle + 1;
    else high = middle;
  }
  return low - 1;
}

export class Actor {
  readonly id: number;
  readonly side: Side;
  readonly shape: Shape;
  readonly isBoss: boolean;
  /** `null` for those who are only known by a word of the mission, such as "peasants at the first place". */
  readonly name: string | null;
  readonly from: number;
  readonly gone: number;
  casts: Casting[] = [];
  /** When it attacked whom. */
  strikes: [t: number, target: number][] = [];
  falls: [t: number, lasts: number][] = [];
  /** When it had noticed the party. Only of foes. */
  awake: [from: number, to: number][] = [];
  /** Units until each place of its way. */
  private readonly walked: number[] = [];

  constructor(
    readonly who: Somebody,
    name: string | null,
    shape: Shape,
  ) {
    this.id = who.id;
    this.shape = shape;
    this.name = name;
    this.isBoss = who.boss;
    this.side = who.side === "party" ? "party" : who.side === "people" ? "people" : who.side.startsWith("foe") || who.side.endsWith("_of_foe") ? "foe" : "ally";
    this.from = who.way[0]?.[0] ?? 0;
    this.gone = who.gone ?? Infinity;
    let units = 0;
    for (const [i, [, x, y]] of who.way.entries()) {
      const before = who.way[i - 1];
      if (before) units += Math.hypot(x - before[1], y - before[2]);
      this.walked.push(units);
    }
  }

  isThere = (now: number) => now >= this.from && now < this.gone;

  healthAt(now: number): number {
    const { health } = this.who;
    return health[Math.max(0, lastBefore(health, now))]?.[1] ?? 100;
  }

  isDead = (now: number) => this.healthAt(now) <= 0;

  /** When it died last, before this time. `null` if it is alive. */
  diedAt(now: number): number | null {
    const { health } = this.who;
    let at = lastBefore(health, now);
    if (at < 0 || health[at]![1] > 0) return null;
    while (at > 0 && health[at - 1]![1] <= 0) at--;
    return health[at]![0];
  }

  place(now: number, spot: Spot): Spot {
    const { way } = this.who;
    const at = Math.max(0, lastBefore(way, now));
    const [t, x, y, plane] = way[at]!;
    const next = way[at + 1];
    [spot.x, spot.y, spot.plane, spot.speed, spot.walked] = [x, y, plane, 0, this.walked[at]!];
    if (!next || now < t) return this.turned(spot, at);
    const [dx, dy, lasts] = [next[1] - x, next[2] - y, next[0] - t];
    const speed = (Math.hypot(dx, dy) / Math.max(1, lasts)) * 1_000;
    if (speed > JUMP) return this.turned(spot, at);
    const part = (now - t) / Math.max(1, lasts);
    [spot.x, spot.y] = [x + dx * part, y + dy * part];
    spot.walked += Math.hypot(dx, dy) * part;
    if (speed < STANDING) return this.turned(spot, at);
    [spot.speed, spot.heading] = [speed, Math.atan2(dy, dx)];
    return spot;
  }

  /** Whoever stands still looks where it walked last. */
  private turned(spot: Spot, at: number): Spot {
    const { way } = this.who;
    for (let i = at; i > 0 && i > at - 6; i--) {
      const [dx, dy] = [way[i]![1] - way[i - 1]![1], way[i]![2] - way[i - 1]![2]];
      if (Math.hypot(dx, dy) < 30) continue;
      spot.heading = Math.atan2(dy, dx);
      return spot;
    }
    // Any direction, but always the same one
    spot.heading = (this.id * 2.4) % (2 * Math.PI);
    return spot;
  }

  /** The skill that it is using. Shouts and the like take no time, and are seen for a moment. */
  castingAt(now: number): Casting | null {
    for (let i = this.lastCast(now); i >= 0; i--) {
      const it = this.casts[i]!;
      if (now < Math.max(it.to, it.from + 250)) return it;
      if (it.from < now - 12_000) break;
    }
    return null;
  }

  private lastCast(now: number): number {
    let [low, high] = [0, this.casts.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (this.casts[middle]!.from <= now) low = middle + 1;
      else high = middle;
    }
    return low - 1;
  }

  /** From 0 to 1 while it strikes, and nothing otherwise. */
  strikeAt(now: number): number | null {
    const last = this.strikes[lastBefore(this.strikes, now)];
    return last && now < last[0] + STRIKE ? (now - last[0]) / STRIKE : null;
  }

  isDown(now: number): boolean {
    const last = this.falls[lastBefore(this.falls, now)];
    return last !== undefined && now < last[0] + last[1];
  }

  isAwake(now: number): boolean {
    const last = this.awake[lastBefore(this.awake, now)];
    return last !== undefined && now < last[1];
  }

  /** Whom it fights, or `null` if that is over. */
  targetAt(now: number): number | null {
    const cast = this.casts[this.lastCast(now)];
    const strike = this.strikes[lastBefore(this.strikes, now)];
    const [castAt, strikeAt] = [cast ? Math.max(cast.from, Math.min(now, cast.to)) : -Infinity, strike?.[0] ?? -Infinity];
    const at = Math.max(castAt, strikeAt);
    if (now - at > LOOKS) return null;
    const target = castAt >= strikeAt ? cast!.target : strike![1];
    return target === this.id || target === 0 ? null : target;
  }
}

const isWord = (name: string) => /^\p{Ll}/u.test(name);

export function castOf({ film, run, team }: Film, skillName: (id: number) => string): Cast {
  const everybody = film.who.filter((it) => it.way.length > 0).map((who) => {
    const isSpirit = who.side === "spirit" || who.side === "spirit_of_foe";
    const isMinion = who.side === "minion" || who.side === "minion_of_foe";
    // The members have the first numbers, in their order
    const member = who.side === "party" ? team.members[who.id - 1] : undefined;
    const made = isSpirit && who.skill ? skillName(who.skill) : null;
    const name = member?.name ?? made ?? (who.name && !isWord(who.name) ? who.name : isMinion ? "Minion" : null);
    const shape: Shape = isSpirit ? "spirit" : isMinion ? "minion" : ((member?.profession as Shape | undefined) ?? PROFESSIONS[who.profession] ?? "nobody");
    return new Actor(who, name, shape);
  });
  const of = new Map(everybody.map((it) => [it.id, it]));
  addDeeds(of, run.details);
  return { everybody, of, party: everybody.filter((it) => it.side === "party").sort((a, b) => a.id - b.id) };
}

function addDeeds(of: Map<number, Actor>, details: Details) {
  for (const [from, to, by, target, skill, , end] of details.used) of.get(by)?.casts.push({ from, to, target, skill, end });
  for (const [t, by, target] of details.attacks) of.get(by)?.strikes.push([t, target]);
  for (const [t, , target, lasts] of details.knocked_down) of.get(target)?.falls.push([t, lasts]);
  for (const [from, to, who] of details.awake) of.get(who)?.awake.push([from, to]);
  for (const it of of.values()) {
    it.casts.sort((a, b) => a.from - b.from);
    for (const list of [it.strikes, it.falls, it.awake]) (list as [number, number][]).sort((a, b) => a[0] - b[0]);
  }
}

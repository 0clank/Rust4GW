// Everything that happened in a simulated run, with everybody known by whom they count for. The simulation writes it down in
// crates/gw-simulate/src/details.rs.

import type { Fight, Run } from "./runs";

/** How the use of a skill ended. */
export type End = "done" | "failed" | "interrupted" | "knocked_down" | "died" | "given_up";

/** In the second before this time, to whom, by whom, with which skill, and how many points. */
type Arrow = [t: number, target: number, by: number, skill: number, points: number];

/** Times are in milliseconds since the start, and everybody has a number. The numbers of the party begin with 1. */
export interface Details {
  /** `more` is what the target did not have any more. */
  hurt: [t: number, by: number, target: number, skill: number, points: number, more: number, critical: 0 | 1][];
  /** Also what was more than the target had lost, but that is not `useful`. */
  healed: [t: number, by: number, target: number, skill: number, points: number, useful: number][];
  energised: [t: number, target: number, skill: number, points: number][];
  used: [from: number, to: number, by: number, target: number, skill: number, energy: number, end: End][];
  /** With the weapon only. */
  attacks: [t: number, by: number, target: number][];
  lost_shots: [t: number, by: number, target: number][];
  /** The skill that was stopped, and the one that did it. 0 if it was an attack. */
  interrupted: [t: number, by: number, target: number, skill: number, because: number][];
  knocked_down: [t: number, by: number, target: number, lasts: number][];
  died: [t: number, who: number][];
  revived: [t: number, who: number][];
  sets: [t: number, set: number][];
  lost_to_arrows: Arrow[];
  healed_by_arrows: Arrow[];
  energised_by_arrows: Arrow[];
  /** `condition` is its name. Then the skill is what has brought it. */
  on: [from: number, to: number, on: number, by: number, skill: number, condition: string | null][];
  /** Foes that had noticed somebody and lived. */
  awake: [from: number, to: number, who: number][];
  /** Members count from 0 here. */
  recharging: [from: number, to: number, member: number, skill: number][];
  /** Ready, but without the energy or the adrenaline for it. */
  unpaid: [from: number, to: number, member: number, skill: number][];
  /** Skills that the ground of the map uses. Those who are on it have them from themselves. */
  of_ground: number[];
}

export type SideOf = "party" | "spirit" | "minion" | "summoned" | "foe" | "spirit_of_foe" | "minion_of_foe";

/** Somebody who was there. */
export interface Seen {
  id: number;
  side: SideOf;
  level: number;
  /** Place in the kinds of foes of the run. */
  kind: number | null;
  name: string | null;
  /** For spirits, minions and pets: who has made them, and with which skill. */
  by: number | null;
  skill: number | null;
}

/** Whoever something counts for: a member of the party, all foes of a kind, or somebody else. */
export interface Owner {
  key: string;
  is: "member" | "foe" | "ground" | "other";
  /** Its place in the party. */
  member: number;
  /** Of everybody but the party. */
  name: string;
}

export type Span = [from: number, to: number];

/** A hit, or what arrows took in a second. */
export interface Blow {
  t: number;
  by: Owner;
  to: Owner;
  skill: number;
  points: number;
  more: number;
  isCritical: boolean;
  isArrow: boolean;
  /** Not on a spirit or a minion that counts for a member. */
  isOnMember: boolean;
}

export interface Heal {
  t: number;
  by: Owner;
  to: Owner;
  skill: number;
  points: number;
  useful: number;
  isArrow: boolean;
}

export interface Use {
  from: number;
  to: number;
  by: Owner;
  target: Owner;
  isOnItself: boolean;
  /** If the target is a spirit, a minion or another helper of `target`, what it is. */
  helper: "Spirit" | "Minion" | "Helper" | null;
  skill: number;
  energy: number;
  end: End;
}

/** Something that somebody had on. */
export interface On {
  from: number;
  to: number;
  /** The number of whoever had it. */
  id: number;
  on: Owner;
  by: Owner;
  /** Of a condition, the one that has brought it. */
  skill: number;
  condition: string | null;
}

/** A run with everybody known by what they are, and not by numbers. */
interface Told {
  blows: Blow[];
  heals: Heal[];
  uses: Use[];
  on: On[];
  awake: { from: number; to: number; who: Owner }[];
  whoIs: (id: number) => Owner;
}

const known = new WeakMap<Run, Told>();

/** Milliseconds. What happens so long before or after a fight still belongs to it: `CALM` in crates/gw-simulate/src/lib.rs. */
export const CALM = 8_000;

function told(run: Run): Told {
  const before = known.get(run);
  if (before) return before;
  const { details, seen, kinds } = run;
  const all = new Map(seen.map((it) => [it.id, it]));
  const ofGround = new Set(details.of_ground);
  const ground: Owner = { key: "ground", is: "ground", member: -1, name: "The ground" };
  const nobody: Owner = { key: "nobody", is: "other", member: -1, name: "Somebody unknown" };
  const owners = new Map<number, Owner>();
  const whoIs = (id: number): Owner => {
    const found = owners.get(id);
    if (found) return found;
    const it = all.get(id);
    let owner = nobody;
    if (isMember(id)) owner = { key: `member ${id - 1}`, is: "member", member: id - 1, name: "" };
    else if (it?.by !== null && it?.by !== undefined && it.by !== id) owner = whoIs(it.by);
    else if (it?.kind !== null && it?.kind !== undefined) {
      const { name, level } = kinds[it.kind]!;
      owner = { key: `foe ${name} ${level}`, is: "foe", member: -1, name };
    } else if (it) owner = { key: `other ${it.name}`, is: "other", member: -1, name: it.name ?? "Ally" };
    owners.set(id, owner);
    return owner;
  };
  const whoDid = (by: number, on: number, skill: number) => (by === on && ofGround.has(skill) ? ground : whoIs(by));
  const isMember = (id: number) => id >= 1 && id <= run.members.length;
  const madeWith = (id: number) => (id > run.members.length ? (all.get(id)?.skill ?? null) : null);
  const helper = (id: number): Use["helper"] => {
    const it = all.get(id);
    if (isMember(id) || !it || it.by === null) return null;
    if (it.side.startsWith("spirit")) return "Spirit";
    return it.side.startsWith("minion") ? "Minion" : "Helper";
  };
  const sideOf = (id: number) => all.get(id)?.side ?? "party";
  const isOurs = (side: SideOf) => side === "party" || side === "spirit" || side === "minion" || side === "summoned";
  /** The same rule as in statistics.rs: only what is done to the other side, and nothing that is done to spirits of foes. */
  const counts = (by: Owner, target: number) =>
    by.is === "member" ? sideOf(target) === "foe" : by.is === "foe" ? isOurs(sideOf(target)) : by.is === "ground" && isMember(target);

  const blows: Blow[] = [];
  for (const [t, by, target, skill, points, more, critical] of details.hurt) {
    const owner = whoDid(by, target, skill);
    if (!counts(owner, target)) continue;
    const own = { by: owner, to: whoIs(target), skill: madeWith(by) ?? skill };
    blows.push({ t, ...own, points, more, isCritical: critical === 1, isArrow: false, isOnMember: isMember(target) });
  }
  for (const [t, target, by, skill, points] of details.lost_to_arrows) {
    const owner = whoDid(by, target, skill);
    if (!counts(owner, target)) continue;
    const own = { by: owner, to: whoIs(target), skill: madeWith(by) ?? skill };
    blows.push({ t, ...own, points, more: 0, isCritical: false, isArrow: true, isOnMember: isMember(target) });
  }
  const heals: Heal[] = [
    ...details.healed.map(([t, by, target, skill, points, useful]) => {
      const own = { by: whoIs(by), to: whoIs(target), skill: skill || (madeWith(by) ?? 0) };
      return { t, ...own, points, useful, isArrow: false };
    }),
    ...details.healed_by_arrows.map(([t, target, by, skill, points]) => {
      const own = { by: whoIs(by), to: whoIs(target), skill: skill || (madeWith(by) ?? 0) };
      return { t, ...own, points, useful: points, isArrow: true };
    }),
  ];
  const uses = details.used
    // What spirits and minions use are their attacks
    .filter(([, , by]) => madeWith(by) === null)
    .map(([from, to, by, target, skill, energy, end]) => {
      const own = { by: whoIs(by), target: whoIs(target), isOnItself: by === target, helper: helper(target) };
      return { from, to, ...own, skill, energy, end };
    });
  const on = details.on.map(([from, to, on, by, skill, condition]) => {
    return { from, to, id: on, on: whoIs(on), by: whoDid(by, on, skill), skill, condition };
  });
  const awake = details.awake.map(([from, to, who]) => ({ from, to, who: whoIs(who) }));
  const now = { blows, heals, uses, on, awake, whoIs };
  known.set(run, now);
  return now;
}

/** What is looked at of one run: all of it, or one fight. */
export interface Part {
  run: Run;
  fights: Fight[];
  /** Only a whole run has what happened outside of fights. */
  has: (t: number) => boolean;
  /** Milliseconds in fights. */
  length: number;
  told: Told;
}

/** The fight at this time, also a little before it and after it, as in statistics.rs. */
export function fightAt(fights: Fight[], t: number): Fight | undefined {
  const next = fights.findIndex((it) => it.to >= t);
  const comes = next < 0 ? undefined : fights[next]!;
  const last = next < 0 ? fights.at(-1) : fights[next - 1];
  if (comes && comes.from <= t) return comes;
  if (last && last.to + CALM >= t) return last;
  return comes && comes.from <= t + CALM ? comes : undefined;
}

export function partOf(run: Run, fight: Fight | null): Part {
  const fights = fight ? [fight] : run.fights;
  return {
    run,
    fights,
    has: fight ? (t) => fightAt(run.fights, t) === fight : () => true,
    length: sum(fights, (it) => it.to - it.from),
    told: told(run),
  };
}

export const sum = <T>(all: T[], of: (it: T) => number) => all.reduce((points, it) => points + of(it), 0);

/** Without counting anything twice. */
export function union(spans: Span[]): Span[] {
  const all: Span[] = [];
  for (const [from, to] of [...spans].sort((a, b) => a[0] - b[0])) {
    const last = all.at(-1);
    if (last && from <= last[1]) last[1] = Math.max(last[1], to);
    else all.push([from, to]);
  }
  return all;
}

/** Milliseconds of these spans inside of the others, which have to be in order and beside each other. */
export function overlap(spans: Span[], inside: Span[]): number {
  let points = 0;
  for (const [from, to] of spans) {
    for (const [begin, end] of inside) {
      if (begin >= to) break;
      points += Math.max(0, Math.min(to, end) - Math.max(from, begin));
    }
  }
  return points;
}

export const spanOf = ({ from, to }: { from: number; to: number }): Span => [from, to];

/** When a member was in a fight and alive. */
export function aliveIn(part: Part, member: number): Span[] {
  const { died, revived } = part.run.details;
  const id = member + 1;
  const back = revived.filter(([, who]) => who === id).map(([t]) => t);
  const deaths = died.filter(([, who]) => who === id).map(([t]): Span => [t, back.find((it) => it >= t) ?? Infinity]);
  const all: Span[] = [];
  for (const { from, to } of part.fights) {
    let since = from;
    for (const [dead, again] of deaths) {
      if (again <= since || dead >= to) continue;
      if (dead > since) all.push([since, dead]);
      since = Math.max(since, again);
    }
    if (since < to) all.push([since, to]);
  }
  return all;
}

/** What each member did in each fight: points of damage, by the place of the member and then of the fight. */
export function damageInFights(run: Run): number[][] {
  const all = run.members.map(() => run.fights.map(() => 0));
  for (const { t, by, points, isOnMember } of told(run).blows) {
    const fight = by.is === "member" && !isOnMember ? fightAt(run.fights, t) : undefined;
    if (fight) all[by.member]![run.fights.indexOf(fight)]! += points;
  }
  return all;
}

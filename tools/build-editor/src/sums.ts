// What happened in the simulated runs, added up in tables: by member, by kind of foe, by skill, and over several runs.

import { aliveIn, CALM, overlap, spanOf, sum, union, type Details, type End, type Owner, type Part, type Span, type Use } from "./events";
import { isKilledByFoes } from "./runs";

type Values<K extends string> = Record<K, number | null>;

/** A row of a table about one run. */
interface Row<M, K extends string> {
  key: string;
  of: M;
  values: Values<K>;
}

/** The same row over all runs that are looked at. */
export interface Mean<M, K extends string> {
  key: string;
  of: M;
  mean: Values<K>;
  /** How far a run usually is from the mean: https://en.wikipedia.org/wiki/Standard_deviation */
  spread: Record<K, number>;
}

/** Puts the tables of all runs together. `empty` is what a run counts as in which a row does not occur. */
export function across<M, K extends string>(tables: Row<M, K>[][], empty: Values<K>, join?: (all: M, next: M) => M): Mean<M, K>[] {
  const rows = new Map<string, { of: M; all: Values<K>[] }>();
  tables.forEach((table, at) => {
    for (const { key, of, values } of table) {
      const row = rows.get(key);
      const own = row ?? { of, all: tables.map(() => empty) };
      if (row && join) own.of = join(row.of, of);
      own.all[at] = values;
      rows.set(key, own);
    }
  });
  const names = Object.keys(empty) as K[];
  return [...rows].map(([key, { of, all }]) => {
    const mean = {} as Values<K>;
    const spread = {} as Record<K, number>;
    for (const name of names) {
      const points = all.map((it) => it[name]).filter((it) => it !== null);
      const middle = points.length > 0 ? sum(points, (it) => it) / points.length : null;
      mean[name] = middle;
      const away = middle === null ? 0 : sum(points, (it) => (it - middle) ** 2);
      spread[name] = points.length > 1 ? Math.sqrt(away / (points.length - 1)) : 0;
    }
    return { key, of, mean, spread };
  });
}

class Table<M, K extends string> {
  private readonly rows = new Map<string, Row<M, K>>();

  constructor(private readonly empty: Values<K>) {}

  at(key: string, of: () => M): Record<K, number> {
    let row = this.rows.get(key);
    if (!row) {
      row = { key, of: of(), values: { ...this.empty } };
      this.rows.set(key, row);
    }
    // Whoever adds something up begins with a number
    return row.values as Record<K, number>;
  }

  get all(): Row<M, K>[] {
    return [...this.rows.values()];
  }

  of(key: string): M | undefined {
    return this.rows.get(key)?.of;
  }

  done(finish?: (row: Row<M, K>) => void): Row<M, K>[] {
    if (finish) this.all.forEach(finish);
    return this.all;
  }
}

/** Lists by a key. */
class Lists<T> {
  private readonly all = new Map<string, T[]>();

  add(key: string, item: T) {
    const own = this.all.get(key);
    if (own) own.push(item);
    else this.all.set(key, [item]);
  }

  of(key: string): T[] {
    return this.all.get(key) ?? [];
  }

}

const zeros = <K extends string>(...names: K[]) => Object.fromEntries(names.map((it) => [it, 0])) as Record<K, number>;
const part100 = (part: number, all: number) => (all > 0 ? (100 * part) / all : 0);
const meanOf = (all: number[]) => (all.length > 0 ? sum(all, (it) => it) / all.length : null);

/** What each member did in all. */
export function ofMembers(part: Part) {
  const { run, told, has, length } = part;
  const table = new Table<{ member: number }, keyof typeof EMPTY_MEMBER>(EMPTY_MEMBER);
  run.members.forEach((_, member) => table.at(`${member}`, () => ({ member })));
  const row = (owner: Owner) => (owner.is === "member" ? table.at(`${owner.member}`, () => ({ member: owner.member })) : null);
  for (const it of told.blows.filter((it) => has(it.t))) {
    const by = row(it.by);
    if (by) by.damage += it.points;
    const to = it.isOnMember ? row(it.to) : null;
    if (to) to[it.isArrow ? "worn_down" : "taken"] += it.points;
  }
  for (const it of told.heals.filter((it) => has(it.t))) {
    const by = row(it.by);
    if (by && it.skill !== 0) {
      by.useful += it.useful;
      by.healing += it.points;
    }
  }
  for (const it of told.uses.filter((it) => has(it.from) && it.end === "done")) {
    const by = row(it.by);
    if (by) by.used += 1;
  }
  for (const [t, by] of run.details.attacks) {
    const own = has(t) && by <= run.members.length ? row(told.whoIs(by)) : null;
    if (own) own.attacks += 1;
  }
  for (const [t, by, target] of run.details.interrupted) {
    const own = has(t) && told.whoIs(target).is === "foe" ? row(told.whoIs(by)) : null;
    if (own) own.interrupts += 1;
  }
  for (const [t, by, target] of run.details.knocked_down) {
    const own = has(t) && told.whoIs(target).is === "foe" ? row(told.whoIs(by)) : null;
    if (own) own.knock_downs += 1;
  }
  for (const [t, who] of run.details.died) {
    const own = has(t) && who <= run.members.length ? row(told.whoIs(who)) : null;
    if (own) own.deaths += 1;
  }
  for (const { died, by } of run.foes) {
    const own = died !== null && has(died) && by !== null && "member" in by ? table.at(`${by.member}`, () => ({ member: by.member })) : null;
    if (own) own.kills += 1;
  }
  const all = sum(table.all, (it) => it.values.damage ?? 0);
  return table.done(({ values, of }) => {
    const own = values as Record<keyof typeof EMPTY_MEMBER, number>;
    const minutes = length / 60_000;
    own.share = part100(own.damage, all);
    own.each_second = length > 0 ? own.damage / (length / 1_000) : 0;
    own.healing_each_second = length > 0 ? own.useful / (length / 1_000) : 0;
    own.skills_each_minute = minutes > 0 ? own.used / minutes : 0;
    own.attacks_each_minute = minutes > 0 ? own.attacks / minutes : 0;
    own.alive = part100(sum(aliveIn(part, of.member), ([from, to]) => to - from), length);
  });
}
export const EMPTY_MEMBER = zeros(
  "damage",
  "share",
  "each_second",
  "healing",
  "useful",
  "healing_each_second",
  "taken",
  "worn_down",
  "deaths",
  "used",
  "skills_each_minute",
  "attacks",
  "attacks_each_minute",
  "kills",
  "interrupts",
  "knock_downs",
  "alive",
);

export interface SkillOf {
  by: Owner;
  skill: number;
}
export const EMPTY_DAMAGE = {
  ...zeros("points", "hits", "arrows", "more"),
  each: null as number | null,
  highest: null as number | null,
  critical: null as number | null,
};

/** Damage by whom and with which skill. */
export function damageBySkill({ told, has }: Part) {
  const table = new Table<SkillOf, keyof typeof EMPTY_DAMAGE>(EMPTY_DAMAGE);
  for (const it of told.blows.filter((it) => has(it.t))) {
    const own = table.at(`${it.by.key} ${it.skill}`, () => ({ by: it.by, skill: it.skill }));
    own.points += it.points;
    own.more += it.more;
    if (it.isArrow) own.arrows += it.points;
    else {
      own.hits += 1;
      own.highest = Math.max(own.highest ?? 0, it.points + it.more);
      own.critical = (own.critical ?? 0) + (it.isCritical ? 1 : 0);
    }
  }
  return table.done(({ values }) => {
    const own = values as Record<keyof typeof EMPTY_DAMAGE, number>;
    if (own.hits === 0) return;
    own.each = (own.points - own.arrows) / own.hits;
    own.critical = part100(own.critical, own.hits);
  });
}

export interface FromTo {
  by: Owner;
  to: Owner;
  skill: number;
}
export const EMPTY_POINTS = zeros("points", "hits");

/** Damage by whom and to whom. `bySkill`: with which skill as well. `itself`: without what spirits and minions suffered for a member. */
export function damageBetween({ told, has }: Part, bySkill: boolean, itself = false) {
  const table = new Table<FromTo, keyof typeof EMPTY_POINTS>(EMPTY_POINTS);
  for (const it of told.blows.filter((it) => has(it.t) && (!itself || it.isOnMember))) {
    const skill = bySkill ? it.skill : 0;
    const own = table.at(`${it.by.key} ${it.to.key} ${skill}`, () => ({ by: it.by, to: it.to, skill }));
    own.points += it.points;
    own.hits += it.isArrow ? 0 : 1;
  }
  return table.done();
}

export const EMPTY_HEALING = zeros("points", "useful", "arrows", "times", "needless");

/** Healing of the party and its helpers by whom and with which skill. Without a skill it comes back by itself. */
export function healingBySkill({ told, has }: Part) {
  const table = new Table<SkillOf, keyof typeof EMPTY_HEALING>(EMPTY_HEALING);
  for (const it of told.heals.filter((it) => has(it.t))) {
    const own = table.at(`${it.by.key} ${it.skill}`, () => ({ by: it.by, skill: it.skill }));
    own.points += it.points;
    own.useful += it.useful;
    if (it.isArrow) own.arrows += it.points;
    else own.times += 1;
  }
  return table.done(({ values }) => {
    const own = values as Record<keyof typeof EMPTY_HEALING, number>;
    own.needless = part100(own.points - own.useful, own.points);
  });
}

export const EMPTY_HEALED = zeros("points");

/** What members had lost and somebody gave back to them with a skill. */
export function healingBetween({ told, has }: Part) {
  const table = new Table<Omit<FromTo, "skill">, keyof typeof EMPTY_HEALED>(EMPTY_HEALED);
  for (const it of told.heals.filter((it) => has(it.t) && it.skill !== 0)) {
    table.at(`${it.by.key} ${it.to.key}`, () => ({ by: it.by, to: it.to })).points += it.useful;
  }
  return table.done();
}

export const EMPTY_USAGE = {
  ...zeros("used", "failed", "stopped", "each_minute", "energy", "recharging", "unpaid", "using", "ready", "in_fights"),
  /** Seconds, and nothing if there is nothing to tell. */
  recharge: null as number | null,
  gap: null as number | null,
  first: null as number | null,
  cast: null as number | null,
};
const STOPPED: End[] = ["interrupted", "knocked_down", "died"];

/** How each member used its skills. `bars` are those of the team, so that also those that nobody used are in it. */
export function usage(part: Part, bars: number[][]) {
  const { run, told, has, fights, length } = part;
  const table = new Table<SkillOf, keyof typeof EMPTY_USAGE>(EMPTY_USAGE);
  const add = (member: number, skill: number) => {
    const by = told.whoIs(member + 1);
    return table.at(`${member} ${skill}`, () => ({ by, skill }));
  };
  bars.forEach((bar, member) => bar.filter((it) => it !== 0).forEach((it) => add(member, it)));
  const uses = new Lists<Use>();
  for (const it of told.uses.filter((it) => it.by.is === "member" && has(it.from))) {
    const own = add(it.by.member, it.skill);
    if (it.end === "done") own.used += 1;
    else if (it.end === "failed") own.failed += 1;
    else if (STOPPED.includes(it.end)) own.stopped += 1;
    own.energy += it.energy;
    uses.add(`${it.by.member} ${it.skill}`, it);
  }
  for (const [t, by] of run.details.attacks) {
    if (by <= run.members.length && has(t)) add(by - 1, 0).used += 1;
  }
  for (const [t, by] of run.details.lost_shots) {
    if (by <= run.members.length && has(t)) add(by - 1, 0).failed += 1;
  }
  const alive = run.members.map((_, member) => aliveIn(part, member));
  const times = alive.map((all) => sum(all, ([from, to]) => to - from));
  const spansOf = (rows: Details["recharging"]) => {
    const all = new Lists<Span>();
    for (const [from, to, member, skill] of rows) all.add(`${member} ${skill}`, [from, to]);
    return all;
  };
  const recharging = spansOf(run.details.recharging);
  const unpaid = spansOf(run.details.unpaid);
  return table.done(({ key, of, values }) => {
    const own = values as Record<keyof typeof EMPTY_USAGE, number>;
    own.each_minute = length > 0 ? own.used / (length / 60_000) : 0;
    if (of.skill === 0) return;
    const { member } = of.by;
    const all = uses.of(key);
    const time = times[member] ?? 0;
    const inside = alive[member] ?? [];
    const recharges = recharging.of(key);
    own.recharging = part100(overlap(recharges, inside), time);
    own.unpaid = part100(overlap(unpaid.of(key), inside), time);
    own.using = part100(overlap(union(all.map(spanOf)), inside), time);
    own.ready = Math.max(0, 100 - own.recharging - own.unpaid - own.using);
    values.recharge = meanOf(recharges.filter(([from]) => has(from)).map(([from, to]) => (to - from) / 1_000));
    values.cast = meanOf(all.filter((it) => it.end === "done").map((it) => (it.to - it.from) / 1_000));
    const gaps: number[] = [];
    const firsts: number[] = [];
    for (const fight of fights) {
      const inIt = all.filter((it) => it.from >= fight.from - CALM && it.from <= fight.to);
      if (inIt[0]) firsts.push(Math.max(0, inIt[0].from - fight.from) / 1_000);
      inIt.slice(1).forEach((it, at) => gaps.push((it.from - inIt[at]!.from) / 1_000));
    }
    values.gap = meanOf(gaps);
    values.first = meanOf(firsts);
    own.in_fights = part100(firsts.length, fights.length);
  });
}

export interface Stopped {
  by: Owner;
  target: Owner;
  /** What the target was using, 0 for an attack. */
  skill: number;
  /** With what it was stopped, 0 for an attack. */
  because: number;
}
export const EMPTY_STOPPED = zeros("times");

/** Which skills were interrupted, by whom and with what. */
export function interruptions({ run, told, has }: Part) {
  const table = new Table<Stopped, keyof typeof EMPTY_STOPPED>(EMPTY_STOPPED);
  for (const [t, by, target, skill, because] of run.details.interrupted) {
    if (!has(t)) continue;
    const of = { by: told.whoIs(by), target: told.whoIs(target), skill, because };
    table.at(`${of.by.key} ${of.target.key} ${skill} ${because}`, () => of).times += 1;
  }
  return table.done();
}

export interface EffectOn {
  /** `null` if it is about all together. */
  on: Owner | null;
  /** 0 for a condition. */
  skill: number;
  condition: string | null;
  /** Who has brought it, with which skill, and for how long in all. */
  by: Map<string, { owner: Owner; skill: number; time: number }>;
  /** It comes from the own side. */
  isFriendly: boolean;
}
export const EMPTY_EFFECT = { ...zeros("up", "times"), lasted: null as number | null };

/** The ground is no friend of the party either. */
export const isOfFoes = ({ is }: Owner) => is === "foe" || is === "ground";

/**
 * What was on the members of the party or on foes, in parts of the time that they were in a fight and alive. `each`: for each member and
 * each kind of foe, and otherwise for all together. `by`: only what this member has brought.
 */
export function effects(part: Part, of: "member" | "foe", each: boolean, by: number | null = null) {
  const { run, told, fights } = part;
  const windows = fights.map(spanOf);
  const alive = run.members.map((_, member) => aliveIn(part, member));
  const times = new Map<string, number>();
  const count = (key: string, time: number) => times.set(key, (times.get(key) ?? 0) + time);
  const about = (owner: Owner) => (each ? owner.key : "all");
  if (of === "member") alive.forEach((all, member) => count(about(told.whoIs(member + 1)), sum(all, ([from, to]) => to - from)));
  else for (const it of told.awake) count(about(it.who), overlap([spanOf(it)], windows));

  const table = new Table<EffectOn, keyof typeof EMPTY_EFFECT>(EMPTY_EFFECT);
  /** Of each one that had it, because nobody can have it twice. */
  const spans = new Map<string, Map<number, Span[]>>();
  const insideOf = (owner: Owner) => (owner.is === "member" ? alive[owner.member]! : windows);
  for (const it of told.on) {
    if (it.on.is !== of || (by !== null && it.by.member !== by)) continue;
    const time = overlap([spanOf(it)], insideOf(it.on));
    if (time <= 0) continue;
    const isFriendly = isOfFoes(it.by) === (of === "foe");
    const key = `${about(it.on)} ${it.condition ?? it.skill} ${isFriendly}`;
    const own = table.at(key, () => {
      const what = it.condition ? { skill: 0, condition: it.condition } : { skill: it.skill, condition: null };
      return { on: each ? it.on : null, ...what, by: new Map(), isFriendly };
    });
    own.times += 1;
    own.lasted = (own.lasted ?? 0) + (it.to - it.from) / 1_000;
    const sources = table.of(key)!.by;
    const from = `${it.by.key} ${it.skill}`;
    const source = sources.get(from) ?? { owner: it.by, skill: it.skill, time: 0 };
    source.time += time;
    sources.set(from, source);
    const all = spans.get(key) ?? new Map<number, Span[]>();
    all.set(it.id, [...(all.get(it.id) ?? []), spanOf(it)]);
    spans.set(key, all);
  }
  return table.done(({ key, of: it, values }) => {
    const own = values as Record<keyof typeof EMPTY_EFFECT, number>;
    const inside = of === "member" ? (id: number) => alive[id - 1]! : () => windows;
    const up = sum([...spans.get(key)!], ([id, all]) => overlap(union(all), inside(id)));
    own.up = Math.min(100, part100(up, times.get(it.on?.key ?? "all") ?? 0));
    own.lasted /= own.times;
  });
}

/** When the same effect came from others in another run. */
export function joinEffects(all: EffectOn, next: EffectOn): EffectOn {
  const by = new Map([...all.by].map(([key, it]) => [key, { ...it }]));
  for (const [key, it] of next.by) by.set(key, { ...it, time: it.time + (by.get(key)?.time ?? 0) });
  return { ...all, by };
}

export const EMPTY_ENERGY = zeros("at_once", "arrows", "paid", "balance");

/** What each skill cost a member, and what it brought. Without a skill it is what comes by itself, and also Soul Reaping. */
export function energyBySkill({ run, told, has }: Part) {
  const table = new Table<{ member: number; skill: number; by: Owner }, keyof typeof EMPTY_ENERGY>(EMPTY_ENERGY);
  const at = (member: number, skill: number, by: Owner) => table.at(`${member} ${skill} ${by.key}`, () => ({ member, skill, by }));
  for (const [t, target, skill, points] of run.details.energised) {
    const who = told.whoIs(target);
    // The log does not say who gave it
    if (has(t) && who.is === "member" && target <= run.members.length) at(who.member, skill, who).at_once += points;
  }
  for (const [t, target, by, skill, points] of run.details.energised_by_arrows) {
    const who = told.whoIs(target);
    if (has(t) && who.is === "member") at(who.member, skill, told.whoIs(by)).arrows += points;
  }
  for (const it of told.uses.filter((it) => it.by.is === "member" && it.energy > 0 && has(it.from))) {
    at(it.by.member, it.skill, it.by).paid += it.energy;
  }
  return table.done(({ values }) => {
    const own = values as Record<keyof typeof EMPTY_ENERGY, number>;
    own.balance = own.at_once + own.arrows - own.paid;
  });
}

export const EMPTY_FOE = {
  ...zeros("all", "killed", "by_foes", "to_party", "to_others", "taken", "used", "interrupted", "knocked_down", "kills"),
  /** Seconds from when it noticed somebody until it died. */
  lived: null as number | null,
};

/** Each kind of foe, without what its spirits and minions suffered. */
export function foes({ run, told, has, fights }: Part) {
  const table = new Table<{ foe: Owner; level: number }, keyof typeof EMPTY_FOE>(EMPTY_FOE);
  const itself = new Map(run.seen.filter((it) => it.side === "foe").map((it) => [it.id, it]));
  const at = (id: number) => {
    const foe = told.whoIs(id);
    return table.at(foe.key, () => ({ foe, level: itself.get(id)?.level ?? 0 }));
  };
  const noticed = new Map<number, number>();
  for (const [from, , who] of run.details.awake) noticed.set(who, Math.min(from, noticed.get(who) ?? Infinity));
  // The bot of a farm never comes to most foes of the map
  for (const id of itself.keys()) if (!run.is_farm || noticed.has(id)) at(id).all += 1;
  const lived = new Lists<number>();
  // One that was brought back dies again
  for (const [who, t] of new Map(run.details.died.map(([t, who]) => [who, t]))) {
    if (!itself.has(who) || !has(t)) continue;
    at(who).killed += 1;
    const since = noticed.get(who);
    if (since !== undefined && since <= t) lived.add(told.whoIs(who).key, (t - since) / 1_000);
  }
  for (const foe of run.foes.filter((it) => isKilledByFoes(it) && has(it.died!))) {
    const { name, level } = run.kinds[foe.kind]!;
    const own = table.all.find((it) => it.of.foe.name === name && it.of.level === level);
    if (own) (own.values as Record<string, number>).by_foes! += 1;
  }
  for (const [t, , target] of run.details.interrupted) if (itself.has(target) && has(t)) at(target).interrupted += 1;
  for (const [t, , target] of run.details.knocked_down) if (itself.has(target) && has(t)) at(target).knocked_down += 1;
  const row = (foe: Owner) => table.at(foe.key, () => ({ foe, level: 0 }));
  for (const it of told.blows.filter((it) => has(it.t))) {
    if (it.to.is === "foe") row(it.to).taken += it.points;
    else if (it.by.is !== "foe") continue;
    else if (it.isOnMember) row(it.by).to_party += it.points;
    else row(it.by).to_others += it.points;
  }
  for (const it of told.uses) if (it.by.is === "foe" && it.end === "done" && has(it.from)) row(it.by).used += 1;
  for (const death of fights.flatMap((it) => it.deaths)) {
    const own = table.all.find((it) => it.of.foe.name === death.by);
    if (own) (own.values as Record<string, number>).kills! += 1;
  }
  const all = table.done(({ key, values }) => {
    values.lived = meanOf(lived.of(key));
  });
  // Others use skills for themselves far away
  return run.is_farm ? all.filter(({ values }) => values.all || values.to_party || values.taken) : all;
}

/** How often each skill was the first, second and so on that somebody used in a fight, in parts of the fights that had so many. */
export function openings({ told, fights }: Part, member: number, most: number): Map<number, number>[] {
  const places = Array.from({ length: most }, () => new Map<number, number>());
  for (const skills of ordersOf(told.uses, fights, member)) {
    skills.slice(0, most).forEach((skill, at) => places[at]!.set(skill, (places[at]!.get(skill) ?? 0) + 1));
  }
  return places;
}

/** How often one skill came right after another in the same fight. */
export function followers({ told, fights }: Part, member: number): Map<number, Map<number, number>> {
  const all = new Map<number, Map<number, number>>();
  for (const skills of ordersOf(told.uses, fights, member)) {
    skills.slice(1).forEach((next, at) => {
      const own = all.get(skills[at]!) ?? new Map<number, number>();
      own.set(next, (own.get(next) ?? 0) + 1);
      all.set(skills[at]!, own);
    });
  }
  return all;
}

/** The skills of a member in each fight in their order, also those shortly before it. */
function ordersOf(uses: Use[], fights: Part["fights"], member: number): number[][] {
  const own = uses.filter((it) => it.by.member === member && it.end === "done");
  return fights.map((fight, at) => {
    const from = Math.max(fight.from - CALM, at > 0 ? fights[at - 1]!.to : 0);
    return own.filter((it) => it.from >= from && it.from <= fight.to).map((it) => it.skill);
  });
}

/** Points in each second of a stretch of time. */
export function eachSecond(all: { t: number; points: number }[], from: number, to: number): number[] {
  const seconds = Array.from({ length: Math.max(1, Math.ceil((to - from) / 1_000)) }, () => 0);
  for (const { t, points } of all) {
    const at = Math.floor((t - from) / 1_000);
    if (at >= 0 && at < seconds.length) seconds[at]! += points;
  }
  return seconds;
}

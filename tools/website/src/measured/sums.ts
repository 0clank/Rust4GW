// What the runs on a map come to: those of one team in the vanquish guide, and those of all known teams in scripts/measure.

import { isStranded, type Death, type Mission, type OfSkill, type Run } from "../build-editor/runs";
import type { Group } from "../site/data";
import type { Danger, Lost, MeasuredFoe, MeasuredMap, MeasuredMission, MeasuredTeam, Share } from "./measured";
import { better } from "./results";

/** What is kept of a simulated run. */
export interface Kept {
  seed: number;
  error: string | null;
  seconds: number;
  killed: number;
  left: number;
  /** How often the whole party died. */
  wipes: number;
  members: { deaths: number; damage: number; healing: number }[];
  /** Those from before 2026-12-27 do not know which foes died there. */
  fights: { from: number; to: number; at: [number, number]; taken: number; killed?: Record<string, number>; deaths: Death[] }[];
  kinds: { name: string; to_party: number; kills: number; skills: Record<string, number> }[];
  way: [number, number][];
  /** The player was dead and nobody could help: build-editor/runs.ts. */
  isStranded?: boolean;
  /** Only of a mission. Times are in seconds. */
  mission?: Pick<Mission, "won" | "lost">;
}

export interface PlayedTeam {
  key: string;
  name: string;
  classes: string[];
  /** Of a team that was made smaller: the one it is from, and who is left of it. */
  from?: { key: string; members: number[] };
  runs: Kept[];
}

const pointsOf = (skills: Record<string, OfSkill>, what: (it: OfSkill) => number) => Object.values(skills).reduce((sum, it) => sum + what(it), 0);

/** Without all that only a page about one run shows. */
export function keptOf({ seed, error, mission, seconds, killed, left, members, fights, kinds, shrines, looks }: Run): Kept {
  return {
    seed,
    error,
    seconds,
    killed,
    left,
    wipes: shrines.length,
    members: members.map((it) => ({
      deaths: it.deaths,
      damage: pointsOf(it.skills, (skill) => skill.damage + skill.worn_down),
      healing: pointsOf(it.skills, (skill) => skill.healing),
    })),
    fights: fights.map(({ from, to, at, killed, deaths, taken }) => ({ from, to, at, taken, killed, deaths })),
    kinds: kinds.map(({ name, to_party, kills, skills }) => ({
      name,
      to_party,
      kills,
      skills: Object.fromEntries(Object.entries(skills).map(([id, it]) => [id, it.damage + it.worn_down])),
    })),
    way: looks.at.map(([x, y]) => [Math.round(x), Math.round(y)]),
    ...(isStranded({ error, looks }) ? { isStranded: true } : {}),
    ...(mission ? { mission: { won: mission.won, lost: mission.lost } } : {}),
  };
}

const DANGERS = 8;
const SKILLS = 4;
/** So much of a party dead in one fight is a lost fight. */
const NEARLY_ALL = 0.75;
/** A corner of the way that is less than this away from the straight line is left out. */
const STRAIGHT = 60;

const sum = (all: number[]) => all.reduce((sum, it) => sum + it, 0);
const mean = (all: number[]) => sum(all) / Math.max(1, all.length);
const digits = (value: number, digits: number) => Number(value.toFixed(digits));
/** A mission is won with foes left, and then the time is that of the end. */
export const isCleared = ({ mission, error, left }: Kept) => (mission ? mission.won !== null : error === null && left === 0);
const secondsOf = ({ mission, seconds }: Kept) => mission?.won ?? seconds;
const leftOf = ({ mission, left }: Kept) => (mission ? 0 : left);
const deathsIn = (run: Kept) => sum(run.members.map((it) => it.deaths));

class Counter {
  readonly all = new Map<string, number>();
  add(name: string, value = 1) {
    this.all.set(name, (this.all.get(name) ?? 0) + value);
  }
  shares(most: number): Share[] {
    const total = sum([...this.all.values()]);
    const sorted = [...this.all].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
    return sorted.slice(0, most).map(([name, value]) => [name, digits(value / total, 3)]);
  }
}

export function sumOfTeam({ key, name, classes, from, runs }: PlayedTeam): MeasuredTeam {
  const cleared = runs.filter(isCleared);
  return {
    key,
    name,
    classes,
    ...(from ? { from } : {}),
    runs: runs.length,
    cleared: cleared.length,
    deaths: digits(mean(runs.map(deathsIn)), 1),
    seconds: cleared.length > 0 ? Math.round(mean(cleared.map(secondsOf))) : null,
    left: Math.round(mean(runs.map(leftOf))),
  };
}

/** The group with one of these kinds of foes that is the nearest to the fight. Without one, somebody has followed the party from far away. */
export function groupOf(groups: readonly Group[], [x, y]: [number, number], kinds: readonly (string | null)[]): Group | null {
  const fitting = groups.filter((it) => it.foes.some(({ name }) => kinds.includes(name)));
  const away = (it: Group) => Math.hypot(it.x - x, it.y - y);
  return fitting.reduce<Group | null>((best, it) => (best && away(best) <= away(it) ? best : it), null);
}

/** Those that kill come first, and then those that cost the most health. */
function dangersOf(runs: readonly Kept[], groups: readonly Group[], nameOf: (skill: number) => string): Danger[] {
  const found = new Map<Group, { deaths: number; wipes: number; harm: number; by: Counter; skills: Counter }>();
  const of = (group: Group) => {
    const own = found.get(group) ?? { deaths: 0, wipes: 0, harm: 0, by: new Counter(), skills: new Counter() };
    found.set(group, own);
    return own;
  };
  const skillOf = (skill: number) => (skill === 0 ? "" : nameOf(skill));
  for (const run of runs) {
    for (const fight of run.fights) {
      const here = groupOf(groups, fight.at, Object.keys(fight.killed ?? {}));
      if (here) of(here).harm += fight.taken;
      const most = new Map<Group, number>();
      for (const death of fight.deaths) {
        const group = groupOf(groups, fight.at, [death.by]);
        if (!group) continue;
        const own = of(group);
        own.deaths++;
        own.by.add(death.by!);
        for (const hit of death.hits) own.skills.add(skillOf(hit.skill), hit.points);
        most.set(group, (most.get(group) ?? 0) + 1);
      }
      const [first] = [...most].sort((a, b) => b[1] - a[1]);
      if (first && fight.deaths.length >= run.members.length * NEARLY_ALL) found.get(first[0])!.wipes++;
    }
  }
  // Nobody has died there, so it is what such foes do on the whole map
  const everywhere = (group: Group, { by, skills }: { by: Counter; skills: Counter }) => {
    for (const kind of runs.flatMap((it) => it.kinds)) {
      if (kind.to_party <= 0 || !group.foes.some((it) => it.name === kind.name)) continue;
      by.add(kind.name, kind.to_party);
      for (const [skill, points] of Object.entries(kind.skills)) if (points > 0) skills.add(skillOf(Number(skill)), points);
    }
  };
  return [...found]
    .filter(([, it]) => it.deaths > 0 || it.harm > 0)
    .sort((a, b) => b[1].deaths - a[1].deaths || b[1].harm - a[1].harm || a[0].number - b[0].number)
    .slice(0, DANGERS)
    .map(([group, own]) => {
      const { deaths, wipes, harm, by, skills } = own;
      if (deaths === 0) everywhere(group, own);
      return {
        group: group.number,
        at: [Math.round(group.x), Math.round(group.y)],
        foes: group.foes.map(({ name, count }): [string, number] => [name, Math.max(1, Math.round(count))]).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])),
        boss: group.foes.find((it) => it.boss)?.name ?? null,
        deaths,
        wipes,
        ...(harm > 0 ? { harm: Math.round(harm / runs.length) } : {}),
        by: by.shares(3),
        skills: skills.shares(SKILLS),
      };
    });
}

/** Without the points that lie on the line between others. */
// https://en.wikipedia.org/wiki/Ramer%E2%80%93Douglas%E2%80%93Peucker_algorithm
export function thinned(way: [number, number][], most = STRAIGHT): [number, number][] {
  if (way.length < 3) return way;
  const [[ax, ay], [bx, by]] = [way[0]!, way.at(-1)!];
  const long = Math.hypot(bx - ax, by - ay);
  const away = ([x, y]: [number, number]) => (long === 0 ? Math.hypot(x - ax, y - ay) : Math.abs((bx - ax) * (ay - y) - (ax - x) * (by - ay)) / long);
  let far = 0;
  for (let at = 1; at < way.length - 1; at++) if (away(way[at]!) > away(way[far] ?? way[0]!) || far === 0) far = at;
  if (away(way[far]!) <= most) return [way[0]!, way.at(-1)!];
  return [...thinned(way.slice(0, far + 1), most).slice(0, -1), ...thinned(way.slice(far), most)];
}

/** The best one first. */
function sorted(played: PlayedTeam[]): { team: PlayedTeam; sum: MeasuredTeam }[] {
  const teams = played.filter((it) => it.runs.length > 0).map((it) => ({ team: it, sum: sumOfTeam(it) }));
  return teams.sort((a, b) => better(a.sum, b.sum) || a.sum.key.localeCompare(b.sum.key));
}

export function sumOfMap(map: number, party: number, played: PlayedTeam[], groups: readonly Group[], nameOf: (skill: number) => string): MeasuredMap {
  const teams = sorted(played);
  const runs = teams.flatMap((it) => it.team.runs);
  const isPart = runs.every((it) => !isCleared(it)) && runs.filter((it) => it.wipes === 0).length * 2 > runs.length;
  const whole = (teams[0]?.team.runs ?? []).filter(isCleared).sort((a, b) => a.seconds - b.seconds);
  return {
    map,
    runs: runs.length,
    party,
    ...(isPart ? { isPart } : {}),
    teams: teams.map((it) => it.sum),
    way: thinned(whole[0]?.way ?? []),
    dangers: dangersOf(runs, groups, nameOf),
  };
}

/** The bot gives up after some time, or once the player is dead and nobody can help. The mission itself would go on. */
const whyLost = ({ mission, isStranded }: Kept) => mission?.lost?.why ?? (isStranded ? "you died, and nobody could resurrect you" : "it took too long");
export function sumOfMission(place: Pick<MeasuredMission, "map" | "slug" | "mode" | "party">, played: PlayedTeam[]): MeasuredMission {
  const teams = sorted(played);
  const runs = teams.flatMap((it) => it.team.runs);
  const failed = Map.groupBy(runs.filter((it) => !isCleared(it)), whyLost);
  const lost = [...failed].map(([why, all]): Lost => [why, all.length, Math.round(mean(all.map((it) => it.mission?.lost?.at ?? it.seconds)))]);
  return { ...place, runs: runs.length, teams: teams.map((it) => it.sum), lost: lost.sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])) };
}

/** Which kinds of foes killed how many on which map, by the runs of all teams. */
export function sumOfFoes(played: { slug: string; teams: PlayedTeam[] }[], nameOf: (skill: number) => string): Record<string, MeasuredFoe> {
  const found = new Map<string, { maps: Counter; skills: Counter }>();
  for (const { slug, teams } of played) {
    for (const death of teams.flatMap((it) => it.runs).flatMap((it) => it.fights).flatMap((it) => it.deaths)) {
      if (death.by === null) continue;
      const own = found.get(death.by) ?? { maps: new Counter(), skills: new Counter() };
      found.set(death.by, own);
      own.maps.add(slug);
      for (const hit of death.hits) if (hit.by === death.by) own.skills.add(hit.skill === 0 ? "" : nameOf(hit.skill), hit.points);
    }
  }
  const sorted = [...found].sort((a, b) => a[0].localeCompare(b[0]));
  return Object.fromEntries(
    sorted.map(([name, { maps, skills }]) => {
      const all = [...maps.all].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
      return [name, { deaths: sum(all.map((it) => it[1])), maps: all, skills: skills.shares(SKILLS) }];
    }),
  );
}

// What the runs of all teams on a map come to.

import type { Death } from "../../src/build-editor/runs";
import type { Danger, Help, MeasuredFoe, MeasuredMap, MeasuredTeam, Share } from "../../src/measured/measured";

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
  fights: { from: number; to: number; at: [number, number]; taken: number; deaths: Death[] }[];
  kinds: { name: string; to_party: number; kills: number; skills: Record<string, number> }[];
  way: [number, number][];
}

export interface PlayedTeam {
  key: string;
  name: string;
  classes: string[];
  /** The names of all skills in the team. */
  skills: string[];
  /** Of a team that was made smaller: the one it is from, and who is left of it. */
  from?: { key: string; members: number[] };
  runs: Kept[];
}

/** Foes that stand together, with their average number. */
export interface Group {
  number: number;
  x: number;
  y: number;
  foes: { name: string; count: number; boss: boolean }[];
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
const isCleared = (run: Kept) => run.error === null && run.left === 0;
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
    seconds: cleared.length > 0 ? Math.round(mean(cleared.map((it) => it.seconds))) : null,
    left: Math.round(mean(runs.map((it) => it.left))),
  };
}

/** Whoever nearly always clears the map comes first, and of those the ones with fewer deaths. One lucky run counts less than ten good ones. */
// Laplace's rule: https://en.wikipedia.org/wiki/Rule_of_succession
const chance = ({ cleared, runs }: MeasuredTeam) => (cleared + 1) / (runs + 2);
export const better = (a: MeasuredTeam, b: MeasuredTeam) => chance(b) - chance(a) || a.left - b.left || a.deaths - b.deaths || (a.seconds ?? 0) - (b.seconds ?? 0) || a.key.localeCompare(b.key);

/** The group with this kind of foe that is the nearest to the fight. Without one, somebody has followed the party from far away. */
export function groupOf(groups: readonly Group[], [x, y]: [number, number], by: string | null): Group | null {
  const fitting = groups.filter((it) => it.foes.some(({ name }) => name === by));
  const away = (it: Group) => Math.hypot(it.x - x, it.y - y);
  return fitting.reduce<Group | null>((best, it) => (best && away(best) <= away(it) ? best : it), null);
}

/** A skill has to be in so many teams, and missing in so many, to say something about it. */
const ENOUGH = 4;
const HELPS = 5;

/** Skills whose teams clear the map much more often than the others. Of those that are always in the same teams only the first. */
export function helpsOf(teams: readonly PlayedTeam[]): Help[] {
  const rate = (all: readonly PlayedTeam[]) => mean(all.map(({ runs }) => runs.filter(isCleared).length / runs.length));
  const seen = new Set<string>();
  return [...new Set(teams.flatMap((it) => it.skills))]
    .flatMap((skill): (Help & { teams: string })[] => {
      const [own, others] = [teams.filter((it) => it.skills.includes(skill)), teams.filter((it) => !it.skills.includes(skill))];
      if (own.length < ENOUGH || others.length < ENOUGH) return [];
      return [{ skill, with: digits(rate(own), 2), without: digits(rate(others), 2), teams: own.map((it) => it.key).join() }];
    })
    .filter((it) => it.with > it.without)
    .sort((a, b) => b.with - b.without - (a.with - a.without) || a.skill.localeCompare(b.skill))
    .filter((it) => !seen.has(it.teams) && seen.add(it.teams))
    .slice(0, HELPS)
    .map(({ teams: _, ...it }) => it);
}

function dangersOf(teams: readonly PlayedTeam[], groups: readonly Group[], nameOf: (skill: number) => string): Danger[] {
  const found = new Map<Group, { deaths: number; wipes: number; by: Counter; skills: Counter }>();
  for (const run of teams.flatMap((it) => it.runs)) {
    for (const fight of run.fights) {
      const most = new Map<Group, number>();
      for (const death of fight.deaths) {
        const group = groupOf(groups, fight.at, death.by);
        if (!group) continue;
        const own = found.get(group) ?? { deaths: 0, wipes: 0, by: new Counter(), skills: new Counter() };
        found.set(group, own);
        own.deaths++;
        own.by.add(death.by!);
        for (const hit of death.hits) own.skills.add(hit.skill === 0 ? "" : nameOf(hit.skill), hit.points);
        most.set(group, (most.get(group) ?? 0) + 1);
      }
      const [first] = [...most].sort((a, b) => b[1] - a[1]);
      if (first && fight.deaths.length >= run.members.length * NEARLY_ALL) found.get(first[0])!.wipes++;
    }
  }
  return [...found]
    .sort((a, b) => b[1].deaths - a[1].deaths || a[0].number - b[0].number)
    .slice(0, DANGERS)
    .map(([group, { deaths, wipes, by, skills }]) => ({
      group: group.number,
      at: [Math.round(group.x), Math.round(group.y)],
      foes: group.foes.map(({ name, count }): [string, number] => [name, Math.max(1, Math.round(count))]).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])),
      boss: group.foes.find((it) => it.boss)?.name ?? null,
      deaths,
      wipes,
      by: by.shares(3),
      skills: skills.shares(SKILLS),
    }));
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

export function sumOfMap(map: number, party: number, played: PlayedTeam[], groups: readonly Group[], nameOf: (skill: number) => string): MeasuredMap {
  const teams = played.filter((it) => it.runs.length > 0).map((it) => ({ team: it, sum: sumOfTeam(it) }));
  teams.sort((a, b) => better(a.sum, b.sum));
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
    dangers: dangersOf(teams.map((it) => it.team), groups, nameOf),
    helps: helpsOf(teams.map((it) => it.team)),
  };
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

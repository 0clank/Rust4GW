// What a farm gives in an hour. A farm is a map that is vanquished in hard mode, the farm of a bot, or a way that somebody has drawn. What is
// recorded comes first. Where nothing is, the foes on the way count, and the gold items that so many foes drop in recorded runs.

import type { Mode } from "../build-editor/team";
import { linesOf, type Trip, type RoutePart } from "../community/routes";
import { spotsIn } from "../database/model";
import { RANGES, type Point } from "../route-planner/way";
import { RARITIES, type FoeOf, type Foes, type ItemOf, type MapOf, type Rarity, type RunOf, type Spot } from "../site/data";
import { nameOfMap } from "../site/now";
import { HUNTS, IN_WAVES, ROUNDS, SAME_FARM } from "./hunts";

/** What one can be after. */
export const AFTER = ["gold", "coins", "foes", "item"] as const;
export type After = (typeof AFTER)[number];

/** What a farm is: a map as a whole, that of a bot, or a way that somebody has drawn. */
export const SORTS = ["map", "known", "drawn"] as const;
export type Sort = (typeof SORTS)[number];

/** The recorded runs of a farm. */
export interface Recorded {
  runs: number;
  party: number;
  /** All of these are for one run, on average. */
  seconds: number;
  killed: number;
  coins: number;
  items: Record<Rarity, number>;
}

export interface Farm extends Recorded {
  map: MapOf;
}

export interface Row {
  /** In the address. Some runs are called after their map, so those of the routes begin with `route-`. */
  key: string;
  sort: Sort;
  name: string;
  /** What is not a map as a whole. */
  trip: Trip | null;
  /** Other ways to do the same farm, for another class or party. */
  others: Trip[];
  maps: readonly number[];
  mode: Mode | null;
  /** `null`: any. */
  party: number | null;
  /** Of one run, recorded or as its author says. */
  seconds: number | null;
  /** In one run. */
  killed: number | null;
  /** Nothing if nobody has recorded a run. Then all the numbers are only about right. */
  recorded: Recorded | null;
  /** In an hour. Nothing if it is not known. */
  gold: number | null;
  coins: number | null;
  foes: number | null;
  /** Foes in one run that can drop the item, and in an hour. Nothing if no item is chosen. */
  droppers: number | null;
  item: number | null;
}

const HOUR = 3_600;
const sum = (all: readonly number[]) => all.reduce((total, it) => total + it, 0);
const mean = (all: number[]) => sum(all) / all.length;

function averageOf(runs: readonly RunOf[]): Recorded {
  const of = (what: (run: RunOf) => number) => mean(runs.map(what));
  return {
    runs: runs.length,
    party: Math.max(...runs.map((it) => it.party)),
    seconds: of((it) => it.seconds),
    killed: of((it) => it.killed),
    coins: of((it) => it.coins),
    items: Object.fromEntries(RARITIES.map((rarity) => [rarity, of((it) => it.items[rarity] ?? 0)])) as Record<Rarity, number>,
  };
}

export function farmsOf(runs: readonly RunOf[], maps: ReadonlyMap<number, MapOf>): Farm[] {
  return [...Map.groupBy(runs, (it) => it.map)].flatMap(([id, own]) => {
    const map = maps.get(id);
    return map ? [{ map, ...averageOf(own) }] : [];
  });
}

/** How many foes on each map can drop an item in hard mode. */
export function droppersOf(item: Pick<ItemOf, "name">, { foes }: Pick<Foes, "foes">): Map<number, number> {
  const found = new Map<number, number>();
  for (const foe of foes) {
    if (!foe.drops.some(([name]) => name === item.name)) continue;
    for (const [map] of spotsIn(foe, "hard")) found.set(map, (found.get(map) ?? 0) + 1);
  }
  return found;
}

const inHour = (value: number | null, seconds: number | null) => (value === null || seconds === null || seconds === 0 ? null : (value / seconds) * HOUR);

/** The maps as a whole, and with an item only those with foes that can drop it, also where nobody has recorded a run. */
export function mapRows(farms: readonly Farm[], maps: ReadonlyMap<number, MapOf>, droppers: ReadonlyMap<number, number> | null): Row[] {
  const byMap = new Map(farms.map((it) => [it.map.id, it]));
  const wanted = droppers ? [...droppers.keys()].flatMap((it) => maps.get(it) ?? []) : farms.map((it) => it.map);
  return wanted.map((map): Row => {
    const recorded = byMap.get(map.id) ?? null;
    const { party = null, seconds = null, killed = null } = recorded ?? {};
    const here = droppers?.get(map.id) ?? null;
    return {
      key: map.slug,
      sort: "map",
      name: nameOfMap(map),
      trip: null,
      others: [],
      maps: [map.id],
      mode: "hard",
      party,
      seconds,
      killed,
      recorded,
      gold: inHour(recorded && recorded.items.gold, seconds),
      coins: inHour(recorded && recorded.coins, seconds),
      foes: inHour(killed, seconds),
      droppers: here,
      item: inHour(here, seconds),
    };
  });
}

/** Gold items for each foe that a party kills, all of the party together. Only a part of them is for the player. */
export const goldOfFoe = (runs: readonly RunOf[]): number => sum(runs.map((it) => it.items.gold ?? 0)) / Math.max(1, sum(runs.map((it) => it.killed / it.party)));

function distance([x, y]: Point, [fromX, fromY]: Point, [toX, toY]: Point): number {
  const [wide, high] = [toX - fromX, toY - fromY];
  const long = wide * wide + high * high;
  const part = long === 0 ? 0 : Math.min(1, Math.max(0, ((x - fromX) * wide + (y - fromY) * high) / long));
  return Math.hypot(x - fromX - part * wide, y - fromY - part * high);
}

const isFight = (it: RoutePart) => it.do === "fight" || it.do === "pull" || it.do === "among";

const isNamed = (name: string, wanted: string) => {
  const [start, end] = wanted.split("*") as [string, string?];
  return end === undefined ? name === start : name.length > start.length + end.length && name.startsWith(start) && name.endsWith(end);
};

/** Whom a farm is after. `null`: whoever stands where it fights. */
function huntedBy({ id, isOurs, maps }: Pick<Trip, "id" | "isOurs" | "maps">, { foes, places }: Pick<Foes, "foes" | "places">): FoeOf[] | null {
  const names = isOurs && Object.hasOwn(HUNTS, id) ? HUNTS[id]! : null;
  if (!names) return null;
  const all = foes.filter((foe) => names.some((it) => isNamed(foe.name, it)));
  const here = all.filter((foe) => foe.places.some((at) => maps.includes(places[at]!.map ?? -1)) || foe.spots.some(([map]) => maps.includes(map)));
  return here.length > 0 ? here : all;
}

export interface Prey {
  /** Everybody whom it is after, also where nobody has recorded them. */
  kinds: FoeOf[];
  /** Those that stand where it goes, as they were recorded. */
  met: { foe: FoeOf; spot: Spot }[];
  /** How often it kills them in one run. */
  rounds: number;
}

/** Whom a bot kills, or who goes a drawn way. `null`: nobody knows, or it only runs. */
export function preyOf(trip: Omit<Trip, "by">, files: Pick<Foes, "foes" | "places">): Prey | null {
  const hunted = huntedBy(trip, files);
  const { isOurs } = trip;
  if (hunted && isOurs && IN_WAVES.includes(trip.id)) return { kinds: hunted, met: [], rounds: 1 };
  if (!hunted && !trip.legs.some((leg) => leg.parts.some(isFight))) return null;
  const met = new Map<Spot, FoeOf>();
  for (const { map, parts, walk } of trip.legs) {
    const lines = linesOf({ steps: [{ parts }], walk });
    const fights = parts.filter(isFight);
    const isMet = (at: Point) =>
      hunted
        ? lines.some((line) => line.some((it, index) => distance(at, line[index - 1] ?? it, it) <= RANGES.earshot))
        : fights.some((it) => it.points.some((point) => distance(at, point, point) <= (it.reach ?? RANGES.earshot)));
    const here = (hunted ?? files.foes).flatMap((foe) => foe.spots.filter((spot) => spot[0] === map).map((spot) => ({ foe, spot })));
    // Most maps were only recorded in one of the modes. The same foes stand there in the other one
    const inMode = here.filter(({ spot }) => spot[1] === (trip.mode === "normal" ? 0 : 1));
    for (const { foe, spot } of inMode.length > 0 ? inMode : here) if (isMet([spot[3], spot[4]])) met.set(spot, foe);
  }
  return { kinds: hunted ?? [...new Set(met.values())], met: [...met].map(([spot, foe]) => ({ foe, spot })), rounds: (isOurs && ROUNDS[trip.id]) || 1 };
}

/** A recorded run is one of a bot if it took at most so many times as long as the farm says, or as short. */
const LIKE = 2;

/** Runs of a bot. The recordings do not say whose they are: it is the same map, as many people and about the time that it takes. */
function runsOf({ isOurs, maps, mode, party, seconds }: Trip, parts: readonly RunOf[]): RunOf[] {
  if (!isOurs || maps.length !== 1 || mode !== "hard" || party === null || seconds === null) return [];
  return parts.filter((it) => it.map === maps[0] && it.party === party && it.seconds <= seconds * LIKE && it.seconds >= seconds / LIKE);
}

/** The farm that this is another way of. `null`: it is a farm itself. */
const farmOf = ({ id }: Trip): string | null => (Object.hasOwn(SAME_FARM, id) ? SAME_FARM[id]! : null);

/** The farms of bots, each once, and what people have drawn. With an item only those that kill somebody who can drop it. */
export function tripRows(trips: readonly Trip[], { foes, runs }: { foes: Pick<Foes, "foes" | "places">; runs: { runs: RunOf[]; parts: RunOf[] } }, item: Pick<ItemOf, "name"> | null): Row[] {
  const perFoe = goldOfFoe(runs.runs);
  const drops = (foe: FoeOf) => foe.drops.some(([name]) => name === item?.name);
  return trips.flatMap((trip): Row[] => {
    const { isOurs } = trip;
    if (isOurs && farmOf(trip)) return [];
    const prey = preyOf(trip, foes);
    if (item && !prey?.kinds.some(drops)) return [];
    const own = runsOf(trip, runs.parts);
    const recorded = own.length > 0 ? averageOf(own) : null;
    const { id, name, maps, mode, party } = trip;
    // What the recording does not have: the way back to the start
    const seconds = recorded ? Math.max(recorded.seconds, trip.seconds ?? 0) : trip.seconds;
    const counted = prey && prey.met.length > 0 ? prey.met.length * prey.rounds : null;
    const killed = recorded ? recorded.killed : counted;
    const gold = recorded ? recorded.items.gold : killed !== null && party !== null && mode === "hard" ? (killed * perFoe) / party : null;
    const here = item && counted !== null ? prey!.met.filter((it) => drops(it.foe)).length * prey!.rounds : null;
    return [
      {
        key: `route-${id}`,
        sort: isOurs ? "known" : "drawn",
        name,
        trip,
        others: isOurs ? trips.filter((it) => it.isOurs && farmOf(it) === id) : [],
        maps,
        mode,
        party,
        seconds,
        killed,
        recorded,
        gold: inHour(gold, seconds),
        coins: inHour(recorded && recorded.coins, seconds),
        foes: inHour(killed, seconds),
        droppers: here,
        item: inHour(here, seconds),
      },
    ];
  });
}

/** The best one is the first. Those of which nothing is known are the last, the short ones before the long ones. */
export function ranked(rows: readonly Row[], after: After): Row[] {
  const value = (row: Row) => row[after] ?? -1;
  const time = (row: Row) => row.seconds ?? Number.MAX_VALUE;
  return rows.toSorted((a, b) => value(b) - value(a) || (b.droppers ?? 0) - (a.droppers ?? 0) || (b.foes ?? 0) - (a.foes ?? 0) || time(a) - time(b) || a.name.localeCompare(b.name));
}

/** The items that the most foes of a map can drop in hard mode. */
export function itemsOn(map: number, { foes }: Pick<Foes, "foes">): [name: string, foes: number][] {
  const found = new Map<string, number>();
  for (const foe of foes) {
    const here = spotsIn(foe, "hard").filter(([id]) => id === map).length;
    if (here > 0) for (const name of new Set(foe.drops.map(([name]) => name))) found.set(name, (found.get(name) ?? 0) + here);
  }
  return [...found].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

/** What those can drop whom a farm kills, and how many of them have it. 0: nobody has recorded where they stand. */
export function itemsOf({ kinds, met }: Pick<Prey, "kinds" | "met">): [name: string, foes: number][] {
  const found = new Map(kinds.flatMap((foe) => foe.drops.map(([name]): [string, number] => [name, 0])));
  for (const { foe } of met) for (const name of new Set(foe.drops.map(([name]) => name))) found.set(name, (found.get(name) ?? 0) + 1);
  return [...found].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

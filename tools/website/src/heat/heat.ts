// Where on a map teams die, where fights take long and where loot lies. All of it is worked out in the browser of the visitor: the server
// only has the spots, those of recorded runs in world/world.db and those of simulated ones in src/measured/heat.

import type { Mode } from "../build-editor/team";
import type { Kept } from "../measured/sums";
import type { Area } from "../site/board";

export const WHATS = ["deaths", "fights", "loot"] as const;
export type What = (typeof WHATS)[number];
export const SOURCES = ["simulated", "recorded"] as const;
export type Source = (typeof SOURCES)[number];

/** `amount` is how many died there or how many things lay there. Of fights it is how many seconds they took there. */
export interface Spot {
  x: number;
  y: number;
  amount: number;
  /** The run that it is from, where one can tell. */
  run?: number | string;
}

/** What so many runs have left behind. */
export interface Spots {
  runs: number;
  spots: Spot[];
}

/** Of one mode. */
export interface MeasuredHeat {
  /** For each run the x and y of all who died, one after the other. */
  deaths: number[][];
  /** Of all runs together: x, y and seconds of one square after the other. */
  fights: number[];
}
/** A file of src/measured/heat. */
export type HeatOfMap = Partial<Record<Mode, MeasuredHeat>>;

/** Sides of the squares in which the time of fights is counted, as SQUARE in crates/gw-record/src/world/spots.rs. */
export const SQUARE = 250;
/** Milliseconds between two places of the way: EVERY and APART in crates/gw-simulate/src/statistics.rs. */
const LOOK = 1_000;

const middle = (it: number) => Math.floor(it / SQUARE) * SQUARE + SQUARE / 2;

type Told = Pick<Kept, "way" | "fights">;

/** What simulated runs leave behind, as it is in a file. The seconds are in tenths, and in the same order each time for git. */
export function packed(runs: readonly Told[]): MeasuredHeat {
  const squares = new Map<string, [x: number, y: number, time: number]>();
  const deaths = runs.map(({ way, fights }) =>
    fights.flatMap(({ from, to, at, deaths: died }) => {
      for (let look = Math.floor(from / LOOK); look * LOOK < to; look++) {
        const [x, y] = (way[look] ?? at).map(middle) as [number, number];
        const square = squares.get(`${x} ${y}`) ?? [x, y, 0];
        square[2] += Math.min(to, (look + 1) * LOOK) - Math.max(from, look * LOOK);
        squares.set(`${x} ${y}`, square);
      }
      return died.flatMap(({ t, at: own }) => own ?? way[Math.floor(t / LOOK)] ?? at);
    }),
  );
  const seconds = [...squares.values()].map(([x, y, time]) => [x, y, Math.round(time / 100) / 10] as const);
  return { deaths, fights: seconds.filter(([, , time]) => time > 0).sort((a, b) => a[0] - b[0] || a[1] - b[1]).flat() };
}

export function unpacked({ deaths, fights }: MeasuredHeat): { deaths: Spots; fights: Spots } {
  const each = <T>(numbers: readonly number[], size: number, of: (at: number) => T) => Array.from({ length: Math.floor(numbers.length / size) }, (_, i) => of(i * size));
  return {
    deaths: { runs: deaths.length, spots: deaths.flatMap((own, run) => each(own, 2, (i) => ({ x: own[i]!, y: own[i + 1]!, amount: 1, run }))) },
    fights: { runs: deaths.length, spots: each(fights, 3, (i) => ({ x: fights[i]!, y: fights[i + 1]!, amount: fights[i + 2]! })) },
  };
}

/** Where the party died and fought in simulated runs. */
export const heatOf = (runs: readonly Told[]) => unpacked(packed(runs));

/** So far a spot reaches. Whoever stands in the middle of a fight hears all of it from there. */
export const REACH = 900;
/** Between two points at which the heat is worked out. */
const STEP = 100;

/** How much a spot counts that is so far away: 1 at the place itself, and 0 from `REACH` on. */
// https://en.wikipedia.org/wiki/Kernel_(statistics)#Kernel_functions_in_common_use, the quartic one without its factor
const near = (far: number) => (far >= REACH ? 0 : (1 - (far / REACH) ** 2) ** 2);

/** For each run, how much there is around each place of a map. */
export class Heat {
  /** The part of the map with something in it. */
  readonly area: Area;
  readonly highest: number;
  readonly width: number;
  readonly height: number;
  /** In rows from the north to the south. */
  readonly values: Float32Array;

  get runs() {
    return this.of.runs;
  }

  constructor(private readonly of: Spots) {
    const { spots, runs } = of;
    // reduce, because there can be too many for the arguments of one call
    const end = (side: (it: Spot) => number, than: (a: number, b: number) => number) => spots.reduce((last, it) => than(last, side(it)), spots[0] ? side(spots[0]) : 0);
    const [west, east] = [end((it) => it.x, Math.min) - REACH, end((it) => it.x, Math.max) + REACH];
    const [south, north] = [end((it) => it.y, Math.min) - REACH, end((it) => it.y, Math.max) + REACH];
    this.width = Math.ceil((east - west) / STEP) + 1;
    this.height = Math.ceil((north - south) / STEP) + 1;
    this.area = { west, north, east: west + (this.width - 1) * STEP, south: north - (this.height - 1) * STEP };
    this.values = new Float32Array(this.width * this.height);
    for (const { x, y, amount } of spots) {
      const [left, top] = [(x - west) / STEP, (north - y) / STEP];
      const far = REACH / STEP;
      for (let row = Math.ceil(top - far); row <= top + far; row++) {
        for (let column = Math.ceil(left - far); column <= left + far; column++) {
          this.values[row * this.width + column]! += (amount / Math.max(1, runs)) * near(Math.hypot(column - left, row - top) * STEP);
        }
      }
    }
    this.highest = this.values.reduce((most, it) => Math.max(most, it), 0);
  }

  /** In how many runs there was something around a place, if one can tell. A single bad run can make it hot. */
  runsAt(x: number, y: number): number | null {
    const all = this.of.spots.filter((it) => Math.hypot(it.x - x, it.y - y) < REACH);
    return all.every(({ run }) => run !== undefined) ? new Set(all.map(({ run }) => run)).size : null;
  }

  /** Between the points it is worked out from the four around it. */
  at(x: number, y: number): number {
    const [left, top] = [(x - this.area.west) / STEP, (this.area.north - y) / STEP];
    const [column, row] = [Math.floor(left), Math.floor(top)];
    if (!(column >= 0 && row >= 0 && column < this.width - 1 && row < this.height - 1)) return 0;
    const [right, down] = [left - column, top - row];
    const value = (more: number, below: number) => this.values[(row + below) * this.width + column + more]!;
    return (value(0, 0) * (1 - right) + value(1, 0) * right) * (1 - down) + (value(0, 1) * (1 - right) + value(1, 1) * right) * down;
  }
}

/** The places with the most, none of them within reach of another one. */
export function peaksOf(heat: Heat, most: number): Spot[] {
  const { values, width, area } = heat;
  const order = Array.from(values.keys()).filter((i) => values[i]! > 0 && values[i]! >= heat.highest / 10).sort((a, b) => values[b]! - values[a]!);
  const found: Spot[] = [];
  for (const i of order) {
    if (found.length === most) break;
    const [x, y] = [area.west + (i % width) * STEP, area.north - Math.floor(i / width) * STEP];
    if (found.every((it) => Math.hypot(it.x - x, it.y - y) >= 2 * REACH)) found.push({ x, y, amount: values[i]! });
  }
  return found;
}

/** From the least to the most, 0 to 1. Places with little would not be seen at all beside one with very much, so they are lifted. */
export const shareOf = (amount: number, highest: number) => (highest > 0 ? Math.sqrt(Math.min(1, amount / highest)) : 0);
export const amountOf = (share: number, highest: number) => share ** 2 * highest;

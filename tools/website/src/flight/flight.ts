// A camera flight along a way: where the camera is at each time, where it stops, and what it looks at there. All of it is worked out once
// before it begins, and only goes by the time, so one can jump to any place of it. It draws nothing itself.

import type { Aim } from "../cinema/director";
import type { Triple } from "../cinema/land";
import type { Point } from "../route-planner/way";

/** What is at a place of the way. */
export type StopKind = "start" | "task" | "door" | "boss" | "danger" | "ally" | "end";

/** A place where something is told. */
export interface Stop {
  is: StopKind;
  title: string;
  text?: string;
  /** On the way, or right beside it. */
  at: Point;
  /** What the camera looks at, if it is somewhere else. */
  look?: Point;
  /** Doors by their planes. They open or close while the camera is there. */
  opens?: number[];
  closes?: number[];
  /** The camera flies past it, and only the words are shown. */
  isBrief?: boolean;
}

/** A stop in its time. */
export interface Halt extends Stop {
  /** Units from the start of the way. */
  along: number;
  /** Milliseconds: when the camera has arrived, and when it leaves again. The same for a brief one. */
  from: number;
  to: number;
  /** Until then its words are there. */
  until: number;
}

export interface Options {
  /** Units in a second, between the stops. */
  speed: number;
  /** From the middle of the picture to its edge, on the way. */
  reach: number;
  /** A way into a dead end and back is left out if it is not longer than this. */
  detour: number;
}

/** Units between two samples of the way. */
const EACH = 100;
/** Within so many samples the way of the camera is evened out, and more for where it looks, so that no corner makes one dizzy. */
const [SMOOTH, SMOOTH_HEIGHT, SMOOTH_TURN] = [4, 7, 11];
/** The camera looks so many samples ahead. */
const AHEAD = 4;
const TILT = { way: 0.52, stop: 0.5 };
/** Over the ground, about where a head is. */
const HEAD = 60;
/** How near the camera comes to what it stops for. */
const REACHES: Record<StopKind, number> = { start: 700, task: 560, door: 520, boss: 430, danger: 760, ally: 480, end: 700 };
/** Turns in a second while it stops. */
const AROUND = 0.05;
/** Milliseconds: from standing to full speed, until it looks at a stop, and the first and the last picture. */
const [STARTS, TURNS, FIRST, LAST] = [1_100, 1_700, 1_200, 2_200];
/** It turns no more than this away from the way to see what is beside it, so that nobody gets lost. */
const ASIDE = 0.9;
/** Milliseconds that one needs to see where one is, and to read each letter. */
const [SEES, READS, LONGEST] = [1_500, 48, 10_000];
/** Words of a place that the camera flies past. */
const [BRIEF, BEFORE] = [3_200, 900];
/** Closer than this to where the way has been, it is the same place. */
const SAME = 220;
/** From the way one still sees what is so far beside it. */
const SEEN = 700;
/** The words about somebody beside the way only come if they are not farther away than this. */
const SIGHT = 1_600;
/** Milliseconds after its arrival at which a door opens, so that one sees it. */
const OPENS = 900;

/** So long a stop has to be there to be read. */
export const readingTime = ({ title, text = "" }: Pick<Stop, "title" | "text">) => Math.min(LONGEST, SEES + READS * (title.length + text.length));

const distance = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]);
const lengthOf = (line: readonly Point[]) => line.slice(1).reduce((sum, it, at) => sum + distance(line[at]!, it), 0);

/** Points of the line that are `EACH` apart, with its first and its last one. */
export function sampled(line: readonly Point[], each = EACH): Point[] {
  const [first] = line;
  if (!first) return [];
  const all: Point[] = [first];
  let left = each;
  for (let at = 1; at < line.length; at++) {
    const [a, b] = [line[at - 1]!, line[at]!];
    const long = distance(a, b);
    let gone = left;
    for (; gone <= long; gone += each) all.push([a[0] + ((b[0] - a[0]) * gone) / long, a[1] + ((b[1] - a[1]) * gone) / long]);
    left = gone - long;
  }
  const last = line.at(-1)!;
  if (distance(all.at(-1)!, last) > 1) all.push(last);
  return all;
}

/** Without the ways into a dead end and back, such as to pull foes, if they are not longer than `most`. Whoever flies does not have to go
 *  back. If one of the places `seen` is in it, the way goes on until one sees it. */
export function withoutDetours(points: readonly Point[], most: number, seen: readonly Point[] = []): Point[] {
  const all: Point[] = [];
  const steps = Math.floor(most / EACH);
  for (let at = 0; at < points.length; at++) {
    const here = points[at]!;
    all.push(here);
    let away = 0;
    let [back, nearest] = [at, at];
    for (let next = at + 1; next < Math.min(points.length, at + steps + 1); next++) {
      const far = distance(here, points[next]!);
      away = Math.max(away, far);
      if (away < 2 * SAME || far > SAME) continue;
      if (nearest === at || far < distance(here, points[nearest]!)) nearest = next;
      back = next;
    }
    // The end of a longer dead end is no detour of its own
    let more = 0;
    while (at - more > 0 && nearest + more < points.length - 1 && distance(points[at - more - 1]!, points[nearest + more + 1]!) < SAME) more += 1;
    if (back === at || nearest - at + 2 * more > steps) continue;
    const left = points.slice(at, back + 1);
    if (!seen.some((it) => distance(it, here) > SEEN && left.some((point) => distance(it, point) < SAME))) at = back;
  }
  return all;
}

/** Each number as the mean of those around it. The first and the last one stay about where they are. */
function even(numbers: readonly number[], reach: number): number[] {
  let all = [...numbers];
  // Twice, so that also the changes are even
  for (let round = 0; round < 2; round++) {
    all = all.map((_, at) => {
      const side = Math.min(reach, at, all.length - 1 - at);
      let sum = 0;
      for (let i = at - side; i <= at + side; i++) sum += all[i]!;
      return sum / (2 * side + 1);
    });
  }
  return all;
}

/** Angles without jumps from one side of the circle to the other. */
function unrolled(angles: readonly number[]): number[] {
  const all: number[] = [];
  for (const angle of angles) all.push(all.length === 0 ? angle : all.at(-1)! + between(all.at(-1)!, angle));
  return all;
}

/** The shorter way from one direction to another. */
export function between(from: number, to: number): number {
  const turn = (to - from) % (2 * Math.PI);
  return turn > Math.PI ? turn - 2 * Math.PI : turn < -Math.PI ? turn + 2 * Math.PI : turn;
}

const mix = (a: number, b: number, part: number) => a + (b - a) * part;
const soft = (part: number) => {
  const it = Math.min(1, Math.max(0, part));
  return it * it * (3 - 2 * it);
};
/** To the right from the north, as the camera counts it. */
const turnTo = ([x, y]: Point, [toX, toY]: Point) => Math.PI / 2 - Math.atan2(toY - y, toX - x);

/** A part of the way without a jump. */
interface Section {
  /** Units from the start of the whole way to its own, and to its end. */
  from: number;
  to: number;
  /** All `EACH` apart but the last one. */
  points: Point[];
  /** Where the camera looks at each of the points. */
  middle: Triple[];
  turns: number[];
}

/** From one place of the way to the next one, or the time at one of them. */
interface Phase {
  from: number;
  to: number;
  start: number;
  end: number;
}

/** How long it takes to go so far, faster at first and slower in the end. */
const secondsFor = (units: number, speed: number) => (units >= (speed * STARTS) / 1_000 ? units / speed + STARTS / 1_000 : 2 * Math.sqrt((units * STARTS) / 1_000 / speed));

/** Which part of a phase is behind the camera. */
function gone({ from, to, start, end }: Phase, now: number): number {
  const units = end - start;
  if (units <= 0 || now >= to) return end;
  if (now <= from) return start;
  const [time, whole] = [(now - from) / 1_000, (to - from) / 1_000];
  const ramp = Math.min(STARTS / 1_000, whole / 2);
  const speed = units / (whole - ramp);
  if (time < ramp) return start + (speed * time * time) / (2 * ramp);
  if (time > whole - ramp) return end - (speed * (whole - time) ** 2) / (2 * ramp);
  return start + speed * (time - ramp / 2);
}

/** How high the ground is at the points of a way, one after the other. */
export type Ground = (line: readonly Point[]) => number[];

export class Flight {
  /** Milliseconds. */
  readonly end: number;
  readonly halts: readonly Halt[];
  /** Units. */
  readonly length: number;
  private readonly sections: Section[] = [];
  private readonly phases: Phase[] = [];
  /** Of what the camera looks at beside the way. */
  private readonly heights = new Map<Point, number>();
  /** Doors that are closed when it begins. */
  private readonly closed: ReadonlySet<number>;

  /** `lines` are the parts of the way, between which the game takes the player from one place to the next. The stops are in the order of the
   *  way. For those who are `beside` it the camera does not stop, and nobody has to know when it comes to them. */
  constructor(lines: readonly (readonly Point[])[], stops: readonly Stop[], ground: Ground, private readonly options: Options, beside: readonly Stop[] = []) {
    let length = 0;
    for (const line of lines) {
      const points = sampled(withoutDetours(sampled(line), options.detour, stops.map((it) => it.at)));
      if (points.length === 0) continue;
      const to = length + lengthOf(points);
      this.sections.push({ from: length, to, points, ...cameraOver(points, ground(points)) });
      length = to;
    }
    this.length = length;
    const halts: Halt[] = [];
    let [now, along] = [0, 0];
    const go = (to: number) => {
      const took = secondsFor(to - along, options.speed) * 1_000;
      this.phases.push({ from: now, to: now + took, start: along, end: to });
      [now, along] = [now + took, to];
    };
    const stay = (time: number) => {
      this.phases.push({ from: now, to: now + time, start: along, end: along });
      now += time;
    };
    stay(FIRST);
    const placed = this.placed(stops);
    for (const { look } of stops) if (look) this.heights.set(look, ground([look])[0]! + HEAD);
    for (const { stop, along: place } of placed) {
      // Those that it flies past get their time afterwards
      if (stop.isBrief) {
        halts.push({ ...stop, along: place, from: 0, to: 0, until: 0 });
        continue;
      }
      if (place > along) go(place);
      const from = now;
      stay(readingTime(stop));
      halts.push({ ...stop, along: place, from, to: now, until: now + 500 });
    }
    if (length > along) go(length);
    stay(LAST);
    this.end = now;
    for (const stop of beside) {
      const [along, away] = this.nearest(stop.at, 0);
      if (away <= SIGHT) halts.push({ ...stop, isBrief: true, along, from: 0, to: 0, until: 0 });
    }
    for (const it of halts) {
      if (!it.isBrief) continue;
      it.from = it.to = this.timeOf(it.along);
      it.until = it.from + BRIEF;
    }
    this.halts = halts.toSorted((a, b) => a.from - b.from);
    const first = new Map<number, boolean>();
    for (const { opens = [], closes = [] } of this.halts) {
      for (const plane of opens) if (!first.has(plane)) first.set(plane, true);
      for (const plane of closes) if (!first.has(plane)) first.set(plane, false);
    }
    this.closed = new Set([...first].filter(([, isClosed]) => isClosed).map(([plane]) => plane));
  }

  /** Units from the start of the way at a time. */
  along(now: number): number {
    const phase = this.phases.findLast((it) => it.from <= now) ?? this.phases[0];
    return phase ? gone(phase, now) : 0;
  }

  /** When the camera comes to a place of the way. */
  timeOf(along: number): number {
    let [low, high] = [0, this.phases.at(-1)?.to ?? 0];
    for (let step = 0; step < 30; step++) {
      const middle = (low + high) / 2;
      if (this.along(middle) < along) low = middle;
      else high = middle;
    }
    return high;
  }

  /** What the camera shows at a time. */
  at(now: number): Aim {
    const along = this.along(now);
    const section = this.sectionAt(along);
    // Two stops at the same place go over into each other, but the camera does not glide to where the game takes the player at once
    return this.halts.reduce((aim, halt) => {
      if (halt.isBrief || this.sectionAt(halt.along) !== section) return aim;
      const strong = Math.min(soft((now - halt.from + TURNS) / TURNS), 1 - soft((now - halt.to) / TURNS));
      return strong <= 0 ? aim : mixed(aim, this.before(halt, now), strong);
    }, this.onWay(along));
  }

  /** The way as it is flown, for the line on the map. */
  get lines(): Point[][] {
    return this.sections.map((it) => it.points);
  }

  /** The point on the ground, which is a little before the camera. */
  placeAt(now: number): Point {
    const along = this.along(now);
    const section = this.sectionAt(along);
    if (!section) return [0, 0];
    const [low, high, part] = inside(section, along);
    const [a, b] = [section.points[low]!, section.points[high]!];
    return [mix(a[0], b[0], part), mix(a[1], b[1], part)];
  }

  /** Whose words are there. Those of a stop are more important than those of a place that it flies past. */
  told(now: number): Halt | null {
    const all = this.halts.filter((it) => now >= it.from - (it.isBrief ? BEFORE : TURNS / 2) && now < it.until);
    return all.findLast((it) => !it.isBrief) ?? all.at(-1) ?? null;
  }

  /** The doors that this flight knows, and whether they are closed at a time. */
  doors(now: number): { plane: number; isClosed: boolean }[] {
    const all = new Map<number, boolean>();
    for (const { opens = [], closes = [] } of this.halts) for (const plane of [...opens, ...closes]) all.set(plane, this.closed.has(plane));
    for (const { opens = [], closes = [], from, isBrief } of this.halts) {
      if (now < from + (isBrief ? -BEFORE : OPENS)) continue;
      for (const plane of opens) all.set(plane, false);
      for (const plane of closes) all.set(plane, true);
    }
    return [...all].map(([plane, isClosed]) => ({ plane, isClosed }));
  }

  /** The stop to jump to, from a time on. Shortly after a stop has begun, the one before it is meant. */
  next(now: number, by: 1 | -1): Halt | null {
    const all = this.halts.filter((it) => !it.isBrief);
    return (by === 1 ? all.find((it) => it.from > now + 50) : all.findLast((it) => it.from < now - 1_500)) ?? null;
  }

  private before({ look, at, is, from, along }: Halt, now: number): Aim {
    const own = this.onWay(along);
    const [x, y] = look ?? at;
    const height = (look && this.heights.get(look)) ?? own.at[2];
    const here: Point = [own.at[0], own.at[1]];
    const aside = distance(here, [x, y]) > 350 ? between(own.turn, turnTo(here, [x, y])) : 0;
    const turn = own.turn + Math.min(ASIDE, Math.max(-ASIDE, aside));
    return { at: [x, y, height], reach: REACHES[is], turn: turn + ((now - from) / 1_000) * AROUND, tilt: TILT.stop };
  }

  /** For each stop in its order the first place of the way that is about as close to it as any. */
  private placed(stops: readonly Stop[]): { stop: Stop; along: number }[] {
    let along = 0;
    return stops.map((stop) => ({ stop, along: ([along] = this.nearest(stop.at, along))[0] }));
  }

  /** The way can come to a place several times. This is the first time after `least` that it is about as close as ever, and how close. */
  private nearest(place: Point, least: number): [along: number, away: number] {
    let [best, near] = [least, Infinity];
    for (const { from, to, points } of this.sections) {
      for (const [at, point] of points.entries()) {
        // The end of a part belongs to it, and not to the next one
        const along = Math.max(from, Math.min(from + at * EACH, to - 1));
        if (along < least) continue;
        const away = distance(point, place);
        if (away < near - EACH || (away < near && along - best < 6 * EACH)) [best, near] = [along, away];
      }
    }
    return [best, near];
  }

  private sectionAt = (along: number) => this.sections.findLast((it) => it.from <= along) ?? this.sections[0];

  private onWay(along: number): Aim {
    const { reach } = this.options;
    const section = this.sectionAt(along);
    if (!section) return { at: [0, 0, 0], reach, turn: 0, tilt: TILT.way };
    const [low, high, part] = inside(section, along);
    const [a, b] = [section.middle[low]!, section.middle[high]!];
    return { at: [mix(a[0], b[0], part), mix(a[1], b[1], part), mix(a[2], b[2], part)], reach, turn: mix(section.turns[low]!, section.turns[high]!, part), tilt: TILT.way };
  }
}

/** The samples before and after a place, and how far it is from the one to the other. */
function inside({ from, points }: Section, along: number): [low: number, high: number, part: number] {
  const last = points.length - 1;
  const at = Math.min(last, Math.max(0, (along - from) / EACH));
  return [Math.floor(at), Math.min(last, Math.floor(at) + 1), at % 1];
}

/** Where the camera looks on its way, and in which direction. */
function cameraOver(points: readonly Point[], ground: readonly number[]): Pick<Section, "middle" | "turns"> {
  const last = points.length - 1;
  const ahead = (at: number) => Math.min(last, at + AHEAD);
  const [xs, ys] = [0, 1].map((axis) => even(points.map((_, at) => points[ahead(at)]![axis as 0 | 1]), SMOOTH)) as [number[], number[]];
  const zs = even(points.map((_, at) => ground[ahead(at)]!), SMOOTH_HEIGHT);
  const directions = points.map((_, at): number | null => {
    const [from, to] = [Math.max(0, at - 2), Math.min(last, at + AHEAD)];
    return distance([xs[from]!, ys[from]!], [xs[to]!, ys[to]!]) < 1 ? null : turnTo([xs[from]!, ys[from]!], [xs[to]!, ys[to]!]);
  });
  const known = directions.find((it) => it !== null) ?? 0;
  let before = known;
  const turns = even(unrolled(directions.map((it) => (before = it ?? before))), SMOOTH_TURN);
  return { middle: points.map((_, at): Triple => [xs[at]!, ys[at]!, zs[at]! + HEAD]), turns };
}

function mixed(a: Aim, b: Aim, part: number): Aim {
  return {
    at: [mix(a.at[0], b.at[0], part), mix(a.at[1], b.at[1], part), mix(a.at[2], b.at[2], part)],
    reach: mix(a.reach, b.reach, part),
    turn: a.turn + between(a.turn, b.turn) * part,
    tilt: mix(a.tilt, b.tilt, part),
  };
}

/** How to fly over a way: a film for beginners goes slowly and near the ground, and a long route is shown in a few minutes. */
export function optionsFor(kind: "tour" | "route", lines: readonly (readonly Point[])[]): Options {
  const length = lines.reduce((sum, it) => sum + lengthOf(it), 0);
  const within = (least: number, most: number, wanted: number) => Math.min(most, Math.max(least, wanted));
  return kind === "tour"
    ? { speed: within(800, 2_600, length / 60), reach: 950, detour: 12_000 }
    : { speed: within(900, 2_600, length / 150), reach: 1_400, detour: 1_500 };
}

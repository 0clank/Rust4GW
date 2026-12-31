// A map in 3D: the land with its walls, those who stand on it, and where in the picture something is. The page around it is in
// ../site/board.tsx, which loads this only when somebody wants to see it.

import type { Land, Triple } from "../cinema/land";
import { clothOf, lightOf, lookOf, SIDES } from "../cinema/looks";
import type { Shape } from "../cinema/cast";
import type { Figures, Picture } from "../cinema/picture";
import { OF_FIGURE } from "../cinema/shaders";
import { putGate, Theatre, type Paint } from "../cinema/theatre";
import { Camera } from "../map-viewer/camera";
import type { Crowd, Place, Point } from "../site/board";

/** Where somebody looks at. */
export interface Seen {
  x: number;
  y: number;
  /** Without it, the height of the ground there. */
  z?: number | undefined;
  /** Pixels for each unit of the map in the middle of the picture. */
  scale: number;
  /** To the right from the north. */
  turn: number;
  /** From above, a quarter of a circle is straight down. */
  tilt: number;
}

export interface Door {
  plane: number;
  isClosed: boolean;
}

/** All that is on the land. */
export interface Things {
  crowds: readonly Crowd[];
  doors?: readonly Door[] | undefined;
  paint?: Paint | null | undefined;
}

export const [LOWEST, HIGHEST] = [0.25, 1.5];
/** A miniature is about so high, and never smaller than so many pixels. */
const [HIGH, LEAST] = [110, 17];
/** Units over the ground that the eye stays. */
const CLEAR = 120;
/** Units between two points of a line on the ground. */
const EVERY = 90;
const ROUND = 72;
/** A picture may take so long, in milliseconds. */
const SLOW_PICTURE = 40;
const LEAST_SHARP = 0.75;
/** The color around the maps in 2D: `--deep` of look.css. */
const TABLE = "#15121c";
const NO_LIGHTS = new Float32Array(0);
/** Something behind the viewer is there, so that nobody sees it. */
const BEHIND: [number, number] = [-9_999, -9_999];

const COLORS: Record<string, string> = { foe: SIDES.foe, gold: "#f0c869", accent: SIDES.party, white: "#ffffff", other: "#8a7fa1" };

const clamp = (it: number, least: number, most: number) => Math.min(most, Math.max(least, it));

export class DeepView {
  readonly camera = new Camera();
  private readonly canvas = document.createElement("canvas");
  private readonly theatre: Theatre;
  private readonly tints = new Map<string, Triple>();
  private readonly heights = new Map<string, number>();
  private readonly ways = new WeakMap<readonly Point[], Triple[]>();
  private readonly stands = new WeakMap<readonly Point[], Triple[]>();
  private seen: Seen = { x: 0, y: 0, scale: 1, turn: 0, tilt: 1 };
  private middle: Triple = [0, 0, 0];
  private size: [width: number, height: number] = [1, 1];
  private sharp = Math.min(2, devicePixelRatio || 1);
  private before = 0;
  private slow = 0;

  constructor(
    holder: HTMLElement,
    readonly land: Land,
  ) {
    this.theatre = new Theatre(this.canvas);
    holder.append(this.canvas);
  }

  close() {
    this.theatre.close();
    this.canvas.remove();
  }

  /** The heights of the ground around a point, evened out, so that the picture does not jump while it is moved. */
  private softAt(x: number, y: number, scale: number): number {
    const far = clamp(90 / scale, 200, 2_500);
    let sum = 0;
    for (let row = -2; row <= 2; row++) for (let column = -2; column <= 2; column++) sum += this.land.terrainAt(x + column * far * 0.5, y + row * far * 0.5);
    return sum / 25;
  }

  /** Looks there, and tells where the things of the map are now. */
  look(seen: Seen, width: number, height: number): Place {
    const { camera, land } = this;
    [this.seen, this.size] = [seen, [width, height]];
    this.middle = [seen.x, seen.y, seen.z ?? this.softAt(seen.x, seen.y, seen.scale)];
    camera.turn = seen.turn;
    // Not into a hill
    for (let tilt = clamp(seen.tilt, LOWEST, HIGHEST); ; tilt += 0.04) {
      camera.tilt = Math.min(HIGHEST, tilt);
      camera.look(this.middle, seen.scale, width, height);
      const [x, y, z] = camera.eye;
      if (tilt >= HIGHEST || z > land.terrainAt(x, y) + CLEAR) break;
    }
    return {
      at: (x, y, plane) => camera.toScreen([x, y, plane === undefined ? this.standAt(x, y) : land.heightAt(x, y, plane)]) ?? BEHIND,
      from: (left, top) => this.under(left, top),
      line: (points) => this.pathOf(this.wayOf(points)),
      ring: (x, y, radius) => this.pathOf(this.ringOf(x, y, radius)),
      scale: seen.scale,
      width,
      height,
      isDeep: true,
    };
  }

  /** The point of the map that is seen there. */
  under(left: number, top: number): [x: number, y: number] {
    const { camera, land } = this;
    const [across, up] = [(left - this.size[0] / 2) / camera.focus, (this.size[1] / 2 - top) / camera.focus];
    const way = camera.forward.map((it, i) => it + camera.right[i]! * across + camera.up[i]! * up);
    const long = Math.hypot(...way);
    const found = land.seenFrom([...camera.eye], way.map((it) => it / long) as Triple, camera.distance * 4 + 20_000);
    if (found) return [found[0], found[1]];
    const flat = camera.toMap(left, top, this.middle[2]);
    return flat ? [flat.x, flat.y] : [this.middle[0], this.middle[1]];
  }

  /** The middle of the picture after the map was drawn from one place of it to another. */
  drawn([left, top]: Point, [toLeft, toTop]: Point): [x: number, y: number] {
    const { camera, seen } = this;
    const [from, to] = [camera.toMap(left, top, this.middle[2]), camera.toMap(toLeft, toTop, this.middle[2])];
    // Close to the horizon a pixel is a long way
    const most = (6 * Math.hypot(toLeft - left, toTop - top)) / seen.scale;
    if (!from || !to) return [seen.x, seen.y];
    const [x, y] = [from.x - to.x, from.y - to.y];
    const less = Math.min(1, most / Math.max(1e-6, Math.hypot(x, y)));
    return [seen.x + x * less, seen.y + y * less];
  }

  /** The middle after the picture became `by` times larger around a place in it. */
  zoomed([left, top]: Point, by: number): [x: number, y: number] {
    const { camera, seen } = this;
    const at = camera.toMap(left, top, this.middle[2]);
    if (!at || Math.hypot(at.x - seen.x, at.y - seen.y) * seen.scale > 3 * Math.max(...this.size)) return [seen.x, seen.y];
    return [at.x + (seen.x - at.x) / by, at.y + (seen.y - at.y) / by];
  }

  draw({ crowds, doors = [], paint }: Things) {
    const { land, theatre, camera } = this;
    const [width, height] = this.size;
    this.spare();
    const figures = new Map<string, Figures>();
    for (const crowd of crowds) this.put(figures, crowd);
    const gates: number[] = [];
    const lengths: number[] = [];
    for (const { plane, isClosed } of doors) {
      const gate = isClosed ? land.gate(plane) : null;
      if (!gate) continue;
      putGate(gates, gate, 0, 0);
      lengths.push(gate.length);
    }
    const picture: Picture = { now: 0, figures, gates: new Float32Array(gates), gateLengths: lengths, lights: NO_LIGHTS, shown: [] };
    // From the side one sees farther than the picture is wide
    const reach = Math.min((Math.hypot(width, height) / 2 / this.seen.scale) * (1 + 1.4 * Math.cos(camera.tilt)), Math.hypot(land.east - land.west, land.north - land.south) / 2 + 2_000);
    // Close to the ground, walls before the middle would be all that one sees
    const open = clamp((this.seen.scale - 0.07) / 0.12, 0, 1);
    theatre.enter(land, lookOf(land.region), new Set(doors.map((it) => it.plane)));
    theatre.draw(camera, width, height, this.sharp, { at: this.middle, reach, open, watched: [], around: { table: TABLE }, paint: paint ?? null }, picture);
  }

  /** Fewer points on a device that cannot keep up while the map is moved. */
  private spare() {
    const now = performance.now();
    const took = now - this.before;
    this.before = now;
    if (took > 400) return;
    this.slow = this.slow * 0.9 + (took > SLOW_PICTURE ? 0.1 : 0);
    if (this.slow < 0.6 || this.sharp <= LEAST_SHARP) return;
    [this.sharp, this.slow] = [Math.max(LEAST_SHARP, this.sharp * 0.75), 0];
  }

  private put(figures: Map<string, Figures>, { at, kind = "foe", color, profession, boss }: Crowd) {
    if (at.length === 0) return;
    const shape: Shape = (profession as Shape | null | undefined) ?? "nobody";
    let own = figures.get(shape);
    if (!own) figures.set(shape, (own = { numbers: new Float32Array(0), count: 0 }));
    const numbers = new Float32Array((own.count + at.length) * OF_FIGURE);
    numbers.set(own.numbers);
    const base = this.tint(color ?? COLORS[kind] ?? SIDES.foe);
    const cloth = profession ? this.tint(clothOf(profession)) : (base.map((it) => it * 0.55 + 0.04) as Triple);
    let stands = this.stands.get(at);
    if (!stands) this.stands.set(at, (stands = at.map(([x, y]) => [x, y, this.standAt(x, y)])));
    const { camera } = this;
    for (const [i, [x, y, z]] of stands.entries()) {
      const deep = Math.max(1, (x - camera.eye[0]) * camera.forward[0] + (y - camera.eye[1]) * camera.forward[1] + (z - camera.eye[2]) * camera.forward[2]);
      const pixels = (HIGH * camera.focus) / deep;
      const size = (boss ? 1.7 : kind === "other" ? 0.8 : 1.15) * Math.max(1, LEAST / pixels);
      const chance = (i * 0.618034) % 1;
      // Everybody looks somewhere else, but always the same way
      numbers.set([x, y, z, chance * 2 * Math.PI, ...cloth, size, ...base, 0, 0, 0, 0, 0, 0, 1, boss ? 1 : 0, chance], (own.count + i) * OF_FIGURE);
    }
    [own.numbers, own.count] = [numbers, own.count + at.length];
  }

  private tint(color: string): Triple {
    let tint = this.tints.get(color);
    if (!tint) this.tints.set(color, (tint = lightOf(color.startsWith("#") ? color : (COLORS[color] ?? SIDES.foe))));
    return tint;
  }

  private standAt(x: number, y: number): number {
    const key = `${x} ${y}`;
    let height = this.heights.get(key);
    if (height !== undefined) return height;
    if (this.heights.size > 5_000) this.heights.clear();
    this.heights.set(key, (height = this.land.standAt(x, y)));
    return height;
  }

  private wayOf(points: readonly Point[]): Triple[] {
    let way = this.ways.get(points);
    if (!way) this.ways.set(points, (way = onGround(this.land, points)));
    return way;
  }

  private ringOf(x: number, y: number, radius: number): Triple[] {
    const points = Array.from({ length: ROUND + 1 }, (_, step): Point => {
      const angle = (step / ROUND) * 2 * Math.PI;
      return [x + Math.cos(angle) * radius, y + Math.sin(angle) * radius];
    });
    return points.map(([x, y]) => [x, y, this.land.terrainAt(x, y) + 6]);
  }

  private pathOf(way: readonly Triple[]): string {
    let path = "";
    let isOn = false;
    for (const point of way) {
      const at = this.camera.toScreen(point);
      if (at) path += `${isOn ? "L" : "M"}${at[0].toFixed(1)} ${at[1].toFixed(1)}`;
      isOn = at !== undefined;
    }
    return path;
  }
}

/** A line that follows the ground, over bridges too. */
export function onGround(land: Pick<Land, "standAt">, points: readonly Point[]): Triple[] {
  const way: Triple[] = [];
  let before: number | undefined;
  const add = (x: number, y: number) => {
    before = land.standAt(x, y, before);
    way.push([x, y, before + 8]);
  };
  for (const [i, [x, y]] of points.entries()) {
    const last = points[i - 1];
    if (last) {
      const steps = Math.ceil(Math.hypot(x - last[0], y - last[1]) / EVERY);
      for (let step = 1; step < steps; step++) add(last[0] + ((x - last[0]) * step) / steps, last[1] + ((y - last[1]) * step) / steps);
    }
    add(x, y);
  }
  return way;
}

// Somebody who walks over a map: the keys and the fingers that lead them, the camera behind them, and what they see. The page around it is
// in walk.tsx.

import type { Triple } from "../cinema/box";
import type { Land } from "../cinema/land";
import { clothOf, lightOf, lookOf, SIDES } from "../cinema/looks";
import { ring, STEP_LENGTH, type Figures } from "../cinema/picture";
import { OF_FIGURE } from "../cinema/shaders";
import { Theatre } from "../cinema/theatre";
import { Sharpness } from "../deep/sharp";
import { Camera } from "../map-viewer/camera";
import type { Point } from "../site/board";
import { drawCompass, drawNames, type Named } from "./drawn";
import { Feet, type Spot } from "./feet";
import { DANGER, type Exit, type Person } from "./people";

/** What the page shows beside the picture. */
export interface Told {
  x: number;
  y: number;
  turn: number;
  /** Who stands beside the walker, or was clicked at. */
  person: Person | null;
  exit: Exit | null;
}

export interface Scene {
  land: Land;
  /** The ground from above, for the compass. */
  ground: string;
  people: readonly Person[];
  exits: readonly Exit[];
  /** Where to begin. Without it at an exit, or else beside somebody. */
  at?: Point | undefined;
  turn?: number | undefined;
  /** Whether that is an exit. Then the walker is already a few steps inside. */
  isExit?: boolean | undefined;
}

interface Placed extends Person {
  z: number;
  heading: number;
  /** Any number from 0 to 1, always the same. */
  chance: number;
}

/** Units in a second, without any skill. crates/gw-simulate/src/lib.rs: SPEED */
const SPEED = 288;
/** No skill of the game is so fast, but the maps are large. */
export const HURRY = 3;
/** One can see so far, and draws nobody who is farther away. */
const [SIGHT, FAR] = [15_000, 9_000];
/** So near somebody stands beside the walker, and an exit can be used. */
const [BESIDE, AT_EXIT] = [260, 700];
/** How far the eye is behind the walker. Nearer than `INSIDE` it is that of the walker. */
const [NEAREST, FARTHEST, INSIDE, USUAL] = [60, 2_400, 130, 620];
const [LOWEST, HIGHEST] = [-0.5, 1.45];
/** So far from an exit somebody comes in. */
const INSIDE_EXIT = 450;
/** With less room behind the walker, the camera looks from higher up, at most so much. */
const ROOM = 300;
const HIGHER = 0.6;
const NARROW = 110;
/** What is more than this below a bridge is not hidden by it any more. */
const UNDER = 150;
/** The camera looks at the shoulders, and from the eyes when it is inside. */
const [SHOULDERS, EYES] = [95, 105];
/** It stays so far from the ground and from walls. */
const CLEAR = 26;
/** Turned for each pixel of the mouse, and in a second with a key. */
const [EACH, BY_KEY] = [0.0055, 2.1];
/** Pixels that a finger may move in a click, and from a click to somebody. */
const [STILL, AIM] = [6, 34];
/** After somebody has turned the camera it stays there for so many milliseconds. */
const LEFT = 2_500;
/** Milliseconds between two times that the page is told. */
const TELLS = 150;
const SIZE = { self: 1.2, foe: 1.15, boss: 1.95, person: 1.15 };
const [GOLD, GREEN, WHITE] = [lightOf("#ffcf70"), lightOf(SIDES.party), lightOf("#ffffff")];

const clamp = (it: number, least: number, most: number) => Math.min(most, Math.max(least, it));
/** From one angle to another, the shorter way. */
const towards = (from: number, to: number) => Math.atan2(Math.sin(to - from), Math.cos(to - from));

const KEYS: Record<string, "ahead" | "back" | "left" | "right" | "turnLeft" | "turnRight"> = {
  KeyW: "ahead", ArrowUp: "ahead", KeyS: "back", ArrowDown: "back", KeyA: "left", KeyD: "right",
  KeyQ: "turnLeft", ArrowLeft: "turnLeft", KeyE: "turnRight", ArrowRight: "turnRight",
};

/** Units of a square, and how far beside the ground still counts: its shape is not more exact. */
const [SQUARE, ROUGH] = [100, 200];

/** Whether a point belongs to the ground of a map. */
function insideOf(ground: Path2D, { west, east, south, north }: Land): (x: number, y: number) => boolean {
  const [columns, rows] = [Math.ceil((east - west) / SQUARE), Math.ceil((north - south) / SQUARE)];
  const pen = new OffscreenCanvas(columns, rows).getContext("2d")!;
  pen.scale(1 / SQUARE, 1 / SQUARE);
  pen.translate(-west, -south);
  pen.lineWidth = 2 * ROUGH;
  pen.fill(ground, "evenodd");
  pen.stroke(ground);
  const { data } = pen.getImageData(0, 0, columns, rows);
  return (x, y) => {
    const [column, row] = [Math.floor((x - west) / SQUARE), Math.floor((y - south) / SQUARE)];
    return column >= 0 && row >= 0 && column < columns && row < rows && data[(row * columns + column) * 4 + 3]! > 100;
  };
}

export class Walker {
  /** Runs faster than one can in the game. */
  isHurrying = false;
  private readonly theatre: Theatre;
  private readonly camera = new Camera();
  private readonly sharp = new Sharpness();
  private readonly feet: Feet;
  private readonly people: Placed[];
  private readonly ground: Path2D;
  private readonly figures = new Map<string, Figures>();
  private readonly tints = new Map<string, Triple>();
  private readonly stop = new AbortController();
  private readonly held = new Set<string>();
  private readonly fingers = new Map<number, Point>();
  private isShifted = false;
  /** Of a thumb on the screen: to the right and ahead, at most 1 long. */
  private stick: Point = [0, 0];
  private spot: Spot;
  private z: number;
  private turn: number;
  private tilt = 0.2;
  private away = USUAL;
  /** How far the eye really is, because of walls behind the walker. */
  private free = USUAL;
  /** How much higher than the visitor wants it. */
  private lift = 0;
  /** Whether the walker is in the picture, and it is not that of their eyes. */
  private isSeen = true;
  private heading: number;
  private walked = 0;
  private pace = 0;
  private way: Spot[] = [];
  private aim: Placed | null = null;
  private stuck = 0;
  private moved = 0;
  private turnedAt = -Infinity;
  private before = 0;
  private toldAt = 0;
  private frame = 0;

  constructor(
    private readonly scene: Scene,
    private readonly stage: HTMLCanvasElement,
    private readonly names: HTMLCanvasElement,
    private readonly compass: HTMLCanvasElement,
    /** The class whose clothes the walker has. */
    private readonly shape: string,
    private readonly told: (told: Told) => void,
  ) {
    const { land, people, at, turn } = scene;
    this.ground = new Path2D(scene.ground);
    this.feet = new Feet(land, insideOf(this.ground, land));
    const stands = people.map((it) => this.feet.nearest(it.x, it.y, { within: 500 }));
    this.people = people.map((it, i) => ({ ...it, z: stands[i]?.z ?? land.standAt(it.x, it.y), heading: ((i * 0.618034) % 1) * 2 * Math.PI, chance: (i * 0.618034) % 1 }));
    const first = at ?? this.entrance();
    const spot = this.feet.nearest(first[0], first[1]);
    if (!spot) throw new Error("Nobody knows where one can walk on this map.");
    this.turn = turn ?? this.open(spot);
    this.spot = at && !scene.isExit ? spot : this.inside(spot);
    this.z = this.spot.z;
    this.heading = Math.PI / 2 - this.turn;
    this.theatre = new Theatre(stage);
    this.listen();
    this.frame = requestAnimationFrame(this.next);
  }

  close() {
    cancelAnimationFrame(this.frame);
    this.stop.abort();
    this.theatre.close();
  }

  private inside(from: Spot): Spot {
    let now = from;
    for (let far = 0; far < INSIDE_EXIT; far += 50) now = this.feet.straight(now, now.x + Math.sin(this.turn) * 50, now.y + Math.cos(this.turn) * 50) ?? now;
    return now;
  }

  /** The first exit, or else somebody around the middle of the map. */
  private entrance(): Point {
    const { land, exits, people } = this.scene;
    const door = exits.find((it) => this.feet.nearest(it.x, it.y, { within: 1_500 }));
    if (door) return [door.x, door.y];
    const [x, y] = [(land.west + land.east) / 2, (land.south + land.north) / 2];
    const far = (it: Person) => Math.hypot(it.x - x, it.y - y);
    const near = people.reduce<Person | null>((best, it) => (best && far(best) <= far(it) ? best : it), null);
    return near ? [near.x, near.y] : [x, y];
  }

  /** The direction in which one can go farthest. */
  private open(from: Spot): number {
    let [best, most] = [0, -1];
    for (let step = 0; step < 24; step++) {
      const turn = (step / 24) * 2 * Math.PI;
      let [now, far] = [from, 0];
      while (far < 4_000) {
        const next = this.feet.straight(now, now.x + Math.sin(turn) * 100, now.y + Math.cos(turn) * 100);
        if (!next) break;
        [now, far] = [next, far + 100];
      }
      if (far > most) [best, most] = [turn, far];
    }
    return best;
  }

  lead(stick: Point) {
    this.stick = stick;
    if (stick[0] !== 0 || stick[1] !== 0) this.halt();
  }

  private halt() {
    [this.way, this.aim, this.stuck] = [[], null, 0];
  }

  // Each picture

  private readonly next = (time: number) => {
    this.frame = requestAnimationFrame(this.next);
    const took = this.before === 0 ? 0 : Math.min(0.1, (time - this.before) / 1_000);
    this.before = time;
    this.move(took, time);
    this.draw(time, took);
    if (time - this.toldAt < TELLS) return;
    this.toldAt = time;
    this.tell();
  };

  private is = (what: (typeof KEYS)[string]) => Object.entries(KEYS).some(([key, it]) => it === what && this.held.has(key));

  private move(took: number, time: number) {
    const sum = (more: (typeof KEYS)[string], less: (typeof KEYS)[string]) => Number(this.is(more)) - Number(this.is(less));
    const turning = sum("turnRight", "turnLeft");
    if (turning !== 0) {
      this.turn += turning * BY_KEY * took;
      this.turnedAt = time;
    }
    let [right, ahead] = [sum("right", "left") + this.stick[0], sum("ahead", "back") + this.stick[1]];
    const long = Math.hypot(right, ahead);
    if (long > 1) [right, ahead] = [right / long, ahead / long];
    let [east, north] = [Math.sin(this.turn) * ahead + Math.cos(this.turn) * right, Math.cos(this.turn) * ahead - Math.sin(this.turn) * right];
    const fast = SPEED * (this.isHurrying !== this.isShifted ? HURRY : 1);
    let far = fast * took;
    if (long > 0) this.halt();
    else if (this.way.length > 0) {
      while (this.way.length > 1 && Math.hypot(this.way[0]!.x - this.spot.x, this.way[0]!.y - this.spot.y) < Math.max(4, far)) this.way.shift();
      const [to] = this.way as [Spot];
      const left = Math.hypot(to.x - this.spot.x, to.y - this.spot.y);
      // In front of somebody, and not in the same place
      if (left <= (this.aim ? 110 : 3) && this.way.length === 1) {
        if (this.aim) this.heading = Math.atan2(this.aim.y - this.spot.y, this.aim.x - this.spot.x);
        [this.way, this.stuck] = [[], 0];
      } else {
        [east, north] = [(to.x - this.spot.x) / left, (to.y - this.spot.y) / left];
        far = Math.min(far, left);
      }
    }
    const last = this.spot;
    if ((east !== 0 || north !== 0) && far > 0) {
      this.spot = this.feet.step(last, east * far, north * far);
      const wanted = Math.atan2(north, east);
      this.heading += towards(this.heading, wanted) * (1 - Math.exp(-14 * took));
      // A finger on the map or a way: the camera comes after the walker, unless somebody has just turned it
      const isLed = this.way.length > 0 || this.stick[0] !== 0 || this.stick[1] !== 0;
      if (isLed && time - this.turnedAt > LEFT && this.fingers.size === 0) this.turn += towards(this.turn, Math.PI / 2 - this.heading) * (1 - Math.exp(-1.3 * took));
    }
    const went = Math.hypot(this.spot.x - last.x, this.spot.y - last.y);
    this.walked += went;
    if (took > 0) this.pace += (Math.min(1, went / took / 160) - this.pace) * (1 - Math.exp(-12 * took));
    this.stuck = this.way.length > 0 && went < far * 0.2 ? this.stuck + took : 0;
    if (this.stuck > 0.5) this.halt();
    this.z += (this.spot.z - this.z) * (1 - Math.exp(-16 * took));
  }

  /** The camera behind the walker, as far away as walls and hills let it. */
  private look(width: number, height: number, took: number) {
    const { camera, spot, z } = this;
    const { land } = this.scene;
    const at: Triple = [spot.x, spot.y, z + SHOULDERS];
    camera.turn = this.turn;
    const see = (away: number, tilt: number) => {
      camera.tilt = tilt;
      camera.look(at, height / 2 / Math.tan(Math.PI / 9) / away, width, height);
    };
    const fromInside = () => {
      this.free = NARROW;
      at[2] = z + EYES;
      see(1, this.tilt);
    };
    this.isSeen = false;
    if (this.away < INSIDE) return fromInside();
    // A ridge can hide the legs, and so can a bridge or a stair. Below the land, such as in a tunnel, it is above everything anyway
    const low = z + 30;
    const isAbove = low > land.terrainAt(at[0], at[1]);
    const isHidden = (x: number, y: number, height: number) =>
      (isAbove && height < land.terrainAt(x, y)) || land.decksAt(x, y).some((deck) => height < deck && deck < height + UNDER);
    /** How far away the eye can be, seen from there. */
    const roomAt = (tilt: number) => {
      see(this.away, tilt);
      const [x, y, high] = camera.eye;
      let free = land.freeUntil(at, [x, y, high]);
      for (let part = 0.04; part <= free; part += 0.04) {
        if (isHidden(at[0] + (x - at[0]) * part, at[1] + (y - at[1]) * part, low + (high - low) * part)) free = part - 0.04;
      }
      return free < 1 ? Math.max(NEAREST, this.away * free - CLEAR) : this.away;
    };
    let [lift, away] = [0, roomAt(this.tilt)];
    for (let more = 0.12; away < Math.min(this.away, ROOM) && more <= HIGHER && this.tilt + more < HIGHEST; more += 0.12) {
      const room = roomAt(this.tilt + more);
      if (room > away * 1.15) [lift, away] = [more, room];
    }
    // With a wall right behind the walker there is no room for the camera
    if (away < NARROW) return fromInside();
    this.isSeen = true;
    // Quickly away from a wall, and slowly back
    const soft = (rate: number) => (took === 0 ? 1 : 1 - Math.exp(-rate * took));
    this.lift += (lift - this.lift) * soft(5);
    this.free += (away - this.free) * soft(away < this.free ? 14 : 3);
    see(this.free, this.tilt + this.lift);
  }

  private draw(time: number, took: number) {
    const { stage, theatre, camera, spot, z } = this;
    const [width, height] = [stage.clientWidth, stage.clientHeight];
    if (width === 0 || height === 0) return;
    const { land, exits } = this.scene;
    this.look(width, height, took);
    this.sharp.next(time);
    for (const own of this.figures.values()) own.count = 0;
    const { isSeen } = this;
    if (isSeen) this.put(this.shape, [spot.x, spot.y, z], this.heading, SIZE.self, clothOf(this.shape), SIDES.party, 0);
    const shown: Named[] = [];
    for (const it of this.people) {
      const far = Math.hypot(it.x - spot.x, it.y - spot.y);
      if (far > FAR) continue;
      // Whoever notices the walker looks there
      const isNear = far < (it.isFoe ? DANGER : BESIDE) && far > 1;
      if (isNear) it.heading += towards(it.heading, Math.atan2(spot.y - it.y, spot.x - it.x)) * (1 - Math.exp(-5 * took));
      const size = it.isBoss ? SIZE.boss : it.isFoe ? SIZE.foe : SIZE.person;
      // Nobody stands in the way of the camera
      const seen = clamp((Math.hypot(it.x - camera.eye[0], it.y - camera.eye[1], it.z + 60 - camera.eye[2]) - 160) / 160, 0, 1);
      if (seen > 0) this.put(it.shape, [it.x, it.y, it.z], it.heading, size, clothOf(it.shape), it.isFoe ? SIDES.foe : SIDES.people, it.chance, it.isBoss, seen);
      if (far < 3_200 && seen === 1) shown.push({ name: it.name, at: [it.x, it.y, it.z + 122 * size], far, kind: it.isBoss ? "boss" : it.isFoe ? "foe" : "person", isChosen: it === this.aim });
    }
    const lights: number[] = [];
    for (const { name, x, y } of exits) {
      const far = Math.hypot(x - spot.x, y - spot.y);
      if (far > SIGHT) continue;
      const at: Triple = [x, y, this.heightOf(x, y)];
      ring(lights, at, 100, GOLD, 0.55 + 0.15 * Math.sin(time / 500), 1);
      // Nobody should look through it from the inside
      const seen = clamp((Math.hypot(x - camera.eye[0], y - camera.eye[1]) - 500) / 1_500, 0, 1);
      if (seen > 0) lights.push(...at, 60, 0, 0, 900, 3, ...GOLD, 0.5 * seen);
      shown.push({ name: `To ${name}`, at: [x, y, at[2] + 260], far, kind: "exit", isChosen: false });
    }
    const end = this.way.at(-1);
    if (this.aim) ring(lights, [this.aim.x, this.aim.y, this.aim.z], 75, WHITE, 0.6, 1);
    else if (end) ring(lights, [end.x, end.y, end.z], 34 + 5 * Math.sin(time / 180), GREEN, 0.8, 1);
    theatre.enter(land, lookOf(land.region), new Set());
    const reach = clamp(this.free * 1.4 + 900, 1_300, 3_000);
    theatre.draw(camera, width, height, this.sharp.now, { at: [spot.x, spot.y, z], reach, open: 0, watched: isSeen ? [[spot.x, spot.y, z + 60]] : [], around: { sky: SIGHT } }, {
      now: time, figures: this.figures, gates: new Float32Array(0), gateLengths: [], lights: new Float32Array(lights), shown: [],
    });
    const isOpen = ({ at }: Named) => land.freeUntil([...camera.eye], at) >= 1;
    drawNames(this.names, camera, width, height, shown, isOpen);
    drawCompass(this.compass, { ground: this.ground, x: spot.x, y: spot.y, turn: this.turn, heading: this.heading, people: this.people, exits });
  }

  private readonly heights = new Map<string, number>();
  private heightOf(x: number, y: number): number {
    const key = `${x} ${y}`;
    let height = this.heights.get(key);
    if (height === undefined) this.heights.set(key, (height = this.scene.land.standAt(x, y)));
    return height;
  }

  private tint(color: string): Triple {
    let tint = this.tints.get(color);
    if (!tint) this.tints.set(color, (tint = lightOf(color)));
    return tint;
  }

  private put(shape: string, at: Triple, heading: number, size: number, cloth: string, team: string, chance: number, isBoss = false, seen = 1) {
    let own = this.figures.get(shape);
    if (!own) this.figures.set(shape, (own = { numbers: new Float32Array((this.people.length + 1) * OF_FIGURE), count: 0 }));
    const isSelf = team === SIDES.party;
    const numbers = [...at, heading, ...this.tint(cloth), size, ...this.tint(team), 0, isSelf ? (this.walked / STEP_LENGTH) % (2 * Math.PI) : 0, isSelf ? this.pace : 0, 0, 0, 0, seen, isBoss ? 1 : 0, chance];
    own.numbers.set(numbers, own.count++ * OF_FIGURE);
  }

  private tell() {
    const { spot, turn, aim } = this;
    const far = (it: { x: number; y: number }) => Math.hypot(it.x - spot.x, it.y - spot.y);
    const nearest = <T extends { x: number; y: number }>(all: readonly T[], within: number) => all.reduce<T | null>((best, it) => (far(it) < (best ? far(best) : within) ? it : best), null);
    this.told({ x: Math.round(spot.x), y: Math.round(spot.y), turn: ((turn % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI), person: aim ?? nearest(this.people, BESIDE), exit: nearest(this.scene.exits, AT_EXIT) });
  }

  // What the visitor does

  private listen() {
    const { stage } = this;
    const { signal } = this.stop;
    addEventListener("keydown", (event) => {
      if (event.ctrlKey || event.metaKey || event.altKey || (event.target as Element | null)?.closest?.("input, select, textarea")) return;
      this.isShifted = event.shiftKey;
      if (!(event.code in KEYS)) return;
      event.preventDefault();
      this.held.add(event.code);
    }, { signal });
    addEventListener("keyup", (event) => {
      this.isShifted = event.shiftKey;
      this.held.delete(event.code);
    }, { signal });
    addEventListener("blur", () => (this.held.clear(), (this.isShifted = false)), { signal });

    const placeOf = (event: PointerEvent): Point => {
      const { left, top } = stage.getBoundingClientRect();
      return [event.clientX - left, event.clientY - top];
    };
    stage.addEventListener("contextmenu", (event) => event.preventDefault(), { signal });
    stage.addEventListener("pointerdown", (event) => {
      if (this.fingers.size === 0) this.moved = 0;
      this.fingers.set(event.pointerId, placeOf(event));
      stage.setPointerCapture(event.pointerId);
    }, { signal });
    stage.addEventListener("pointermove", (event) => {
      const last = this.fingers.get(event.pointerId);
      if (!last) return;
      const next = placeOf(event);
      const other = [...this.fingers].find(([id]) => id !== event.pointerId)?.[1];
      this.fingers.set(event.pointerId, next);
      this.moved += Math.hypot(next[0] - last[0], next[1] - last[1]);
      if (this.moved <= STILL) return;
      if (other) return this.zoom(Math.hypot(last[0] - other[0], last[1] - other[1]) / Math.max(10, Math.hypot(next[0] - other[0], next[1] - other[1])));
      this.turn += (next[0] - last[0]) * EACH;
      this.tilt = clamp(this.tilt + (next[1] - last[1]) * EACH, LOWEST, HIGHEST);
      this.turnedAt = event.timeStamp;
    }, { signal });
    const end = (event: PointerEvent) => {
      if (!this.fingers.delete(event.pointerId) || this.fingers.size > 0 || event.type !== "pointerup" || this.moved > STILL || event.button !== 0) return;
      this.go(...placeOf(event));
    };
    stage.addEventListener("pointerup", end, { signal });
    stage.addEventListener("pointercancel", end, { signal });
    stage.addEventListener("wheel", (event) => {
      event.preventDefault();
      this.zoom(Math.exp(event.deltaY * (event.deltaMode === 1 ? 0.05 : 0.0014)));
    }, { signal, passive: false });
  }

  zoom(by: number) {
    this.away = clamp(this.away * by, NEAREST, FARTHEST);
  }

  /** A click: to somebody, or to the ground there. */
  private go(left: number, top: number) {
    const { camera, spot } = this;
    const { land } = this.scene;
    let [aim, near]: [Placed | null, number] = [null, AIM];
    for (const it of this.people) {
      const point = camera.toScreen([it.x, it.y, it.z + 65]);
      const away = point ? Math.hypot(point[0] - left, point[1] - top) : Infinity;
      if (away < near && land.freeUntil([...camera.eye], [it.x, it.y, it.z + 65]) >= 1) [aim, near] = [it, away];
    }
    const found = aim ? ([aim.x, aim.y, aim.z] as const) : land.seenFrom([...camera.eye], [...camera.way(left, top)], SIGHT);
    if (!found) return;
    const to = this.feet.nearest(found[0], found[1], { z: found[2], parts: new Set([this.feet.partOf(spot)]) });
    const way = to && this.feet.wayTo(spot, to);
    if (!way) return;
    this.halt();
    [this.way, this.aim] = [way, aim];
  }
}

// Plays a film on two canvases: the stage in 3D, and the names over it. The page around it is in player.tsx.

import { Camera, type Vector } from "../map-viewer/camera";
import type { Game } from "../build-editor/numbers";
import { castOf, type Actor, type Cast } from "./cast";
import { Director, type Aim } from "./director";
import type { Film, Stage } from "./film";
import { Land, stayAt, type Stay } from "./land";
import { lookOf } from "./looks";
import { Overlay } from "./overlay";
import { Pictures, type Shown } from "./picture";
import { Playback } from "./playback";
import { endOfFilm, momentsOf, scenesOf, type Moment, type Scene } from "./story";
import { Theatre } from "./theatre";

/** How the camera is led: by the director, behind somebody, or by the viewer alone. */
export type Mode = "director" | "follow" | "free";

/** How much faster it goes between fights, and how slow it gets when a boss falls. */
const [HURRY, SLOW] = [6, 0.35];
/** Milliseconds of the film around the death of a boss that are slow. */
const [SLOW_BEFORE, SLOW_AFTER] = [150, 700];
/** Milliseconds until the camera is where another mode wants it. */
const TURNS = 700;
/** Pixels that a finger can move until it is no press. */
const STILL = 6;
/** A picture may take so long. If it takes longer, there are fewer points in it. */
const SLOW_PICTURE = 34;
const LEAST_SHARP = 0.75;

interface Own {
  turn: number;
  tilt: number;
  zoom: number;
}
const UNTOUCHED: Own = { turn: 0, tilt: 0, zoom: 1 };

const clamp = (it: number, least: number, most: number) => Math.min(most, Math.max(least, it));

export class Show {
  readonly cast: Cast;
  readonly moments: Moment[];
  readonly scenes: Scene[];
  readonly playback: Playback;
  readonly names = { names: true, numbers: true };
  mode: Mode = "director";
  followed: number | null = null;
  /** The camera is somewhere else than with the party for a moment. */
  isAway = false;
  private readonly stays: Stay[];
  private readonly doors: ReadonlySet<number>[];
  private readonly pictures: Pictures;
  private readonly director: Director;
  private readonly theatre: Theatre;
  private readonly overlay: Overlay;
  private readonly camera = new Camera();
  /** What the viewer has added to what the camera would do. */
  private own: Own = { ...UNTOUCHED };
  private free: Aim | null = null;
  private last: { aim: Aim; since: number } | null = null;
  private aim: Aim | null = null;
  private lifted = 0;
  private shown: Shown[] = [];
  private frame = 0;
  private before = 0;
  private isStale = true;
  private sharp: number;
  private slow = 0;
  private readonly slowly: readonly number[];
  private readonly stop = new AbortController();
  private readonly watcher: ResizeObserver;

  constructor(
    private readonly game: Game,
    film: Film,
    lands: ReadonlyMap<number, Land>,
    private readonly stage: HTMLCanvasElement,
    names: HTMLCanvasElement,
    /** Told for each picture. */
    private readonly told: () => void,
    /** Told when the viewer has chosen somebody or moved the camera. */
    private readonly changed: () => void,
    /** When two are shown beside each other, both follow the time of this one. */
    private readonly leader: Playback | null = null,
  ) {
    const end = endOfFilm(film);
    this.cast = castOf(film, (id) => game.skillName(id));
    this.scenes = scenesOf(film);
    this.moments = momentsOf(film, this.cast).filter((it) => it.t <= end);
    this.stays = film.run.maps.flatMap(([from, map]) => {
      const land = lands.get(map);
      return land ? [{ from, land }] : [];
    });
    this.doors = this.stays.map((stay) => new Set(film.film.doors.filter(([t]) => stayAt(this.stays, t) === stay).map((it) => it[1])));
    const skills = {
      professionOf: (id: number) => game.skills.get(id)?.profession ?? null,
      isSpell: (id: number) => /spell|signet|hex|enchantment|ritual|skill/i.test(game.skills.get(id)?.type ?? "spell"),
    };
    this.pictures = new Pictures(film, this.cast, this.stays, skills, end);
    this.director = new Director(film, this.cast, this.stays, this.scenes, this.moments, (plane, now) => this.pictures.gateAt(plane, now)?.at ?? null, end);
    this.slowly = this.moments.filter((it) => it.is === "boss-died").map((it) => it.t);
    this.playback = new Playback(end, this.paceAt);
    this.theatre = new Theatre(stage);
    this.overlay = new Overlay(names, this.pictures.numbers);
    this.sharp = Math.min(2, devicePixelRatio || 1);
    this.playback.hear(() => void (this.isStale = true));
    this.watcher = new ResizeObserver(() => void (this.isStale = true));
    this.watcher.observe(stage);
    this.listen();
    this.frame = requestAnimationFrame(this.step);
  }

  /** How much faster or slower than usual this time should be. */
  readonly paceAt = (now: number, isHurrying: boolean): number => {
    if (this.slowly.some((it) => now > it - SLOW_BEFORE && now < it + SLOW_AFTER)) return SLOW;
    const isQuiet = !this.scenes.some((it) => now >= it.from && now <= it.to) && !this.director.isAway(now);
    return isHurrying && isQuiet ? HURRY : 1;
  };

  close() {
    cancelAnimationFrame(this.frame);
    this.stop.abort();
    this.watcher.disconnect();
    this.theatre.close();
  }

  lead(mode: Mode, followed: number | null = null) {
    if (this.aim) this.last = { aim: this.aim, since: performance.now() };
    if (mode === "free" && this.aim) this.free = { ...this.aim };
    if (mode !== "free") this.own = { ...UNTOUCHED };
    [this.mode, this.followed, this.isStale] = [mode, followed, true];
    this.changed();
  }

  show(some: Partial<Show["names"]>) {
    Object.assign(this.names, some);
    this.isStale = true;
    this.changed();
  }

  skillAt(actor: Actor): string | null {
    const cast = actor.isDead(this.playback.now) ? null : actor.castingAt(this.playback.now);
    return cast ? this.game.skillName(cast.skill) : null;
  }

  /** Bosses that fight right now, and are on the stage. */
  bosses = (): Shown[] => this.shown.filter(({ actor, isDead }) => actor.isBoss && actor.side === "foe" && !isDead && actor.isAwake(this.playback.now)).slice(0, 3);

  private readonly step = (time: number) => {
    this.frame = requestAnimationFrame(this.step);
    const took = this.before === 0 ? 16 : time - this.before;
    this.before = time;
    const isMoving = this.leader ? this.follow(this.leader) : this.playback.step(took);
    const isTurning = this.last !== null;
    if (!isMoving && !this.isStale && !isTurning) return;
    this.isStale = false;
    if (isMoving) this.spare(took);
    this.draw(time);
    this.told();
  };

  /** Whoever is done first waits at the end for the other one. */
  private follow(leader: Playback): boolean {
    const now = Math.min(this.playback.end, leader.now);
    if (now === this.playback.now) return false;
    this.playback.now = now;
    return true;
  }

  /** Fewer points on a device that cannot keep up. */
  private spare(took: number) {
    this.slow = took > 500 ? this.slow : this.slow * 0.96 + (took > SLOW_PICTURE ? 0.04 : 0);
    if (this.slow < 0.6 || this.sharp <= LEAST_SHARP) return;
    [this.sharp, this.slow] = [Math.max(LEAST_SHARP, this.sharp * 0.75), 0];
  }

  /** Where the camera should look, without what the viewer has added. */
  private wanted(now: number): Aim {
    if (this.mode === "free" && this.free) return this.free;
    const actor = this.followed === null ? undefined : this.cast.of.get(this.followed);
    if (this.mode === "follow" && actor) return this.director.follow(actor, now, this.pictures.placeOf(actor, now));
    return this.director.at(now);
  }

  private draw(time: number) {
    const { playback, stage, camera } = this;
    const { now } = playback;
    const [width, height] = [stage.clientWidth, stage.clientHeight];
    if (width === 0 || height === 0) return;
    this.pictures.forget();
    let aim = this.wanted(now);
    if (this.mode !== "free") {
      this.isAway = this.mode === "director" && this.director.isAway(now);
      const { turn, tilt, zoom } = this.isAway ? UNTOUCHED : this.own;
      aim = { ...aim, turn: aim.turn + turn, tilt: aim.tilt + tilt, reach: aim.reach / zoom };
    } else this.isAway = false;
    if (this.last) {
      const part = (time - this.last.since) / TURNS;
      const { aim: from } = this.last;
      if (part >= 1 || Math.hypot(from.at[0] - aim.at[0], from.at[1] - aim.at[1]) > 6_000) this.last = null;
      else {
        const eased = part * part * (3 - 2 * part);
        const mix = (a: number, b: number) => a + (b - a) * eased;
        const turn = from.turn + (((((aim.turn - from.turn + Math.PI) % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI)) - Math.PI) * eased;
        aim = { at: [mix(from.at[0], aim.at[0]), mix(from.at[1], aim.at[1]), mix(from.at[2], aim.at[2])], reach: mix(from.reach, aim.reach), turn, tilt: mix(from.tilt, aim.tilt) };
      }
    }
    this.aim = aim;
    const stay = stayAt(this.stays, now);
    this.look(aim, width, height, stay.land);
    const reach = Math.max(1_500, aim.reach * 3);
    const picture = this.pictures.at(now, aim.at, reach);
    this.shown = picture.shown;
    const isWatched = ({ actor }: Shown) => actor.side === "party" || actor.id === this.followed;
    const watched = this.shown.filter(isWatched).map(({ at: [x, y, z], height: high }): Vector => [x, y, z + high / 2]);
    this.theatre.enter(stay.land, lookOf(stay.land.region), this.doors[this.stays.indexOf(stay)]!);
    this.theatre.draw(camera, width, height, this.sharp, { at: aim.at, reach, open: 0.93, watched }, picture);
    this.overlay.draw(camera, width, height, Math.min(2, devicePixelRatio || 1), picture, { ...this.names, followed: this.followed }, ({ actor }) => this.skillAt(actor));
  }

  private look({ at, reach, turn, tilt }: Aim, width: number, height: number, land: Land) {
    const { camera } = this;
    const zoom = Math.min(width, height * 1.3) / 2 / reach;
    const see = (more: number) => {
      [camera.turn, camera.tilt] = [turn, clamp(tilt + more, 0.2, 1.5)];
      camera.look(at, zoom, width, height);
    };
    // Hills must not be between the camera and the middle. It goes up until it sees over them
    let lift = 0;
    see(lift);
    while (lift < 0.9 && !isOpen(camera.eye, at, land)) see((lift += 0.06));
    this.lifted += (lift - this.lifted) * (Math.abs(lift - this.lifted) > 0.5 ? 1 : 0.08);
    if (Math.abs(lift - this.lifted) > 0.004) this.isStale = true;
    see(this.lifted);
  }

  // What the viewer does with the mouse or the fingers

  private turnBy(turn: number, tilt: number) {
    if (this.mode === "free" && this.free) [this.free.turn, this.free.tilt] = [this.free.turn + turn, clamp(this.free.tilt + tilt, 0.2, 1.5)];
    else {
      const base = this.wanted(this.playback.now).tilt;
      [this.own.turn, this.own.tilt] = [this.own.turn + turn, clamp(this.own.tilt + tilt, 0.2 - base, 1.5 - base)];
    }
    this.isStale = true;
  }

  private zoomBy(factor: number) {
    if (this.mode === "free" && this.free) this.free.reach = clamp(this.free.reach / factor, 150, 6_000);
    else this.own.zoom = clamp(this.own.zoom * factor, 0.2, 4);
    this.isStale = true;
  }

  /** Only when the camera is free. The point under the mouse stays under it. */
  private drag(x: number, y: number, toX: number, toY: number) {
    const { free, camera } = this;
    if (!free) return;
    const [from, to] = [camera.toMap(x, y, free.at[2]), camera.toMap(toX, toY, free.at[2])];
    if (!from || !to || Math.hypot(from.x - to.x, from.y - to.y) > 4_000) return;
    const { land } = stayAt(this.stays, this.playback.now);
    const [east, north] = [clamp(free.at[0] + from.x - to.x, land.west, land.east), clamp(free.at[1] + from.y - to.y, land.south, land.north)];
    const high = land.terrainAt(east, north) + 45;
    free.at = [east, north, free.at[2] + (high - free.at[2]) * 0.15];
    this.isStale = true;
  }

  private choose(x: number, y: number) {
    let [best, away] = [null as Actor | null, 34];
    for (const { actor, at, height } of this.shown) {
      const point = this.camera.toScreen([at[0], at[1], at[2] + height / 2]);
      if (!point) continue;
      const far = Math.hypot(point[0] - x, point[1] - y);
      if (far < away) [best, away] = [actor, far];
    }
    if (best) this.lead("follow", best.id);
  }

  private listen() {
    const { stage } = this;
    const fingers = new Map<number, [x: number, y: number]>();
    let moved = 0;
    const { signal } = this.stop;
    const placeOf = (event: PointerEvent): [number, number] => {
      const { left, top } = stage.getBoundingClientRect();
      return [event.clientX - left, event.clientY - top];
    };
    stage.addEventListener("pointerdown", (event) => {
      stage.setPointerCapture(event.pointerId);
      if (fingers.size === 0) moved = 0;
      fingers.set(event.pointerId, placeOf(event));
    }, { signal });
    stage.addEventListener("pointermove", (event) => {
      const before = fingers.get(event.pointerId);
      if (!before) return;
      const now = placeOf(event);
      moved += Math.hypot(now[0] - before[0], now[1] - before[1]);
      if (fingers.size === 1) {
        const isDrag = this.mode === "free" && event.buttons !== 2 && !event.shiftKey;
        if (isDrag) this.drag(...before, ...now);
        else this.turnBy((now[0] - before[0]) * 0.006, (now[1] - before[1]) * 0.005);
      } else if (fingers.size === 2) {
        const [other] = [...fingers].filter(([id]) => id !== event.pointerId).map(([, at]) => at);
        const spread = (at: readonly number[]) => Math.hypot(at[0]! - other![0], at[1]! - other![1]);
        const angle = (at: readonly number[]) => Math.atan2(at[1]! - other![1], at[0]! - other![0]);
        this.zoomBy(clamp(spread(now) / Math.max(1, spread(before)), 0.5, 2));
        const turned = angle(now) - angle(before);
        if (Math.abs(turned) < 1) this.turnBy(-turned, 0);
      }
      fingers.set(event.pointerId, now);
    }, { signal });
    const up = (event: PointerEvent) => {
      const at = fingers.get(event.pointerId);
      fingers.delete(event.pointerId);
      if (at && event.type === "pointerup" && fingers.size === 0 && moved < STILL) this.choose(...at);
    };
    stage.addEventListener("pointerup", up, { signal });
    stage.addEventListener("pointercancel", up, { signal });
    stage.addEventListener("contextmenu", (event) => event.preventDefault(), { signal });
    stage.addEventListener("wheel", (event) => {
      event.preventDefault();
      this.zoomBy(Math.exp(-event.deltaY * (event.deltaMode === 1 ? 0.03 : 0.0012)));
    }, { signal, passive: false });
  }
}

/** Whether the land leaves the view from one point to the other free. */
function isOpen(eye: Vector, at: Vector, land: Land): boolean {
  for (let step = 0; step < 14; step++) {
    const part = step / 16;
    const [x, y, z] = [0, 1, 2].map((i) => eye[i]! + (at[i]! - eye[i]!) * part) as [number, number, number];
    if (land.terrainAt(x, y) > z - 20) return false;
  }
  return true;
}

/** The lands of all maps that the party comes to, as the server has them. */
export async function loadLands(film: Film, ask: (map: number) => Promise<Stage>): Promise<Map<number, Land>> {
  const maps = [...new Set(film.run.maps.map((it) => it[1]))];
  return new Map(await Promise.all(maps.map(async (map) => [map, new Land(await ask(map))] as const)));
}

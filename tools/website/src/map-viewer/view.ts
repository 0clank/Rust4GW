// Draws one map on the canvas and answers what lies under the mouse.

import { Camera } from "./camera";
import type { Area } from "./continent";
import { walls, type Line } from "./ground";
import { kinds, lookOf, marksOf, QUESTS, questLayers, type Kind, type Marks, type QuestLayer } from "./kinds";
import { Pictures } from "./picture";
import { Relief } from "./relief";
import { Scene } from "./scene";
import type { DeepView } from "../deep/view";
import { loadOutlines } from "../site/load";
import { LETTERS } from "../site/words";
import { AMBUSHES, ambushLayers, ambushOf, type Ambush } from "./ambush";
import { foeLayerOf, foeLayers, type FoeLayer } from "./missions";
import type { OutpostKind } from "./outposts";
import type { Paint } from "../cinema/theatre";
import type { Animal, Boss, Foe, GameMap, Group, Npc, Outpost, Point } from "./world";

/** Each kind can be hidden by itself. */
export const OUTPOST_LAYERS = { town: "towns", outpost: "outposts", mission: "missionOutposts" } as const satisfies Record<OutpostKind, string>;
type OutpostLayer = (typeof OUTPOST_LAYERS)[OutpostKind];

export type Layer = Kind | QuestLayer | Ambush | "names" | "exits" | "doors" | FoeLayer | "patrols" | "notes" | "bosses" | "shrines" | "animals" | "beyond" | OutpostLayer;

export const COLORS = {
  exits: "#ece8f3",
  doors: "#d08a4a",
  foes: "#ff8f79",
  ambush: "#b08cff",
  missions: "#ffb700",
  notes: "#c78be8",
  bosses: "#ff5d6c",
  animals: "#3f7fd6",
  shrines: "#2b93c2",
  outposts: "#1f7a4d",
  beyond: "#a03a46",
};

/** Around the map, and the edge of dark marks. */
const SOLID = "#15121c";
/** The ground that one can walk on, and its edge. Bridges and stairs are blue. */
export const GROUND = { fill: "#544c6a", edge: "#ece8f3" };
export const UPPER = { fill: "#4d5c91", edge: "#b9caff" };
/** Nobody gets there on this map. */
const BEYOND = { fill: "#33202b", edge: "#a03a46" };
/** The same beside a heatmap, whose red would look like it. */
const BEYOND_QUIET = { fill: "#231f2d", edge: "#4a4459" };
const LIGHT = "#ece8f3";
/** Letters on light marks. */
const INK = "#1d1926";
const FONT = '"IBM Plex Sans", sans-serif';

/** How wide the edge of the ground is drawn, in pixels: wider from closer, and never too thin to see. */
export const edgeWidth = (zoom: number) => Math.min(3, Math.max(1.2, zoom * 25));

export const LAYERS: Layer[] = [
  ...kinds, ...questLayers, ...ambushLayers, "names", "exits", "doors", ...foeLayers, "patrols", "notes", "bosses", "shrines", "animals", "beyond",
  ...Object.values(OUTPOST_LAYERS),
];

/** The corners of the mark of a town or an outpost, 1 away from its middle. That of a mission is round. */
export const HEXAGON = Array.from({ length: 6 }, (_, i) => [Math.sin((i * Math.PI) / 3), Math.cos((i * Math.PI) / 3)] as const);

/** Drawn in white, 24 wide and high: a castle, a house and a banner with a sword. */
export const OUTPOST_ICONS: Record<OutpostKind, string> = {
  town: "M3 21V7h2V4h3v3h2V4h4v3h2V4h3v3h2v14h-6v-5a3 3 0 0 0-6 0v5z",
  outpost: "M12 3l10 9h-3v9h-5v-6h-4v6H5v-9H2z",
  mission: "M11 2h2l1 2v10h5v2h-5.500v2.500a2 2 0 1 1-3 0V16H5v-2h5V4z",
};

/** What can be pointed at or chosen. `at` is where it stands on the map. */
export type Place =
  | { kind: "exit"; at: GameMap["exits"][number] }
  | { kind: "door"; at: GameMap["doors"][number] }
  | { kind: "npc"; at: GameMap["npcs"][number] }
  | { kind: "foe"; at: Foe }
  | { kind: "note"; at: GameMap["notes"][number] }
  | { kind: "boss"; at: Boss }
  | { kind: "shrine"; at: GameMap["shrines"][number] }
  | { kind: "animal"; at: Animal }
  | { kind: "outpost"; at: Outpost }
  | { kind: "group"; at: Group }
  | { kind: "area"; at: Area }
  | { kind: "point"; at: Point };

/** The group in a few words: what all names begin with, such as Am Fah, or else all of them. */
export function groupName({ number, kinds, foes }: Group): string {
  const names = [...new Set((kinds.length > 0 ? kinds : foes).map((of) => of.name))].sort();
  const [first = [], ...others] = names.map((name) => name.split(" "));
  const differs = first.findIndex((word, i) => others.some((name) => name[i] !== word));
  const same = differs < 0 ? first : first.slice(0, differs);
  return `Group ${number}: ${same.length > 0 ? same.join(" ") : names.join(", ")}`;
}

export const exitName = ({ number, to }: GameMap["exits"][number]) => `Exit ${number}${to ? ` to ${to.name}` : ""}`;

/** From this zoom on, the marks of a continent have names. */
const CLOSE = 0.012;
/** Below this one, it only has the marks of its towns and dots for foes. All others would cover the ground. */
const OVERVIEW = 0.005;

/** The name of the land, because its towns are small. World lists it first if the wiki knows it. */
export function areaName({ maps }: Area): string {
  const name = maps.find(({ name }) => name.endsWith(" Explorable"))?.name ?? maps[0]?.name ?? "";
  return name.replace(/ (Explorable|Mission)$/, "");
}

interface Drawing {
  ground: Path2D;
  upper: Path2D;
  beyond: Path2D;
  groundEdge: Path2D;
  upperEdge: Path2D;
  beyondEdge: Path2D;
  /** All that can be reached. */
  walkable: Path2D;
}

export class View {
  readonly shown = new Set<Layer>(LAYERS);
  /** Only quests that this class can do are marked. Null for all */
  profession: string | null = null;
  chosen: Place | undefined;
  /** A heatmap, which lies on the ground. */
  paint: Paint | null = null;

  private readonly pen: CanvasRenderingContext2D;
  private map: GameMap | undefined;
  private drawing: Drawing | undefined;
  private center: Point = { x: 0, y: 0 };
  /** Pixels for one unit of the game */
  private zoom = 0.02;
  private least = 0.001;
  private width = 0;
  private height = 0;
  private waiting = false;
  /** Of the map, once it was shown in 3D */
  private relief: Relief | undefined;
  private scene: Scene | undefined;
  /** The same with walls and the land around it, once the server has sent it. Until then the scene shows the heights alone */
  private land: DeepView | null = null;
  private wanted: GameMap | undefined;
  private continent: string | null = null;
  private readonly camera = new Camera();
  private deep = false;
  /** How high each place stands. It is looked up for each frame, and does not change */
  private lifts = new WeakMap<Point, number>();
  /** Whether the whole map is in view, and should stay so when the window changes its size */
  private whole = true;
  private readonly pictures = new Pictures();
  private readonly icons = new Map<string, Path2D>();
  private seen = new WeakMap<Npc, { marks: Marks; of: string | null }>();

  constructor(private readonly canvas: HTMLCanvasElement, private readonly back: HTMLCanvasElement, private readonly holder: HTMLElement, private readonly drawn: (unit: number) => void) {
    const pen = canvas.getContext("2d");
    if (!pen) throw new Error("This browser cannot draw on a canvas.");
    this.pen = pen;
    new ResizeObserver(() => this.resize()).observe(canvas);
    this.resize();
  }

  /** `continent` is its key, if it is one. */
  show(map: GameMap, continent: string | null = null) {
    this.map = map;
    this.continent = continent;
    this.chosen = undefined;
    this.drawing = prepare(map);
    this.relief = undefined;
    this.lifts = new WeakMap();
    this.land?.close();
    this.land = null;
    this.wanted = undefined;
    this.setDeep(this.deep && this.hasHeights);
    this.fit();
  }

  get isDeep() {
    return this.deep;
  }

  get hasHeights() {
    return this.continent !== null || (this.map?.heights.size ?? 0) > 0;
  }

  /** Whether it is drawn in 3D right now. A continent stays as it is from above until its land is there. */
  private get isTilted() {
    return this.deep && (this.continent === null || this.land !== null);
  }

  private get closest() {
    // The land of a continent is not made to be seen from close up
    return this.isTilted && this.land ? Math.min(2, 230 / this.land.land.step) : 2;
  }

  /** Changes between the map from above and the one in 3D. Fails if the browser cannot draw it. */
  setDeep(deep: boolean) {
    const map = this.map;
    if (deep && map && this.continent === null) {
      this.scene ??= new Scene(this.back, { solid: SOLID, ground: GROUND.fill, upper: UPPER.fill, beyond: "#6b3540", edge: "#a79fbc" });
      if (!this.relief) {
        this.relief = new Relief(map.pieces, map.links, map.heights, map.beyond);
        this.scene.show(this.relief);
      }
    }
    this.deep = deep && map !== undefined;
    this.back.hidden = !this.deep || this.land !== null || this.continent !== null;
    this.holder.hidden = !this.deep;
    if (this.deep && map && this.wanted !== map) void this.load(map).catch(console.error);
    this.aim();
    this.redraw();
  }

  /** Without the land the scene stays: some maps have none, and somebody may be without a connection. */
  private async load(map: GameMap) {
    this.wanted = map;
    const [{ loadLand }, { DeepView }] = await Promise.all([import("../deep/lands"), import("../deep/view")]);
    const [land, outlines] = await Promise.all([loadLand(this.continent ?? map.id!), this.continent === null ? null : loadOutlines(this.continent)]);
    if (this.wanted !== map) return;
    land.within = outlines
      ? map.areas.flatMap(({ maps, east, north }) => maps.flatMap(({ id }) => (outlines[id] ? [{ path: outlines[id].path, at: [east, north] as const }] : [])))
      : [pathOf(map)];
    this.land = new DeepView(this.holder, land);
    this.lifts = new WeakMap();
    this.back.hidden = true;
    this.aim();
    this.redraw();
  }

  /** Draws a layer or hides it. */
  setShown(layer: Layer, on: boolean) {
    if (on) this.shown.add(layer);
    else this.shown.delete(layer);
    // The part one can get to is often much smaller
    if (layer === "beyond" && this.whole) this.fit();
    this.redraw();
  }

  /** Turns the map in 3D around the middle of the window, in radians. */
  turn(right: number, down: number) {
    if (!this.deep) return;
    this.camera.rotate(right, down);
    this.aim();
    this.redraw();
  }

  /** Where somebody would begin to walk: in the middle of what is seen. Nothing while the whole map is shown. */
  get looksAt(): { at?: [x: number, y: number]; turn?: number } {
    return this.whole ? {} : { at: [this.center.x, this.center.y], ...(this.isTilted ? { turn: this.camera.turn } : {}) };
  }

  /** After each change of the center, the zoom or the size. */
  private aim() {
    if (!this.isTilted) return;
    const { x, y } = this.center;
    this.land?.look({ x, y, scale: this.zoom, turn: this.camera.turn, tilt: this.camera.tilt }, this.width, this.height);
    this.camera.look([x, y, this.relief?.heightNear(x, y) ?? 0], this.zoom, this.width, this.height);
  }

  private lift(at: Point): number {
    let height = this.lifts.get(at);
    if (height === undefined) {
      const plane = "plane" in at && typeof at.plane === "number" ? at.plane : undefined;
      const land = this.land?.land;
      height = land ? (plane === undefined ? land.standAt(at.x, at.y) : land.heightAt(at.x, at.y, plane)) : (this.relief?.heightNear(at.x, at.y, plane) ?? 0);
      this.lifts.set(at, height);
    }
    return height;
  }

  /** Shows the whole map. */
  fit() {
    const map = this.map;
    if (!map) return;
    let [left, right, bottom, top] = [Infinity, -Infinity, Infinity, -Infinity];
    const add = (x: number, y: number) => {
      left = Math.min(left, x);
      right = Math.max(right, x);
      bottom = Math.min(bottom, y);
      top = Math.max(top, y);
    };
    for (const [place, p] of map.pieces) {
      if (map.beyond.has(place) && !this.shown.has("beyond")) continue;
      add(Math.min(p.topLeft, p.bottomLeft), p.bottom);
      add(Math.max(p.topRight, p.bottomRight), p.top);
    }
    for (const { x, y, width, height } of map.areas) {
      add(x - width / 2, y - height / 2);
      add(x + width / 2, y + height / 2);
    }
    for (const p of [...this.exits(), ...map.npcs.flatMap((npc) => [npc, ...npc.patrol]), ...map.groups.flatMap((g) => [g, ...g.foes, ...g.patrol]), ...map.notes]) add(p.x, p.y);
    if (left > right) [left, right, bottom, top] = [-1000, 1000, -1000, 1000];
    this.frame({ x: (left + right) / 2, y: (bottom + top) / 2, width: right - left, height: top - bottom });
    this.least = this.zoom / 3;
    this.whole = true;
  }

  /** Shows a part of the map as large as it fits. `x` and `y` are its middle. */
  frame({ x, y, width, height }: Point & { width: number; height: number }) {
    this.center = { x, y };
    const space = Math.min(48, this.width / 8);
    this.zoom = Math.min(
      Math.max(1, this.width - 2 * space) / Math.max(500, width),
      Math.max(1, this.height - 2 * space) / Math.max(500, height),
    );
    this.whole = false;
    this.aim();
    this.redraw();
  }

  /** Moves to a place, and closer if one could not make it out from here. */
  goTo(at: Point) {
    this.center = { x: at.x, y: at.y };
    this.zoom = Math.min(this.closest, Math.max(this.zoom, 0.12));
    this.whole = false;
    this.aim();
    this.redraw();
  }

  move(right: number, down: number) {
    if (this.isTilted && this.land) {
      const middle = [this.width / 2, this.height / 2] as const;
      const [x, y] = this.land.drawn(middle, [middle[0] + right, middle[1] + down]);
      this.center = { x, y };
    } else if (this.isTilted) {
      const { turn, tilt } = this.camera;
      // Seen from the side, the same way on the ground is shorter on the canvas
      const [east, north] = [-right / this.zoom, down / this.zoom / Math.sin(tilt)];
      this.center = {
        x: this.center.x + east * Math.cos(turn) + north * Math.sin(turn),
        y: this.center.y - east * Math.sin(turn) + north * Math.cos(turn),
      };
    } else {
      this.center = { x: this.center.x - right / this.zoom, y: this.center.y + down / this.zoom };
    }
    this.whole = false;
    this.aim();
    this.redraw();
  }

  /** Zooms, and the point of the map at `x`, `y` on the canvas stays where it is. */
  zoomBy(factor: number, x = this.width / 2, y = this.height / 2) {
    const zoom = Math.min(this.closest, Math.max(this.least, this.zoom * factor));
    if (this.isTilted && this.land) {
      const [east, north] = this.land.zoomed([x, y], zoom / this.zoom);
      [this.center, this.zoom] = [{ x: east, y: north }, zoom];
    } else {
      const before = this.toMap(x, y);
      this.zoom = zoom;
      this.aim();
      const after = this.toMap(x, y);
      this.center = { x: this.center.x + before.x - after.x, y: this.center.y + before.y - after.y };
    }
    this.whole = false;
    this.aim();
    this.redraw();
  }

  toMap(x: number, y: number): Point {
    if (this.isTilted && this.land) {
      const [east, north] = this.land.under(x, y);
      return { x: east, y: north };
    }
    if (this.isTilted) {
      let at: Point = this.center;
      let height = this.relief?.heightNear(at.x, at.y) ?? 0;
      // The height there leads to a better point, and that to a better height
      for (let i = 0; i < 12; i++) {
        const next = this.camera.toMap(x, y, height);
        if (!next) break;
        at = next;
        const found = this.relief?.heightAt(at.x, at.y);
        if (found === undefined || Math.abs(found - height) < 1) break;
        height = (height + found) / 2;
      }
      return at;
    }
    return { x: this.center.x + (x - this.width / 2) / this.zoom, y: this.center.y - (y - this.height / 2) / this.zoom };
  }

  /** The nearest mark under a point of the canvas. */
  placeAt(x: number, y: number): Place | undefined {
    let best: Place | undefined;
    let least = 14;
    for (const place of this.marks()) {
      const [px, py] = this.toScreen(place.at);
      const away = Math.hypot(px - x, py - y);
      if (away <= least) [best, least] = [place, away];
    }
    return best;
  }

  redraw() {
    if (this.waiting) return;
    this.waiting = true;
    requestAnimationFrame(() => {
      this.waiting = false;
      this.draw();
    });
  }

  private toScreen(at: Point): [number, number] {
    // What lies behind the eye is nowhere near the canvas
    if (this.isTilted) return (this.land?.camera ?? this.camera).toScreen([at.x, at.y, this.lift(at)]) ?? [-1e6, -1e6];
    return [(at.x - this.center.x) * this.zoom + this.width / 2, (this.center.y - at.y) * this.zoom + this.height / 2];
  }

  private resize() {
    const { width, height } = this.canvas.getBoundingClientRect();
    this.width = width;
    this.height = height;
    this.canvas.width = Math.round(width * devicePixelRatio);
    this.canvas.height = Math.round(height * devicePixelRatio);
    this.aim();
    if (this.whole && this.map) this.fit();
    else this.redraw();
  }

  private exits() {
    return (this.map?.exits ?? []).filter((exit) => !exit.beyond || this.shown.has("beyond"));
  }

  private groups(): Group[] {
    return (this.map?.groups ?? []).filter((g) => this.shown.has(foeLayerOf(g)) || this.ambushes(g).length > 0);
  }

  /** The signs of a group with foes that are not there from the beginning. */
  private ambushes({ foes }: Group): Ambush[] {
    return ambushLayers.filter((layer) => this.shown.has(layer) && foes.some((foe) => ambushOf(foe) === layer));
  }

  /** Where these signs are on the screen: beside each other, above the highest of the foes that they are for. */
  private ambushSpots(group: Group) {
    const layers = this.ambushes(group);
    if (layers.length === 0) return [];
    const half = this.size() < 6 ? 7 : 10;
    const [x, y] = this.toScreen(highest(group.foes.filter((foe) => layers.some((layer) => ambushOf(foe) === layer))));
    return layers.map((layer, i) => ({ layer, half, x: x + (i - (layers.length - 1) / 2) * 2.2 * half, y: y - this.size() - half - 2 }));
  }

  /** The marks of an NPC. Worked out once, because each frame asks for them. */
  private marksAt(npc: Npc) {
    let about = this.seen.get(npc);
    if (!about || about.of !== this.profession) {
      about = { marks: marksOf(npc, this.profession), of: this.profession };
      this.seen.set(npc, about);
    }
    return about.marks;
  }

  /** Those that are shown, for their kind or for a quest. */
  private npcs(): Npc[] {
    return this.map?.npcs.filter((npc) => this.shown.has(npc.kind) || this.signs(npc).length > 0) ?? [];
  }

  /** The signs above an NPC for the quests that are shown. */
  private signs(npc: Npc): { sign: string; color: string; ink: string }[] {
    const { layers, classes, isClassMain } = this.marksAt(npc);
    return layers.filter((layer) => this.shown.has(layer)).map((layer) => {
      // A quest of a class can be a main quest too, and then has its color
      const { color, ink } = QUESTS[layer === "questsClass" && isClassMain ? "questsMain" : layer];
      const { sign } = QUESTS[layer];
      const [only, ...others] = classes;
      return { sign: layer === "questsClass" && only && others.length === 0 ? LETTERS[only] ?? sign : sign, color, ink };
    });
  }

  /** Half the width of the mark of an NPC. From far away on a continent, the symbols would only cover each other. */
  private npcSize(npc: Npc) {
    const isFar = (this.map?.areas.length ?? 0) > 0 && this.zoom < CLOSE;
    return npc.kind === "others" || isFar ? Math.max(5.5, this.size()) : Math.max(9, this.size() * 1.1);
  }

  /** Half the width of the mark. Towns are larger, as on the map of the game. */
  private outpostSize({ kind }: Outpost) {
    return Math.max(kind === "town" ? 11 : 8, this.size() * (kind === "town" ? 1.4 : 1.15));
  }

  /** Where the signs of an NPC are: their middles and how far each reaches. */
  private signSpots(npc: Npc, count: number) {
    const reach = this.size() < 6 ? 5 : 7;
    const high = -this.npcSize(npc) - reach + 1;
    return { reach, high, all: Array.from({ length: count }, (_, i) => (i - (count - 1) / 2) * (2 * reach + 1)) };
  }

  private get isOverview() {
    return (this.map?.areas.length ?? 0) > 0 && this.zoom < OVERVIEW;
  }

  private marks(): Place[] {
    const map = this.map;
    if (!map) return [];
    const on = <T>(layer: Layer, all: T[]) => (this.shown.has(layer) ? all : []);
    const outposts = map.outposts.filter(({ kind }) => this.shown.has(OUTPOST_LAYERS[kind])).map((at) => ({ kind: "outpost", at }) as const);
    if (this.isOverview) return outposts;
    // The last ones are drawn on top
    return [
      ...on("notes", map.notes).map((at) => ({ kind: "note", at }) as const),
      ...this.groups().flatMap((g) => g.foes).map((at) => ({ kind: "foe", at }) as const),
      ...on("bosses", map.bosses).map((at) => ({ kind: "boss", at }) as const),
      ...on("animals", map.animals).map((at) => ({ kind: "animal", at }) as const),
      ...on("shrines", map.shrines.filter((shrine) => !shrine.beyond || this.shown.has("beyond"))).map((at) => ({ kind: "shrine", at }) as const),
      ...this.npcs().map((at) => ({ kind: "npc", at }) as const),
      ...on("doors", map.doors.filter((door) => !door.beyond || this.shown.has("beyond"))).map((at) => ({ kind: "door", at }) as const),
      ...on("exits", this.exits()).map((at) => ({ kind: "exit", at }) as const),
      ...outposts,
    ];
  }

  private draw() {
    const { pen, map, drawing, zoom } = this;
    const dots = devicePixelRatio;
    pen.setTransform(dots, 0, 0, dots, 0, 0);
    pen.lineJoin = pen.lineCap = "round";
    if (this.isTilted && map) {
      pen.clearRect(0, 0, this.width, this.height);
      if (this.land) this.land.draw({ crowds: [], paint: this.paint });
      else this.scene?.draw(this.camera, this.width, this.height, this.shown.has("beyond"));
      this.drawMarks(zoom);
      return;
    }
    pen.fillStyle = SOLID;
    pen.fillRect(0, 0, this.width, this.height);
    if (!map || !drawing) return;
    if (map.areas.length > 0) {
      this.pictures.draw(pen, map.areas, zoom, this.width, this.height, (at) => this.toScreen(at));
      this.drawMarks(zoom);
      return;
    }

    // The ground is drawn in units of the game, where y grows to the north
    pen.save();
    pen.translate(this.width / 2, this.height / 2);
    pen.scale(zoom, -zoom);
    pen.translate(-this.center.x, -this.center.y);
    pen.lineWidth = edgeWidth(zoom) / zoom;
    for (const [area, edge, look] of [
      ...(this.shown.has("beyond") ? [[drawing.beyond, drawing.beyondEdge, this.paint ? BEYOND_QUIET : BEYOND] as const] : []),
      [drawing.ground, drawing.groundEdge, GROUND],
      [drawing.upper, drawing.upperEdge, UPPER],
    ] as const) {
      pen.fillStyle = look.fill;
      pen.fill(area);
      pen.strokeStyle = look.edge;
      pen.stroke(edge);
    }
    if (this.paint) {
      const { area, picture, strength = 1 } = this.paint;
      pen.clip(drawing.walkable);
      pen.scale(1, -1);
      pen.globalAlpha = strength;
      pen.imageSmoothingQuality = "high";
      pen.drawImage(picture, area.west, -area.north, area.east - area.west, area.north - area.south);
    }
    pen.restore();
    this.drawMarks(zoom);
  }

  private drawMarks(zoom: number) {
    const { pen } = this;
    if (this.isOverview) this.dots();
    const together = this.isOverview ? [] : this.groups();
    // On a heatmap only what has to do with fights stands out. Where many people live, they would hide all of it, and colors would mix
    if (!this.paint) for (const group of together) this.outline(group);
    if (this.shown.has("patrols") && !this.isOverview) {
      if (!this.paint) for (const npc of this.npcs()) this.patrol(npc.patrol, `color-mix(in srgb, ${lookOf(npc.kind).color} 50%, white)`);
      for (const group of together) this.patrol(group.patrol, COLORS.foes);
    }
    const marks = this.marks();
    const [outposts, others] = [marks.filter(({ kind }) => kind === "outpost"), marks.filter(({ kind }) => kind !== "outpost")];
    const isFaint = ({ kind }: Place) => this.paint !== null && (kind === "npc" || kind === "animal" || kind === "note");
    pen.save();
    pen.globalAlpha = 0.25;
    for (const place of others.filter(isFaint)) this.mark(place);
    pen.restore();
    for (const place of others.filter((it) => !isFaint(it))) this.mark(place);
    for (const group of together) this.drawAmbushes(group);
    // There are few of them, and many foes around them
    for (const place of outposts) this.mark(place);
    if (this.chosen) this.ring(this.chosen);
    if (this.chosen?.kind === "foe" || this.chosen?.kind === "group") this.cameFrom(this.chosen);
    this.labels(marks.filter((it) => this.isSeen(it.at) && !isFaint(it)), together.filter((group) => this.isSeen(group)));
    this.drawn(zoom);
  }

  /** Where foes are, from far away. */
  private dots() {
    const { pen } = this;
    pen.fillStyle = COLORS.foes;
    for (const foe of this.groups().flatMap((group) => group.foes)) {
      const [x, y] = this.toScreen(foe);
      pen.fillRect(x - 0.75, y - 0.75, 1.5, 1.5);
    }
  }

  private isSeen(at: Point) {
    const [x, y] = this.toScreen(at);
    return x > -50 && y > -50 && x < this.width + 50 && y < this.height + 50;
  }

  private patrol(way: Point[], color: string) {
    if (way.length < 2) return;
    const { pen } = this;
    pen.save();
    pen.strokeStyle = color;
    pen.lineWidth = 2;
    pen.setLineDash([7, 5]);
    pen.beginPath();
    for (const at of way) pen.lineTo(...this.toScreen(at));
    pen.stroke();
    pen.restore();
  }

  /** Lines from where the player stood to the foes that only appeared then. */
  private cameFrom(place: Place & { kind: "foe" | "group" }) {
    const { pen } = this;
    pen.save();
    pen.strokeStyle = LIGHT;
    pen.lineWidth = 2;
    pen.setLineDash([2, 4]);
    for (const foe of place.kind === "foe" ? [place.at] : place.at.foes) {
      if (!foe.player) continue;
      const [x, y] = this.toScreen(foe.player);
      pen.beginPath();
      pen.moveTo(...this.toScreen(foe));
      pen.lineTo(x, y);
      pen.stroke();
      pen.fillStyle = INK;
      pen.fillRect(x - 5, y - 5, 10, 10);
      pen.strokeRect(x - 5, y - 5, 10, 10);
    }
    pen.restore();
  }

  private outline(group: Group) {
    const { pen } = this;
    const far = this.size() + 7;
    const rim = group.foes.flatMap((f) => {
      const [x, y] = this.toScreen(f);
      return Array.from({ length: 16 }, (_, i) => ({ x: x + Math.cos((i * Math.PI) / 8) * far, y: y + Math.sin((i * Math.PI) / 8) * far }));
    });
    pen.beginPath();
    for (const at of around(rim)) pen.lineTo(at.x, at.y);
    pen.closePath();
    pen.fillStyle = group.mission === null ? "rgba(255, 143, 121, 0.2)" : "rgba(255, 183, 0, 0.26)";
    pen.fill();
  }

  /** Half the width of a mark in pixels. Marks grow a little when one comes closer. */
  private size() {
    return Math.min(11, Math.max(3.5, 3 + this.zoom * 55));
  }

  private mark(place: Place) {
    const { pen } = this;
    const [x, y] = this.toScreen(place.at);
    const size = this.size();
    pen.save();
    pen.translate(x, y);
    pen.strokeStyle = "#fff";
    pen.lineWidth = 1.5;
    pen.beginPath();
    if (place.kind === "exit") {
      const half = Math.max(8, size);
      pen.strokeStyle = SOLID;
      pen.fillStyle = COLORS.exits;
      pen.roundRect(-half, -half, 2 * half, 2 * half, 2.5);
      pen.fill();
      pen.stroke();
      this.letters(String(place.at.number), half, INK);
    } else if (place.kind === "door") {
      const half = Math.max(9, size);
      pen.strokeStyle = SOLID;
      pen.fillStyle = COLORS.doors;
      pen.roundRect(-half * 0.7, -half, half * 1.4, 2 * half, [half * 0.7, half * 0.7, 0, 0]);
      pen.fill();
      pen.stroke();
      pen.fillStyle = INK;
      pen.beginPath();
      pen.arc(half * 0.3, half * 0.15, half * 0.16, 0, 2 * Math.PI);
      pen.fill();
    } else if (place.kind === "note") {
      const half = Math.max(6, size);
      pen.strokeStyle = SOLID;
      pen.fillStyle = COLORS.notes;
      pen.moveTo(0, -half);
      pen.lineTo(half, 0);
      pen.lineTo(0, half);
      pen.lineTo(-half, 0);
      pen.closePath();
      pen.fill();
      pen.stroke();
    } else if (place.kind === "boss") {
      const half = Math.max(4.5, size * 1.2);
      pen.strokeStyle = SOLID;
      pen.fillStyle = COLORS.bosses;
      pen.moveTo(0, -half);
      pen.lineTo(half, half * 0.8);
      pen.lineTo(-half, half * 0.8);
      pen.closePath();
      pen.fill();
      pen.stroke();
    } else if (place.kind === "shrine") {
      const half = Math.max(7, size * 1.1);
      pen.fillStyle = COLORS.shrines;
      pen.roundRect(-half, -half, 2 * half, 2 * half, half * 0.4);
      pen.fill();
      pen.stroke();
      // A cross
      pen.fillStyle = "#fff";
      pen.fillRect(-half * 0.18, -half * 0.62, half * 0.36, half * 1.24);
      pen.fillRect(-half * 0.62, -half * 0.18, half * 1.24, half * 0.36);
    } else if (place.kind === "outpost") {
      const half = this.outpostSize(place.at);
      pen.fillStyle = COLORS.outposts;
      if (place.at.kind === "mission") {
        this.missionRing(half);
        pen.arc(0, 0, half, 0, 2 * Math.PI);
      } else {
        for (const [x, y] of HEXAGON) pen.lineTo(half * 1.12 * x, half * 1.12 * y);
        pen.closePath();
      }
      pen.fill();
      pen.stroke();
      this.icon(OUTPOST_ICONS[place.at.kind], half);
    } else if (place.kind === "animal") {
      const half = Math.max(7, size * 1.1);
      pen.fillStyle = COLORS.animals;
      pen.arc(0, 0, half, 0, 2 * Math.PI);
      pen.fill();
      pen.stroke();
      // A paw
      pen.fillStyle = "#fff";
      for (const [x, y, wide, high] of [[0, 0.3, 0.38, 0.3], [-0.52, -0.08, 0.15, 0.2], [-0.19, -0.42, 0.15, 0.2], [0.19, -0.42, 0.15, 0.2], [0.52, -0.08, 0.15, 0.2]] as const) {
        pen.beginPath();
        pen.ellipse(x * half, y * half, wide * half, high * half, 0, 0, 2 * Math.PI);
        pen.fill();
      }
    } else if (place.kind === "npc" || place.kind === "foe") {
      const { looks, profession } = place.at;
      const kind = place.kind === "npc" ? place.at.kind : undefined;
      const icon = kind && lookOf(kind).icon;
      const half = place.kind === "npc" ? this.npcSize(place.at) : place.at.boss ? size * 1.4 : size;
      const isAmbush = place.kind === "foe" && ambushOf(place.at) !== null;
      pen.fillStyle = kind ? lookOf(kind).color : isAmbush ? COLORS.ambush : COLORS.foes;
      if (!kind) pen.strokeStyle = SOLID;
      if (place.kind === "foe" && place.at.group.mission !== null) this.missionRing(half);
      // Seen from closer, a tip shows where it looks
      if (half > 6) {
        // 3D turns the map, and with it where everybody looks
        const turned = (looks * Math.PI) / 180 + (this.isTilted ? this.camera.turn : 0);
        const corner = (by: number, far: number) => [Math.cos(turned + by) * half * far, -Math.sin(turned + by) * half * far] as const;
        pen.moveTo(...corner(0.6, 1));
        pen.lineTo(...corner(0, 1.65));
        pen.lineTo(...corner(-0.6, 1));
        pen.fill();
        pen.beginPath();
      }
      pen.arc(0, 0, half, 0, 2 * Math.PI);
      pen.fill();
      pen.stroke();
      // Hollow: it is not there from the beginning
      if (isAmbush) {
        pen.fillStyle = SOLID;
        pen.beginPath();
        pen.arc(0, 0, half * 0.5, 0, 2 * Math.PI);
        pen.fill();
      } else if (icon) {
        if (half >= 8) this.icon(icon, half);
      } else if (half >= 8 && profession) this.letters(LETTERS[profession] ?? "", half, place.kind === "foe" ? INK : "#fff");
      if (place.kind === "npc") this.drawSigns(place.at);
    }
    pen.restore();
  }

  /** Around the mark of a foe in a mission, and of a mission itself. The edge of the mark is between them. */
  private missionRing(half: number) {
    const { pen } = this;
    pen.save();
    pen.fillStyle = COLORS.missions;
    pen.strokeStyle = SOLID;
    pen.lineWidth = 1;
    pen.beginPath();
    pen.arc(0, 0, half + 3.5, 0, 2 * Math.PI);
    pen.fill();
    pen.stroke();
    pen.restore();
    pen.beginPath();
  }

  private drawAmbushes(group: Group) {
    const { pen } = this;
    for (const { layer, half, x, y } of this.ambushSpots(group)) {
      pen.save();
      pen.translate(x, y);
      pen.lineJoin = "round";
      pen.beginPath();
      pen.moveTo(0, -half);
      pen.lineTo(half, half * 0.8);
      pen.lineTo(-half, half * 0.8);
      pen.closePath();
      pen.strokeStyle = SOLID;
      pen.lineWidth = 4;
      pen.stroke();
      pen.fillStyle = pen.strokeStyle = COLORS.ambush;
      pen.lineWidth = 1.5;
      pen.fill();
      pen.stroke();
      pen.translate(0, half * 0.2);
      this.letters(AMBUSHES[layer].sign, half, INK);
      pen.restore();
    }
  }

  private icon(drawn: string, half: number) {
    const { pen } = this;
    let path = this.icons.get(drawn);
    if (!path) this.icons.set(drawn, path = new Path2D(drawn));
    pen.save();
    const scale = (half * 1.3) / 24;
    pen.scale(scale, scale);
    pen.translate(-12, -12);
    pen.fillStyle = "#fff";
    pen.fill(path, "evenodd");
    pen.restore();
  }

  private drawSigns(npc: Npc) {
    const { pen } = this;
    const signs = this.signs(npc);
    const { reach, high, all } = this.signSpots(npc, signs.length);
    signs.forEach(({ sign, color, ink }, i) => {
      pen.save();
      pen.translate(all[i]!, high);
      pen.beginPath();
      pen.arc(0, 0, reach, 0, 2 * Math.PI);
      pen.fillStyle = color;
      pen.strokeStyle = SOLID;
      pen.lineWidth = 1.2;
      pen.fill();
      pen.stroke();
      this.letters(sign, reach * (sign.length > 1 ? 0.86 : 1.15), ink);
      pen.restore();
    });
  }

  private letters(what: string, half: number, color: string) {
    const { pen } = this;
    pen.fillStyle = color;
    pen.font = `600 ${half * 1.3}px ${FONT}`;
    pen.textAlign = "center";
    pen.textBaseline = "alphabetic";
    pen.fillText(what, 0, half * 0.45);
  }

  private ring(place: Place) {
    const { pen } = this;
    const at = place.at;
    const [x, y] = this.toScreen(at);
    pen.save();
    for (const [color, width] of [[SOLID, 6], [LIGHT, 2.5]] as const) {
      pen.strokeStyle = color;
      pen.lineWidth = width;
      pen.beginPath();
      if (place.kind === "group") {
        const far = Math.max(0, ...place.at.foes.map((f) => Math.hypot(f.x - at.x, f.y - at.y))) * this.zoom;
        pen.arc(x, y, far + this.size() + 12, 0, 2 * Math.PI);
      } else if (place.kind === "area") {
        const [wide, high] = [place.at.width * this.zoom, place.at.height * this.zoom];
        pen.rect(x - wide / 2, y - high / 2, wide, high);
      } else if (place.kind === "point") {
        pen.moveTo(x - 9, y);
        pen.lineTo(x + 9, y);
        pen.moveTo(x, y - 9);
        pen.lineTo(x, y + 9);
      } else {
        pen.arc(x, y, Math.max(8, this.size()) + 7, 0, 2 * Math.PI);
      }
      pen.stroke();
    }
    pen.restore();
  }

  /** Names, as many as fit without covering each other or seeming to belong to another mark. The first ones matter most. */
  private labels(marks: Place[], together: Group[]) {
    const signed = marks.flatMap((place) => (place.kind === "npc" ? [place.at] : []));
    const triangles = together.flatMap((group) => this.ambushSpots(group));
    if (!this.shown.has("names")) [marks, together] = [[], []];
    const { pen } = this;
    const gap = Math.max(8, this.size()) + 5;
    const near = this.zoom > 0.2;
    // `of` is all that the name stands for. A foe belongs to its group, so their names do not keep each other away
    const wanted: { text: string; at: Point; gap: number; of: Point[]; owner: Point }[] = [];
    const add = (text: string, at: Point) => wanted.push({ text, at, gap, of: [at], owner: at });
    const areas = this.map?.areas ?? [];
    // On a whole continent the names of the maps matter, and those of the marks only from closer
    const settled = marks.flatMap((place) => (place.kind === "outpost" ? [place.at] : []));
    if (areas.length > 0 && this.zoom < CLOSE) [marks, together] = [[], []];
    for (const kind of ["town", "mission", "outpost"]) for (const at of settled) if (at.kind === kind) add(at.name, at);
    for (const place of marks) if (place.kind === "exit") add(exitName(place.at), place.at);
    for (const place of marks) if (place.kind === "door") add("Door", place.at);
    for (const group of together) {
      const of = group.foes.length > 0 ? group.foes : [group];
      wanted.push({ text: groupName(group), at: highest(of), gap: gap + 6, of, owner: group });
    }
    for (const place of marks) if (place.kind === "boss") add(place.at.name, place.at);
    for (const place of marks) if (place.kind === "shrine") add("Shrine", place.at);
    for (const place of marks) if (place.kind === "animal" && place.at.name) add(place.at.name, place.at);
    for (const place of marks) if (place.kind === "npc" && place.at.name) add(place.at.name, place.at);
    if (near) for (const place of marks) if (place.kind === "note") add(place.at.what, place.at);
    if (near) for (const { at } of marks.filter((m) => m.kind === "foe")) wanted.push({ text: at.name, at, gap, of: [at], owner: at.group });

    pen.save();
    pen.font = `500 13px ${FONT}`;
    pen.textBaseline = "middle";
    const height = 20;
    const marked = wanted.map(({ of, owner }) => ({ owner, of: of.map((at) => this.toScreen(at)) }));
    const taken = signed.flatMap((npc): [number, number, number, number][] => {
      const { reach, high, all } = this.signSpots(npc, this.signs(npc).length);
      const [x, y] = this.toScreen(npc);
      const [first, last] = [all[0], all.at(-1)];
      return first === undefined || last === undefined ? [] : [[x + first - reach, y + high - reach, x + last + reach, y + high + reach]];
    });
    for (const { half, x, y } of triangles) taken.push([x - half, y - half, x + half, y + half]);
    const write = ({ text, at, gap, owner }: (typeof wanted)[number]) => {
      const [x, y] = this.toScreen(at);
      const width = pen.measureText(text).width + 10;
      const away = (left: number, top: number, [px, py]: [number, number]) =>
        Math.hypot(Math.max(left - px, 0, px - left - width), Math.max(top - py, 0, py - top - height));
      const spots: [number, number][] = [
        [x + gap, y - height / 2],
        [x - gap - width, y - height / 2],
        [x - width / 2, y - gap - height],
        [x - width / 2, y + gap],
        [x + gap * 0.7, y - gap * 0.7 - height],
        [x - gap * 0.7 - width, y - gap * 0.7 - height],
        [x + gap * 0.7, y + gap * 0.7],
        [x - gap * 0.7 - width, y + gap * 0.7],
      ];
      const free = spots.find(([left, top]) =>
        left >= 4 && top >= 4 && left + width <= this.width - 4 && top + height <= this.height - 4 &&
        taken.every(([l, t, r, b]) => left >= r || left + width <= l || top >= b || top + height <= t) &&
        marked.every((other) => other.owner === owner || other.of.every((mark) => away(left, top, mark) > away(left, top, [x, y]))));
      if (!free) return;
      const [left, top] = free;
      taken.push([left, top, left + width, top + height]);
      pen.strokeStyle = "rgba(21, 18, 28, 0.85)";
      pen.lineWidth = 4;
      pen.strokeText(text, left + 5, top + height / 2 + 0.5);
      pen.fillStyle = LIGHT;
      pen.fillText(text, left + 5, top + height / 2 + 0.5);
    };
    // Those of a continent in their order: its towns, the maps and all others
    const towns = new Set<Point>(areas.length > 0 ? settled.filter(({ kind }) => kind === "town") : []);
    for (const one of wanted) if (towns.has(one.owner)) write(one);
    if (areas.length > 0) {
      for (const outpost of settled) {
        const [x, y] = this.toScreen(outpost);
        const half = this.outpostSize(outpost);
        taken.push([x - half, y - half, x + half, y + half]);
      }
    }
    pen.textAlign = "center";
    pen.lineWidth = 4;
    pen.strokeStyle = "rgba(21, 18, 28, 0.85)";
    // Where there is nothing but a town, its own name is enough
    const named = new Set(settled.map(({ map }) => map));
    for (const area of areas.filter(({ maps }) => !maps.every(({ id }) => named.has(id)))) {
      const [x, middle] = this.toScreen(area);
      const text = areaName(area);
      const half = pen.measureText(text).width / 2 + 3;
      const y = [middle, middle - 18, middle + 18].find((y) => taken.every(([l, t, r, b]) => x - half >= r || x + half <= l || y - 9 >= b || y + 9 <= t));
      if (y === undefined) continue;
      taken.push([x - half, y - 9, x + half, y + 9]);
      pen.strokeText(text, x, y);
      pen.fillStyle = "#fff";
      pen.fillText(text, x, y);
    }
    pen.textAlign = "left";
    for (const one of wanted) if (!towns.has(one.owner)) write(one);
    pen.restore();
  }
}

const highest = (all: Point[]) => all.reduce((a, b) => (b.y > a.y ? b : a));

/** The ground on which one can walk and that one can get to, for an SVG. */
const pathOf = ({ pieces, beyond }: GameMap) =>
  [...pieces]
    .filter(([place, p]) => p.plane === 0 && !beyond.has(place))
    .map(([, p]) => `M${p.topLeft} ${p.top}L${p.topRight} ${p.top} ${p.bottomRight} ${p.bottom} ${p.bottomLeft} ${p.bottom}Z`)
    .join("");

function prepare(map: GameMap): Drawing {
  const drawing = {
    ground: new Path2D(), upper: new Path2D(), beyond: new Path2D(),
    groundEdge: new Path2D(), upperEdge: new Path2D(), beyondEdge: new Path2D(),
    walkable: new Path2D(),
  };
  for (const [place, p] of map.pieces) {
    const path = map.beyond.has(place) ? drawing.beyond : p.plane === 0 ? drawing.ground : drawing.upper;
    path.moveTo(p.topLeft, p.top);
    path.lineTo(p.topRight, p.top);
    path.lineTo(p.bottomRight, p.bottom);
    path.lineTo(p.bottomLeft, p.bottom);
    path.closePath();
  }
  drawing.walkable.addPath(drawing.ground);
  drawing.walkable.addPath(drawing.upper);
  const add = (path: Path2D, line: Line) => {
    path.moveTo(line.x1, line.y1);
    path.lineTo(line.x2, line.y2);
  };
  const part = (isBeyond: boolean) => new Map([...map.pieces].filter(([place]) => map.beyond.has(place) === isBeyond));
  for (const line of walls(part(false), map.links)) add(line.plane === 0 ? drawing.groundEdge : drawing.upperEdge, line);
  for (const line of walls(part(true), map.links)) add(drawing.beyondEdge, line);
  return drawing;
}

/** The outermost of the points, in order around them. */
function around(points: Point[]): Point[] {
  const sorted = [...points].sort((a, b) => a.x - b.x || a.y - b.y);
  const half = (all: Point[]) => {
    const found: Point[] = [];
    for (const p of all) {
      while (found.length > 1) {
        const [a, b] = found.slice(-2) as [Point, Point];
        if ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) > 0) break;
        found.pop();
      }
      found.push(p);
    }
    return found;
  };
  return [...half(sorted), ...half(sorted.reverse())];
}

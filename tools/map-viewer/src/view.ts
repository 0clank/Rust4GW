// Draws one map on the canvas and answers what lies under the mouse.

import { walls, type Line } from "./ground";
import type { Foe, GameMap, Point } from "./world";

export type Layer = "exits" | "npcs" | "foesHard" | "foesNormal" | "patrols" | "runs" | "notes";

export const COLORS = {
  exits: "#d99a00",
  npcs: "#00796b",
  foes: "#c22f3d",
  runs: "#3d63c9",
  notes: "#7b3fa0",
};

const SOLID = "#4d5f68";
const GROUND = "#f4f6f4";
const UPPER = "#cddde3";
const EDGE = "#26343b";

/** What can be pointed at or chosen. `at` is where it stands on the map. */
export type Place =
  | { kind: "exit"; at: GameMap["exits"][number] }
  | { kind: "npc"; at: GameMap["npcs"][number] }
  | { kind: "foe"; at: Foe }
  | { kind: "note"; at: GameMap["notes"][number] }
  | { kind: "group"; at: Point; foes: Foe[] }
  | { kind: "point"; at: Point };

/** As the game writes them, such as W/Mo. */
const PROFESSIONS: Record<string, string> = {
  warrior: "W", ranger: "R", monk: "Mo", necromancer: "N", mesmer: "Me",
  elementalist: "E", assassin: "A", ritualist: "Rt", paragon: "P", dervish: "D",
};

/** Foes that stand together. The same number in the other mode is another group. */
export function groups(foes: Foe[]): Extract<Place, { kind: "group" }>[] {
  return [...Map.groupBy(foes, (f) => `${f.hard} ${f.group}`).values()].map((of) => ({
    kind: "group",
    foes: of,
    at: { x: mean(of.map((f) => f.x)), y: mean(of.map((f) => f.y)) },
  }));
}

const mean = (values: number[]) => values.reduce((a, b) => a + b, 0) / values.length;

export const kinds = (foes: Foe[]) => [...new Set(foes.map((f) => f.name))].sort().join(", ");

/** The group in a few words: what all names begin with, such as Am Fah, or else all of them. */
export function groupName(foes: Foe[]): string {
  const [first = [], ...others] = [...new Set(foes.map((f) => f.name))].map((name) => name.split(" "));
  const differs = first.findIndex((word, i) => others.some((name) => name[i] !== word));
  const same = differs < 0 ? first : first.slice(0, differs);
  return `Group ${foes[0]?.group}: ${same.length > 0 ? same.join(" ") : kinds(foes)}`;
}

interface Drawing {
  ground: Path2D;
  upper: Path2D;
  groundEdge: Path2D;
  upperEdge: Path2D;
}

export class View {
  readonly shown = new Set<Layer>(["exits", "npcs", "foesHard", "foesNormal", "patrols", "notes"]);
  chosen: Place | undefined;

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
  /** Whether the whole map is in view, and should stay so when the window changes its size */
  private whole = true;

  constructor(private readonly canvas: HTMLCanvasElement, private readonly drawn: (unit: number) => void) {
    const pen = canvas.getContext("2d");
    if (!pen) throw new Error("This browser cannot draw on a canvas.");
    this.pen = pen;
    new ResizeObserver(() => this.resize()).observe(canvas);
    this.resize();
  }

  show(map: GameMap) {
    this.map = map;
    this.chosen = undefined;
    this.drawing = prepare(map);
    this.fit();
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
    for (const p of map.pieces.values()) {
      add(Math.min(p.topLeft, p.bottomLeft), p.bottom);
      add(Math.max(p.topRight, p.bottomRight), p.top);
    }
    for (const p of [...map.exits, ...map.npcs, ...map.foes, ...map.notes, ...map.runs.flat()]) add(p.x, p.y);
    if (left > right) [left, right, bottom, top] = [-1000, 1000, -1000, 1000];
    this.center = { x: (left + right) / 2, y: (bottom + top) / 2 };
    const space = Math.min(48, this.width / 8);
    this.zoom = Math.min(
      Math.max(1, this.width - 2 * space) / Math.max(500, right - left),
      Math.max(1, this.height - 2 * space) / Math.max(500, top - bottom),
    );
    this.least = this.zoom / 3;
    this.whole = true;
    this.redraw();
  }

  /** Moves to a place, and closer if one could not make it out from here. */
  goTo(at: Point) {
    this.center = { x: at.x, y: at.y };
    this.zoom = Math.max(this.zoom, 0.12);
    this.whole = false;
    this.redraw();
  }

  move(right: number, down: number) {
    this.center = { x: this.center.x - right / this.zoom, y: this.center.y + down / this.zoom };
    this.whole = false;
    this.redraw();
  }

  /** Zooms, and the point of the map at `x`, `y` on the canvas stays where it is. */
  zoomBy(factor: number, x = this.width / 2, y = this.height / 2) {
    const before = this.toMap(x, y);
    this.zoom = Math.min(2, Math.max(this.least, this.zoom * factor));
    const after = this.toMap(x, y);
    this.center = { x: this.center.x + before.x - after.x, y: this.center.y + before.y - after.y };
    this.whole = false;
    this.redraw();
  }

  toMap(x: number, y: number): Point {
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
    return [(at.x - this.center.x) * this.zoom + this.width / 2, (this.center.y - at.y) * this.zoom + this.height / 2];
  }

  private resize() {
    const { width, height } = this.canvas.getBoundingClientRect();
    this.width = width;
    this.height = height;
    this.canvas.width = Math.round(width * devicePixelRatio);
    this.canvas.height = Math.round(height * devicePixelRatio);
    if (this.whole && this.map) this.fit();
    else this.redraw();
  }

  private foes(): Foe[] {
    return (this.map?.foes ?? []).filter((f) => this.shown.has(f.hard ? "foesHard" : "foesNormal"));
  }

  private marks(): Place[] {
    const map = this.map;
    if (!map) return [];
    const on = <T>(layer: Layer, all: T[]) => (this.shown.has(layer) ? all : []);
    // The last ones are drawn on top
    return [
      ...on("notes", map.notes).map((at) => ({ kind: "note", at }) as const),
      ...this.foes().map((at) => ({ kind: "foe", at }) as const),
      ...on("npcs", map.npcs).map((at) => ({ kind: "npc", at }) as const),
      ...on("exits", map.exits).map((at) => ({ kind: "exit", at }) as const),
    ];
  }

  private draw() {
    const { pen, map, drawing, zoom } = this;
    const dots = devicePixelRatio;
    pen.setTransform(dots, 0, 0, dots, 0, 0);
    pen.lineJoin = pen.lineCap = "round";
    pen.fillStyle = SOLID;
    pen.fillRect(0, 0, this.width, this.height);
    if (!map || !drawing) return;

    // The ground is drawn in units of the game, where y grows to the north
    pen.save();
    pen.translate(this.width / 2, this.height / 2);
    pen.scale(zoom, -zoom);
    pen.translate(-this.center.x, -this.center.y);
    pen.strokeStyle = EDGE;
    pen.lineWidth = Math.min(1.5, Math.max(0.6, zoom * 14)) / zoom;
    for (const [area, edge, color] of [
      [drawing.ground, drawing.groundEdge, GROUND],
      [drawing.upper, drawing.upperEdge, UPPER],
    ] as const) {
      pen.fillStyle = color;
      pen.fill(area);
      pen.stroke(edge);
    }
    pen.restore();

    if (this.shown.has("runs")) this.ways(map.runs, COLORS.runs, 1.5, 0.55);
    const together = groups(this.foes());
    for (const group of together) this.outline(group);
    if (this.shown.has("patrols")) this.ways(this.foes().map((f) => [f, ...f.way]), COLORS.foes, 1.25, 0.7);
    const marks = this.marks();
    for (const place of marks) this.mark(place);
    if (this.chosen) this.ring(this.chosen);
    this.labels(marks, together);
    this.drawn(zoom);
  }

  private ways(ways: Point[][], color: string, width: number, strength: number) {
    const { pen } = this;
    pen.save();
    pen.strokeStyle = color;
    pen.lineWidth = width;
    pen.globalAlpha = strength;
    for (const way of ways) {
      if (way.length < 2) continue;
      pen.beginPath();
      for (const at of way) pen.lineTo(...this.toScreen(at));
      pen.stroke();
    }
    pen.restore();
  }

  private outline(group: { foes: Foe[] }) {
    const { pen } = this;
    const far = this.size() + 7;
    const rim = group.foes.flatMap((f) => {
      const [x, y] = this.toScreen(f);
      return Array.from({ length: 16 }, (_, i) => ({ x: x + Math.cos((i * Math.PI) / 8) * far, y: y + Math.sin((i * Math.PI) / 8) * far }));
    });
    pen.beginPath();
    for (const at of around(rim)) pen.lineTo(at.x, at.y);
    pen.closePath();
    pen.fillStyle = "rgba(194, 47, 61, 0.24)";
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
      pen.fillStyle = COLORS.exits;
      pen.rect(-half, -half, 2 * half, 2 * half);
      pen.fill();
      pen.stroke();
      this.letters(String(place.at.number), half, "#1d1600");
    } else if (place.kind === "note") {
      const half = Math.max(6, size);
      pen.fillStyle = COLORS.notes;
      pen.moveTo(0, -half);
      pen.lineTo(half, 0);
      pen.lineTo(0, half);
      pen.lineTo(-half, 0);
      pen.closePath();
      pen.fill();
      pen.stroke();
    } else if (place.kind === "npc" || place.kind === "foe") {
      const { looks, profession } = place.at;
      const half = place.kind === "npc" ? Math.max(5.5, size) : place.at.boss ? size * 1.4 : size;
      pen.fillStyle = place.kind === "npc" ? COLORS.npcs : COLORS.foes;
      // Seen from closer, a tip shows where it looks
      if (half > 6) {
        const turned = (looks * Math.PI) / 180;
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
      if (half >= 8 && profession) this.letters(PROFESSIONS[profession] ?? "", half, "#fff");
    }
    pen.restore();
  }

  private letters(what: string, half: number, color: string) {
    const { pen } = this;
    pen.fillStyle = color;
    pen.font = `700 ${half * 1.25}px "Zen Kaku Gothic New", sans-serif`;
    pen.textAlign = "center";
    pen.textBaseline = "alphabetic";
    pen.fillText(what, 0, half * 0.45);
  }

  private ring(place: Place) {
    const { pen } = this;
    const at = place.at;
    const [x, y] = this.toScreen(at);
    pen.save();
    for (const [color, width] of [["#fff", 6], [EDGE, 2.5]] as const) {
      pen.strokeStyle = color;
      pen.lineWidth = width;
      pen.beginPath();
      if (place.kind === "group") {
        const far = Math.max(...place.foes.map((f) => Math.hypot(f.x - at.x, f.y - at.y))) * this.zoom;
        pen.arc(x, y, far + this.size() + 12, 0, 2 * Math.PI);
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

  /** Names, as many as fit without covering each other. The first ones matter most. */
  private labels(marks: Place[], together: Extract<Place, { kind: "group" }>[]) {
    const { pen } = this;
    const gap = Math.max(8, this.size()) + 5;
    const near = this.zoom > 0.2;
    const wanted: { text: string; at: Point; gap: number }[] = [];
    for (const place of marks) if (place.kind === "exit") wanted.push({ text: `Exit ${place.at.number}`, at: place.at, gap });
    for (const group of together) wanted.push({ text: groupName(group.foes), at: highest(group.foes), gap: gap + 6 });
    for (const place of marks) if (place.kind === "npc" && place.at.name) wanted.push({ text: place.at.name, at: place.at, gap });
    if (near) for (const place of marks) if (place.kind === "note") wanted.push({ text: place.at.what, at: place.at, gap });
    if (near) for (const place of marks) if (place.kind === "foe") wanted.push({ text: place.at.name, at: place.at, gap });

    pen.save();
    pen.font = '500 13px "Zen Kaku Gothic New", sans-serif';
    pen.textBaseline = "middle";
    const taken: [number, number, number, number][] = [];
    for (const { text, at, gap } of wanted) {
      const [x, y] = this.toScreen(at);
      const width = pen.measureText(text).width + 10;
      const free = [
        [x + gap, y - 10],
        [x - gap - width, y - 10],
        [x - width / 2, y - gap - 20],
        [x - width / 2, y + gap],
      ].find(([left, top]) =>
        left! >= 4 && top! >= 4 && left! + width <= this.width - 4 && top! + 20 <= this.height - 4 &&
        taken.every(([l, t, r, b]) => left! >= r || left! + width <= l || top! >= b || top! + 20 <= t));
      if (!free) continue;
      const [left, top] = free as [number, number];
      taken.push([left, top, left + width, top + 20]);
      pen.fillStyle = "rgba(255, 255, 255, 0.92)";
      pen.beginPath();
      pen.roundRect(left, top, width, 20, 3);
      pen.fill();
      pen.fillStyle = EDGE;
      pen.fillText(text, left + 5, top + 10.5);
    }
    pen.restore();
  }
}

const highest = (all: Point[]) => all.reduce((a, b) => (b.y > a.y ? b : a));

function prepare(map: GameMap): Drawing {
  const drawing = { ground: new Path2D(), upper: new Path2D(), groundEdge: new Path2D(), upperEdge: new Path2D() };
  for (const p of map.pieces.values()) {
    const path = p.plane === 0 ? drawing.ground : drawing.upper;
    path.moveTo(p.topLeft, p.top);
    path.lineTo(p.topRight, p.top);
    path.lineTo(p.bottomRight, p.bottom);
    path.lineTo(p.bottomLeft, p.bottom);
    path.closePath();
  }
  const add = (line: Line) => {
    const path = line.plane === 0 ? drawing.groundEdge : drawing.upperEdge;
    path.moveTo(line.x1, line.y1);
    path.lineTo(line.x2, line.y2);
  };
  walls(map.pieces, map.links).forEach(add);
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

// Names, bars of health and numbers over the stage, on a canvas of its own above the one in 3D.

import type { Camera } from "../map-viewer/camera";
import { lastBefore } from "./cast";
import { SIDES } from "./looks";
import type { Picture, Rising, Shown } from "./picture";

/** Milliseconds that a number goes up. */
const RISES = 1_100;
/** More than so many names at once nobody can read. */
const MOST_NAMES = 26;
/** Whoever was hit or healed so lately shows its health. */
const LATELY = 4_000;
const FONT = '"IBM Plex Sans", "Segoe UI", system-ui, sans-serif';
const COLORS: Record<Rising["is"], string> = { hurt: "#ffd9c9", critical: "#ffe06a", healed: "#8dffb0" };

export interface Shows {
  names: boolean;
  numbers: boolean;
  /** Whose name is always there. */
  followed: number | null;
}

export class Overlay {
  private readonly pen: CanvasRenderingContext2D;
  private readonly hits = new Map<number, [number][]>();

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly numbers: readonly Rising[],
  ) {
    const pen = canvas.getContext("2d");
    if (!pen) throw new Error("This browser cannot draw.");
    this.pen = pen;
    for (const { t, target } of numbers) {
      const own = this.hits.get(target);
      if (own) own.push([t]);
      else this.hits.set(target, [[t]]);
    }
  }

  draw(camera: Camera, width: number, height: number, sharp: number, picture: Picture, shows: Shows, skillAt: (it: Shown) => string | null) {
    const { canvas, pen } = this;
    const [w, h] = [Math.round(width * sharp), Math.round(height * sharp)];
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    pen.setTransform(sharp, 0, 0, sharp, 0, 0);
    pen.clearRect(0, 0, width, height);
    pen.textAlign = "center";
    pen.lineJoin = "round";
    if (shows.names) this.drawNames(camera, width, height, picture, shows, skillAt);
    if (shows.numbers) this.drawNumbers(camera, width, height, picture);
  }

  private drawNames(camera: Camera, width: number, height: number, { shown, now }: Picture, { followed }: Shows, skillAt: (it: Shown) => string | null) {
    const { pen } = this;
    const taken: [left: number, top: number, right: number, bottom: number][] = [];
    const wanted = shown
      .map((it) => ({ it, rank: this.rank(it, now, followed) }))
      .filter(({ rank }) => rank > 0)
      .sort((a, b) => b.rank - a.rank)
      .slice(0, MOST_NAMES * 2);
    let count = 0;
    for (const { it, rank } of wanted) {
      const { actor, at, health } = it;
      const point = camera.toScreen([at[0], at[1], at[2] + it.height]);
      if (!point) continue;
      const [x, y] = point;
      if (x < -40 || x > width + 40 || y < 0 || y > height + 20) continue;
      const isBig = actor.isBoss || actor.id === followed;
      const name = rank >= 2 ? actor.name : null;
      const size = isBig ? 14 : 11.5;
      pen.font = `${isBig ? 600 : 500} ${size}px ${FONT}`;
      const wide = Math.max(isBig ? 84 : 40, name ? pen.measureText(name).width : 0);
      const [bar, thick] = [isBig ? 84 : 40, isBig ? 5 : 3.5];
      const box: (typeof taken)[number] = [x - wide / 2 - 2, y - (name ? size + 8 : 5), x + wide / 2 + 2, y + thick + 2];
      if (!isBig && taken.some((other) => box[0] < other[2] && box[2] > other[0] && box[1] < other[3] && box[3] > other[1])) continue;
      taken.push(box);
      if (++count > MOST_NAMES) break;
      pen.globalAlpha = 1;
      pen.fillStyle = "rgb(12 9 18 / 75%)";
      pen.fillRect(x - bar / 2 - 1, y - 1, bar + 2, thick + 2);
      pen.fillStyle = SIDES[actor.side];
      pen.fillRect(x - bar / 2, y, (bar * Math.max(0, Math.min(100, health))) / 100, thick);
      if (name) this.write(name, x, y - 5, actor.side === "people" ? "#ddd6ea" : lighter(actor.side));
      const skill = isBig || actor.side === "party" ? skillAt(it) : null;
      if (skill) {
        pen.font = `400 11px ${FONT}`;
        this.write(skill, x, y + thick + 13, "#f4e6b4");
      }
    }
  }

  /** Nothing for those who show no bar, and 2 or more for those with a name. */
  private rank({ actor, isDead }: Shown, now: number, followed: number | null): number {
    if (actor.id === followed) return 9;
    if (isDead) return 0;
    if (actor.isBoss) return 8;
    if (actor.side === "party") return 5;
    const hits = this.hits.get(actor.id);
    const last = hits?.[lastBefore(hits, now)]?.[0] ?? -Infinity;
    const isBusy = now - last < LATELY;
    if (actor.side === "people" || actor.shape === "spirit" || actor.shape === "minion") return isBusy ? 1 : 0;
    // Allies that the mission needs, such as Master Togo
    if (actor.side === "ally") return actor.name ? (isBusy ? 4 : 2.5) : isBusy ? 1 : 0;
    return isBusy ? (actor.isAwake(now) ? 3 : 1) : 0;
  }

  private drawNumbers(camera: Camera, width: number, height: number, { shown, now }: Picture) {
    const { pen, numbers } = this;
    const at = new Map(shown.map((it) => [it.actor.id, it]));
    let [low, high] = [0, numbers.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (numbers[middle]!.t < now - RISES) low = middle + 1;
      else high = middle;
    }
    const stacked = new Map<number, number>();
    for (let i = low; i < numbers.length && numbers[i]!.t <= now; i++) {
      const { t, target, text, is } = numbers[i]!;
      const own = at.get(target);
      if (!own) continue;
      const place = camera.toScreen([own.at[0], own.at[1], own.at[2] + own.height * 0.8]);
      if (!place || place[0] < 0 || place[0] > width || place[1] < 0 || place[1] > height) continue;
      const part = (now - t) / RISES;
      const beside = stacked.get(target) ?? 0;
      stacked.set(target, beside + 1);
      const side = (is === "healed" ? -1 : 1) * (26 + (beside % 2) * 20);
      const size = is === "critical" ? 19 : own.actor.side === "party" || is === "healed" ? 13 : 14.5;
      pen.globalAlpha = part < 0.6 ? 1 : 1 - (part - 0.6) / 0.4;
      pen.font = `600 ${size * (part < 0.12 ? 1.35 - (part / 0.12) * 0.35 : 1)}px ${FONT}`;
      const color = is === "hurt" && own.actor.side === "party" ? "#ff8f79" : COLORS[is];
      this.write(text, place[0] + side, place[1] - 14 - part * 46 - (beside % 4) * 8, color);
    }
    pen.globalAlpha = 1;
  }

  private write(text: string, x: number, y: number, color: string) {
    const { pen } = this;
    pen.lineWidth = 3;
    pen.strokeStyle = "rgb(12 9 18 / 80%)";
    pen.strokeText(text, x, y);
    pen.fillStyle = color;
    pen.fillText(text, x, y);
  }
}

const lighter = (side: "party" | "ally" | "foe") => ({ party: "#c9f5e9", ally: "#cfdfff", foe: "#ffc9c0" })[side];

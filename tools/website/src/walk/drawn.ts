// What is drawn over the picture: names above heads, and the compass.

import type { Triple } from "../cinema/land";
import type { Camera } from "../map-viewer/camera";
import { COMPASS, DANGER, type Exit, type Person } from "./people";

export interface Named {
  name: string;
  /** Over the head. */
  at: Triple;
  /** Units away from the walker. */
  far: number;
  kind: "foe" | "boss" | "person" | "exit";
  isChosen: boolean;
}

const FONT = '"IBM Plex Sans", "Segoe UI", system-ui, sans-serif';
const COLORS: Record<Named["kind"], string> = { foe: "#ff9d8c", boss: "#ffb4a4", person: "#c9f0c0", exit: "#ffd98a" };
/** More names than so many at once nobody can read. */
const MOST = 18;
/** Names of exits are there from afar, others fade away up to here. */
const FADES = 3_200;

/** The context of a canvas that is as sharp as the screen, in pixels of the page. */
function penOf(canvas: HTMLCanvasElement, width: number, height: number): CanvasRenderingContext2D {
  const sharp = Math.min(2, devicePixelRatio || 1);
  const [w, h] = [Math.round(width * sharp), Math.round(height * sharp)];
  if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
  const pen = canvas.getContext("2d")!;
  pen.setTransform(sharp, 0, 0, sharp, 0, 0);
  pen.clearRect(0, 0, width, height);
  return pen;
}

/** `isOpen` tells whether nothing stands before it. */
export function drawNames(canvas: HTMLCanvasElement, camera: Camera, width: number, height: number, all: readonly Named[], isOpen: (it: Named) => boolean) {
  const pen = penOf(canvas, width, height);
  pen.textAlign = "center";
  pen.lineJoin = "round";
  pen.lineWidth = 3.5;
  pen.strokeStyle = "rgb(12 9 18 / 80%)";
  const rank = ({ kind, isChosen, far }: Named) => (isChosen ? 0 : kind === "exit" ? 1 : far);
  const taken: [left: number, top: number, right: number, bottom: number][] = [];
  for (const it of [...all].sort((a, b) => rank(a) - rank(b))) {
    if (taken.length >= MOST) break;
    const point = camera.toScreen(it.at);
    if (!point) continue;
    const [x, y] = point;
    if (x < -60 || x > width + 60 || y < 10 || y > height) continue;
    const size = it.kind === "exit" ? 14 : it.kind === "boss" ? 14 : 12.5;
    pen.font = `600 ${size}px ${FONT}`;
    const half = pen.measureText(it.name).width / 2 + 4;
    const box: (typeof taken)[number] = [x - half, y - size - 2, x + half, y + 4];
    if (taken.some((other) => box[0] < other[2] && box[2] > other[0] && box[1] < other[3] && box[3] > other[1])) continue;
    if (it.kind !== "exit" && !isOpen(it)) continue;
    taken.push(box);
    pen.globalAlpha = it.kind === "exit" || it.isChosen ? 1 : Math.min(1, 1.6 * (1 - it.far / FADES));
    pen.strokeText(it.name, x, y);
    pen.fillStyle = it.isChosen ? "#ffffff" : COLORS[it.kind];
    pen.fillText(it.name, x, y);
  }
  pen.globalAlpha = 1;
}

interface Around {
  ground: Path2D;
  x: number;
  y: number;
  turn: number;
  heading: number;
  people: readonly Pick<Person, "x" | "y" | "isFoe" | "isBoss">[];
  exits: readonly Exit[];
}

/** Round, with the walker in the middle and what is ahead at the top, as in the game. */
export function drawCompass(canvas: HTMLCanvasElement, { ground, x, y, turn, heading, people, exits }: Around) {
  const size = canvas.clientWidth;
  if (size === 0) return;
  const pen = penOf(canvas, size, size);
  const [middle, radius] = [size / 2, size / 2 - 9];
  const scale = radius / COMPASS;
  const [s, c] = [Math.sin(turn), Math.cos(turn)];
  const at = (toX: number, toY: number): [number, number] => {
    const [east, north] = [toX - x, toY - y];
    return [middle + (east * c - north * s) * scale, middle - (east * s + north * c) * scale];
  };
  const circle = (left: number, top: number, wide: number) => {
    pen.beginPath();
    pen.arc(left, top, wide, 0, 2 * Math.PI);
  };
  pen.save();
  circle(middle, middle, radius);
  pen.fillStyle = "rgb(18 14 26 / 82%)";
  pen.fill();
  pen.clip();
  pen.save();
  pen.transform(scale * c, -scale * s, -scale * s, -scale * c, ...at(0, 0));
  pen.fillStyle = "#6d6485";
  pen.fill(ground, "evenodd");
  pen.restore();
  circle(middle, middle, DANGER * scale);
  pen.fillStyle = "rgb(255 255 255 / 12%)";
  pen.fill();
  pen.strokeStyle = "rgb(255 255 255 / 55%)";
  pen.lineWidth = 1;
  pen.stroke();
  for (const isFoe of [false, true]) {
    pen.fillStyle = isFoe ? "#ff7a66" : "#8fe08a";
    for (const it of people) {
      if (it.isFoe !== isFoe || Math.hypot(it.x - x, it.y - y) > COMPASS) continue;
      circle(...at(it.x, it.y), it.isBoss ? 3.6 : 2.2);
      pen.fill();
    }
  }
  pen.fillStyle = "#ffcf70";
  for (const it of exits) {
    const [left, top] = at(it.x, it.y);
    pen.fillRect(left - 3.5, top - 3.5, 7, 7);
  }
  // The walker, who can look somewhere else than the camera
  pen.translate(middle, middle);
  pen.rotate(Math.PI / 2 - heading - turn);
  pen.beginPath();
  for (const [left, top] of [[0, -7], [5, 5.5], [0, 2.5], [-5, 5.5]] as const) pen.lineTo(left, top);
  pen.fillStyle = "#ffffff";
  pen.fill();
  pen.restore();
  circle(middle, middle, radius);
  pen.strokeStyle = "#5a5070";
  pen.lineWidth = 2;
  pen.stroke();
  // The north on the rim
  const [left, top] = [middle - s * radius, middle - c * radius];
  circle(left, top, 8);
  pen.fillStyle = "#272232";
  pen.fill();
  pen.fillStyle = "#ece8f3";
  pen.font = `600 11px ${FONT}`;
  pen.textAlign = "center";
  pen.textBaseline = "middle";
  pen.fillText("N", left, top + 0.5);
}

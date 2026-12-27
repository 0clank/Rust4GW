// Where the ground of a map ends. The simulation says which pieces there are, but not which of them belong together.

import { walls, type Line, type Piece } from "../../map-viewer/src/ground";
import type { Ground } from "./runs";

/** Sides that are closer than this are the same one. */
const NEAR = 8;

/** Two pieces that touch are one ground, and there is no line between them. */
export function outlineOf(pieces: Ground["pieces"]): Line[] {
  const all = pieces.map(([top, topLeft, topRight, bottom, bottomLeft, bottomRight]): Piece => {
    return { plane: 0, top, topLeft, topRight, bottom, bottomLeft, bottomRight };
  });
  const sorted = [...all.keys()].sort((a, b) => all[b]!.top - all[a]!.top);
  const links: [number, number][] = [];
  sorted.forEach((one, at) => {
    const upper = all[one]!;
    for (const other of sorted.slice(at + 1)) {
      const lower = all[other]!;
      if (lower.top < upper.bottom - NEAR) break;
      if (left(lower) <= right(upper) + NEAR && left(upper) <= right(lower) + NEAR) links.push([one, other]);
    }
  });
  return walls(new Map(all.entries()), links);
}

const left = (it: Piece) => Math.min(it.topLeft, it.bottomLeft);
const right = (it: Piece) => Math.max(it.topRight, it.bottomRight);

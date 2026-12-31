// The walkable ground: pieces with a flat upper and lower side, and links between those one can walk between.

export interface Piece {
  plane: number;
  top: number;
  topLeft: number;
  topRight: number;
  bottom: number;
  bottomLeft: number;
  bottomRight: number;
}

export interface Line {
  plane: number;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/** So far apart two sides can lie and still be the same one: corners are rounded to whole numbers. */
const SAME_SIDE = 8;

export function sides(p: Piece): Line[] {
  const line = (x1: number, y1: number, x2: number, y2: number) => ({ plane: p.plane, x1, y1, x2, y2 });
  return [
    line(p.topLeft, p.top, p.topRight, p.top),
    line(p.bottomLeft, p.bottom, p.bottomRight, p.bottom),
    line(p.bottomLeft, p.bottom, p.topLeft, p.top),
    line(p.bottomRight, p.bottom, p.topRight, p.top),
  ];
}

/** The part of `a` that `b` lies on, from 0 to 1 along `a`. */
export function shared(a: Line, b: Line): [number, number] | undefined {
  const dx = a.x2 - a.x1;
  const dy = a.y2 - a.y1;
  const length = Math.hypot(dx, dy);
  if (length === 0) return undefined;
  const away = (x: number, y: number) => Math.abs((x - a.x1) * dy - (y - a.y1) * dx) / length;
  if (away(b.x1, b.y1) > SAME_SIDE || away(b.x2, b.y2) > SAME_SIDE) return undefined;
  const along = (x: number, y: number) => ((x - a.x1) * dx + (y - a.y1) * dy) / length ** 2;
  const [from, to] = [along(b.x1, b.y1), along(b.x2, b.y2)].sort((m, n) => m - n) as [number, number];
  const start = Math.max(0, from);
  const end = Math.min(1, to);
  return end > start ? [start, end] : undefined;
}

/** The longest part of a side that two pieces share: through it one goes from one to the other. */
export function doorOf(one: Piece, other: Piece): Line | null {
  let door: Line | null = null;
  for (const a of sides(one)) {
    for (const b of sides(other)) {
      const part = shared(a, b);
      if (!part) continue;
      const at = (t: number) => [a.x1 + (a.x2 - a.x1) * t, a.y1 + (a.y2 - a.y1) * t] as const;
      const [[x1, y1], [x2, y2]] = [at(part[0]), at(part[1])];
      if (!door || Math.hypot(x2 - x1, y2 - y1) > Math.hypot(door.x2 - door.x1, door.y2 - door.y1)) door = { plane: a.plane, x1, y1, x2, y2 };
    }
  }
  return door;
}

/** All sides of the pieces, without the parts through which one can walk to another piece. */
export function walls(pieces: ReadonlyMap<number, Piece>, links: Iterable<readonly [number, number]>): Line[] {
  const all = new Map<number, { side: Line; open: [number, number][] }[]>();
  for (const [place, piece] of pieces) all.set(place, sides(piece).map((side) => ({ side, open: [] })));
  for (const [one, other] of links) {
    for (const a of all.get(one) ?? []) {
      for (const b of all.get(other) ?? []) {
        const inA = shared(a.side, b.side);
        const inB = shared(b.side, a.side);
        if (inA) a.open.push(inA);
        if (inB) b.open.push(inB);
      }
    }
  }
  const result: Line[] = [];
  for (const { side, open } of [...all.values()].flat()) {
    const length = Math.hypot(side.x2 - side.x1, side.y2 - side.y1);
    const add = (from: number, to: number) => {
      if ((to - from) * length < 1) return;
      const at = (t: number) => [side.x1 + (side.x2 - side.x1) * t, side.y1 + (side.y2 - side.y1) * t] as const;
      const [x1, y1] = at(from);
      const [x2, y2] = at(to);
      result.push({ plane: side.plane, x1, y1, x2, y2 });
    };
    let done = 0;
    for (const [from, to] of open.sort((m, n) => m[0] - n[0])) {
      add(done, from);
      done = Math.max(done, to);
    }
    add(done, 1);
  }
  return result;
}

/** The levels of the ground at a point, lowest number first. Empty if one cannot stand there. */
export function planesAt(pieces: Iterable<Piece>, x: number, y: number): number[] {
  const found = new Set<number>();
  for (const p of pieces) {
    if (y < p.bottom || y > p.top || p.top === p.bottom) continue;
    const up = (y - p.bottom) / (p.top - p.bottom);
    const left = p.bottomLeft + (p.topLeft - p.bottomLeft) * up;
    const right = p.bottomRight + (p.topRight - p.bottomRight) * up;
    if (x >= left && x <= right) found.add(p.plane);
  }
  return [...found].sort((a, b) => a - b);
}

/** The middle of a few pieces, where larger ones count more. Nothing if there is none. */
export function middle(pieces: Piece[]): { x: number; y: number } | undefined {
  let [all, x, y] = [0, 0, 0];
  for (const p of pieces) {
    const area = (p.top - p.bottom) * (p.topRight - p.topLeft + p.bottomRight - p.bottomLeft);
    all += area;
    x += (area * (p.topLeft + p.topRight + p.bottomLeft + p.bottomRight)) / 4;
    y += (area * (p.top + p.bottom)) / 2;
  }
  return all > 0 ? { x: Math.round(x / all), y: Math.round(y / all) } : undefined;
}

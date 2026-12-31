// How high bridges and stairs are. The game only tells where one can walk on them, and the boxes that stand on the map. So from where such a
// deck meets the land, its height is followed from box to box, and where there is none, it goes evenly from one to the next.

import { doorOf, type Piece } from "../map-viewer/ground";
import { spanOf, topOf, type Box } from "./box";
import { pop, push } from "./heap";

/** Heights are worked out at points this far from each other. */
const GRID = 48;
/** From one point to the next it is as steep as this without being a jump. */
const STEEP = 40;
/** No jump is larger. What is higher is a wall beside the deck. */
const JUMP = 220;
/** Where no box is known, a deck can go up or down by this between two points, and it counts like so many points. */
const LOOSE = 25;
const BARE = 3;
/** Somebody is as tall as this, and does not fit between two platforms that are nearer. */
const TALL = 70;
/** Of a deck that nothing leads to, the land below only tells so much. */
const NEAR = 260;
/** The box under one's feet is so near to what was worked out: the steps of a stair. */
const FOOT = 40;
/** What is higher than this is no step any more, but the wall of a platform. */
export const LEDGE = 60;
const SWEEPS = 150;

/** What a point is. One at the edge is a little beside the deck, where there can be a house, and is only there to work out what is before it. */
const enum Kind { None, Edge, On }

/** The points of one level, in rows from the south-west corner on. */
interface Deck {
  left: number;
  low: number;
  columns: number;
  rows: number;
  /** Nothing where the deck is not. */
  heights: Float32Array;
  /** Where a box or the land told the height. */
  isKnown: Uint8Array;
  kinds: Uint8Array;
}

interface Reached {
  all: number;
  deck: Deck;
  at: number;
  height: number;
  /** So many points ago a box told it. */
  bare: number;
}

export class Decks {
  private readonly decks = new Map<number, Deck>();

  constructor(
    pieces: ReadonlyMap<number, Piece>,
    links: readonly (readonly [number, number])[],
    private readonly landAt: (x: number, y: number) => number,
    private readonly boxesAt: (x: number, y: number) => readonly Box[],
  ) {
    const own = new Map<number, Piece[]>();
    for (const it of pieces.values()) {
      if (it.plane === 0) continue;
      const others = own.get(it.plane);
      if (others) others.push(it);
      else own.set(it.plane, [it]);
    }
    for (const [plane, all] of own) this.decks.set(plane, deckOf(all));
    const open: Reached[] = [];
    /** Where one goes from a deck to another one. */
    const across = new Map<Deck, Map<number, [Deck, number][]>>();
    for (const [one, other] of links) {
      const [a, b] = [pieces.get(one), pieces.get(other)];
      if (!a || !b || a.plane === b.plane) continue;
      const door = doorOf(a, b);
      if (!door) continue;
      const steps = Math.max(1, Math.ceil(Math.hypot(door.x2 - door.x1, door.y2 - door.y1) / GRID));
      for (let step = 0; step <= steps; step++) {
        const [x, y] = [door.x1 + ((door.x2 - door.x1) * step) / steps, door.y1 + ((door.y2 - door.y1) * step) / steps];
        const sides = [a, b].flatMap(({ plane }) => {
          const deck = this.decks.get(plane);
          return deck ? [[deck, nearest(deck, x, y)] as [Deck, number]] : [];
        });
        if (sides.length === 1) push(open, { all: 0, deck: sides[0]![0], at: sides[0]![1], height: landAt(x, y), bare: 0 });
        else for (const [from, to] of [sides, sides.toReversed()] as [Deck, number][][]) {
          const there = across.get(from![0]) ?? new Map<number, [Deck, number][]>();
          across.set(from![0], there.set(from![1], [...(there.get(from![1]) ?? []), to!]));
        }
      }
    }
    this.follow(open, across);
    for (const deck of this.decks.values()) this.settle(deck, across);
  }

  /** From the ends of the decks on, first where it goes on evenly. */
  private follow(open: Reached[], across: ReadonlyMap<Deck, ReadonlyMap<number, [Deck, number][]>>) {
    while (open.length > 0) {
      const { all, deck, at, height, bare } = pop(open);
      if (deck.kinds[at] === Kind.None || !Number.isNaN(deck.heights[at]!)) continue;
      const [column, row] = [at % deck.columns, Math.floor(at / deck.columns)];
      const isEnd = all === 0;
      let [own, cost, isKnown] = [height, isEnd ? 0 : BARE, isEnd];
      const [x, y] = [deck.left + column * GRID, deck.low + row * GRID];
      for (const box of this.boxesAt(x, y)) {
        const top = topOf(box, x, y);
        if (top === null) continue;
        const off = Math.max(0, Math.abs(top - height) - LOOSE * bare);
        if (off > JUMP) continue;
        const price = (off / STEEP) ** 2;
        if (price < cost || (price === cost && Math.abs(top - height) < Math.abs(own - height))) [own, cost, isKnown] = [top, price, true];
      }
      if (deck.kinds[at] === Kind.On) {
        const upper = this.onTop(x, y, own);
        if (upper !== own) [own, cost, isKnown] = [upper, BARE, true];
      }
      deck.heights[at] = own;
      if (isKnown) deck.isKnown[at] = 1;
      const next = { height: own, bare: isKnown ? 0 : bare + 1 };
      for (let up = -1; up <= 1; up++) {
        for (let right = -1; right <= 1; right++) {
          const [j, i] = [column + right, row + up];
          if ((up || right) && j >= 0 && i >= 0 && j < deck.columns && i < deck.rows) {
            const to = i * deck.columns + j;
            if (deck.kinds[to] !== Kind.None && Number.isNaN(deck.heights[to]!)) push(open, { all: all + cost + (up && right ? 1.4 : 1), deck, at: to, ...next });
          }
        }
      }
      for (const [other, to] of across.get(deck)?.get(at) ?? []) push(open, { all: all + cost + 0.5, deck: other, at: to, ...next });
    }
  }

  /** What no box tells lies evenly between what is known. */
  private settle(deck: Deck, across: ReadonlyMap<Deck, ReadonlyMap<number, [Deck, number][]>>) {
    const { heights, isKnown, kinds, columns, rows } = deck;
    const loose: number[] = [];
    for (let at = 0; at < kinds.length; at++) {
      if (kinds[at] === Kind.None) continue;
      // Nothing leads there
      if (Number.isNaN(heights[at]!)) {
        const [x, y] = [deck.left + (at % columns) * GRID, deck.low + Math.floor(at / columns) * GRID];
        const land = this.landAt(x, y);
        const top = this.topNear(x, y, land, NEAR);
        heights[at] = top ?? land;
        if (top !== null) isKnown[at] = 1;
      }
      if (!isKnown[at]) loose.push(at);
    }
    for (let sweep = 0; sweep < SWEEPS; sweep++) {
      let most = 0;
      for (const at of loose) {
        const [column, row] = [at % columns, Math.floor(at / columns)];
        let [sum, count] = [0, 0];
        const add = (to: number) => {
          if (kinds[to] === Kind.None) return;
          sum += heights[to]!;
          count += 1;
        };
        if (column > 0) add(at - 1);
        if (column + 1 < columns) add(at + 1);
        if (row > 0) add(at - columns);
        if (row + 1 < rows) add(at + columns);
        for (const [other, to] of across.get(deck)?.get(at) ?? []) {
          sum += other.heights[to]!;
          count += 1;
        }
        if (count === 0) continue;
        const change = (sum / count - heights[at]!) * 1.7;
        heights[at]! += change;
        most = Math.max(most, Math.abs(change));
      }
      if (most < 1) break;
    }
  }

  /** Nothing if the map has no such level. */
  heightAt(x: number, y: number, plane: number): number | null {
    const deck = this.decks.get(plane);
    if (!deck) return null;
    const { left, low, columns, rows, heights, isKnown, kinds } = deck;
    const [right, up] = [Math.min(columns - 1, Math.max(0, (x - left) / GRID)), Math.min(rows - 1, Math.max(0, (y - low) / GRID))];
    const [column, row] = [Math.min(columns - 2, Math.floor(right)), Math.min(rows - 2, Math.floor(up))];
    const around = [[0, 0], [0, 1], [1, 0], [1, 1]].flatMap(([i, j]) => {
      const at = (row + i!) * columns + column + j!;
      const weight = (i ? up - row : 1 - up + row) * (j ? right - column : 1 - right + column) + 1e-6;
      return kinds[at] === Kind.None ? [] : [{ height: heights[at]!, weight, isKnown: isKnown[at] }];
    });
    if (around.length === 0) return null;
    const between = (some: typeof around) => some.reduce((sum, it) => sum + it.height * it.weight, 0) / some.reduce((sum, it) => sum + it.weight, 0);
    let there = between(around);
    const least = Math.min(...around.map((it) => it.height));
    const upper = around.filter((it) => it.height > least + LEDGE);
    // Between two platforms there is no slope: beside the upper one is the lower one
    if (upper.length > 0 && around.every((it) => it.isKnown)) {
      const top = this.topNear(x, y, between(upper), FOOT);
      if (top !== null) return top;
      there = between(around.filter((it) => it.height <= least + LEDGE));
    }
    return this.onTop(x, y, this.topNear(x, y, there, FOOT) ?? there);
  }

  /** The same height, or that of the platform inside of which somebody would be there. */
  private onTop(x: number, y: number, height: number): number {
    let [own, isIn] = [height, true];
    while (isIn) {
      isIn = false;
      for (const box of this.boxesAt(x, y)) {
        const span = box.isPlatform ? spanOf(box, x, y) : null;
        if (span && span[0] < own + TALL && span[1] > own + 1 && span[1] - own <= JUMP) [own, isIn] = [span[1], true];
      }
    }
    return own;
  }

  /** The top of a box over a point that is nearest to a height. */
  private topNear(x: number, y: number, height: number, within: number): number | null {
    let [best, away]: [number | null, number] = [null, within];
    for (const box of this.boxesAt(x, y)) {
      const top = topOf(box, x, y);
      if (top !== null && Math.abs(top - height) < away) [best, away] = [top, Math.abs(top - height)];
    }
    return best;
  }
}

function deckOf(pieces: readonly Piece[]): Deck {
  const least = (of: (it: Piece) => number) => pieces.reduce((all, it) => Math.min(all, of(it)), Infinity);
  const left = least((it) => Math.min(it.topLeft, it.bottomLeft)) - GRID;
  const low = least((it) => it.bottom) - GRID;
  const columns = Math.ceil((-least((it) => -Math.max(it.topRight, it.bottomRight)) + GRID - left) / GRID) + 1;
  const rows = Math.ceil((-least((it) => -it.top) + GRID - low) / GRID) + 1;
  const kinds = new Uint8Array(columns * rows);
  for (const p of pieces) {
    const sideAt = (y: number, bottom: number, top: number) => bottom + (top - bottom) * (p.top > p.bottom ? Math.min(1, Math.max(0, (y - p.bottom) / (p.top - p.bottom))) : 0);
    // All four points around each place on it
    for (let row = Math.max(0, Math.floor((p.bottom - low) / GRID)); row <= Math.min(rows - 1, Math.ceil((p.top - low) / GRID)); row++) {
      const y = low + row * GRID;
      const from = Math.min(sideAt(y - GRID, p.bottomLeft, p.topLeft), sideAt(y + GRID, p.bottomLeft, p.topLeft));
      const to = Math.max(sideAt(y - GRID, p.bottomRight, p.topRight), sideAt(y + GRID, p.bottomRight, p.topRight));
      const [first, last] = [Math.max(0, Math.floor((from - left) / GRID)), Math.min(columns - 1, Math.ceil((to - left) / GRID))];
      for (let at = row * columns + first; at <= row * columns + last; at++) kinds[at] ||= Kind.Edge;
      if (y < p.bottom || y > p.top) continue;
      const on = [Math.ceil((sideAt(y, p.bottomLeft, p.topLeft) - left) / GRID), Math.floor((sideAt(y, p.bottomRight, p.topRight) - left) / GRID)] as const;
      if (on[1] >= on[0]) kinds.fill(Kind.On, row * columns + on[0], row * columns + on[1] + 1);
    }
  }
  return { left, low, columns, rows, kinds, isKnown: new Uint8Array(columns * rows), heights: new Float32Array(columns * rows).fill(NaN) };
}

/** The point of a deck that is nearest to a place at its side. */
function nearest({ left, low, columns, rows, kinds }: Deck, x: number, y: number): number {
  const [column, row] = [Math.round((x - left) / GRID), Math.round((y - low) / GRID)];
  let [best, away] = [Math.min(rows - 1, Math.max(0, row)) * columns + Math.min(columns - 1, Math.max(0, column)), Infinity];
  for (let i = Math.max(0, row - 1); i <= Math.min(rows - 1, row + 1); i++) {
    for (let j = Math.max(0, column - 1); j <= Math.min(columns - 1, column + 1); j++) {
      const own = Math.hypot(left + j * GRID - x, low + i * GRID - y);
      if (kinds[i * columns + j] !== Kind.None && own < away) [best, away] = [i * columns + j, own];
    }
  }
  return best;
}

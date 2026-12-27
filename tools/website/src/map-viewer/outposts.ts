// Towns and outposts: which maps are some, and where they are on the ground that they share with others.

import list from "../../../../crates/gw-data/src/outposts.txt?raw";
import type { Piece } from "./ground";
import { size, type Ground } from "./portal";
import { CRUMB, nearest, partsOf, type Part, type Spot } from "./reach";

/** A mission outpost is where the party of a mission meets. */
export type OutpostKind = "town" | "outpost" | "mission";

export interface About {
  kind: OutpostKind;
  name: string;
  campaign: string;
  region: string;
  /** Title of its page in the wiki */
  page: string;
}

export const OUTPOST_KINDS: Record<OutpostKind, { name: string; one: string }> = {
  town: { name: "Towns", one: "Town" },
  outpost: { name: "Outposts", one: "Outpost" },
  mission: { name: "Mission outposts", one: "Mission outpost" },
};

const isKind = (word: string | undefined): word is OutpostKind => word !== undefined && word in OUTPOST_KINDS;

/** Each line has the number of the map, the kind, the campaign, the region and the page, with tabs between them. */
export const readOutposts = (text: string): Map<number, About> =>
  new Map(text.split("\n").flatMap((line) => {
    const [map, kind, campaign = "", region = "", page = ""] = line.split("\t");
    return isKind(kind) ? [[Number(map), { kind, name: page.replace(/ \(outpost\)$/, ""), campaign, region, page }]] : [];
  }));

/** By the number of the map, without those that have no place on a continent. */
export const OUTPOSTS: ReadonlyMap<number, About> = readOutposts(list);

/** An outpost that shares its ground with other maps. */
export interface Settled {
  id: number;
  /** All its known exits */
  portals: readonly Spot[];
  /** Those of them that lead to another map on the same ground */
  gates: readonly Spot[];
}

export interface Found extends Spot {
  /** It is the middle of its own ground. Otherwise only its exit is known, or not even that */
  isSure: boolean;
}

/** No town has more ground than this. The largest is Lion's Arch with 83 million. */
const LARGEST = 100_000_000;
/** Exits that are closer to each other can be those of one outpost. */
const TOGETHER = 9000;

/**
 * Where the outposts of a landscape are. Each has the part of the ground at most of its exits, and of several the smallest, because
 * the other side of an exit is the land. Without such a part it is at its exits, and without exits in the middle of everything.
 */
export function placesOf(outposts: readonly Settled[], ground: Ground, exits: readonly Spot[]): Map<number, Found> {
  const parts = partsOf(ground);
  const all = parts.reduce((sum, part) => sum + part.size, 0);
  const small = parts.filter((part) => part.size > all * CRUMB && part.size < LARGEST);
  const touched = (part: Part, spots: readonly Spot[]) =>
    spots.filter((spot) => {
      const exit = nearest(exits, spot);
      return exit !== undefined && part.exits.has(exit);
    }).length;
  const wanted = outposts.map(({ id, portals, gates }) => {
    const at = gates.length > 0 ? gates : portals;
    const homes = small.filter((part) => touched(part, at) > 0)
      .map((part) => ({ part, count: touched(part, portals) }))
      .sort((a, b) => b.count - a.count || a.part.size - b.part.size);
    return { id, at, homes };
  });
  // Who is at most exits of a part is surely there. The others get what is left
  wanted.sort((a, b) => (b.homes[0]?.count ?? 0) - (a.homes[0]?.count ?? 0) || a.homes.length - b.homes.length);
  const taken = new Set<Part>();
  const found = new Map<number, Found>();
  for (const { id, at, homes } of wanted) {
    const home = homes.find(({ part }) => !taken.has(part))?.part;
    if (home) taken.add(home);
    found.set(id, home
      ? { ...middleOf([...home.places].flatMap((place) => ground.pieces.get(place) ?? [])), isSure: true }
      : { ...(besides(at) ?? middleOf([...ground.pieces.values()])), isSure: false });
  }
  return found;
}

/** Of the ground, and not of its edges: an outpost can have a long way to its exit. */
function middleOf(pieces: readonly Piece[]): Spot {
  let [all, x, y] = [0, 0, 0];
  for (const piece of pieces) {
    const share = size(piece);
    all += share;
    x += (share * (piece.topLeft + piece.topRight + piece.bottomLeft + piece.bottomRight)) / 4;
    y += (share * (piece.top + piece.bottom)) / 2;
  }
  return all > 0 ? { x: x / all, y: y / all } : { x: 0, y: 0 };
}

/** The middle of most of the exits that are together. */
function besides(exits: readonly Spot[]): Spot | undefined {
  const groups = exits.map((one) => exits.filter((other) => Math.hypot(one.x - other.x, one.y - other.y) < TOGETHER));
  const most = groups.sort((a, b) => b.length - a.length)[0];
  if (!most) return undefined;
  const mean = (of: (spot: Spot) => number) => most.reduce((sum, spot) => sum + of(spot), 0) / most.length;
  return { x: mean(({ x }) => x), y: mean(({ y }) => y) };
}

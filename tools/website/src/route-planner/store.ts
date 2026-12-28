// Ways that stay in this browser, and links that carry one.

import { pack, readShort, shortened, unpack } from "../build-editor/link";
import type { Game } from "../build-editor/numbers";
import { keep, readKept, Shelf } from "../site/kept";
import { linkTo } from "../site/now";
import type { Played } from "./verdict";
import { readWay, type Way } from "./way";

/** Each map has a way that is open. */
const OPEN = "route-planner.open";
export const SAVED = "route-planner.saved";
/** What happened on the way of each map the last time. */
const PLAYED = new Shelf<Played>("route-planner.played", { most: 30, version: 1 });

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);

export function openWay(game: Game, map: number): Way | null {
  const all = readKept(OPEN);
  const way = isObject(all) ? readWay(game, all[map]) : null;
  return way?.map === map ? way : null;
}

export function keepOpen(way: Way) {
  const all = readKept(OPEN);
  keep(OPEN, { ...(isObject(all) ? all : {}), [way.map]: way });
}

export function savedWays(game: Game): Way[] {
  const all = readKept(SAVED);
  return Array.isArray(all) ? all.map((it) => readWay(game, it)).filter((it) => it !== null) : [];
}

const isSame = (one: Way, other: Way) => one.name === other.name && one.map === other.map;

/** One of the same map with the same name is replaced. */
export function saveWay(game: Game, way: Way): Way[] {
  const all = [...savedWays(game).filter((it) => !isSame(it, way)), way].sort((a, b) => a.name.localeCompare(b.name));
  keep(SAVED, all);
  return all;
}

export function forgetWay(game: Game, way: Way): Way[] {
  const all = savedWays(game).filter((it) => !isSame(it, way));
  keep(SAVED, all);
  return all;
}

export const keepPlayed = (played: Played) => PLAYED.keep(String(played.way.map), played);

export async function lastPlayed(game: Game, map: number): Promise<Played | null> {
  const played = await PLAYED.read(String(map));
  const way = played && readWay(game, played.way);
  // JSON has no `undefined`
  return played && way && { ...played, way, stepOf: played.stepOf.map((it) => it ?? undefined) };
}

/** `slug` is that of the map, so that the link says where it leads. */
export async function linkOf(game: Game, way: Way, slug: string): Promise<string> {
  const code = await pack({ ...way, team: shortened(game, way.team) });
  return `${linkTo("route-planner", null, { map: slug, mode: way.mode })}#way=${code}`;
}

/** `null` if there is none in this address, and "broken" if it cannot be read. */
export async function readLink(game: Game, hash: string): Promise<Way | "broken" | null> {
  const code = new URLSearchParams(hash.replace(/^#/, "")).get("way");
  if (code === null) return null;
  const value = await unpack(code);
  return (isObject(value) && readWay(game, { ...value, team: readShort(game, value.team) })) || "broken";
}

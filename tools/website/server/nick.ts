// What Nicholas the Traveler wants in each week: the farms for it, and the ways to them and to him.

import { placesFrom } from "../src/community/places.ts";
import type { BotRoute, Trip, Unseen } from "../src/community/routes.ts";
import { preyOf } from "../src/farm-finder/farms.ts";
import { SAME_FARM } from "../src/farm-finder/hunts.ts";
import { OUTPOSTS } from "../src/map-viewer/outposts.ts";
import { WAYS, type Way } from "../src/map-viewer/ways.ts";
import { addressOf } from "../src/build-editor/presets.ts";
import { KNOWN, type KnownFarm as Told } from "../src/nick/known.ts";
import { farmedFor } from "../src/nick/made.ts";
import { isSolo, keyOfPlace, type Dropper, type FarmOfNick, type KnownFarm, type LegThere, type NickRow, type NickWeek, type OurFarm, type SimulatedFarm, type Trader, type WayThere } from "../src/nick/nick.ts";
import type { Solo } from "../src/nick/solo.ts";
import { away, nearestTo, placesIn, roundOf, walksOn } from "../src/nick/spots.ts";
import { PLACES } from "../src/nick/places.ts";
import { shownItem, WISHES, type Wish } from "../src/nick/weeks.ts";
import { gridOf } from "../src/route-planner/path.ts";
import type { Point } from "../src/route-planner/way.ts";
import type { Files, Floor, FoeOf, MapOf, Ware } from "../src/site/data.ts";
import { slugOf } from "../src/site/data.ts";
import { areaCalled, wikiNameOf } from "../src/today/places.ts";

const WIKI = "https://wiki.guildwars.com/wiki/";
const MOST_DROPPERS = 8;
/** Farms of our bots for one item. */
const MOST_OURS = 3;
/** So many of the kinds that a farm of ours is after have to drop it. Otherwise one gets it only by chance. */
const LEAST_DROPPERS = 1 / 4;
/** Areas that are shown if nobody has written down a farm. */
const MOST_AREAS = 2;
const MOST_TRADERS = 3;
/** Another map on the way is as bad as walking so far: one waits until it is loaded, about 17 seconds. */
const ANOTHER_MAP = 5_000;

/** Farms of ours for things that no foe of theirs was recorded with, or that lie on the ground. */
const GIVES: Readonly<Record<string, readonly string[]>> = {
  "Red Iris Flower": ["eden-iris"],
  "Minotaur Horn": ["minotaurs"],
  "Gloom Seed": ["fissure-of-woe"],
};

/**
 * Where one comes from to maps that nobody of us has walked into, so that our list of exits does not have them. Each is from "Exits" or
 * "Getting there" on the page of the map in the wiki.
 */
const BEHIND: Readonly<Record<number, number>> = {
  17: 18, // Talmark Wilderness, from The Black Curtain
  256: 284, // Sunjiang District, from Zin Ku Corridor
  269: 284, // Tahnnakai Temple, from Zin Ku Corridor
  233: 226, // Raisu Palace, from Imperial Sanctum
  247: 273, // Boreas Seabed, from Zos Shivros Channel
  413: 434, // The Hidden City of Ahdashim, from Dasha Vestibule
  443: 442, // Poisoned Outcrops, from Lair of the Forgotten
  625: 652, // Battledepths, from Central Transfer Chamber
};

const round = ([x, y]: Point): Point => [Math.round(x), Math.round(y)];

export interface ForNick extends Pick<Files, "maps" | "foes" | "npcs" | "items"> {
  floors: ReadonlyMap<number, Floor>;
  trips: readonly Omit<Trip, "by">[];
  routes: { maps: Unseen; routes: readonly BotRoute[] };
  solos: Readonly<Record<string, readonly Solo[]>>;
}

/** The ways to all maps. */
class Ways {
  private readonly walks = new Map<number, ReturnType<typeof walksOn> | null>();
  private readonly maps: ReadonlyMap<number, MapOf>;
  private readonly floors: ReadonlyMap<number, Floor>;

  constructor(maps: readonly MapOf[], floors: ReadonlyMap<number, Floor>) {
    this.maps = new Map(maps.map((it) => [it.id, it]));
    this.floors = floors;
  }

  on(map: number): ReturnType<typeof walksOn> | null {
    const known = this.walks.get(map);
    if (known !== undefined) return known;
    const floor = this.floors.get(map);
    const made = floor ? walksOn(gridOf(floor)) : null;
    this.walks.set(map, made);
    return made;
  }

  nameOf(map: number): string {
    const own = this.maps.get(map);
    return OUTPOSTS.get(map)?.name ?? (own ? wikiNameOf(own) : `Map ${map}`);
  }

  private leg(map: number, line: Point[]): LegThere {
    const own = this.maps.get(map);
    return { map, slug: own?.slug ?? null, name: own ? wikiNameOf(own) : this.nameOf(map), hasGround: own?.hasGround ?? false, line: line.map(round) };
  }

  /** To a place on a map, from the outpost with the shortest way there. Without a way to it only to the map. */
  toPlace(map: number, place: Point): WayThere {
    const walk = this.on(map);
    const way = this.to(map, undefined, (enter) => walk?.(enter, place)?.length ?? null);
    const last = way.legs.at(-1)!;
    const [enter] = last.line;
    const walked = enter && walk?.(enter, place);
    return walked ? { ...way, legs: [...way.legs.slice(0, -1), { ...last, line: [enter, ...walked.way.map(round)] }] } : way;
  }

  /** From the nearest outpost, or from the one with this name if there is a way. `inside` is how far it still is from an entrance of the map. */
  to(map: number, from?: string, inside?: Inside): WayThere {
    const own = this.maps.get(map);
    if (own?.what === "mission") return { from: this.nameOf(map), isMission: true, legs: [this.leg(map, [])] };
    const before = BEHIND[map];
    if (before !== undefined) {
      if (isOutpost(before)) return { from: this.nameOf(before), isMission: false, legs: [this.leg(map, [])] };
      const there = this.to(before, from);
      return { ...there, legs: [...there.legs, this.leg(map, [])] };
    }
    const wanted = from === undefined ? undefined : slugOf(from);
    const isStart = (it: number) => isOutpost(it) && (wanted === undefined || slugOf(this.nameOf(it)) === wanted);
    const ways = shortest(map, isStart, inside) ?? (wanted === undefined ? null : shortest(map, isOutpost, inside));
    if (!ways) return { from: null, isMission: false, legs: [this.leg(map, [])] };
    const legs = ways.slice(1).flatMap((way, at): LegThere[] => {
      const enter = ways[at]!.there;
      if (isOutpost(way.from)) return [];
      const line = this.on(way.from)?.(enter, [way.x, way.y]);
      return [this.leg(way.from, [enter, ...(line?.way ?? [[way.x, way.y] as Point])])];
    });
    return { from: this.nameOf(ways[0]!.from), isMission: false, legs: [...legs, this.leg(map, [ways.at(-1)!.there])] };
  }
}

/** Haiju Lagoon and Jaya Bluffs have foes, but are in the list of outposts. */
const isOutpost = (map: number) => OUTPOSTS.has(map);

/** All exits on the way to a map, beginning with that of the outpost. In a straight line, because looking for the real way on each map takes long. */
function shortest(to: number, isStart: (map: number) => boolean, inside: Inside = () => 0): Way[] | null {
  const into = [...WAYS.values()].flat().filter((it) => it.to === to && it.from !== to);
  const lengths = into.map((way) => ({ way, length: inside(way.there), next: null as Node | null }));
  const reached = lengths.filter((it): it is Node => it.length !== null);
  // If nobody can walk on from any entrance, each of them is as good as the others
  const open = reached.length > 0 ? reached : lengths.map((it): Node => ({ ...it, length: 0 }));
  const done = new Set<Way>();
  for (;;) {
    open.sort((a, b) => a.length - b.length);
    const best = open.shift();
    if (!best) return null;
    if (done.has(best.way)) continue;
    done.add(best.way);
    if (isStart(best.way.from)) {
      const ways: Way[] = [];
      for (let it: Node | null = best; it; it = it.next) ways.push(it.way);
      return ways;
    }
    for (const back of WAYS.get(best.way.from) ?? []) {
      // The same exit, the other way around
      const way = WAYS.get(back.to)?.find((it) => it.to === best.way.from && it.x === back.there[0] && it.y === back.there[1]);
      if (way && back.to !== to && !done.has(way)) open.push({ way, length: best.length + ANOTHER_MAP + away(way.there, [best.way.x, best.way.y]), next: best });
    }
  }
}

/** How far it is from where one comes in, and `null` if there is no way. */
type Inside = (enter: Point) => number | null;

interface Node {
  way: Way;
  length: number;
  next: Node | null;
}

const drops = (foe: FoeOf, item: string) => foe.drops.some(([name]) => name === item);

/** Where they were recorded on a map, and otherwise where a list has them. */
function spotsOn(foes: readonly FoeOf[], map: number): Pick<KnownFarm, "spots" | "isAboutRight"> {
  const recorded = foes.flatMap((it) => it.spots.filter(([id]) => id === map).map(([, , , x, y]) => round([x, y])));
  if (recorded.length > 0) return { spots: recorded, isAboutRight: false };
  return { spots: foes.flatMap((it) => it.about.filter((one) => one.map === map).map(({ x, y }) => round([x, y]))), isAboutRight: true };
}

/** All of them, the week of the list first. */
export function nickOf({ maps: { maps }, foes, npcs, items, floors, trips, routes, solos }: ForNick): NickWeek[] {
  const ways = new Ways(maps, floors);
  const byId = new Map(maps.map((it) => [it.id, it]));
  const slugs = new Map(items.items.map((it) => [it.name.toLowerCase(), it]));
  const itemOf = (name: string) => slugs.get(name.toLowerCase());

  const mapCalled = (name: string): MapOf | null =>
    areaCalled(maps, name).map ?? maps.find((it) => it.what === "mission" && slugOf(it.name) === slugOf(name)) ?? null;

  /** With a way around the places where they stand, if that is known. */
  const wayAround = (map: MapOf, spots: readonly Point[], isAboutRight: boolean, from?: string): WayThere => {
    const way = ways.to(map.id, from);
    const last = way.legs.at(-1)!;
    const [enter] = last.line;
    const walk = ways.on(map.id);
    if (!enter || !walk || isAboutRight) return way;
    const places = placesIn(spots);
    const [first] = nearestTo(walk, enter, places);
    if (!first) return way;
    return { ...way, legs: [...way.legs.slice(0, -1), { ...last, line: [enter, ...roundOf(walk, enter, places, first).flat()] }] };
  };

  const toldFarm = (told: Told, item: string, droppers: readonly FoeOf[]): KnownFarm[] => {
    const map = mapCalled(told.map);
    if (!map) return [];
    const spots = spotsOn(droppers, map.id);
    const source = told.pvx ? addressOf(told.pvx) : `${itemOf(item)?.source ?? WIKI + item.replaceAll(" ", "_")}#Farming`;
    return [{ kind: "known", party: told.isSolo ? 1 : null, seconds: null, where: wikiNameOf(map), what: told.what, source, way: wayAround(map, spots.spots, spots.isAboutRight, told.from), ...spots }];
  };

  /** Where the most kinds of those live that drop it, rather where they were recorded and close to an outpost. */
  const areasOf = (item: string, droppers: readonly FoeOf[]): KnownFarm[] => {
    const kinds = new Map<number, FoeOf[]>();
    for (const foe of droppers) {
      for (const id of new Set(foe.places.flatMap((place) => foes.places[place]?.map ?? []))) {
        const map = byId.get(id);
        if (map && (map.what === null || map.what === "area") && !/\(.*\)/.test(map.name)) kinds.set(id, [...(kinds.get(id) ?? []), foe]);
      }
    }
    return [...kinds]
      .map(([id, own]) => ({ map: byId.get(id)!, own, ...spotsOn(own, id), way: ways.to(id) }))
      .filter((it) => it.way.from !== null)
      .sort((a, b) => Number(a.isAboutRight) - Number(b.isAboutRight) || b.own.length - a.own.length || a.way.legs.length - b.way.legs.length)
      .slice(0, MOST_AREAS)
      .map(({ map, own, spots, isAboutRight }): KnownFarm => {
        const names = [...new Set(own.map((it) => it.name))];
        const what = `${names.slice(0, 4).join(", ")}${names.length > 4 ? ` and ${names.length - 4} more` : ""} can drop it here. Nobody has written down a farm for it yet.`;
        return { kind: "area", party: null, seconds: null, where: wikiNameOf(map), what, source: itemOf(item)?.source ?? WIKI, way: wayAround(map, spots, isAboutRight), spots, isAboutRight };
      });
  };

  /** Those that are after foes that drop it, each once. */
  const isFor = (trip: Omit<Trip, "by">, item: string): boolean => {
    if (GIVES[item]?.includes(trip.id)) return true;
    if (trip.party === null || Object.hasOwn(SAME_FARM, trip.id)) return false;
    const kinds = preyOf(trip, foes)?.kinds ?? [];
    return kinds.length > 0 && kinds.filter((it) => drops(it, item)).length >= kinds.length * LEAST_DROPPERS;
  };
  const placeOf = placesFrom(maps, routes.maps);
  const nameOf = (map: number) => {
    const own = byId.get(map);
    return own ? wikiNameOf(own) : ways.nameOf(map);
  };
  const oursFor = (item: string): OurFarm[] =>
    trips
      .filter((trip) => isFor(trip, item))
      .flatMap(({ id, name, about, party, seconds, mode, maps: own }): OurFarm[] => {
        const route = routes.routes.find((it) => it.id === id);
        if (!route) return [];
        const { legs, first, again } = route;
        const all = [...legs.map((it) => [it.map, it.town] as const), ...(first ? [[first.map, false] as const] : [])];
        const places = Object.fromEntries(all.map(([map, isTown]) => [keyOfPlace(map, isTown), placeOf(map, isTown)]));
        const where = own.length > 2 ? `${nameOf(own[0]!)} and ${own.length - 1} more maps` : own.map(nameOf).join(" and ");
        return [{ kind: "ours", id, name, about, party, seconds, mode, where, legs, first, again, places }];
      })
      .sort((a, b) => (a.party ?? Infinity) - (b.party ?? Infinity) || (a.seconds ?? Infinity) - (b.seconds ?? Infinity))
      .slice(0, MOST_OURS);

  const simulatedFor = (item: string, droppers: readonly FoeOf[]): SimulatedFarm[] =>
    (solos[item] ?? []).flatMap((solo): SimulatedFarm[] => {
      const map = byId.get(solo.map);
      if (!map) return [];
      const entrance = map.from?.find((it) => it.outpost === solo.outpost);
      if (!entrance) return [];
      const line = [round(entrance.back), ...solo.steps.flat()];
      const way: WayThere = { from: entrance.name, isMission: false, legs: [{ map: map.id, slug: map.slug, name: wikiNameOf(map), hasGround: map.hasGround, line }] };
      return [{ kind: "simulated", party: 1, seconds: solo.seconds, where: wikiNameOf(map), solo, slug: map.slug, way, spots: spotsOn(droppers, map.id).spots }];
    });

  const traders = (who: readonly number[]): Trader[] =>
    who.flatMap((at) => {
      const npc = npcs.npcs[at];
      if (!npc) return [];
      const [place] = npc.places;
      return [{ slug: npc.slug, name: npc.name, where: place ? (npcs.places[place[0]]?.name ?? "") : "" }];
    }).slice(0, MOST_TRADERS);

  /** Who has it as a ware of a kind, and the cheapest of them. */
  const wareOf = (item: string, kind: Ware["kind"]): { ware: Ware; who: number[] } | null => {
    const all = npcs.npcs.flatMap((npc, at) => npc.wares.filter((it) => it.kind === kind && it.name.toLowerCase() === item.toLowerCase()).map((ware) => ({ ware, at })));
    const best = all.toSorted((a, b) => (a.ware.gold ?? 0) - (b.ware.gold ?? 0))[0];
    return best ? { ware: best.ware, who: all.filter((it) => it.ware.gold === best.ware.gold).map((it) => it.at) } : null;
  };

  const weekOf = ({ at, item, amount, map: place }: Wish): NickWeek => {
    const farmed = farmedFor(item, foes.foes, npcs.npcs);
    const droppers = foes.foes.filter((it) => drops(it, farmed.item));
    const told = (KNOWN[item] ?? []).flatMap((it) => toldFarm(it, item, droppers));
    const known = [...told, ...(farmed.item === item ? [] : (KNOWN[farmed.item] ?? []).flatMap((it) => toldFarm(it, farmed.item, droppers)))];
    const all: FarmOfNick[] = [...oursFor(farmed.item), ...simulatedFor(farmed.item, droppers), ...(known.length > 0 ? known : areasOf(farmed.item, droppers))];
    // Each group stays in its order
    const farms = [...all.filter(isSolo), ...all.filter((it) => !isSolo(it))];
    const [crafted, sells] = [wareOf(item, "crafts"), wareOf(item, "sells")];
    const own = itemOf(item);
    const map = mapCalled(place)!;
    const hasMission = maps.some((it) => it.what === "mission" && slugOf(it.name) === slugOf(place));
    const [best] = farms;
    const stands = PLACES[map.id] ?? null;
    return {
      at,
      item: shownItem(own?.name ?? item),
      slug: own?.slug ?? null,
      amount,
      map: place,
      region: map.region,
      campaign: map.campaign,
      farm: best ? best.where : null,
      isSolo: best !== undefined && isSolo(best),
      farmed: farmed.item === item ? null : { item: farmed.item, slug: itemOf(farmed.item)?.slug ?? null, each: farmed.each, traders: traders(farmed.npcs) },
      made: crafted && { gold: crafted.ware.gold, costs: crafted.ware.costs, traders: traders(crafted.who) },
      sold: sells?.ware.gold ? { gold: sells.ware.gold, traders: traders(sells.who) } : null,
      isTraded: own?.kind === "rare material",
      droppers: droppers
        .toSorted((a, b) => b.spots.length - a.spots.length || Number(a.boss) - Number(b.boss))
        .filter((it, index, list) => list.findIndex((one) => one.name === it.name) === index)
        .slice(0, MOST_DROPPERS)
        .map(({ slug, name, profession, picture }): Dropper => ({ slug, name, profession, picture })),
      farms,
      way: stands ? ways.toPlace(map.id, stands) : ways.to(map.id),
      place: stands,
      source: own?.source ?? `${WIKI}${item.replaceAll(" ", "_")}`,
      pictures: [place, `${place} (explorable area)`].toSorted((a, b) => (hasMission ? b.length - a.length : a.length - b.length)).map((it) => `Nicholas the Traveler ${it} map.jpg`),
    };
  };
  return WISHES.map(weekOf);
}

export const rowOfWeek = ({ at, item, slug, amount, map, region, campaign, farm, isSolo: alone }: NickWeek): NickRow => ({ at, item, slug, amount, map, region, campaign, farm, isSolo: alone });

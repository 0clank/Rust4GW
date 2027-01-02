import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { beforeAll, expect, test } from "vitest";
import { preparedFiles } from "../server/prepared";
import { loadPresets } from "../src/build-editor/presets";
import { OF_OURS } from "../src/community/farmed";
import { OUTPOSTS } from "../src/map-viewer/outposts";
import { KNOWN } from "../src/nick/known";
import { farmedFor } from "../src/nick/made";
import { isSolo, keyOfPlace, type FarmOfNick, type NickRow, type NickWeek } from "../src/nick/nick";
import { PLACES } from "../src/nick/places";
import { away } from "../src/nick/spots";
import { SOLOS } from "../src/nick/solo";
import { dayOfWeek, startOf, weekFrom, WISHES, wishAt } from "../src/nick/weeks";
import { slugOf, type Foes, type Items, type MapOf, type Npcs } from "../src/site/data";
import { areaCalled } from "../src/today/places";

let maps: MapOf[];
let foes: Foes;
let npcs: Npcs;
let items: Items;
let rows: NickRow[];
let weeks: NickWeek[];
beforeAll(async () => {
  const prepared = preparedFiles(resolve(import.meta.dirname, "../../.."));
  const read = async <T>(name: string) => JSON.parse(gunzipSync((await prepared(`${name}.json`))!.bytes).toString()) as T;
  ({ maps } = await read<{ maps: MapOf[] }>("maps"));
  [foes, npcs, items, rows] = await Promise.all([read<Foes>("foes"), read<Npcs>("npcs"), read<Items>("items"), read<NickRow[]>("nick")]);
  weeks = await Promise.all(WISHES.map((it) => read<NickWeek>(`nick-${it.at}`)));
}, 240_000);

const at = (time: string) => wishAt(Date.parse(time)).wish;

// https://wiki.guildwars.com/wiki/Nicholas_the_Traveler/Cycle
test("a new set comes on Monday at 15:00 UTC, and all of them begin again after 137 weeks", () => {
  expect(at("2026-12-28T14:59:59Z")).toMatchObject({ item: "Water Djinn Essence", amount: 1, map: "Turai's Procession" });
  expect(at("2026-12-28T15:00:00Z")).toMatchObject({ item: "Guardian Moss", amount: 1, map: "Maishang Hills" });
  expect(at("2027-01-04T14:59:59Z").item).toBe("Guardian Moss");
  expect(at("2027-01-04T15:00:00Z")).toMatchObject({ item: "Dwarven Ale", amount: 6, map: "The Floodplain of Mahnkelon" });
  expect(WISHES).toHaveLength(137);
  expect(at("2027-02-22T15:00:00Z").at).toBe(0);
  expect(at("2024-07-08T15:00:00Z").at).toBe(0);
  // Before the first known week as well
  expect(at("2024-07-08T14:59:59Z")).toBe(WISHES.at(-1));
});

test("the bot for Nicholas has the same weeks, places and known farms", () => {
  const text = readFileSync(resolve(import.meta.dirname, "../../../bots/farms/nicholas_weeks.py"), "utf8");
  const all = (pattern: RegExp) => [...text.matchAll(pattern)].map(([, ...parts]) => parts);
  const mapCalled = (name: string) => areaCalled(maps, name).map?.id;
  const ofBot = all(/^ {4}Week\("(.+?)", \d+, (\d+), (\d+), "(.+?)"\),$/gm);
  expect(ofBot).toEqual(WISHES.map(({ item, amount, map }) => [item, String(amount), String(mapCalled(map)), map]));
  const places = all(/^ {4}(\d+): \((-?\d+), (-?\d+)\),/gm).map(([map, x, y]) => [map, [Number(x), Number(y)]]);
  expect(Object.fromEntries(places)).toEqual(PLACES);
  // The bot does not play missions
  const known = Object.entries(KNOWN).map(([item, farms]) => [item, [...new Set(farms.flatMap((it) => mapCalled(it.map) ?? []))].join(", ")]);
  expect(Object.fromEntries(all(/^ {4}"(.+?)": \[(.+?)\],/gm))).toEqual(Object.fromEntries(known.filter(([, farms]) => farms !== "")));
});

test("the address of a week has its Monday, and any other day leads there too", () => {
  const monday = Date.parse("2027-01-04T15:00:00Z");
  expect(dayOfWeek(monday)).toBe("2027-01-04");
  expect([weekFrom("2027-01-04"), weekFrom("2027-01-10")]).toEqual([monday, monday]);
  expect(["soon", "2027-13-01", "", null].map(weekFrom)).toEqual([null, null, null, null]);
});

test("the list has the running week, and of all others when they come the next time", () => {
  const now = Date.parse("2027-01-01T12:00:00Z");
  const from = (item: string) => dayOfWeek(startOf(WISHES.find((it) => it.item === item)!, now));
  // Water Djinn Essence was there a week before Guardian Moss, so it comes 136 weeks after it
  expect(["Guardian Moss", "Dwarven Ale", "Roaring Ether Heart", "Water Djinn Essence"].map(from)).toEqual(["2026-12-28", "2027-01-04", "2027-02-22", "2029-08-06"]);
});

test("what a collector gives for loot is farmed as that loot", () => {
  const farmed = (item: string) => {
    const { item: loot, each } = farmedFor(item, foes.foes, npcs.npcs);
    return [loot, each];
  };
  // https://wiki.guildwars.com/wiki/Bowl_of_Skalefin_Soup, /Drake_Kabob and /Pahnai_Salad
  expect(farmed("Bowl of Skalefin Soup")).toEqual(["Skale Fin", 2]);
  expect(farmed("Drake Kabob")).toEqual(["Chunk of Drake Flesh", 1]);
  expect(farmed("Pahnai Salad")).toEqual(["Iboga Petal", 2]);
  expect(farmed("Guardian Moss")).toEqual(["Guardian Moss", 1]);
});

test("every farm from the wiki is for a wanted item, on a map that we have and from an outpost that is there", () => {
  const wanted = new Set(WISHES.flatMap(({ item }) => [item, farmedFor(item, foes.foes, npcs.npcs).item]));
  const outposts = new Set([...OUTPOSTS.values()].map((it) => slugOf(it.name)));
  const isMap = (name: string) => areaCalled(maps, name).map !== null || maps.some((it) => it.what === "mission" && slugOf(it.name) === slugOf(name));
  expect(Object.keys(KNOWN).filter((it) => !wanted.has(it))).toEqual([]);
  const all = Object.values(KNOWN).flat();
  expect(all.filter((it) => !isMap(it.map)).map((it) => it.map)).toEqual([]);
  expect(all.filter((it) => it.from !== undefined && !outposts.has(slugOf(it.from))).map((it) => it.from)).toEqual([]);
});

const waysOf = (farm: FarmOfNick) => (farm.kind === "ours" ? [] : [farm.way]);

test("every week says how to get the set and how to reach Nicholas", () => {
  expect(rows.map((it) => it.at)).toEqual(WISHES.map((it) => it.at));
  expect(weeks.filter((it) => it.farms.length === 0 && !it.made && !it.sold && !it.isTraded).map((it) => it.item)).toEqual([]);
  // Only the Underworld has no exit that leads there
  const lost = weeks.flatMap((it) => [it.way, ...it.farms.flatMap(waysOf)]).filter((it) => it.from === null);
  expect([...new Set(lost.map((it) => it.legs.at(-1)!.name))]).toEqual(["The Underworld"]);
  // He is on the last map of the way
  expect(weeks.map((it) => slugOf(it.way.legs.at(-1)!.name))).toEqual(WISHES.map((it) => slugOf(it.map)));
});

test("the way leads from outposts through exits that are really there", () => {
  const { way } = weeks.find((it) => it.item === "Gruesome Ribcage")!;
  // https://wiki.guildwars.com/wiki/Gruesome_Ribcage also goes through Flame Temple Corridor
  expect([way.from, ...way.legs.map((it) => it.name)]).toEqual(["Grendich Courthouse", "Diessa Lowlands", "Flame Temple Corridor", "Dragon's Gullet"]);
  expect(way.legs.map((it) => it.line.length > 1)).toEqual([true, true, false]);
});

test("where his place is known, one can walk there from the outpost that is nearest to it", () => {
  const maps = weeks.map((it) => it.way.legs.at(-1)!.map);
  expect(Object.keys(PLACES).filter((it) => !maps.includes(Number(it)))).toEqual([]);
  // A place from a picture can be a little beside the ground, but nobody may stand behind a wall or on another map
  const ends = weeks.flatMap(({ item, place, way }) => (place ? [{ item, away: away(place, way.legs.at(-1)!.line.at(-1) ?? [Infinity, 0]) }] : []));
  expect(ends).toHaveLength(Object.keys(PLACES).length);
  expect(ends.filter((it) => it.away > 300)).toEqual([]);
  // The dots on https://wiki.guildwars.com/wiki/File:Nicholas_the_Traveler_Maishang_Hills_map.jpg begin there, and not at Gyala Hatchery
  expect(weeks.find((it) => it.item === "Guardian Moss")!.way.from).toBe("Eredon Terrace");
});

test("solo farms come first, and the list says where the first one is", () => {
  for (const { farms, farm, isSolo: alone, item } of weeks) {
    const solos = farms.map(isSolo);
    expect(solos, item).toEqual(solos.toSorted((a, b) => Number(b) - Number(a)));
    expect([farm, alone], item).toEqual([farms[0]?.where ?? null, solos[0] ?? false]);
  }
});

test("the page knows all places of our own farms", () => {
  const ours = weeks.flatMap((it) => it.farms).filter((it) => it.kind === "ours");
  expect(ours.length).toBeGreaterThan(0);
  // The routes of the category for him are in one of his weeks
  const forHim = Object.keys(OF_OURS).filter((it) => OF_OURS[it]!.includes("nicholas"));
  expect(forHim.filter((id) => !ours.some((it) => it.id === id))).toEqual([]);
  for (const { id, legs, first, places } of ours) {
    const asked = [...legs.map((it) => keyOfPlace(it.map, it.town)), ...(first ? [keyOfPlace(first.map)] : [])];
    expect(asked.filter((it) => !(it in places)), id).toEqual([]);
  }
});

test("the simulated solo farms have a build that is still there, and begin at the exit of their outpost", async () => {
  const { builds } = await loadPresets();
  for (const [item, solos] of Object.entries(SOLOS)) {
    expect(items.items.some((it) => it.name === item), item).toBe(true);
    for (const { name, page, profession, map, outpost, steps, runs, lived } of solos) {
      expect(builds.some((it) => it.name === name && it.page === page && it.build.profession === profession), `${item}: ${name}`).toBe(true);
      const entrance = maps.find((it) => it.id === map)?.from?.find((it) => it.outpost === outpost);
      expect(entrance, `${item}: ${map} from ${outpost}`).toBeDefined();
      expect(steps.flat().length, item).toBeGreaterThan(0);
      expect(lived / runs, `${item}: ${name}`).toBeGreaterThanOrEqual(0.8);
    }
  }
});

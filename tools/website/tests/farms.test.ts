import { expect, test } from "vitest";
import type { Trip } from "../src/community/routes";
import { droppersOf, farmsOf, itemsOf, itemsOn, mapRows, preyOf, ranked, tripRows } from "../src/farm-finder/farms";
import { HUNTS, IN_WAVES, ROUNDS, SAME_FARM } from "../src/farm-finder/hunts";
import type { FoeOf, MapOf, RunOf } from "../src/site/data";
import { OURS } from "../server/ours";

const map = (id: number, name: string) => ({ id, name, slug: name.toLowerCase(), what: null }) as MapOf;
const maps = new Map([map(1, "Bazaar"), map(2, "Tunnels"), map(3, "Crater")].map((it) => [it.id, it]));
const run = (map: number, seconds: number, more: Partial<RunOf> = {}): RunOf => ({ map, seconds, party: 8, killed: 100, coins: 0, items: {}, ...more });
const foe = (name: string, drops: string[], spots: FoeOf["spots"]) => ({ slug: name, name, drops: drops.map((it) => [it]), spots, places: [] }) as unknown as FoeOf;

test("a farm is the average of its runs, and its numbers are for an hour", () => {
  // One run without any gold: that counts too
  const farms = farmsOf([run(1, 1_000, { items: { gold: 3 }, coins: 500 }), run(1, 2_000, { items: { white: 4 }, killed: 200 }), run(2, 1_800, { items: { gold: 1 } })], maps);
  expect(farms[0]).toMatchObject({ runs: 2, seconds: 1_500, killed: 150, coins: 250, items: { gold: 1.5, white: 2, blue: 0 } });
  const rows = ranked(mapRows(farms, maps, null), "gold");
  // 1.5 in 25 minutes, and 1 in 30
  expect(rows.map((it) => [it.name, it.gold])).toEqual([["Bazaar", 3.6], ["Tunnels", 2]]);
  // 150 foes in 25 minutes are more than 100 in 30
  expect(rows.map((it) => it.foes)).toEqual([360, 200]);
});

test("for one item only maps with foes that drop it count, also those that nobody has recorded as a whole", () => {
  const foes = [
    foe("thief", ["Idol", "Cloth"], [[1, 1, 26, 0, 0], [1, 1, 26, 1, 1], [3, 1, 26, 0, 0], [2, 0, 20, 0, 0]]),
    foe("healer", ["Idol"], [[3, 1, 26, 0, 0], [3, 1, 26, 1, 1]]),
    foe("wolf", ["Fur"], [[2, 1, 5, 0, 0]]),
  ];
  const droppers = droppersOf({ name: "Idol" }, { foes });
  // The thief of the Tunnels only stands there in normal mode
  expect([...droppers]).toEqual([[1, 2], [3, 3]]);
  const rows = ranked(mapRows(farmsOf([run(1, 1_800), run(2, 1_800)], maps), maps, droppers), "item");
  expect(rows.map((it) => [it.name, it.droppers, it.item])).toEqual([["Bazaar", 2, 4], ["Crater", 3, null]]);
  expect(itemsOn(3, { foes })).toEqual([["Idol", 3], ["Cloth", 1]]);
});

const trip = (id: string, more: Partial<Trip> = {}): Trip => ({ id, name: id, by: "admin", isOurs: true, about: "", maps: [1], mode: "hard", seconds: 90, party: 2, legs: [{ map: 1, parts: [{ do: "walk", points: [[0, 0], [10_000, 0]] }] }], ...more });
const NOBODY = { foes: { foes: [], places: [] }, runs: { runs: [], parts: [] } };

test("a bot that nobody has recorded gets as many foes and gold items as its way is good for", () => {
  // Two close to the place where it fights, one too far away, one on another map, and one that is only there in normal mode
  const mantid = foe("Mantid", ["Pincer"], [[1, 1, 26, 10_000, 500], [1, 1, 26, 9_500, 0], [1, 1, 26, 10_000, 1_100], [2, 1, 26, 10_000, 0], [1, 0, 20, 10_000, 0]]);
  const fights = trip("fights", { legs: [{ map: 1, parts: [{ do: "walk", points: [[0, 0]] }, { do: "fight", points: [[10_000, 0]] }] }] });
  // 8 people killed 100 foes, and 1 gold item was for the player: 0.08 for each foe
  const files = { foes: { foes: [mantid], places: [] }, runs: { runs: [run(1, 1_800, { items: { gold: 1 } })], parts: [] } };
  const [row] = tripRows([fights], files, null);
  // 2 foes in 90 seconds are 80 in an hour, and with 0.08 for each one there are 6.4 gold items for two people
  expect(row).toMatchObject({ key: "route-fights", sort: "known", recorded: null, killed: 2, foes: 80, coins: null });
  expect(row!.gold).toBeCloseTo(3.2);
  // The recorded runs are all in hard mode, and nobody knows how many share the items if any party will do
  expect(tripRows([{ ...fights, mode: "normal" }], files, null)[0]).toMatchObject({ killed: 1, gold: null });
  expect(tripRows([{ ...fights, party: null }], files, null)[0]!.gold).toBeNull();
  // Who has drawn a way can say how far it is about foes
  const wide = trip("wide", { isOurs: false, legs: [{ map: 1, parts: [{ do: "pull", points: [[10_000, 0]], reach: 1_248 }] }] });
  expect(tripRows([wide], files, null)[0]).toMatchObject({ sort: "drawn", killed: 3 });
});

test("a bot that only runs kills nobody, and is after whoever has the item if it hunts them", () => {
  const files = {
    ...NOBODY,
    foes: {
      foes: [foe("Sensali Claw", ["Feather"], [[1, 1, 26, 5_000, 900], [1, 1, 26, 5_000, 1_100]]), foe("Raptor", ["Bone"], []), foe("Thief", ["Feather", "Bone"], [[1, 1, 26, 5_000, 0]])],
      places: [],
    },
  };
  // The thief stands on the way too, but the bot is not after him
  const all = [trip("runs"), trip("feathers"), trip("raptors")];
  expect(tripRows(all, files, null).map((it) => it.killed)).toEqual([null, 1, null]);
  expect(tripRows(all, files, { name: "Feather" }).map((it) => [it.name, it.droppers, it.item])).toEqual([["feathers", 1, 40]]);
  // Nobody has recorded a raptor, but it is known what they drop
  expect(tripRows(all, files, { name: "Bone" }).map((it) => [it.name, it.droppers])).toEqual([["raptors", null]]);
  expect(itemsOf(preyOf(all[2]!, files.foes)!)).toEqual([["Bone", 0]]);
  // What somebody has drawn can have the address of a bot, but not its foes
  expect(preyOf({ ...all[1]!, isOurs: false }, files.foes)).toBeNull();
});

test("a bot with several rounds in a run kills its foes in each one, and who comes in waves is not counted", () => {
  const files = { ...NOBODY, foes: { foes: [foe("Am Fah Healer", ["Cape"], [[1, 1, 26, 5_000, 0], [1, 1, 26, 6_000, 0]]), foe("Outcast Warrior", ["Cape"], [[1, 1, 26, 5_000, 0]])], places: [] } };
  // 4 rounds with 2 foes, in half an hour
  const all = [trip("am-fah-600-spirit-bond", { seconds: 1_800 }), trip("outcast-halcyon")];
  expect(tripRows(all, files, { name: "Cape" }).map((it) => [it.killed, it.foes, it.droppers, it.item])).toEqual([[8, 16, 8, 16], [null, null, null, null]]);
});

test("a recorded run of a part of the map counts for the bot that it fits", () => {
  const runs = { runs: [], parts: [run(1, 60, { party: 2, killed: 18, coins: 100, items: { gold: 1 } }), run(1, 60, { killed: 50 }), run(1, 600, { party: 2 })] };
  const [bot, longer, theirs] = tripRows([trip("bot"), trip("longer", { seconds: 2_000 }), trip("theirs", { isOurs: false })], { ...NOBODY, runs }, null);
  // It took a minute until the last one was dead, and a minute and a half with the way back
  expect(bot).toMatchObject({ recorded: { runs: 1, killed: 18 }, seconds: 90, foes: 720, gold: 40, coins: 4_000 });
  expect([longer!.recorded, theirs!.recorded]).toEqual([null, null]);
});

test("what is known comes first, and then the short ones", () => {
  const rows = [...tripRows([trip("long", { seconds: 600 }), trip("short"), trip("any", { seconds: null })], NOBODY, null), ...mapRows(farmsOf([run(1, 1_000)], maps), maps, null)];
  expect(ranked(rows, "gold").map((it) => it.name)).toEqual(["Bazaar", "short", "long", "any"]);
});

test("a farm that can be done in several ways is in the list once", () => {
  // Somebody else can call a way like one of ours, and that is a farm of its own
  const rows = tripRows([trip("feathers"), trip("feathers-assassin"), trip("kappa"), trip("feathers-assassin", { isOurs: false })], NOBODY, null);
  expect(rows.map((it) => [it.name, it.sort, it.others.map((other) => other.id)])).toEqual([
    ["feathers", "known", ["feathers-assassin"]],
    ["kappa", "known", []],
    ["feathers-assassin", "drawn", []],
  ]);
});

test("all that is written down about farms belongs to one of our bots", () => {
  const ids = OURS.routes.map((it) => it.id);
  expect([...Object.keys(HUNTS), ...Object.keys(ROUNDS), ...IN_WAVES, ...Object.entries(SAME_FARM).flat()].filter((it) => !ids.includes(it))).toEqual([]);
});

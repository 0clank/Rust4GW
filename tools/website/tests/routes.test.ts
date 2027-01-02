import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { beforeAll, beforeEach, expect, test } from "vitest";
import { legsOfWay } from "../src/community/drawn";
import { frameOf, hasPicture } from "../src/community/legs";
import { placesFrom } from "../src/community/places";
import { lineOf, linesOf, mapsOf } from "../src/community/routes";
import { farmedBy, farmedInWords, OF_OURS } from "../src/community/farmed";
import type { Point, Way } from "../src/route-planner/way";
import { OURS } from "../server/ours";
import { campaignRoute, listRoutes, listTrips, withUnseen } from "../server/routes";
import { give } from "../server/given";
import { sharedRoutes } from "../server/shared-routes";
import { oneShared, share, takeBack } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { given, shared, user } from "../server/store/tables";
import { game, player, skill, team } from "./facts";

const BOTS = join(import.meta.dirname, "../../../bots");
const { routes } = OURS;
const of = (id: string) => routes.find((it) => it.id === id)!;

interface BotFile {
  actions?: { do: string; at?: number[]; points?: number[][]; map?: string }[];
  script?: string;
  variants?: { name: string; script?: string }[];
}
/** One that only crafts stays where it is. */
const goesSomewhere = ({ script, actions }: BotFile) => script !== undefined || (actions ?? []).some((it) => it.at || it.points || it.map);
const textOf = (file: string) => readFileSync(join(BOTS, file), "utf8").replaceAll("\r\n", "\n");

test("every bot that goes somewhere is among the routes, as it is now", () => {
  // They go wherever something is left to do
  const without = ["farms/nicholas_the_traveler", "titles/cartographer", "titles/cartographer_vanquish", "titles/vanquisher"];
  const files = ["farms", "runs", "missions", "campaign", "titles"].flatMap((folder) =>
    readdirSync(join(BOTS, folder), { recursive: true, encoding: "utf8" })
      .filter((it) => it.endsWith(".json"))
      .map((it) => join(folder, it.slice(0, -".json".length)).replaceAll("\\", "/")),
  );
  const bots = files.filter((it) => !without.includes(it)).flatMap((file) => {
    const text = textOf(`${file}.json`);
    const bot = JSON.parse(text) as BotFile;
    return goesSomewhere(bot) ? [{ file, text, bot }] : [];
  });
  const old = bots.filter(({ file, text, bot }) => {
    const folder = file.slice(0, file.lastIndexOf("/"));
    const scripts = new Set([bot.script, ...(bot.variants ?? []).map((it) => it.script)].filter((it) => it !== undefined));
    const marks = [text, ...[...scripts].map((it) => text + textOf(`${folder}/${it}`))].map((it) => createHash("sha256").update(it).digest("hex").slice(0, 10));
    const own = routes.filter((it) => it.file === file);
    return own.length === 0 || own.some((it) => !marks.includes(it.of));
  });
  expect(old.map((it) => it.file), "Run python3 tools/website/scripts/bot-routes/trace.py").toEqual([]);
  expect(new Set(routes.map((it) => it.id)).size).toBe(routes.length);
  expect(routes.filter((it) => it.legs.length === 0).map((it) => it.id)).toEqual([]);
});

test("a route has the way of its bot, and what it does before the first run", () => {
  const mantids = of("mantids");
  // bots/farms/mantids.json: out of Nahpui Quarter into Wajjun Bazaar, and once back in
  expect(mantids.legs.map((it) => [it.map, it.town])).toEqual([[216, true], [239, false]]);
  expect(mantids.first).toEqual({ map: 239, points: [[9100, -19600], [9100, -20500]] });
  expect(mantids.legs[1]!.steps.map((it) => it.name).slice(0, 3)).toEqual(["Running to the mantids", "The hero stays behind", "Pulling the first group"]);
  // The way of the player does not lead to where the hero waits
  expect(lineOf(mantids.legs[1]!.steps)).not.toContainEqual([9000, -19500]);
  // bots/farms/raptors.py goes in and out by itself
  expect(of("raptors").first?.map).toBe(501);
});

test("a route over several maps is told map by map, and where its later runs begin", () => {
  // bots/farms/vaettirs.py: from Longeye's Ledge through Bjora Marches, and between the rounds out of Jaga Moraine and back in
  const vaettirs = of("vaettirs");
  expect(vaettirs.legs.map((it) => it.map)).toEqual([650, 482, 546, 482]);
  expect(vaettirs.again).toBe(2);
  expect(mapsOf(vaettirs.legs)).toEqual([482, 546]);
  // The ground of all its maps is known, also of the levels of Slavers' Exile
  expect(withUnseen(of("vsf-perma-tank")).unseen).toEqual({});
});

/** From a point to the nearest one on a line. */
const awayFrom = (line: readonly Point[], [x, y]: Point): number =>
  Math.min(
    ...line.map(([toX, toY], at) => {
      const [fromX, fromY] = line[at - 1] ?? [toX, toY];
      const long = (toX - fromX) ** 2 + (toY - fromY) ** 2;
      const part = long === 0 ? 0 : Math.min(1, Math.max(0, ((x - fromX) * (toX - fromX) + (y - fromY) * (toY - fromY)) / long));
      return Math.hypot(fromX + (toX - fromX) * part - x, fromY + (toY - fromY) * part - y);
    }),
  );

test("each map of our routes has its way on foot, past all places of the bot", () => {
  const wrong = OURS.routes.flatMap(({ id, legs }) =>
    legs.flatMap((leg) => {
      const places = lineOf(leg.steps);
      // Foes behind a wall are hit from the other side of it: BESIDE in apps/mcp/src/ways.rs, and a square more
      const isMissed = (at: Point) => !leg.walk?.lines.some((line) => awayFrom(line, at) < 1_600);
      return places.some(isMissed) ? [`${id}: ${leg.map}`] : [];
    }),
  );
  expect(wrong, "Run python3 tools/website/scripts/bot-routes/trace.py").toEqual([]);
});

test("a way begins at the exit through which the player comes in", () => {
  // From Kaineng Center to the tunnel in Bukdek Byway. connections.txt: 194 3139 -4695 240 -6677 20382
  const [, byway, tunnels] = of("kaineng-to-boreal-station").legs;
  expect(byway).toMatchObject({ map: 240, walk: { in: true } });
  const [line] = linesOf(byway!);
  expect([line![0], line!.at(-1)]).toEqual([[-6_677, 20_382], [-10_103, 16_493]]);
  expect(line!.length).toBeGreaterThan(2);
  // Somebody brings the player into the tunnels
  expect(tunnels!.walk!.in).toBeUndefined();
});

test("a mission is walked on its own ground, and its outpost on another one with the same number", () => {
  // Gate of Pain is played in the Domain of Pain, and its outpost is at the Gate of Torment
  const [outpost, mission] = of("gate-of-pain").legs;
  expect([outpost, mission]).toMatchObject([{ map: 494, town: true, walk: { outpost: true } }, { map: 494, town: false }]);
  expect(mission!.walk!.outpost).toBeUndefined();
  // Without ground, no place could be reached from the one before
  expect(mission!.walk!.lines.length).toBeLessThan(lineOf(mission!.steps).length / 2);
});

test("a map has a picture if there is a way to see on it", () => {
  const leg = (town: boolean, points: Point[], outpost = false) => ({ map: 1, town, steps: [{ parts: [{ do: "walk" as const, points: points.slice(-1) }] }], walk: { ...(outpost ? { outpost } : {}), lines: [points] } });
  const [one, two, three]: Point[][] = [[[0, 0]], [[0, 0], [1, 1]], [[0, 0], [1, 1], [2, 0]]];
  const [known, unknown] = [{ hasGround: true }, { hasGround: false }];
  expect([hasPicture(leg(false, one!), known), hasPicture(leg(true, one!), known), hasPicture(leg(true, two!), known)]).toEqual([true, false, true]);
  // Without its ground, only a longer way says something
  expect([hasPicture(leg(false, two!), unknown), hasPicture(leg(false, three!), unknown), hasPicture(leg(true, three!), unknown)]).toEqual([false, true, false]);
  // The outpost of a mission has ground of its own
  expect(hasPicture(leg(true, two!, true), unknown)).toBe(true);
});

test("the picture of a route has all its points in it, also of one that goes straight ahead", () => {
  const { west, north, width, height } = frameOf([[0, 0], [30_000, 0]]);
  expect([west, west + width]).toEqual([-1_500, 31_500]);
  expect(width / height).toBeCloseTo(2.2);
  expect(north - height / 2).toBeCloseTo(0);
});

let store: Store;
beforeAll(async () => void (store = await openOwn()));
beforeEach(async () => {
  await store.delete(user);
  await store.delete(given);
  await store.insert(user).values(["ann", "bob"].map((id) => ({ id, name: id.toUpperCase(), email: `${id}@mail.example` })));
});

const members = () => team([player("ritualist", { skills: [skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0, 0] })]);
const way: Way = {
  name: "Short",
  map: 239,
  mode: "hard",
  from: 216,
  isStill: false,
  team: members(),
  steps: [
    { name: "", parts: [{ do: "walk", points: [[0, 0], [2_880, 0]] }] },
    { name: "Kill", parts: [{ do: "fight", at: [2_880, 0] }, { do: "wait", seconds: 5 }] },
  ],
};

test("what people draw is among the routes, and teams are not", async () => {
  await share(store, game, "bob", { kind: "team", content: members(), note: "" });
  const id = await share(store, game, "ann", { kind: "way", content: way, note: "" });
  // 2,880 at 288 a second, and 5 seconds of waiting
  expect((await listRoutes(store, "ann")).rows).toMatchObject([{ id, name: "Short", by: "ANN", isMine: true, isOurs: false, gives: [], maps: [239], classes: ["ritualist"], seconds: 15 }]);
  expect((await listRoutes(store, null)).rows[0]!.isMine).toBe(false);
  // Whoever shares one says what it is for, now or later
  await share(store, game, "ann", { kind: "way", content: { ...way, gives: "chests" }, note: "" });
  expect((await listRoutes(store, null)).rows).toMatchObject([{ id, gives: ["chests"] }]);
  await share(store, game, "ann", { kind: "way", content: { ...way, gives: "toString" }, note: "" });
  expect((await listRoutes(store, null)).rows).toMatchObject([{ id, gives: [] }]);

  await store.update(shared).set({ isHidden: true });
  expect((await listRoutes(store, "ann")).rows).toEqual([]);
});

test("each farm of our bots has a category, and those that the window has under Titles are for titles", () => {
  const farms = routes.filter((it) => it.kind !== "campaign");
  expect(Object.keys(OF_OURS).sort()).toEqual(farms.map((it) => it.id).sort());
  const categoryOf = (file: string) => (JSON.parse(textOf(`${file}.json`)) as { category: string }).category;
  const forTitles = farms.filter((it) => farmedBy(it.id)[0] === "titles").map((it) => it.id);
  expect(forTitles).toEqual(farms.filter((it) => categoryOf(it.file) === "Titles").map((it) => it.id));
  // Seven vanquishes, and Deldrimor, LDOA, Lightbringer, and Lightbringer & Sunspear
  expect(forTitles).toHaveLength(11);
  expect(farmedInWords(farmedBy("raptors"))).toBe("gold and loot, titles and gifts for Nicholas");
});

test("the farms and vanquishes of our bots are shared like all others, and keep their addresses", async () => {
  await give(store, sharedRoutes());
  const { rows } = await listRoutes(store, null);
  // Quests and missions are in the campaign
  expect(rows.map((it) => it.id).sort()).toEqual(routes.filter((it) => it.kind !== "campaign").map((it) => it.id).sort());
  // bots/farms/mantids.json and bots/farms/vaettirs.py
  expect(rows.find((it) => it.id === "mantids")).toMatchObject({ name: "Mantids", by: "admin", isOurs: true, gives: ["materials", "weapons"], maps: [239], seconds: of("mantids").minutes! * 60 });
  expect(rows.find((it) => it.id === "vaettirs")!.maps).toEqual([482, 546]);
  expect(rows.find((it) => it.id === "ferndale")).toMatchObject({ gives: ["titles"], mode: "hard" });
  expect((await oneShared(store, "mantids", null))!.content).toEqual(of("mantids"));
  // The farm finder has the recorded runs of whole maps for the vanquishes
  const { trips } = await listTrips(store);
  expect([trips.length, trips.every((it) => it.isOurs)]).toEqual([routes.filter((it) => it.kind === "farm").length, true]);
  expect(trips.find((it) => it.id === "mantids")).toMatchObject({ by: "admin", party: of("mantids").size, legs: [{ map: 239, walk: of("mantids").legs[1]!.walk }] });

  await takeBack(store, "admin", "mantids");
  expect([(await listRoutes(store, null)).rows, (await listTrips(store)).trips].map((all) => all.some((it) => it.id === "mantids"))).toEqual([false, false]);
  expect([campaignRoute("mantids"), campaignRoute("gate-of-pain")!.route.kind]).toEqual([null, "campaign"]);
});

/** Out of Ran Musu Gardens, through Kinya Province and its exit at 16860, 1188 to Sunqua Vale, where one comes out at -20004, 7332. */
const overTwo: Way = {
  ...way,
  name: "Two maps",
  map: 236,
  from: 251,
  steps: [
    { name: "", parts: [{ do: "walk", points: [[16_860, 4_068], [16_860, 2_628]] }, { do: "exit", at: [16_860, 1_188], map: 238 }] },
    { name: "", parts: [{ do: "walk", points: [[-20_004, 8_772]] }] },
    { name: "Kill", parts: [{ do: "fight", at: [-20_004, 10_212] }] },
  ],
};

test("a way over two maps is listed and hunted on both of them", async () => {
  await share(store, game, "ann", { kind: "way", content: overTwo, note: "" });
  // 2,880 on each map at 288 a second
  expect((await listRoutes(store, null)).rows[0]).toMatchObject({ name: "Two maps", maps: [236, 238], seconds: 20 });
  const { trips } = await listTrips(store);
  expect(trips[0]).toMatchObject({ maps: [236, 238], seconds: 20 });
  expect(trips[0]!.legs.map(({ map, parts }) => [map, parts.map((it) => it.do)])).toEqual([[236, ["walk", "exit"]], [238, ["walk", "fight"]]]);
});

const placeOf = placesFrom([], { 236: { name: "Kinya Province", region: null, campaign: null }, 238: { name: "Sunqua Vale", region: null, campaign: null } });

test("each map of a shared way has its own steps", () => {
  const legs = legsOfWay(game, overTwo, placeOf, [16_860, 9_000]);
  expect(legs.map((it) => [it.map, it.town])).toEqual([[251, true], [236, false], [238, false]]);
  expect(legs.map((it) => it.steps.map((step) => step.name))).toEqual([[], ["Go to Sunqua Vale"], ["Run in from Kinya Province", "Kill"]]);
  expect(legs[1]!.steps[0]).toMatchObject({ about: "through the exit at 16860, 1188" });
  // From the outpost, and on the next map from where that exit leads to: connections.txt
  expect(legs[1]!.walk).toEqual({ in: true, lines: [[[16_860, 9_000], [16_860, 4_068], [16_860, 2_628], [16_860, 1_188]]] });
  expect(legs[2]!.walk).toEqual({ in: true, lines: [[[-20_004, 7_332], [-20_004, 8_772], [-20_004, 10_212]]] });
});

test("a shared way is shown with its outpost, its places and its steps", () => {
  const [outpost, leg] = legsOfWay(game, way, placeOf, null);
  expect(outpost).toMatchObject({ map: 216, town: true });
  expect(leg!.steps.map((it) => it.name)).toEqual(["Run in from Nahpui Quarter", "Kill"]);
  expect(leg!.steps[1]).toMatchObject({ about: "all at 2880, 0, wait 5 s", parts: [{ do: "fight", points: [[2_880, 0]] }] });
});

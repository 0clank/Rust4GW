import { resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { beforeAll, beforeEach, expect, test } from "vitest";
import type { z } from "zod";
import { answerApi, type Around } from "../server/api/api";
import { ENDPOINTS, type Sources } from "../server/api/endpoints";
import { openApi } from "../server/api/openapi";
import { knownFor } from "../server/known";
import { boardOf, collect, placesOf, sums } from "../server/leaderboard";
import { Limit } from "../server/limits";
import { overallOf, standings } from "../server/overall";
import { preparedFiles } from "../server/prepared";
import { share } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { user } from "../server/store/tables";
import { fieldsOf, type Schema } from "../src/api/schema";
import type { Files } from "../src/site/data";
import { game, player, skill, team } from "./facts";

const HOME = "https://builds.example.com";
const files = preparedFiles(resolve(import.meta.dirname, "../../.."));
const read = async (name: string) => {
  const file = await files(`${name}.json`);
  return file && (JSON.parse(gunzipSync(file.bytes).toString()) as unknown);
};
let store: Store;
let from: Sources;
let around: Around;
let counted: string[];

beforeAll(async () => {
  store = await openOwn();
  await store.insert(user).values({ id: "ann", name: "Annabelle", email: "ann@mail.example" });
  const spirits = team([player("ritualist", { skills: [skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0, 0] })], { name: "Annabelles secret team", map: 239, mode: "hard" });
  await share(store, game, "ann", { kind: "team", content: spirits, note: "" });
  const runs = Array.from({ length: 6 }, (_, at) => ({ seed: 1 + at, isCleared: at > 0, seconds: 1_500, deaths: at, left: 0 }));
  await collect(store, game, "v1", null, { version: "v1", map: 239, farm: null, mode: "hard", teams: [{ team: spirits, runs }] });
  const kept = new Map(await Promise.all((["maps", "foes", "items", "npcs", "pets", "quests"] as const).map(async (it) => [it as string, await read(it)] as const)));
  from = {
    file: async <K extends keyof Files>(name: K) => kept.get(name) as Files[K],
    part: async <T>(name: string) => (await read(name)) as T | null,
    facts: async () => game.facts,
    places: () => placesOf(store, game, "v1", new Map()),
    board: (place) => boardOf(store, "v1", place, new Map()),
    overall: async (which) => {
      const known = await knownFor(game);
      return overallOf(store, known, await standings(await sums(store), known, "v1"), which);
    },
  };
}, 120_000);
beforeEach(() => {
  counted = [];
  around = { ...from, database: async (name) => new Response(`the file ${name}`), who: "203.0.113.7", count: (what) => counted.push(what), asking: new Limit(1_000, 10), loading: new Limit(2, 60) };
});

const ask = (path: string, more: RequestInit = {}) => answerApi(new Request(`${HOME}/api/v1${path}`, more), path.split("?")[0]!, around);
const get = async (path: string): Promise<any> => {
  const answer = await ask(path);
  expect(answer.status, path).toBe(200);
  return answer.json();
};
const slugs = async (path: string): Promise<string[]> => (await get(path)).data.map((it: { slug: string }) => it.slug);

test.each(ENDPOINTS.map((it) => [it.path, it] as const))("%s answers its example as it is documented", async (_, { example, shape, isList }) => {
  const content = await get(example);
  expect(shape.parse(content)).toEqual(content);
  if (isList) expect(content.data.length).toBeGreaterThan(0);
});

test("everything that is in a list can be asked for, and is as documented", async () => {
  const asked = { from, origin: HOME };
  for (const [list, one] of [["/maps", "/maps/{map}"], ["/foes", "/foes/{foe}"], ["/npcs", "/npcs/{npc}"], ["/pets", "/pets/{pet}"], ["/quests", "/quests/{quest}"], ["/skills", "/skills/{skill}"]]) {
    const [all, each] = [ENDPOINTS.find((it) => it.path === list)!, ENDPOINTS.find((it) => it.path === one)!];
    const rows = (await all.answer(asked, "", {} as never)) as { slug: string }[];
    expect(new Set(rows.map((it) => it.slug)).size, list).toBe(rows.length);
    const wrong: string[] = [];
    for (const { slug } of rows) {
      const read = each.shape.safeParse(await each.answer(asked, slug, {} as never));
      if (!read.success) wrong.push(`${slug}: ${(read.error as z.ZodError).issues[0]!.path.join(".")}`);
    }
    expect(wrong, one).toEqual([]);
  }
}, 60_000);

// https://wiki.guildwars.com/wiki/Track_Down_Panaku
test("quests are found by their class and by what one gets for them", async () => {
  expect(await slugs("/quests?profession=assassin&kind=main&limit=1000")).toContain("track-down-panaku");
  expect(await slugs("/quests?profession=monk&limit=1000")).not.toContain("track-down-panaku");
  expect(await slugs("/quests?reward=healing-breeze")).toEqual(["monk-test"]);
  const { quests } = await get("/npcs/jinzo");
  expect(quests).toContainEqual({ slug: "track-down-panaku", name: "Track Down Panaku", gives: true });
});

// https://wiki.guildwars.com/wiki/Plague_Idol and https://wiki.guildwars.com/wiki/Am_Fah_Marksman
test("foes are found by what they are, do and drop", async () => {
  expect(await slugs("/foes?drops=plague-idol&q=MARKSMAN")).toEqual(["am-fah-marksman"]);
  expect(await slugs("/foes?drops=Plague Idol&q=am marks")).toEqual(["am-fah-marksman"]);
  expect(await slugs("/foes?skill=spike-trap&map=239&profession=ranger")).toContain("am-fah-marksman");
  expect(await slugs("/foes?map=wajjun-bazaar&boss=true&limit=1000")).not.toContain("am-fah-marksman");
  const { skills, spots } = await get("/foes/am-fah-marksman");
  expect(skills).toContainEqual(expect.objectContaining({ slug: "spike-trap", elite: true, onlyIf: null }));
  expect(spots).toContainEqual(expect.objectContaining({ map: 239, mode: "hard", level: 26 }));
  const idol = await get("/items/plague-idol");
  expect(idol.droppedBy.map((it: { slug: string }) => it.slug)).toContain("am-fah-marksman");
  expect(idol.takenBy.map((it: { name: string }) => it.name).sort()).toEqual(["Kegai", "Kiishen", "Magistrate Raisung", "Ohtah"]);
});

test("pictures are only links into the wiki, because we must not have a copy", async () => {
  expect((await get("/skills/signet-of-spirits")).picture).toMatch(/^https:\/\/wiki\.guildwars\.com\/images\/[0-9a-f]\/[0-9a-f]{2}\/Signet_of_Spirits\.jpg$/);
  for (const path of ["/foes?limit=1000", "/items?limit=1000", "/npcs?limit=1000", "/pets", "/skills?limit=1000"]) {
    const all: (string | null)[] = (await get(path)).data.map((it: { picture: string | null }) => it.picture);
    expect(all.filter((it) => it !== null && !it.startsWith("https://wiki.guildwars.com/images/")), path).toEqual([]);
    expect(all.some((it) => it !== null), path).toBe(true);
  }
});

test("a list comes in parts, and the address of the next one keeps what was asked", async () => {
  const first = await get("/foes?profession=ranger&limit=40");
  expect(first).toMatchObject({ offset: 0, limit: 40, next: `${HOME}/api/v1/foes?profession=ranger&limit=40&offset=40` });
  const all: string[] = [];
  for (let next: string | null = first.next, part = first; ; part = await get(next!.slice(`${HOME}/api/v1`.length)), next = part.next) {
    all.push(...part.data.map((it: { slug: string }) => it.slug));
    if (!part.next) break;
  }
  expect(all).toHaveLength(first.total);
  expect(new Set(all).size).toBe(first.total);
});

test("the ground of a map has as many squares as it says", async () => {
  const { squares, outline } = await get("/maps/239/ground");
  expect(squares.runs.reduce((sum: number, it: number) => sum + it, 0)).toBeLessThanOrEqual(squares.columns * squares.rows);
  expect(outline.path).toMatch(/^M-?\d/);
  expect((await ask("/maps/no-such-map/ground")).status).toBe(404);
});

test("whoever asks for something wrong is told what", async () => {
  const wrong = async (path: string, status: number, more?: RequestInit) => {
    const answer = await ask(path, more);
    expect(answer.status, path).toBe(status);
    // Otherwise a website could not read why
    expect(answer.headers.get("access-control-allow-origin")).toBe("*");
    return ((await answer.json()) as { error: string }).error;
  };
  expect(await wrong("/foes?colour=red", 400)).toMatch(/colour.*profession/);
  expect(await wrong("/foes?limit=5000", 400)).toContain("limit");
  expect(await wrong("/foes?boss=perhaps", 400)).toContain("boss");
  expect(await wrong("/foes?map=nowhere", 404)).toContain("nowhere");
  expect(await wrong("/foes/nobody", 404)).toContain("nobody");
  expect(await wrong("/users", 404)).toContain("/users");
  expect(await wrong("/foes/%E0%A4%A", 400)).toContain("address");
  expect(await wrong("/foes", 405, { method: "POST" })).toContain("GET");
  from.places = async () => null;
  around = { ...around, ...from };
  expect(await wrong("/leaderboards", 404)).toContain("no leaderboards");
  from.places = () => placesOf(store, game, "v1", new Map());
  expect(counted).not.toContain("users");
});

test("a leaderboard says nothing about who has shared the team", async () => {
  const board = await get("/leaderboards/wajjun-bazaar");
  expect(board).toMatchObject({ mode: "hard", teams: 1, runs: 6 });
  expect(board.best).toMatchObject([{ rank: 1, runs: 6, cleared: 5, seconds: 1_500, members: [{ profession: "ritualist", skills: [{ name: "Signet of Spirits" }] }] }]);
  const all = JSON.stringify([board, await get("/leaderboards")]);
  expect(all).not.toMatch(/annabelle|secret|mail\.example/i);
});

test("the best teams overall come by size, with where they are good", async () => {
  const { total, data } = await get("/best-teams?size=6&limit=2");
  expect(total).toBeGreaterThan(5);
  expect(data).toMatchObject([{ rank: 1 }, { rank: 2 }]);
  expect(data[0].points).toBeGreaterThanOrEqual(data[1].points);
  expect(data[0].members).toHaveLength(6);
  expect(data[0].maps.map((it: { map: string }) => it.map)).toContain("haiju-lagoon");
  expect(data[0].page).toMatch(/^https:\/\/builds\.example\.com\/leaderboard\?size=6&mode=hard&team=\w+$/);
  const missions = await get("/best-teams?on=missions&limit=1");
  expect(missions.data[0].page).toMatch(/\/leaderboard\/missions\?size=8&mode=hard&team=\w+$/);
  const rows = (await get("/leaderboards?mode=hard&limit=100")).data as { place: string; isMission: boolean }[];
  const isMission = new Map(rows.map((it) => [it.place, it.isMission]));
  expect(missions.data[0].maps.every((it: { map: string }) => isMission.get(it.map))).toBe(true);
  expect(isMission.get("wajjun-bazaar")).toBe(false);
  expect((await ask("/best-teams?size=5")).status).toBe(400);
});

test("what has not changed is not sent again, and what is long comes packed", async () => {
  const first = await ask("/foes/am-fah-marksman", { headers: { "accept-encoding": "gzip, br" } });
  expect(first.headers.get("content-encoding")).toBe("gzip");
  expect(JSON.parse(gunzipSync(Buffer.from(await first.arrayBuffer())).toString())).toEqual(await get("/foes/am-fah-marksman"));
  const again = await ask("/foes/am-fah-marksman", { headers: { "if-none-match": first.headers.get("etag")! } });
  expect(again.status).toBe(304);
  expect(await again.text()).toBe("");
});

test("nobody can ask without end, and even less for the large files", async () => {
  expect(await (await ask("/databases/ground.db")).text()).toBe("the file ground");
  expect((await ask("/databases/world.db")).headers.get("content-disposition")).toContain("world.db");
  const third = await ask("/databases/world.db");
  expect([third.status, third.headers.get("retry-after")]).toEqual([429, "3600"]);
  around.asking = new Limit(1, 10);
  expect((await ask("/pets")).status).toBe(200);
  expect((await ask("/pets")).status).toBe(429);
  expect(counted).toEqual(["databases", "databases", "pets"]);
});

test("the description for programs has each part of the API, with types that a page can show", () => {
  const { paths, servers } = openApi(`${HOME}/api/v1`);
  expect(servers).toEqual([{ url: `${HOME}/api/v1` }]);
  expect(Object.keys(paths)).toEqual([...ENDPOINTS.map((it) => it.path), "/databases/world.db", "/databases/ground.db"]);
  const foe = paths["/foes/{foe}"] as { get: { parameters: unknown[]; responses: { 200: { content: { "application/json": { schema: Schema } } } } } };
  expect(foe.get.parameters).toEqual([{ name: "foe", in: "path", required: true, description: "The slug of a foe", schema: { type: "string" }, example: "am-fah-marksman" }]);
  const fields = fieldsOf(foe.get.responses[200].content["application/json"].schema);
  const type = (name: string) => fields.find((it) => it.name === name)?.type;
  expect([type("name"), type("creature"), type("armorLevel"), type("skills"), type("armies"), type("mode")]).toEqual(["text", "text or nothing", "whole number or nothing", "list of objects", "list of texts", "normal, hard"]);
  expect(fields.filter((it) => it.type.includes("anything"))).toEqual([]);
});

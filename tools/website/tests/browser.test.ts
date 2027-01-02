import { mkdir, mkdtemp, rm, utimes, writeFile } from "node:fs/promises";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import initSqlJs, { type Database, type SqlJsStatic } from "sql.js";
import { toNodeHandler } from "srvx/node";
import { afterAll, beforeAll, expect, test } from "vitest";
import { answerFile, filesForBrowser } from "../server/browser";
import { playAll, playersFor, playOnce, type Player } from "../src/build-editor/browser";
import type { Order, Told } from "../src/build-editor/player";
import type { Line } from "../src/build-editor/runs";

let home: string;
let server: Server;
let address: string;
let sql: SqlJsStatic;

const write = async (name: string, bytes: string | Uint8Array) => {
  await mkdir(dirname(join(home, name)), { recursive: true });
  await writeFile(join(home, name), bytes);
};
const database = (text: string): Uint8Array => {
  const db = new sql.Database();
  db.run(text);
  return db.export();
};
const get = (name: string, headers: Record<string, string> = {}) => fetch(`${address}/${name}`, { headers });
const ask = async (name: string, question: string) => {
  const db: Database = new sql.Database(new Uint8Array(await (await get(name)).arrayBuffer()));
  return db.exec(question)[0]?.values.flat() ?? [];
};

beforeAll(async () => {
  sql = await initSqlJs();
  home = await mkdtemp(join(tmpdir(), "browser-test-"));
  const ground = ["ground_link", "ground_height", "ground_piece"].map((it) => `CREATE TABLE ${it} (map); INSERT INTO ${it} VALUES (1), (2), (3);`);
  await write("world/world.db", database(`CREATE TABLE foe (name); INSERT INTO foe VALUES ('Mantis'); ${ground.join("")}`));
  // Two maps can be parts of the same landscape
  const places = "CREATE TABLE map_place (map, landscape); INSERT INTO map_place VALUES (1, 70), (2, 80), (3, 80), (4, 70);";
  const missions = "CREATE TABLE mission_ground (map, landscape); INSERT INTO mission_ground VALUES (4, 90);";
  await write("world/ground.db", database(`${places} ${missions} CREATE TABLE landscape (file); INSERT INTO landscape VALUES (70), (80), (90);`));
  await write("world/props.db", database("CREATE TABLE props (landscape, box); INSERT INTO props VALUES (70, 'wall'), (80, 'rock'), (90, 'gate');"));
  await write("world/missions/zen_daijun.json", '{"bot": "bots/missions/factions/zen_daijun.json"}');
  await write("bots/missions/factions/zen_daijun.json", "the mission");
  await write("bots/missions/factions/arborstone.json", "of no use, because nobody can play it");
  await write("bots/auto/auto_vanquish.json", "the bot");
  await write("bots/farms/mantids.json", '{"do": "leave_outpost"}');
  await write("bots/farms/raptors.json", '{"script": "raptors.py"}');
  await write("skills/monk.json", "the monk");
  await write("skills/builds/tank.json", "the tank");
  await write("logs/secret.json", "who plays");
  const files = filesForBrowser(home, async () => [1, 2, 4]);
  server = createServer(toNodeHandler((request) => answerFile(files, new URL(request.url).pathname.slice(1), request)));
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  address = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
afterAll(async () => {
  server.close();
  await rm(home, { recursive: true });
});

test("says how long a packed file is unpacked, so that a page can show how far it is", async () => {
  const answer = await get("texts.json");
  expect(answer.headers.get("content-encoding")).toBe("gzip");
  expect(answer.headers.get("x-unpacked-size")).toBe(String((await answer.arrayBuffer()).byteLength));
});

test("the browser gets the ground of one map, and everything else from the database", async () => {
  expect(await ask("2/ground.db", "SELECT file FROM landscape")).toEqual([80]);
  expect(await ask("2/ground.db", "SELECT count(*) FROM map_place")).toEqual([4]);
  expect(await ask("2/props.db", "SELECT box FROM props")).toEqual(["rock"]);
  expect(await ask("world.db", "SELECT name FROM foe")).toEqual(["Mantis"]);
  for (const table of ["ground_link", "ground_height", "ground_piece"]) {
    expect(await ask("world.db", `SELECT map FROM ${table} ORDER BY map`)).toEqual([1, 2]);
  }
});

test("a mission that is played on another ground than its outpost gets both", async () => {
  expect(await ask("4/ground.db", "SELECT file FROM landscape ORDER BY file")).toEqual([70, 90]);
  expect(await ask("4/props.db", "SELECT box FROM props ORDER BY landscape")).toEqual(["wall", "gate"]);
});

test("a way over several maps gets the ground of all of them", async () => {
  expect(await ask("1-2/ground.db", "SELECT file FROM landscape ORDER BY file")).toEqual([70, 80]);
  expect(await ask("1-2/props.db", "SELECT box FROM props ORDER BY landscape")).toEqual(["wall", "rock"]);
  // One that cannot be played, the same maps in another order, one of them twice, and more than a way can have
  for (const name of ["1-3", "2-1", "1-1", "1-2-3-4-5-6-7"]) expect((await get(`${name}/ground.db`)).status).toBe(404);
});

test("only what the simulation reads can be asked for", async () => {
  // Each with the bot of its mission
  expect(await (await get("texts.json")).json()).toEqual({
    "world/missions/zen_daijun.json": '{"bot": "bots/missions/factions/zen_daijun.json"}',
    "bots/missions/factions/zen_daijun.json": "the mission",
    "bots/farms/mantids.json": '{"do": "leave_outpost"}',
    "bots/auto/auto_vanquish.json": "the bot",
    "skills/monk.json": "the monk",
    "skills/builds/tank.json": "the tank",
  });
  for (const name of ["3/ground.db", "2/world.db", "logs/secret.json", "2 OR 1/ground.db", ""]) expect((await get(name)).status).toBe(404);
});

test("a whole campaign also gets its steps and what they play", async () => {
  await write("bots/campaign/0320_Factions_All_Imperial Sanctum.json", "the step");
  await write("bots/vanquishes/mount_qinkai.json", "the vanquish");
  await write("world/campaigns/factions.json", "the quests");
  const texts = (await (await get("campaign/texts.json")).json()) as Record<string, string>;
  expect(Object.keys(texts).sort()).toEqual([
    "bots/auto/auto_vanquish.json",
    "bots/campaign/0320_Factions_All_Imperial Sanctum.json",
    "bots/missions/factions/arborstone.json",
    "bots/missions/factions/zen_daijun.json",
    "bots/vanquishes/mount_qinkai.json",
    "skills/builds/tank.json",
    "skills/monk.json",
    "world/campaigns/factions.json",
    "world/missions/zen_daijun.json",
  ]);
  expect((await get("campaign/secret.json")).status).toBe(404);
});

test("without the program for the browser it says how to build it, and a new one is sent", async () => {
  const missing = await get("simulation.wasm");
  expect(missing.status).toBe(503);
  expect(await missing.text()).toContain("tools/web-simulation/build.sh");

  const program = "target/wasm32-wasip1/release/simulation.wasm";
  await write(program, "old");
  const old = await get("simulation.wasm");
  // The browser compiles nothing else
  expect(old.headers.get("content-type")).toBe("application/wasm");
  expect(await old.text()).toBe("old");
  const again = () => get("simulation.wasm", { "if-none-match": old.headers.get("etag")! });
  expect((await again()).status).toBe(304);
  await write(program, "new");
  await utimes(join(home, program), new Date(), new Date(Date.now() + 5_000));
  expect(await (await again()).text()).toBe("new");
});

test("a core stays free, and phones play fewer runs at the same time", () => {
  expect(playersFor(20, 16, false)).toBe(8);
  expect(playersFor(20, 4, false)).toBe(3);
  expect(playersFor(2, 16, false)).toBe(2);
  expect(playersFor(20, 8, true)).toBe(2);
  expect(playersFor(5, 1, false)).toBe(1);
});

const equipment = { program: {} as WebAssembly.Module, files: {} };
const end: Line = { is: "end", missing: { Meteor: ["the crater"] } };
const lineOf = (is: string, seed: string) => JSON.stringify({ is, seed: Number(seed) });

/** Players that answer each order with what `play` says, and what became of them. */
function players(play: (seed: string) => Told[]) {
  const all: { orders: string[]; isGone: boolean }[] = [];
  const make = (): Player => {
    const own = { orders: [] as string[], isGone: false };
    all.push(own);
    const player: Player = {
      onmessage: null,
      onerror: null,
      terminate: () => (own.isGone = true),
      postMessage: (message: unknown) => {
        if (!Array.isArray(message)) return;
        const [seed] = message as Order;
        own.orders.push(seed!);
        setTimeout(() => {
          for (const data of play(seed!)) player.onmessage?.call(player as Worker, { data } as MessageEvent);
        });
      },
    };
    return player;
  };
  return { all, make };
}

test("the runs of all players look like those of one program", async () => {
  const { all, make } = players((seed) => [
    { line: lineOf("map", seed) },
    { line: lineOf("run", seed) },
    { line: JSON.stringify(end) },
    { line: "" },
    { error: null },
  ]);
  const heard: Line[] = [];
  const orders = ["5", "6", "7", "8", "9"].map((seed) => [seed]);
  await playAll({ players: 2, orders, equipment }, (line) => heard.push(line), new AbortController().signal, make);
  expect(heard.map((it) => it.is)).toEqual(["map", "run", "run", "run", "run", "run", "end"]);
  expect(heard.flatMap((it) => (it.is === "run" ? [it.seed] : [])).sort()).toEqual([5, 6, 7, 8, 9]);
  expect(heard.at(-1)).toEqual(end);
  expect(all.map((it) => it.isGone)).toEqual([true, true]);
  expect(all.flatMap((it) => it.orders).sort()).toEqual(["5", "6", "7", "8", "9"]);
});

test("a run that fails is told, and the others are still played", async () => {
  const { make } = players((seed) => (seed === "1" ? [{ error: "out of memory" }] : [{ line: lineOf("run", seed) }, { error: null }]));
  const heard: Line[] = [];
  await playAll({ players: 2, orders: [["1"], ["2"], ["3"]], equipment }, (line) => heard.push(line), new AbortController().signal, make);
  expect(heard.map((it) => it.is)).toEqual(["run", "run", "failed"]);
  expect(heard.at(-1)).toEqual({ is: "failed", error: "out of memory" });
});

test("a whole campaign is told line by line, and says why it could not be played", async () => {
  const { all, make } = players((seed) => [{ line: lineOf("step", seed) }, { line: "" }, { error: seed === "1" ? null : "out of memory" }]);
  const heard: string[] = [];
  const play = (seed: string, signal = new AbortController().signal) => playOnce(equipment, [seed], (line) => heard.push(line), signal, make);
  await play("1");
  expect(heard).toEqual([lineOf("step", "1")]);
  await expect(play("2")).rejects.toThrow("out of memory");
  await expect(play("3", AbortSignal.abort())).rejects.toThrow();
  expect(all.map((it) => it.isGone)).toEqual([true, true, true]);
});

test("stop ends all players in the middle of their runs", async () => {
  const { all, make } = players(() => []);
  const stop = new AbortController();
  const played = playAll({ players: 2, orders: [["1"], ["2"], ["3"]], equipment }, () => {}, stop.signal, make);
  setTimeout(() => stop.abort(), 5);
  await expect(played).rejects.toThrow();
  expect(all.map((it) => it.isGone)).toEqual([true, true]);
  expect(all.flatMap((it) => it.orders)).toEqual(["1", "2"]);
});

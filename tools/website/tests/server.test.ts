import { chmod, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { toNodeHandler } from "srvx/node";
import { afterAll, beforeAll, expect, test } from "vitest";
import { readPlayable } from "../server/facts";
import { simulate } from "../server/simulate";

let home: string;
let server: Server;
let address: string;

beforeAll(async () => {
  home = await mkdtemp(join(tmpdir(), "build-editor-test-"));
  server = createServer(toNodeHandler((request) => simulate(home, request)));
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  address = `http://127.0.0.1:${(server.address() as AddressInfo).port}/simulate`;
});
afterAll(async () => {
  server.close();
  await rm(home, { recursive: true });
});

test("only the page itself can start simulations, and only sensible ones", async () => {
  const body = { map: 196, mode: "hard", runs: 1, seed: 0, party: { members: [] } };
  const post = async (body: unknown, headers: Record<string, string> = {}) => {
    const all = { "content-type": "application/json", ...headers };
    const answer = await fetch(address, { method: "POST", headers: all, body: JSON.stringify(body) });
    return [answer.status, ((await answer.json()) as { error: string }).error];
  };
  expect((await post(body, { origin: "https://example.com" }))[0]).toBe(403);
  // Other pages can send this without asking the browser first
  expect((await post(body, { "content-type": "text/plain" }))[0]).toBe(403);
  expect((await post({ ...body, map: "196; calc" }))[0]).toBe(400);
  expect((await post({ ...body, runs: 1_000 }))[0]).toBe(400);
  expect((await post({ ...body, mode: "--events" }))[0]).toBe(400);
  const [status, why] = await post(body);
  expect(status).toBe(503);
  expect(why).toContain("cargo build -p mcp --release");
});

/** The program is a script, and Windows does not start one. */
const onlyWithScripts = test.skipIf(process.platform === "win32");
const program = async (script: string) => {
  const folder = join(home, "target/release");
  await mkdir(folder, { recursive: true });
  await writeFile(join(folder, "mcp"), `#!/bin/sh\n${script}\n`);
  await chmod(join(folder, "mcp"), 0o755);
};

onlyWithScripts("normal mode is asked for, and a program that does not know it has to be built again", async () => {
  const post = async (mode: string, film?: boolean) => {
    const body = JSON.stringify({ map: 196, mode, runs: 1, seed: 0, party: {}, film });
    return (await fetch(address, { method: "POST", headers: { "content-type": "application/json" }, body })).text();
  };
  await program(`echo "$@"`);
  expect(await post("normal")).toContain(" --normal");
  expect(await post("hard")).not.toContain("--normal");
  // What older ones say, about the option and about the file of a mission
  const usage = "mcp simulate MAP [--party FILE] [--json]\n    a map";
  const unknown = "Error: world/missions/zen_daijun.json: unknown field `party`, expected one of `map`, `steps` at line 3 column 9";
  for (const words of [usage, unknown]) {
    await program(`cat >&2 <<'E'\n${words}\nE\nexit 1`);
    expect(await post("normal")).toContain("cargo build -p mcp --release");
  }
  await program(`cat >&2 <<'E'\nmcp simulate MAP [--party FILE] [--normal]\nE\nexit 1`);
  expect(await post("normal")).not.toContain("cargo build");
  // The same for films, which only the newest one can make
  expect(await post("normal", true)).toContain("cargo build -p mcp --release");
  await program(`echo "$@"`);
  expect(await post("hard", true)).toContain(" --film");
  expect(await post("hard")).not.toContain("--film");
});

onlyWithScripts("a whole campaign is played with the settings of the page, and nothing else can be asked for", async () => {
  const story = { profession: "monk", side: "luxon", mercenaries: true, quickHeroes: false, sideQuests: false, seed: 3 };
  const post = async (more: object) => {
    const body = JSON.stringify({ story: { ...story, ...more } });
    return (await fetch(address, { method: "POST", headers: { "content-type": "application/json" }, body })).text();
  };
  await program(`echo "$@"\nfor it in "$@"; do case "$it" in *teams.json) cat "$it";; esac; done`);
  const told = await post({});
  expect(told).toMatch(/^campaign Factions --json --profession monk --side luxon --seed 3 --teams \S+teams\.json --no-quick-heroes\n/);
  expect(told).toContain("Mercenary");
  expect(await post({ mercenaries: false })).not.toContain("--teams");
  for (const more of [{ profession: "paragon" }, { side: "--json" }, { seed: -1 }, { sideQuests: "yes" }]) expect(await post(more)).toContain("error");
});

onlyWithScripts("each line of a simulation leaves at once", async () => {
  const go = join(home, "go");
  await program(`echo first\nwhile [ ! -e "${go}" ]; do sleep 0.01; done\necho second`);
  const body = JSON.stringify({ map: 196, mode: "hard", runs: 1, seed: 0, party: {} });
  const answer = await fetch(address, { method: "POST", headers: { "content-type": "application/json" }, body });
  const lines: string[] = [];
  for await (const part of answer.body!.pipeThrough(new TextDecoderStream())) {
    lines.push(part);
    // It only goes on after the first line has arrived
    if (lines.length === 1) await writeFile(go, "");
  }
  expect(lines.join("")).toBe("first\nsecond\n");
});

test("the page learns from the simulation which maps and missions there are", async () => {
  const foes = { foes: [{ name: "Shiro Tagachi", count: 1 }], seen_in_other_mode: false };
  const shiro = {
    id: 226,
    name: "Imperial Sanctum",
    is_mission: true,
    party: 8,
    rewards: { normal: { master_below: 150, expert_below: 300 }, hard: { master_below: 180, expert_below: 360 } },
    normal: { ...foes, seen_in_other_mode: true },
    hard: foes,
    only_part: null,
  };
  const trail = { ...shiro, id: 313, is_mission: false, party: null, rewards: { normal: null, hard: null } };
  const grove = { ...shiro, id: 222, rewards: { normal: { master_alive: 12, expert_alive: 6 }, hard: { master_alive: 12, expert_alive: 6 } } };
  const [mission, map, protects] = await readPlayable("", [shiro, trail, grove].map((it) => JSON.stringify(it)).join("\n"));
  expect(mission).toMatchObject({ isMission: true, party: 8, modes: { normal: { isSeenInOther: true, rewards: { masterBelow: 150 } } } });
  expect(mission!.modes.hard).toEqual({ foes: foes.foes, isSeenInOther: false, rewards: { masterBelow: 180, expertBelow: 360 } });
  expect(map).toMatchObject({ isMission: false, party: null, modes: { hard: { rewards: null } } });
  expect(protects!.modes.hard.rewards).toEqual({ masterAlive: 12, expertAlive: 6 });
});

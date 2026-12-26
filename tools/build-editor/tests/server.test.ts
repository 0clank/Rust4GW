import { mkdtemp, readdir, rm } from "node:fs/promises";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, expect, test, vi } from "vitest";
import { simulate } from "../server/simulate";
import { describe as describeSkill, pictureAddress, Wiki } from "../server/wiki";
import { atRank, piecesOf } from "../src/wiki";

let home: string;
let server: Server;
let address: string;

beforeAll(async () => {
  home = await mkdtemp(join(tmpdir(), "build-editor-test-"));
  server = createServer((request, response) => void simulate(home, request, response));
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  address = `http://127.0.0.1:${(server.address() as AddressInfo).port}/simulate`;
});
afterAll(async () => {
  server.close();
  await rm(home, { recursive: true });
});

test("only the page itself can start simulations, and only sensible ones", async () => {
  const body = { map: 196, runs: 1, seed: 0, party: { members: [] } };
  const ask = async (body: unknown, headers: Record<string, string> = {}) => {
    const all = { "content-type": "application/json", ...headers };
    const answer = await fetch(address, { method: "POST", headers: all, body: JSON.stringify(body) });
    return [answer.status, ((await answer.json()) as { error: string }).error];
  };
  expect((await ask(body, { origin: "https://example.com" }))[0]).toBe(403);
  // Other pages can send this without asking the browser first
  expect((await ask(body, { "content-type": "text/plain" }))[0]).toBe(403);
  expect((await ask({ ...body, map: "196; calc" }))[0]).toBe(400);
  expect((await ask({ ...body, runs: 1_000 }))[0]).toBe(400);
  const [status, why] = await ask(body);
  expect(status).toBe(503);
  expect(why).toContain("cargo build -p mcp --release");
});

// The folders are the first digits of `printf '%s' Shadow_Form.jpg | md5sum` and so on
test("a picture is where the wiki keeps it", () => {
  expect(pictureAddress("Shadow Form")).toMatch(/\/e\/e4\/Shadow_Form\.jpg$/);
  expect(pictureAddress('"I Am Unstoppable!"')).toMatch(/\/e\/ed\/%22I_Am_Unstoppable%21%22\.jpg$/);
});

test("a description loses the marks of the wiki", () => {
  const page = `{{Skill infobox
| name = Test
| energy = 5
| adrenaline =
| activation = {{1/4}}
| recharge = 20
| type = [[Enchantment Spell|Elite enchantment]]
| description = For {{gr|5|17}} seconds, '''foes''' within [[earshot]] lose {{attribute|{{gr|1|3}} energy}}.{{sic}}<br/> Ends&nbsp;early.
}}`;
  expect(describeSkill(page)).toBe(
    "Elite enchantment, 5 energy, 1/4s cast, 20s recharge\nFor 5...17 seconds, foes within earshot lose 1...3 energy. Ends early.",
  );
  expect(describeSkill("{{Disambig}}")).toBe("");
});

test("numbers of a description grow with the rank", () => {
  const [, seconds, words] = piecesOf("For 5...17 seconds.");
  expect(words).toBe(" seconds.");
  expect([0, 12, 15].map((rank) => atRank(seconds as { low: number; high: number }, rank))).toEqual([5, 15, 17]);
});

test("the wiki is asked once for each skill, and an error page is no picture", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  const asked: string[] = [];
  const get = (address: string) => {
    asked.push(address);
    if (address.includes("Dash.jpg")) return Promise.resolve(new Response(new Uint8Array([0xff, 0xd8, 1])));
    if (address.includes("Shadow_Form.jpg")) return Promise.resolve(new Response("<html>"));
    // Dash was moved to another page, and Shadow Form has none
    const query = {
      redirects: [{ from: "Dash", to: "Dash (skill)" }],
      pages: [
        { title: "Shadow Form", missing: true },
        { title: "Dash (skill)", revisions: [{ slots: { main: { content: "| type = Stance\n| description = You run." } } }] },
      ],
    };
    return Promise.resolve(Response.json({ query }));
  };
  const open = () => new Wiki(home, { 1: "Dash", 2: "Shadow Form" }, get);
  const wiki = open();
  expect(await wiki.describe([1, 2, 99])).toEqual({ 1: "Stance\nYou run.", 2: "" });
  expect(await wiki.picture(1)).toHaveLength(3);
  expect(await wiki.picture(2)).toBe(null);
  expect(asked).toHaveLength(3);
  // After a new start, only the picture that failed is asked for again
  const later = open();
  await later.describe([1, 2]);
  await later.picture(1);
  await later.picture(2);
  expect(asked).toHaveLength(4);
  expect((await readdir(join(home, "skill_icons"))).sort()).toEqual(["1.jpg"]);
  warn.mockRestore();
});

test("without the wiki, it is left alone for a while", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  let asked = 0;
  const wiki = new Wiki(join(home, "none"), { 1: "Dash", 2: "Shadow Form" }, () => {
    asked += 1;
    return Promise.reject(new Error("no network"));
  });
  expect(await wiki.describe([1, 2])).toEqual({});
  expect(await wiki.picture(1)).toBe(null);
  expect(await wiki.picture(2)).toBe(null);
  expect(asked).toBe(1);
  warn.mockRestore();
});

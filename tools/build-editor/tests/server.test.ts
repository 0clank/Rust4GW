import { mkdtemp, rm } from "node:fs/promises";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, expect, test } from "vitest";
import { simulate } from "../server/simulate";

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

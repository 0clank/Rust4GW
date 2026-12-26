import { chmod, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer, request, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createGunzip } from "node:zlib";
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
  const [status, why] = await post(body);
  expect(status).toBe(503);
  expect(why).toContain("cargo build -p mcp --release");
});

// The program is a script, and Windows does not start one
test.skipIf(process.platform === "win32")("each line of a simulation is packed and leaves at once", async () => {
  const folder = join(home, "target/release");
  const go = join(home, "go");
  await mkdir(folder, { recursive: true });
  await writeFile(join(folder, "mcp"), `#!/bin/sh\necho first\nwhile [ ! -e "${go}" ]; do sleep 0.01; done\necho second\n`);
  await chmod(join(folder, "mcp"), 0o755);
  const headers = { "content-type": "application/json", "accept-encoding": "gzip" };
  const said = await new Promise<string[]>((done, fail) => {
    const sent = request(address, { method: "POST", headers }, (answer) => {
      expect(answer.headers["content-encoding"]).toBe("gzip");
      const lines: string[] = [];
      const read = answer.pipe(createGunzip());
      read.on("data", (text: Buffer) => {
        lines.push(text.toString());
        // It only goes on after the first line has arrived
        if (lines.length === 1) void writeFile(go, "");
      });
      read.on("end", () => done(lines));
      read.on("error", fail);
    });
    sent.on("error", fail);
    sent.end(JSON.stringify({ map: 196, runs: 1, seed: 0, party: {} }));
  });
  expect(said.join("")).toBe("first\nsecond\n");
  await rm(join(folder, "mcp"));
});

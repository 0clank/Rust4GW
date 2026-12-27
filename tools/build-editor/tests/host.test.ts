import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import type { Server } from "node:http";
import { connect, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, beforeAll, expect, test } from "vitest";
import { host } from "../server/host";

let home: string;
let server: Server;
let port: number;

beforeAll(async () => {
  home = await mkdtemp(join(tmpdir(), "host-test-"));
  const files = {
    "tools/build-editor/dist/index.html": "the editor",
    "tools/map-viewer/dist/index.html": "the maps",
    "tools/map-viewer/dist/assets/index-1.js": "code",
    "world/world.db": "the world",
    "world/ground.db": "the ground",
    "logs/secret.html": "who plays",
  };
  for (const [name, text] of Object.entries(files)) {
    await mkdir(dirname(join(home, name)), { recursive: true });
    await writeFile(join(home, name), text);
  }
  server = await host(home);
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  port = (server.address() as AddressInfo).port;
});
afterAll(async () => {
  server.close();
  await rm(home, { recursive: true });
});

const get = (path: string, headers: Record<string, string> = {}) => fetch(`http://127.0.0.1:${port}${path}`, { headers, redirect: "manual" });

test("both pages and their databases are there, and nothing else", async () => {
  expect(await (await get("/health")).text()).toBe("ok");
  expect(await (await get("/")).text()).toBe("the editor");
  expect(await (await get("/maps/")).text()).toBe("the maps");
  // Its files are looked for in the folder of the page
  expect((await get("/maps")).headers.get("location")).toBe("/maps/");
  expect(await (await get("/maps/world.db")).text()).toBe("the world");
  expect(await (await get("/maps/ground.db")).text()).toBe("the ground");
  for (const path of ["/logs/secret.html", "/world/world.db", "/maps/props.db"]) expect((await get(path)).status).toBe(404);

  // `fetch` would tidy up this address before it asks
  const raw = await new Promise<string>((done) => {
    let said = "";
    const socket = connect(port, "127.0.0.1", () => {
      socket.write("GET /maps/../../../../logs/secret.html HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n");
    });
    socket.on("data", (text) => (said += text.toString()));
    socket.on("close", () => done(said));
  });
  expect(raw).toContain(" 404 ");
  expect(raw).not.toContain("who plays");
});

test("a database is only sent again after it has changed", async () => {
  const tag = (await get("/maps/world.db")).headers.get("etag")!;
  const again = () => get("/maps/world.db", { "if-none-match": tag });
  expect((await again()).status).toBe(304);
  await writeFile(join(home, "world/world.db"), "another world");
  expect(await (await again()).text()).toBe("another world");
});

test("nobody can start a simulation on it", async () => {
  const body = JSON.stringify({ map: 196, mode: "hard", runs: 1, seed: 0, party: {} });
  const answer = await fetch(`http://127.0.0.1:${port}/simulate`, { method: "POST", headers: { "content-type": "application/json" }, body });
  expect(answer.status).toBe(404);
});

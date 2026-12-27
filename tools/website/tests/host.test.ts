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
    "tools/website/dist/pages/start.html": "the start page",
    "tools/website/dist/pages/map-viewer.html": "the maps",
    "tools/website/dist/assets/index-1.js": "code",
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

test("each page has its address, and nothing but the pages and their databases is there", async () => {
  expect(await (await get("/health")).text()).toBe("ok");
  expect(await (await get("/")).text()).toBe("the start page");
  expect(await (await get("/map-viewer?map=cantha")).text()).toBe("the maps");
  expect(await (await get("/map-viewer/")).text()).toBe("the maps");
  expect((await get("/map-viewer")).headers.get("content-type")).toContain("text/html");
  expect(await (await get("/assets/index-1.js")).text()).toBe("code");
  expect(await (await get("/world.db")).text()).toBe("the world");
  expect(await (await get("/ground.db")).text()).toBe("the ground");
  for (const path of ["/logs/secret.html", "/world/world.db", "/props.db", "/map-viewer/cantha", "/data/from.txt"]) expect((await get(path)).status).toBe(404);

  // `fetch` would tidy up this address before it asks
  const raw = await new Promise<string>((done) => {
    let said = "";
    const socket = connect(port, "127.0.0.1", () => {
      socket.write("GET /assets/../../../../logs/secret.html HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n");
    });
    socket.on("data", (text) => (said += text.toString()));
    socket.on("close", () => done(said));
  });
  expect(raw).toContain(" 404 ");
  expect(raw).not.toContain("who plays");
});

test("links from before the website still lead to the maps", async () => {
  for (const path of ["/maps", "/maps/"]) expect((await get(path)).headers.get("location")).toBe("/map-viewer");
});

test("a database is only sent again after it has changed", async () => {
  const tag = (await get("/world.db")).headers.get("etag")!;
  const again = () => get("/world.db", { "if-none-match": tag });
  expect((await again()).status).toBe(304);
  await writeFile(join(home, "world/world.db"), "another world");
  expect(await (await again()).text()).toBe("another world");
});

test("nobody can start a simulation on it", async () => {
  const body = JSON.stringify({ map: 196, mode: "hard", runs: 1, seed: 0, party: {} });
  const answer = await fetch(`http://127.0.0.1:${port}/simulate`, { method: "POST", headers: { "content-type": "application/json" }, body });
  expect(answer.status).toBe(404);
});

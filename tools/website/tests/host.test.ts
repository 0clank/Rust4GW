import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import type { Server } from "node:http";
import { connect, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, beforeAll, expect, test } from "vitest";
import { answersFrom } from "../server/answers";
import { host } from "../server/host";

let home: string;
let server: Server;
let port: number;

beforeAll(async () => {
  home = await mkdtemp(join(tmpdir(), "host-test-"));
  const files = {
    "dist/client/assets/index-1.js": "code",
    "dist/client/assets/index-1.js.map": "what the code was made of",
    "dist/server/server.js": "the server",
    "world/world.db": "the world",
    "world/ground.db": "the ground",
    "logs/secret.html": "who plays",
  };
  for (const [name, text] of Object.entries(files)) {
    await mkdir(dirname(join(home, name)), { recursive: true });
    await writeFile(join(home, name), text);
  }
  const answers = answersFrom(home, "browser");
  server = await host(join(home, "dist/client"), (request) => {
    const { pathname } = new URL(request.url);
    if (pathname === "/world.db") return answers.database("world", request);
    if (pathname === "/simulate") return answers.simulate(request);
    return new Response(`the app answers ${pathname}`, { status: 404 });
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  port = (server.address() as AddressInfo).port;
});
afterAll(async () => {
  server.close();
  await rm(home, { recursive: true });
});

const get = (path: string, headers: Record<string, string> = {}) => fetch(`http://127.0.0.1:${port}${path}`, { headers });

test("what was built for browsers is handed out, and everything else is asked of the app", async () => {
  const code = await get("/assets/index-1.js");
  expect(await code.text()).toBe("code");
  expect(code.headers.get("cache-control")).toContain("immutable");
  for (const path of ["/", "/assets/index-1.js.map", "/server/server.js", "/logs/secret.html", "/world/world.db"]) {
    expect(await (await get(path)).text()).toBe(`the app answers ${path}`);
  }

  // `fetch` would tidy up this address before it asks
  const raw = await new Promise<string>((done) => {
    let said = "";
    const socket = connect(port, "127.0.0.1", () => {
      socket.write("GET /assets/../../../../logs/secret.html HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n");
    });
    socket.on("data", (text) => (said += text.toString()));
    socket.on("close", () => done(said));
  });
  expect(raw).toMatch(/^HTTP\/1.1 40[04] /);
  expect(raw).not.toContain("who plays");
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

// Shows the build editor and the map viewer to others: for a server, not for the own computer. See docs/hosting.md.

import { createHash, timingSafeEqual } from "node:crypto";
import { createReadStream } from "node:fs";
import { readdir, stat } from "node:fs/promises";
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import { extname, join } from "node:path";
import { answersFrom } from "./answers.ts";
import type { Turns } from "./simulate.ts";

const KINDS: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".wasm": "application/wasm",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".db": "application/octet-stream",
};

/** The databases that the map viewer asks for. */
const DATABASES = ["world.db", "ground.db"];

/** Files by their address. Only what is in here can be read by anybody. */
async function filesOf(home: string): Promise<Map<string, string>> {
  const files = new Map<string, string>();
  const pages = [
    ["/", join(home, "tools/build-editor/dist")],
    ["/maps/", join(home, "tools/map-viewer/dist")],
  ] as const;
  for (const [address, folder] of pages) {
    for (const file of await readdir(folder, { recursive: true, withFileTypes: true })) {
      const kind = extname(file.name);
      // The databases are taken from where they are, and not from a copy of the build
      if (!file.isFile() || !(kind in KINDS) || kind === ".db") continue;
      const path = join(file.parentPath, file.name);
      const own = address + path.slice(folder.length + 1).replaceAll("\\", "/");
      files.set(own, path);
      if (file.name === "index.html") files.set(own.slice(0, -"index.html".length), path);
    }
  }
  for (const name of DATABASES) files.set(`/maps/${name}`, join(home, "world", name));
  return files;
}

async function send(address: string, path: string, request: IncomingMessage, response: ServerResponse) {
  const { size, mtimeMs } = await stat(path);
  const tag = `"${size.toString(36)}-${Math.round(mtimeMs).toString(36)}"`;
  // The names of these change with what is in them
  const isForever = address.includes("/assets/");
  response.setHeader("etag", tag);
  response.setHeader("cache-control", isForever ? "private, max-age=31536000, immutable" : "private, no-cache");
  if (request.headers["if-none-match"]?.includes(tag)) return response.writeHead(304).end();
  response.writeHead(200, { "content-type": KINDS[extname(path)], "content-length": size });
  if (request.method === "HEAD") return response.end();
  createReadStream(path)
    .on("error", () => response.destroy())
    .pipe(response);
}

const digest = (text: string) => createHash("sha256").update(text).digest();

/** Any name will do: only the password counts. */
function knowsPassword(request: IncomingMessage, password: string): boolean {
  const [, code = ""] = /^Basic (.+)$/i.exec(request.headers.authorization ?? "") ?? [];
  const said = Buffer.from(code, "base64").toString("utf8");
  const own = said.slice(said.indexOf(":") + 1);
  // Compared by their digests, so that the time it takes tells nothing about the password
  return said.includes(":") && timingSafeEqual(digest(own), digest(password));
}

/** `password` is `null` if everybody may come in. */
export async function host(home: string, password: string | null, turns: Turns): Promise<Server> {
  const files = await filesOf(home);
  const answers = answersFrom(home, turns);
  const answer = async (request: IncomingMessage, response: ServerResponse) => {
    const { pathname } = new URL(request.url ?? "/", "http://localhost");
    response.setHeader("x-content-type-options", "nosniff");
    response.setHeader("x-robots-tag", "noindex");
    // Tells Coolify that it runs, and nothing else
    if (pathname === "/health") return response.end("ok");
    if (password !== null && !knowsPassword(request, password)) {
      response.setHeader("www-authenticate", 'Basic realm="Rust4GW", charset="UTF-8"');
      return response.writeHead(401, { "content-type": "text/plain" }).end("The password is missing or wrong.");
    }
    if (pathname === "/maps") return response.writeHead(302, { location: "/maps/" }).end();
    const path = files.get(pathname);
    if (path && (request.method === "GET" || request.method === "HEAD")) return send(pathname, path, request, response);
    if (await answers(request, response)) return;
    response.writeHead(404, { "content-type": "text/plain" }).end("There is nothing here.");
  };
  return createServer((request, response) => {
    answer(request, response).catch((error: unknown) => {
      console.error(error);
      if (!response.headersSent) response.writeHead(500, { "content-type": "text/plain" });
      response.end();
    });
  });
}

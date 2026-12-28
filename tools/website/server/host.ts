// Shows the built website to others: for a server, not for the own computer. See docs/hosting.md. It hands out what never changes, and
// everything else is answered by the app: src/routes.

import { createReadStream } from "node:fs";
import { readdir, stat } from "node:fs/promises";
import { createServer, type IncomingMessage, type Server, type ServerResponse } from "node:http";
import { extname, join } from "node:path";
import type { FetchHandler } from "srvx";
import { toNodeHandler } from "srvx/node";

const KINDS: Record<string, string> = {
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".wasm": "application/wasm",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
};

/** What the builder has made for browsers, by its address. Only what is in here can be read by anybody. */
async function filesOf(folder: string): Promise<Map<string, string>> {
  const files = new Map<string, string>();
  for (const file of await readdir(folder, { recursive: true, withFileTypes: true })) {
    if (!file.isFile() || !(extname(file.name) in KINDS)) continue;
    const path = join(file.parentPath, file.name);
    files.set(path.slice(folder.length).replaceAll("\\", "/"), path);
  }
  return files;
}

async function send(path: string, request: IncomingMessage, response: ServerResponse) {
  const { size } = await stat(path);
  // Their names change with what is in them
  response.setHeader("cache-control", "max-age=31536000, immutable");
  response.writeHead(200, { "content-type": KINDS[extname(path)], "content-length": size });
  if (request.method === "HEAD") return response.end();
  createReadStream(path)
    .on("error", () => response.destroy())
    .pipe(response);
}

/** `folder` has the files for browsers, and `app` answers everything else. */
export async function host(folder: string, app: FetchHandler): Promise<Server> {
  const files = await filesOf(folder);
  // The proxy of Coolify is the only one who can reach it, and says which address and which protocol the visitor sees
  const others = toNodeHandler(app, { trustProxy: true });
  const answer = async (request: IncomingMessage, response: ServerResponse) => {
    const { pathname } = new URL(request.url ?? "/", "http://localhost");
    response.setHeader("x-content-type-options", "nosniff");
    response.setHeader("x-robots-tag", "noindex");
    response.setHeader("referrer-policy", "strict-origin-when-cross-origin");
    const path = files.get(pathname);
    if (path && (request.method === "GET" || request.method === "HEAD")) return send(path, request, response);
    await others(request, response);
  };
  return createServer((request, response) => {
    answer(request, response).catch((error: unknown) => {
      console.error(error);
      if (!response.headersSent) response.writeHead(500, { "content-type": "text/plain" });
      response.end("The server could not read this. Its log says why.");
    });
  });
}

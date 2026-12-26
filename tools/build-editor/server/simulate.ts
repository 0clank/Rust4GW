// Lets `mcp simulate` play a team on a map, and hands on what it says, line by line.

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";

export const MOST_RUNS = 20;
const LARGEST = 1_000_000;
const PROGRAM = process.platform === "win32" ? "mcp.exe" : "mcp";
const BUILD = "cargo build -p mcp --release";

interface Wanted {
  map: number;
  runs: number;
  seed: number;
  party: object;
}

function read(body: string): Wanted | null {
  try {
    const { map, runs, seed, party } = JSON.parse(body) as Partial<Record<keyof Wanted, unknown>>;
    const isWhole = (it: unknown, most: number): it is number => Number.isInteger(it) && Number(it) >= 0 && Number(it) <= most;
    if (!isWhole(map, 100_000) || !isWhole(runs, MOST_RUNS) || !isWhole(seed, 2 ** 31)) return null;
    return typeof party === "object" && party !== null ? { map, runs: Math.max(1, runs), seed, party } : null;
  } catch {
    return null;
  }
}

async function bodyOf(request: IncomingMessage): Promise<string> {
  const parts: Buffer[] = [];
  let size = 0;
  for await (const part of request as AsyncIterable<Buffer>) {
    size += part.length;
    if (size > LARGEST) return "";
    parts.push(part);
  }
  return Buffer.concat(parts).toString("utf8");
}

/** Only this page may start it, and no other one that is open in the browser. */
function isOwn(request: IncomingMessage): boolean {
  const { origin, host } = request.headers;
  return request.headers["content-type"] === "application/json" && (!origin || new URL(origin).host === host);
}

/** `home` is the folder of the repository. */
export async function simulate(home: string, request: IncomingMessage, response: ServerResponse) {
  const refuse = (status: number, why: string) => {
    response.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify({ is: "failed", error: why }));
  };
  if (request.method !== "POST" || !isOwn(request)) return refuse(403, "Only the build editor can start simulations.");
  const wanted = read(await bodyOf(request));
  if (!wanted) return refuse(400, "This cannot be simulated.");
  const program = join(home, "target/release", PROGRAM);
  if (!existsSync(program)) return refuse(503, `The simulation is not built yet. Run "${BUILD}" in the folder of Rust4GW.`);

  const folder = await mkdtemp(join(tmpdir(), "build-editor-"));
  const file = join(folder, "party.json");
  await writeFile(file, JSON.stringify(wanted.party));
  const { map, runs, seed } = wanted;
  const played = spawn(
    program,
    ["simulate", String(map), "--party", file, "--runs", String(runs), "--seed", String(seed), "--json"],
    { cwd: home, windowsHide: true },
  );
  let errors = "";
  let isOver = false;
  played.stderr.on("data", (text: Buffer) => (errors = (errors + text.toString("utf8")).slice(-4_000)));
  response.writeHead(200, { "content-type": "application/x-ndjson", "cache-control": "no-store" });
  played.stdout.pipe(response, { end: false });
  const end = (error: string | null) => {
    if (isOver) return;
    isOver = true;
    response.end(error === null ? "" : `${JSON.stringify({ is: "failed", error })}\n`);
    void rm(folder, { recursive: true, force: true });
  };
  played.on("error", (error) => end(error.message));
  played.on("close", (code) => {
    // Older ones do not know the options, and say how to use them
    const isOld = errors.includes("mcp simulate MAP") && !errors.includes("--party FILE");
    const why = isOld ? `The simulation is too old. Run "${BUILD}" in the folder of Rust4GW.` : errors.replace(/^Error: /, "");
    end(code === 0 ? null : why.trim() || "The simulation stopped without a word.");
  });
  // Nobody waits for it any more
  response.on("close", () => {
    if (!isOver) played.kill();
  });
}

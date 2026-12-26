// Lets `mcp simulate` play a team on a map, and hands on what it says, line by line.

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import type { IncomingMessage, ServerResponse } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Writable } from "node:stream";
import { constants, createGzip } from "node:zlib";

export const MOST_RUNS = 20;
const LARGEST = 1_000_000;
/** All that the program says about how to use it fits in. */
const MOST_WORDS = 50_000;
/** The simulation. `home` is the folder of the repository. */
export const programIn = (home: string) => join(home, "target/release", process.platform === "win32" ? "mcp.exe" : "mcp");
const BUILD = "cargo build -p mcp --release";
/** Milliseconds. A computer that needs longer than this for a simulation is stuck. */
const LONGEST = 20 * 60_000;

/** On a server that others can reach: only so many simulations play at the same time, and only so many more wait for their turn. */
export class Turns {
  private playing = 0;
  private waiting: (() => void)[] = [];

  constructor(
    private readonly atOnce: number,
    private readonly mostWaiting: number,
  ) {}

  get isFull(): boolean {
    return this.playing >= this.atOnce && this.waiting.length >= this.mostWaiting;
  }

  /** Whether the next one has to wait. */
  get isBusy(): boolean {
    return this.playing >= this.atOnce;
  }

  /** `true` when it is its turn, and then it has to be ended with `end`. `false` if it has left before. */
  async begin(left: AbortSignal): Promise<boolean> {
    if (left.aborted) return false;
    if (this.playing < this.atOnce) {
      this.playing += 1;
      return true;
    }
    return new Promise((done) => {
      const turn = () => {
        left.removeEventListener("abort", leave);
        done(true);
      };
      const leave = () => {
        this.waiting = this.waiting.filter((it) => it !== turn);
        done(false);
      };
      this.waiting.push(turn);
      left.addEventListener("abort", leave, { once: true });
    });
  }

  end() {
    // The next one takes the place, so nobody can come in between
    const next = this.waiting.shift();
    if (next) next();
    else this.playing -= 1;
  }
}

interface Wanted {
  map: number;
  mode: "normal" | "hard";
  runs: number;
  seed: number;
  party: object;
}

function read(body: string): Wanted | null {
  try {
    const { map, mode, runs, seed, party } = JSON.parse(body) as Partial<Record<keyof Wanted, unknown>>;
    const isWhole = (it: unknown, most: number): it is number => Number.isInteger(it) && Number(it) >= 0 && Number(it) <= most;
    if (!isWhole(map, 100_000) || !isWhole(runs, MOST_RUNS) || !isWhole(seed, 2 ** 31)) return null;
    if (mode !== "normal" && mode !== "hard") return null;
    return typeof party === "object" && party !== null ? { map, mode, runs: Math.max(1, runs), seed, party } : null;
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

/** What a run tells is large, and gets four times smaller. Each line still leaves at once. */
function pack(request: IncomingMessage, response: ServerResponse): Writable {
  if (!/\bgzip\b/.test(String(request.headers["accept-encoding"] ?? ""))) return response;
  response.setHeader("content-encoding", "gzip");
  const packed = createGzip({ flush: constants.Z_SYNC_FLUSH });
  packed.pipe(response);
  return packed;
}

/** `home` is the folder of the repository. */
export async function simulate(home: string, request: IncomingMessage, response: ServerResponse, turns?: Turns) {
  const refuse = (status: number, why: string) => {
    response.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify({ is: "failed", error: why }));
  };
  if (request.method !== "POST" || !isOwn(request)) return refuse(403, "Only the build editor can start simulations.");
  const wanted = read(await bodyOf(request));
  if (!wanted) return refuse(400, "This cannot be simulated.");
  const program = programIn(home);
  if (!existsSync(program)) return refuse(503, `The simulation is not built yet. Run "${BUILD}" in the folder of Rust4GW.`);

  if (turns?.isFull) return refuse(503, "Too many simulations are waiting already. Try it again in a few minutes.");

  // Nobody waits for it any more
  const left = new AbortController();
  response.on("close", () => left.abort());
  const answer = pack(request, response);
  response.writeHead(200, { "content-type": "application/x-ndjson", "cache-control": "no-store", "x-accel-buffering": "no" });
  if (turns?.isBusy) answer.write(`${JSON.stringify({ is: "waiting" })}\n`);
  if (turns && !(await turns.begin(left.signal))) return;
  try {
    const error = await play(home, program, wanted, answer, left.signal);
    answer.end(error === null ? "" : `${JSON.stringify({ is: "failed", error })}\n`);
  } finally {
    turns?.end();
  }
}

/** Why it failed, or `null`. */
async function play(
  home: string,
  program: string,
  { map, mode, runs, seed, party }: Wanted,
  answer: Writable,
  left: AbortSignal,
): Promise<string | null> {
  const folder = await mkdtemp(join(tmpdir(), "build-editor-"));
  try {
    const file = join(folder, "party.json");
    await writeFile(file, JSON.stringify(party));
    if (left.aborted) return null;
    return await new Promise((done) => {
      const options = ["--party", file, "--runs", String(runs), "--seed", String(seed), "--json"];
      if (mode === "normal") options.push("--normal");
      const how = { cwd: home, windowsHide: true, signal: left, timeout: LONGEST };
      const played = spawn(program, ["simulate", String(map), ...options], how);
      let errors = "";
      played.stderr.on("data", (text: Buffer) => (errors = (errors + text.toString("utf8")).slice(-MOST_WORDS)));
      played.stdout.pipe(answer, { end: false });
      played.on("error", (error) => done(error.message));
      played.on("close", (code, signal) => {
        // Older ones do not know the options, and say how to use them. Or they do not know what the file of a mission has
        const isOld = /mcp simulate MAP(?![^]*\[--normal\])/.test(errors) || /world.missions.*unknown field/.test(errors);
        const why = isOld ? `The simulation is too old. Run "${BUILD}" in the folder of Rust4GW.` : errors.replace(/^Error: /, "");
        const silent = signal ? "The simulation took too long and was stopped." : "The simulation stopped without a word.";
        done(code === 0 ? null : why.trim() || silent);
      });
    });
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

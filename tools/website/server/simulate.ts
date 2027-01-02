// Lets `mcp simulate` play a team on a map, and hands on what it says, line by line. Only on the own computer: the page of a server that
// others can reach plays in the browser.

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough, Readable } from "node:stream";
import { TEAMS_FILE } from "../src/build-editor/equipment.ts";
import mercenaries from "../src/campaign-simulator/mercenaries.json";
import { BEGINNERS, orderFor, SIDES, type Wanted as Story } from "../src/campaign-simulator/story.ts";

export const MOST_RUNS = 20;
const LARGEST = 1_000_000;
/** All that the program says about how to use it fits in. */
const MOST_WORDS = 50_000;
/** The simulation. `home` is the folder of the repository. */
export const programIn = (home: string) => join(home, "target/release", process.platform === "win32" ? "mcp.exe" : "mcp");
const BUILD = "cargo build -p mcp --release";
/** Milliseconds. A computer that needs longer than this for a simulation is stuck. */
const LONGEST = 20 * 60_000;

interface Wanted {
  /** Its number, or the name of a farm. */
  map: number | string;
  mode: "normal" | "hard";
  runs: number;
  seed: number;
  party: object;
  /** What plays instead of the usual bot: docs/bot-format.md. */
  bot: object | null;
  /** Also tells where everybody was all the time: src/cinema */
  film: boolean;
}

/** Whoever plays a whole campaign: src/campaign-simulator */
function readStory(body: string): Story | null {
  try {
    const { story } = JSON.parse(body) as { story?: Partial<Record<keyof Story, unknown>> };
    if (typeof story !== "object" || story === null) return null;
    const { profession, side, mercenaries, quickHeroes, sideQuests, seed } = story;
    const isOn = (it: unknown): it is boolean => typeof it === "boolean";
    if (!BEGINNERS.some((it) => it === profession) || !SIDES.some((it) => it === side)) return null;
    if (!isOn(mercenaries) || !isOn(quickHeroes) || !isOn(sideQuests) || !Number.isInteger(seed) || Number(seed) < 0 || Number(seed) > 2 ** 31) return null;
    return { ...(story as Story) };
  } catch {
    return null;
  }
}

function read(body: string): Wanted | null {
  try {
    const { map, mode, runs, seed, party, bot = null, film = false } = JSON.parse(body) as Partial<Record<keyof Wanted, unknown>>;
    const isWhole = (it: unknown, most: number): it is number => Number.isInteger(it) && Number(it) >= 0 && Number(it) <= most;
    const isFarm = (it: unknown): it is string => typeof it === "string" && /^\w[\w' -]{0,60}$/.test(it);
    if (!(isWhole(map, 100_000) || isFarm(map)) || !isWhole(runs, MOST_RUNS) || !isWhole(seed, 2 ** 31)) return null;
    if (mode !== "normal" && mode !== "hard") return null;
    if (typeof party !== "object" || party === null || typeof bot !== "object" || typeof film !== "boolean") return null;
    return { map, mode, runs: Math.max(1, runs), seed, party, bot, film };
  } catch {
    return null;
  }
}

async function bodyOf(request: Request): Promise<string> {
  const parts: Uint8Array[] = [];
  let size = 0;
  for await (const part of request.body ?? []) {
    size += part.length;
    if (size > LARGEST) return "";
    parts.push(part);
  }
  return Buffer.concat(parts).toString("utf8");
}

/** Only this page may start it, and no other one that is open in the browser. */
function isOwn(request: Request): boolean {
  const origin = request.headers.get("origin");
  return request.headers.get("content-type") === "application/json" && (!origin || new URL(origin).host === new URL(request.url).host);
}

/** `home` is the folder of the repository. */
export async function simulate(home: string, request: Request): Promise<Response> {
  const refuse = (status: number, why: string) => Response.json({ is: "failed", error: why }, { status });
  if (request.method !== "POST" || !isOwn(request)) return refuse(403, "Only the website itself can start simulations.");
  const body = await bodyOf(request);
  const story = readStory(body);
  const wanted = story ?? read(body);
  if (!wanted) return refuse(400, "This cannot be simulated.");
  const program = programIn(home);
  if (!existsSync(program)) return refuse(503, `The simulation is not built yet. Run "${BUILD}" in the folder of Rust4GW.`);

  const answer = new PassThrough();
  // Nobody waits for it any more
  const left = new AbortController();
  answer.on("close", () => left.abort());
  answer.on("error", () => left.abort());
  const makes = "map" in wanted ? orderIn(wanted) : orderOf(wanted);
  void play(home, program, makes, answer, left.signal).then(
    (error) => answer.end(error === null ? "" : `${JSON.stringify({ is: "failed", error })}\n`),
    (error: unknown) => answer.destroy(error as Error),
  );
  const lines = Readable.toWeb(answer) as ReadableStream<Uint8Array>;
  return new Response(lines, { headers: { "content-type": "application/x-ndjson", "cache-control": "no-store" } });
}

/** What the program is told, with the files that it reads. */
interface Order {
  files: Record<string, object>;
  order: (pathOf: (name: string) => string) => string[];
  /** Stands in what the program says about itself if it is new enough. */
  knows: string;
}

function orderIn({ map, mode, runs, seed, party, bot, film }: Wanted): Order {
  const [PARTY, BOT] = ["party.json", "bot.json"];
  return {
    files: { [PARTY]: party, ...(bot ? { [BOT]: bot } : {}) },
    order: (pathOf) => [
      ...["simulate", String(map), "--party", pathOf(PARTY), "--runs", String(runs), "--seed", String(seed), "--json"],
      ...(mode === "normal" ? ["--normal"] : []),
      ...(bot ? ["--bot", pathOf(BOT)] : []),
      ...(film ? ["--film"] : []),
    ],
    knows: film ? "[--film]" : "[--normal]",
  };
}

const orderOf = (story: Story): Order => ({
  files: story.mercenaries ? { [TEAMS_FILE]: mercenaries } : {},
  order: (pathOf) => orderFor(story, pathOf(TEAMS_FILE)),
  knows: "[--teams",
});

/** Why it failed, or `null`. */
async function play(home: string, program: string, { files, order, knows }: Order, answer: PassThrough, left: AbortSignal): Promise<string | null> {
  const folder = await mkdtemp(join(tmpdir(), "website-"));
  const pathOf = (name: string) => join(folder, name);
  try {
    for (const [name, content] of Object.entries(files)) await writeFile(pathOf(name), JSON.stringify(content));
    if (left.aborted) return null;
    return await new Promise((done) => {
      const how = { cwd: home, windowsHide: true, signal: left, timeout: LONGEST };
      const played = spawn(program, order(pathOf), how);
      let errors = "";
      played.stderr.on("data", (text: Buffer) => (errors = (errors + text.toString("utf8")).slice(-MOST_WORDS)));
      played.stdout.pipe(answer, { end: false });
      played.on("error", (error) => done(error.message));
      played.on("close", (code, signal) => {
        // Older ones do not know the options, and say how to use them. Or they do not know what the file of a mission has
        const knowsAll = errors.includes(knows);
        const isOld = (errors.includes("mcp simulate MAP") && !knowsAll) || /world.missions.*unknown field/.test(errors);
        const why = isOld ? `The simulation is too old. Run "${BUILD}" in the folder of Rust4GW.` : errors.replace(/^Error: /, "");
        const silent = signal ? "The simulation took too long and was stopped." : "The simulation stopped without a word.";
        done(code === 0 ? null : why.trim() || silent);
      });
    });
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

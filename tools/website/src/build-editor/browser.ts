// Plays simulations in the browser, so that a server for many has nothing to do. It is the same program as on the own computer, compiled to
// WebAssembly, and it says the same.

import type { Game } from "./numbers";
import type { Order, Told } from "./player";
import type { Equipment } from "./program";
import { simulate, type Asked, type Line, type Run } from "./runs";
import type { Team } from "./team";

const FILES = "/simulation/";
const partyFile = (at: number) => `party-${at}.json`;
const BOT_FILE = "bot.json";
/** Each one needs up to about 200 MB. */
const MOST_PLAYERS = 8;
/** Phones and tablets have less memory for a page, and close it when that is not enough. */
const MOST_ON_A_PHONE = 2;

/** One core stays free for the page and for everything else. */
export const playersFor = (runs: number, cores: number, isPhone: boolean) =>
  Math.max(1, Math.min(runs, cores - 1, isPhone ? MOST_ON_A_PHONE : MOST_PLAYERS));

/** What was read before, for as long as the server says that it is still the same. */
const kept = new Map<string, { tag: string; made: Promise<unknown> }>();

/** The server says why as plain text. What stands before it, such as a proxy, sends a page or nothing. */
async function whyNot(answer: Response, name: string): Promise<string> {
  const isText = answer.headers.get("content-type")?.startsWith("text/plain");
  return (isText && (await answer.text())) || `The server did not send ${name} (${answer.status}).`;
}

async function load<T>(name: string, make: (answer: Response) => Promise<T>, signal: AbortSignal): Promise<T> {
  const answer = await fetch(FILES + name, { signal });
  if (!answer.ok) throw new Error(await whyNot(answer, name));
  const tag = answer.headers.get("etag") ?? "";
  const known = kept.get(name);
  if (tag && known?.tag === tag) {
    await answer.body?.cancel();
    return known.made as Promise<T>;
  }
  const made = make(answer);
  kept.set(name, { tag, made });
  made.catch(() => kept.delete(name));
  return made;
}

const bytesOf = async (answer: Response) => new Uint8Array(await answer.arrayBuffer());

async function equip(map: number, parties: object[], signal: AbortSignal, bot?: object): Promise<Equipment> {
  const [program, world, ground, props, texts] = await Promise.all([
    load("simulation.wasm", (answer) => WebAssembly.compileStreaming(answer), signal),
    load("world.db", bytesOf, signal),
    load(`${map}/ground.db`, bytesOf, signal),
    load(`${map}/props.db`, bytesOf, signal),
    load("texts.json", async (answer) => (await answer.json()) as Record<string, string>, signal),
  ]);
  const words = new TextEncoder();
  const read = Object.entries(texts).map(([path, text]) => [path, words.encode(text)]);
  return {
    program,
    files: {
      ...Object.fromEntries(read),
      "world/world.db": world,
      "world/ground.db": ground,
      "world/props.db": props,
      ...Object.fromEntries(parties.map((it, at) => [partyFile(at), words.encode(JSON.stringify(it))])),
      ...(bot ? { [BOT_FILE]: words.encode(JSON.stringify(bot)) } : {}),
    },
  };
}

/** What a player has to do with the page. A test has others than the browser. */
export type Player = Pick<Worker, "postMessage" | "terminate" | "onmessage" | "onerror">;

const newPlayer = (): Player => new Worker(new URL("./player.ts", import.meta.url), { type: "module" });

/** Lets each player play one run after the other, and hands on their lines as if one program had played all of them. */
export async function playAll(
  { players, orders, equipment }: { players: number; orders: Order[]; equipment: Equipment },
  hear: (line: Line, order?: Order) => void,
  signal: AbortSignal,
  make: () => Player = newPlayer,
): Promise<void> {
  const left = [...orders];
  let begun = false;
  let end: Line | null = null;
  let failed: string | null = null;
  const listen = (text: string, order: Order) => {
    if (text.trim() === "") return;
    const line = JSON.parse(text) as Line;
    // Each run says these for itself, and they are always the same
    if (line.is === "end") end = line;
    else if (line.is !== "map" || !begun) hear(line, order);
    begun ||= line.is === "map";
  };
  const playOne = (player: Player, order: Order) =>
    new Promise<string | null>((done, fail) => {
      // It does not go on after this. What goes wrong in the simulation itself comes as a message
      player.onerror = (event) => fail(new Error(event.message || "The browser could not start it."));
      player.onmessage = ({ data }: MessageEvent<Told>) => ("line" in data ? listen(data.line, order) : done(data.error));
      player.postMessage(order);
    });
  const all: Player[] = [];
  const work = async () => {
    const player = make();
    all.push(player);
    player.postMessage(equipment);
    for (let order = left.shift(); order; order = left.shift()) {
      const error = await playOne(player, order);
      failed ??= error;
    }
  };
  const stopped = new Promise<never>((_, stop) => {
    if (signal.aborted) stop(signal.reason);
    signal.addEventListener("abort", () => stop(signal.reason), { once: true });
  });
  try {
    await Promise.race([Promise.all(Array.from({ length: players }, work)), stopped]);
  } finally {
    // A player that is in the middle of a run does not listen
    for (const player of all) player.terminate();
  }
  if (failed !== null) hear({ is: "failed", error: failed });
  else if (end) hear(end);
}

const orderFor = (team: Team, party: number, seed: number): Order => {
  const order = [team.farm ?? String(team.map), "--party", partyFile(party), "--seed", String(seed), "--json"];
  return team.mode === "normal" ? [...order, "--normal"] : order;
};
/** How many of so many runs play at the same time on this device. */
export const isPhone = () => matchMedia("(pointer: coarse)").matches;
export const playersHere = (runs: number) => playersFor(runs, navigator.hardwareConcurrency || 2, isPhone());

/** The same as `simulate` in runs.ts, on this device. */
export async function simulateHere(
  game: Game,
  team: Team,
  { runs, seed, bot }: Asked,
  hear: (line: Line) => void,
  signal: AbortSignal,
): Promise<void> {
  hear({ is: "loading" });
  const equipment = await equip(team.map, [game.partyFile(team)], signal, bot);
  const own = bot ? ["--bot", BOT_FILE] : [];
  const orders = Array.from({ length: runs }, (_, at) => [...orderFor(team, 0, seed + at), ...own]);
  await playAll({ players: playersHere(runs), orders, equipment }, hear, signal);
}

/** One run of a team. */
export interface Job {
  team: Team;
  seed: number;
}

/** Plays runs of many teams, all on the same map and in the same mode, in this order. Throws if one of them cannot be played. */
export async function playJobs<J extends Job>(game: Game, jobs: readonly J[], hear: (job: J, run: Run) => void, signal: AbortSignal): Promise<void> {
  const [first] = jobs;
  if (!first) return;
  const listen = (job: J | undefined, line: Line) => {
    if (line.is === "failed") throw new Error(line.error);
    if (line.is === "run" && job) hear(job, line);
  };
  if (game.facts.plays === "server") {
    const left = [...jobs];
    const work = async () => {
      for (let job = left.shift(); job && !signal.aborted; job = left.shift()) {
        const own = job;
        await simulate(game, own.team, { runs: 1, seed: own.seed }, (line) => listen(own, line), signal);
      }
    };
    await Promise.all(Array.from({ length: playersHere(jobs.length) }, work));
    return;
  }
  const teams = [...new Set(jobs.map((it) => it.team))];
  const equipment = await equip(first.team.map, teams.map((it) => game.partyFile(it)), signal);
  const byOrder = new Map(jobs.map((it) => [orderFor(it.team, teams.indexOf(it.team), it.seed), it]));
  let failed: string | null = null;
  const tell = (line: Line, order?: Order) => {
    if (line.is === "failed") failed = line.error;
    else listen(order && byOrder.get(order), line);
  };
  await playAll({ players: playersHere(jobs.length), orders: [...byOrder.keys()], equipment }, tell, signal);
  if (failed !== null) throw new Error(failed);
}

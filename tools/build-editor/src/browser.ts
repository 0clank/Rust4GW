// Plays simulations in the browser, so that a server for many has nothing to do. It is the same program as on the own computer, compiled to
// WebAssembly, and it says the same.

import type { Game } from "./numbers";
import type { Order, Told } from "./player";
import type { Equipment } from "./program";
import type { Line } from "./runs";
import type { Team } from "./team";

const FILES = "/simulation/";
const PARTY = "party.json";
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

async function equip(map: number, party: object, signal: AbortSignal): Promise<Equipment> {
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
      [PARTY]: words.encode(JSON.stringify(party)),
    },
  };
}

/** What a player has to do with the page. A test has others than the browser. */
export type Player = Pick<Worker, "postMessage" | "terminate" | "onmessage" | "onerror">;

const newPlayer = (): Player => new Worker(new URL("./player.ts", import.meta.url), { type: "module" });

/** Lets each player play one run after the other, and hands on their lines as if one program had played all of them. */
export async function playAll(
  { players, orders, equipment }: { players: number; orders: Order[]; equipment: Equipment },
  hear: (line: Line) => void,
  signal: AbortSignal,
  make: () => Player = newPlayer,
): Promise<void> {
  const left = [...orders];
  let begun = false;
  let end: Line | null = null;
  let failed: string | null = null;
  const listen = (text: string) => {
    if (text.trim() === "") return;
    const line = JSON.parse(text) as Line;
    // Each run says these for itself, and they are always the same
    if (line.is === "end") end = line;
    else if (line.is !== "map" || !begun) hear(line);
    begun ||= line.is === "map";
  };
  const playOne = (player: Player, order: Order) =>
    new Promise<string | null>((done, fail) => {
      // It does not go on after this. What goes wrong in the simulation itself comes as a message
      player.onerror = (event) => fail(new Error(event.message || "The browser could not start it."));
      player.onmessage = ({ data }: MessageEvent<Told>) => ("line" in data ? listen(data.line) : done(data.error));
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

/** The same as `simulate` in runs.ts, on this device. */
export async function simulateHere(
  game: Game,
  team: Team,
  { runs, seed }: { runs: number; seed: number },
  hear: (line: Line) => void,
  signal: AbortSignal,
): Promise<void> {
  hear({ is: "loading" });
  const equipment = await equip(team.map, game.partyFile(team), signal);
  const orders = Array.from({ length: runs }, (_, at) => {
    const order = [team.farm ?? String(team.map), "--party", PARTY, "--seed", String(seed + at), "--json"];
    return team.mode === "normal" ? [...order, "--normal"] : order;
  });
  const isPhone = matchMedia("(pointer: coarse)").matches;
  const players = playersFor(runs, navigator.hardwareConcurrency || 2, isPhone);
  await playAll({ players, orders, equipment }, hear, signal);
}

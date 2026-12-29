// The files that a simulation needs, from the server: for the browser, and for the server itself, which plays some runs a second time.

import type { Order } from "./player";
import type { Equipment } from "./program";
import type { Team } from "./team";

const FILES = "/simulation/";
/** The server says with each file which version of the simulation it belongs to: server/version.ts */
export const VERSION = "x-simulation";
const partyFile = (at: number) => `party-${at}.json`;
export const BOT_FILE = "bot.json";

/** What was read before, for as long as the server says that it is still the same. */
const kept = new Map<string, { tag: string; made: Promise<unknown> }>();

/** The server says why as plain text. What stands before it, such as a proxy, sends a page or nothing. */
async function whyNot(answer: Response, name: string): Promise<string> {
  const isText = answer.headers.get("content-type")?.startsWith("text/plain");
  return (isText && (await answer.text())) || `The server did not send ${name} (${answer.status}).`;
}

interface Loading {
  signal: AbortSignal;
  from: string;
  /** What the server says about each file. */
  versions: Set<string | null>;
}

async function load<T>(name: string, make: (answer: Response) => Promise<T>, { signal, from, versions }: Loading): Promise<T> {
  const answer = await fetch(from + FILES + name, { signal });
  if (!answer.ok) throw new Error(await whyNot(answer, name));
  versions.add(answer.headers.get(VERSION));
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

export interface Equipped {
  equipment: Equipment;
  /** Stands for all files that decide how a run ends. Nothing if they changed while they were loaded. */
  version: string | null;
}

interface Besides {
  bot?: object | undefined;
  /** The other maps that this bot goes to. */
  others?: readonly number[];
  /** The address of the server, which a page does not need. */
  from?: string;
}

export async function equip(map: number, parties: object[], signal: AbortSignal, { bot, others = [], from = "" }: Besides = {}): Promise<Equipped> {
  // Always in the same order, so that the server makes the files of the same maps only once
  const maps = [...new Set([map, ...others])].sort((a, b) => a - b).join("-");
  const loading: Loading = { signal, from, versions: new Set() };
  const [program, world, ground, props, texts] = await Promise.all([
    load("simulation.wasm", (answer) => WebAssembly.compileStreaming(answer), loading),
    load("world.db", bytesOf, loading),
    load(`${maps}/ground.db`, bytesOf, loading),
    load(`${maps}/props.db`, bytesOf, loading),
    load("texts.json", async (answer) => (await answer.json()) as Record<string, string>, loading),
  ]);
  const words = new TextEncoder();
  const read = Object.entries(texts).map(([path, text]) => [path, words.encode(text)]);
  const equipment = {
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
  const [version] = loading.versions;
  return { equipment, version: loading.versions.size === 1 ? (version ?? null) : null };
}

/** `party` is the place of the team among those that `equip` got. */
export const orderFor = (team: Pick<Team, "map" | "farm" | "mode">, party: number, seed: number): Order => {
  const order = [team.farm ?? String(team.map), "--party", partyFile(party), "--seed", String(seed), "--json"];
  return team.mode === "normal" ? [...order, "--normal"] : order;
};

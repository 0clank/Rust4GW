// The files that a simulation needs, from the server: for the browser, and for the server itself, which plays some runs a second time.

import type { Setting } from "../contest/contest";
import type { Order } from "./player";
import type { Equipment } from "./program";
import type { Team } from "./team";

/** The simulation of today, or one that is kept for a contest: server/frozen.ts. Those files never change. */
const filesOf = (frozen: string | null) => (frozen === null ? "/simulation/" : `/frozen/${frozen}/`);
/** The server says with each file which version of the simulation it belongs to: server/version.ts */
export const VERSION = "x-simulation";
const partyFile = (at: number) => `party-${at}.json`;
export const BOT_FILE = "bot.json";

/** What was read before, for as long as the server says that it is still the same. */
const kept = new Map<string, { tag: string; version: string | null; made: Promise<unknown> }>();
/** Which simulation they belong to, or `STORY`. Only one is kept, because each takes more than 100 MB. */
let keptOf: string | null = null;
const STORY = "campaign";

function keepOnly(of: string | null) {
  if (keptOf !== of) kept.clear();
  keptOf = of;
}

/** The server says why as plain text. What stands before it, such as a proxy, sends a page or nothing. */
async function whyNot(answer: Response, name: string): Promise<string> {
  const isText = answer.headers.get("content-type")?.startsWith("text/plain");
  return (isText && (await answer.text())) || `The server did not send ${name} (${answer.status}).`;
}

interface Loading {
  signal: AbortSignal;
  from: string;
  frozen: string | null;
  /** Like `keptOf`. */
  of: string | null;
  /** What the server says about each file. */
  versions: Set<string | null>;
}

async function load<T>(name: string, make: (answer: Response) => Promise<T>, { signal, from, frozen, of, versions }: Loading): Promise<T> {
  const known = kept.get(name);
  if (known && frozen !== null) {
    versions.add(known.version);
    return known.made as Promise<T>;
  }
  const answer = await fetch(from + filesOf(frozen) + name, { signal });
  if (!answer.ok) throw new Error(await whyNot(answer, name));
  const version = answer.headers.get(VERSION);
  versions.add(version);
  const tag = answer.headers.get("etag") ?? "";
  if (tag && known?.tag === tag) {
    await answer.body?.cancel();
    return known.made as Promise<T>;
  }
  const made = make(answer);
  if (keptOf === of) kept.set(name, { tag, version, made });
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
  /** The name of a simulation that is kept for a contest. */
  frozen?: string | null;
}

export async function equip(map: number, parties: object[], signal: AbortSignal, { bot, others = [], from = "", frozen = null }: Besides = {}): Promise<Equipped> {
  // Always in the same order, so that the server makes the files of the same maps only once
  const maps = [...new Set([map, ...others])].sort((a, b) => a - b).join("-");
  const loading: Loading = { signal, from, frozen, of: frozen, versions: new Set() };
  keepOnly(frozen);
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

/** Mercenary heroes for a whole campaign: src/campaign-simulator/mercenaries.json */
export const TEAMS_FILE = "teams.json";

/** What a whole campaign needs: the ground of all its maps. */
export async function equipStory(teams: object, signal: AbortSignal): Promise<Equipment> {
  const loading: Loading = { signal, from: "", frozen: null, of: STORY, versions: new Set() };
  keepOnly(STORY);
  const [program, world, ground, props, texts] = await Promise.all([
    load("simulation.wasm", (answer) => WebAssembly.compileStreaming(answer), loading),
    load("campaign/world.db", bytesOf, loading),
    load("campaign/ground.db", bytesOf, loading),
    load("campaign/props.db", bytesOf, loading),
    load("campaign/texts.json", async (answer) => (await answer.json()) as Record<string, string>, loading),
  ]);
  const words = new TextEncoder();
  const read = Object.entries({ ...texts, [TEAMS_FILE]: JSON.stringify(teams) }).map(([path, text]) => [path, words.encode(text)]);
  return { program, files: { ...Object.fromEntries(read), "world/world.db": world, "world/ground.db": ground, "world/props.db": props } };
}

/** `party` is the place of the team among those that `equip` got. */
export const orderFor = (team: Pick<Team, "map" | "farm" | "mode">, party: number, seed: number): Order => {
  const order = [team.farm ?? String(team.map), "--party", partyFile(party), "--seed", String(seed), "--json"];
  return team.mode === "normal" ? [...order, "--normal"] : order;
};

/** The same in a contest: src/contest/contest.ts. `equip` has to get its `bot` and the name of its simulation too. */
export const orderIn = ({ bot, options, ...place }: Pick<Setting, "map" | "farm" | "mode" | "bot" | "options">, party: number, seed: number): Order => [
  ...orderFor(place, party, seed),
  ...(bot ? ["--bot", BOT_FILE] : []),
  ...options,
];

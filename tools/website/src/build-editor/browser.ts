// Plays simulations in the browser, so that a server for many has nothing to do. It is the same program as on the own computer, compiled to
// WebAssembly, and it says the same.

import { tellRun } from "../leaderboard/heard";
import { BOT_FILE, equip, orderFor } from "./equipment";
import type { Game } from "./numbers";
import type { Order, Told } from "./player";
import type { Equipment } from "./program";
import { simulate, type Asked, type Line, type Run } from "./runs";
import type { Team } from "./team";

/** Each one needs up to about 200 MB. */
const MOST_PLAYERS = 8;
/** Phones and tablets have less memory for a page, and close it when that is not enough. */
const MOST_ON_A_PHONE = 2;

/** One core stays free for the page and for everything else. */
export const playersFor = (runs: number, cores: number, isPhone: boolean) =>
  Math.max(1, Math.min(runs, cores - 1, isPhone ? MOST_ON_A_PHONE : MOST_PLAYERS));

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

/** Plays one thing after the other, and hands over each line as it is. Throws if it could not be played. */
export async function playOnce(equipment: Equipment, order: Order, hear: (line: string) => void, signal: AbortSignal, make: () => Player = newPlayer): Promise<void> {
  const player = make();
  try {
    const error = await new Promise<string | null>((done, fail) => {
      if (signal.aborted) fail(signal.reason as Error);
      signal.addEventListener("abort", () => fail(signal.reason as Error), { once: true });
      player.onerror = (event) => fail(new Error(event.message || "The browser could not start it."));
      player.onmessage = ({ data }: MessageEvent<Told>) => ("line" in data ? data.line.trim() !== "" && hear(data.line) : done(data.error));
      player.postMessage(equipment);
      player.postMessage(order);
    });
    if (error !== null) throw new Error(error);
  } finally {
    player.terminate();
  }
}

/** How many of so many runs play at the same time on this device. */
export const isPhone = () => matchMedia("(pointer: coarse)").matches;
export const playersHere = (runs: number) => playersFor(runs, navigator.hardwareConcurrency || 2, isPhone());

/** The same as `simulate` in runs.ts, on this device. */
export async function simulateHere(
  game: Game,
  team: Team,
  { runs, seed, bot, others, film }: Asked,
  hear: (line: Line) => void,
  signal: AbortSignal,
): Promise<void> {
  hear({ is: "loading" });
  const { equipment, version } = await equip(team.map, [game.partyFile(team)], signal, { bot, ...(others ? { others } : {}) });
  const own = [...(bot ? ["--bot", BOT_FILE] : []), ...(film ? ["--film"] : [])];
  const orders = Array.from({ length: runs }, (_, at) => [...orderFor(team, 0, seed + at), ...own]);
  const tell = (line: Line) => {
    // What another bot does with the team says nothing about the team
    if (line.is === "run" && !bot) tellRun({ team, run: line, version });
    hear(line);
  };
  await playAll({ players: playersHere(runs), orders, equipment }, tell, signal);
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
  const { equipment, version } = await equip(first.team.map, teams.map((it) => game.partyFile(it)), signal);
  const byOrder = new Map(jobs.map((it) => [orderFor(it.team, teams.indexOf(it.team), it.seed), it]));
  let failed: string | null = null;
  const tell = (line: Line, order?: Order) => {
    const job = order && byOrder.get(order);
    if (line.is === "failed") failed = line.error;
    else listen(job, line);
    if (line.is === "run" && job) tellRun({ team: job.team, run: line, version });
  };
  await playAll({ players: playersHere(jobs.length), orders: [...byOrder.keys()], equipment }, tell, signal);
  if (failed !== null) throw new Error(failed);
}

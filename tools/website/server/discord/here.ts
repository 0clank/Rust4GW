// The bot of this server, if Coolify was told its values.

import type { KeyObject } from "node:crypto";
import { tally } from "../counting.ts";
import { endOf, questDay } from "../../src/today/rotation.ts";
import { KNOWS } from "../knows.ts";
import type { Store } from "../store/open.ts";
import { todayOf } from "../today.ts";
import { answerDiscord, readKey } from "./bot.ts";
import { channelFrom, postDay } from "./daily.ts";
import { linkToAdd, register } from "./register.ts";

interface Bot {
  id: string;
  secret: string;
  key: KeyObject;
}
let made: { bot: Bot | null } | null = null;
function theBot(): Bot | null {
  if (made) return made.bot;
  const { DISCORD_CLIENT_ID: id, DISCORD_CLIENT_SECRET: secret, DISCORD_PUBLIC_KEY: key } = process.env;
  made = { bot: null };
  try {
    if (id && secret && key) made.bot = { id, secret, key: readKey(key.trim()) };
  } catch (error) {
    problem = String(error);
    console.error(error);
  }
  return made.bot;
}

/** Why Discord does not know the commands. */
let problem: string | null = null;
let isKnown = false;

export type State = "off" | "starting" | "ready" | { problem: string };
export function stateOfBot(): State {
  const bot = theBot();
  return problem !== null ? { problem } : bot === null ? "off" : isKnown ? "ready" : "starting";
}
/** Where one adds it, or `null` without a bot. */
export const addBot = (): string | null => {
  const bot = theBot();
  return bot && linkToAdd(bot.id);
};

export async function answerHere(request: Request): Promise<Response> {
  const bot = theBot();
  if (!bot) return new Response("Discord is not connected here.", { status: 404 });
  return answerDiscord(request, bot.key, KNOWS, (what) => tally(`api discord-${what}`));
}

/** Once after each start, and again as long as it does not work. */
export async function beginBot(): Promise<void> {
  const bot = theBot();
  if (!bot || isKnown) return;
  // Discord only waits for three seconds, and the first answer after a start would take that long
  await Promise.all([KNOWS.known(), todayOf(KNOWS, questDay(Date.now()))]);
  try {
    await register(bot);
    [isKnown, problem] = [true, null];
  } catch (error) {
    problem = error instanceof Error ? error.message : String(error);
    throw error;
  }
}

let postProblem: string | null = null;
/** Why the quests of the day did not get into their channel. */
export const problemOfPost = (): string | null => postProblem;

/** Writes the quests of today into their channel, if there is one. Gives the milliseconds until the next ones. */
export async function postToday(store: Store): Promise<number> {
  const now = Date.now();
  try {
    const channel = channelFrom(process.env);
    if (channel) await postDay(store, channel, (day) => todayOf(KNOWS, day), now);
    postProblem = null;
  } catch (error) {
    postProblem = error instanceof Error ? error.message : String(error);
    throw error;
  }
  return Math.max(0, endOf(questDay(now)) - Date.now()) + SOON;
}
/** So that the clock is surely past the change. */
const SOON = 1_000;

// The bot of this server, if Coolify was told its values.

import type { KeyObject } from "node:crypto";
import { loadMeasured } from "../../src/measured/measured.ts";
import { SOURCES } from "../api/here.ts";
import { tally } from "../counting.ts";
import { theGame } from "../game.ts";
import { knownFor } from "../known.ts";
import { testedTeam } from "../leaderboard.ts";
import { theStore } from "../store/open.ts";
import { answerDiscord, readKey } from "./bot.ts";
import type { Knows } from "./commands.ts";
import { linkToAdd, register } from "./register.ts";

const KNOWS: Knows = {
  file: SOURCES.file,
  board: SOURCES.board,
  game: theGame,
  known: async () => knownFor(await theGame()),
  measured: async (map) => (await loadMeasured(map)) ?? null,
  tested: async (id) => {
    const store = await theStore();
    return store && testedTeam(store, id);
  },
};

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
  if (!bot) return new Response("There is no bot here.", { status: 404 });
  return answerDiscord(request, bot.key, KNOWS, (what) => tally(`api discord-${what}`));
}

/** Once after each start, and again as long as it does not work. */
export async function beginBot(): Promise<void> {
  const bot = theBot();
  if (!bot || isKnown) return;
  // Discord only waits for three seconds, and the first answer after a start would take that long
  await Promise.all([KNOWS.known(), KNOWS.file("foes"), KNOWS.file("maps")]);
  try {
    await register(bot);
    [isKnown, problem] = [true, null];
  } catch (error) {
    problem = error instanceof Error ? error.message : String(error);
    throw error;
  }
}

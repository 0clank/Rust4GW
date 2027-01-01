// All kinds of contests, and what the server does for them.

import type { Game } from "../src/build-editor/numbers.ts";
import type { Contest } from "../src/contest/contest.ts";
import { checkEntry, checksOf, type Kind, type PlayIn } from "./contests.ts";
import { thaw, type Source } from "./frozen.ts";
import { PUZZLE_FIGHTS } from "./puzzles.ts";
import type { Store } from "./store/open.ts";
import { TOURNAMENTS } from "./tournament.ts";

export const KINDS: readonly Kind[] = [TOURNAMENTS, PUZZLE_FIGHTS];

/** The contest with this id. */
export async function contestWith(store: Store, id: string): Promise<Contest | null> {
  const kind = KINDS.find((it) => id.startsWith(`${it.name}/`));
  return kind ? kind.find(store, id) : null;
}

/** Begins what is to begin, and forgets the simulations that nobody can play any more. */
export async function beginContests(store: Store, source: Source, game: Game, now = Date.now(), kinds = KINDS): Promise<void> {
  for (const it of kinds) await it.begin(store, source, game, now);
  const wanted = await Promise.all(kinds.map((it) => it.frozen(store, now)));
  await thaw(store, wanted.flat());
}

/** Plays one thing for the contests, and says how that went. `null` if there is nothing to play. What could not be played comes into `failed`. */
export async function playForContests(store: Store, play: PlayIn, failed: Set<string>, now = Date.now(), kinds = KINDS): Promise<"same" | "different" | "failed" | "played" | null> {
  for (const it of kinds) if (await it.goOn?.(store, play, now)) return "played";
  const running = (await Promise.all(kinds.map((it) => it.running(store, now)))).flat();
  const checks = await Promise.all(running.map((it) => checksOf(store, it, failed)));
  const one = checks.flatMap((it) => it.slice(0, 1))[0];
  if (!one) return null;
  try {
    return await checkEntry(store, one, play);
  } catch (error) {
    console.error(`${one.entry.id} in ${one.contest.id} cannot be checked:`, error);
    failed.add(one.entry.id);
    return "failed";
  }
}

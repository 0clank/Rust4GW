// The facts about the game, for what the server has to check.

import { Game } from "../src/build-editor/numbers.ts";
import { answers } from "./answers.ts";
import type { Facts } from "../src/build-editor/facts.ts";

let known: { facts: Facts; game: Game } | null = null;

export async function theGame(): Promise<Game> {
  const facts = await answers().facts();
  if (known?.facts !== facts) known = { facts, game: new Game(facts) };
  return known.game;
}

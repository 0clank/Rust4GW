// A puzzle fight and our team for it, as the simulation reads them. `npm run puzzles` writes all of them to apps/mcp/tests/puzzles.json. There
// `cargo test` plays them, so each change of the bot or of the simulation shows by itself whether every puzzle can still be beaten.

import type { Game } from "../../src/build-editor/numbers";
import type { Team } from "../../src/build-editor/team";
import { botOf, type Puzzle } from "../../src/puzzles/puzzles";

/** From the folder of the website. */
export const FIGHTS = "../../apps/mcp/tests/puzzles.json";

export const fightOf = (game: Game, puzzle: Puzzle, team: Team) => ({
  slug: puzzle.slug,
  boss: puzzle.boss,
  map: puzzle.map,
  mode: puzzle.mode,
  /** Without one the bot of the mission plays. */
  bot: botOf(puzzle),
  party: game.partyFile(team),
});

/** Each fight on a line of its own, so that a change shows which one it was. */
export const fightsFile = (all: ReturnType<typeof fightOf>[]) => `[\n${all.map((it) => JSON.stringify(it)).join(",\n")}\n]\n`;

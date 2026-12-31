// Where the bot of Discord and the page of the day read everything.

import type { Game } from "../src/build-editor/numbers.ts";
import type { Mode } from "../src/build-editor/team.ts";
import { loadTeams, type MeasuredPlace } from "../src/measured/measured.ts";
import type { Known } from "../src/team-finder/known.ts";
import type { Sources } from "./api/endpoints.ts";
import { SOURCES } from "./api/here.ts";
import { anyTeam } from "./boards.ts";
import { theGame } from "./game.ts";
import { knownFor } from "./known.ts";
import { theStore } from "./store/open.ts";

export interface Knows extends Pick<Sources, "file" | "board" | "overall"> {
  game: () => Promise<Game>;
  known: () => Promise<Known>;
  /** What we have measured on a map or in a mission, by its slug. */
  measured: (slug: string, mode: Mode) => Promise<MeasuredPlace | null>;
  /** A team of the leaderboards. */
  tested: (id: string) => Promise<unknown>;
}

/** Those of this server. */
export const KNOWS: Knows = {
  file: SOURCES.file,
  board: SOURCES.board,
  game: theGame,
  known: async () => knownFor(await theGame()),
  measured: loadTeams,
  overall: SOURCES.overall,
  tested: async (id) => anyTeam(await theStore(), id),
};

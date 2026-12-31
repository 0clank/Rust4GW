// The teams for beginners as the build editor and the simulation want them.

import type { Game } from "../build-editor/numbers";
import { memberFrom } from "../build-editor/presets";
import { newTeam, type Team } from "../build-editor/team";
import { PLAYERS, TEAMS, withCheapRunes, type TeamKey } from "./teams";

const NAMES: Record<TeamKey, string> = { early: "First heroes, with Koss", first: "First heroes", next: "First heroes, with runes and two elites" };

/** Without any rank of a title, because a beginner has none. */
export function teamOf(game: Game, key: TeamKey, profession: string): Team {
  const player = PLAYERS[profession]!;
  const members = [key === "next" ? withCheapRunes(player) : player, ...TEAMS[key]].map((it) => memberFrom(game, it));
  const titles = Object.fromEntries(game.basics.titles.map((it) => [it.name, 0]));
  return { ...newTeam(game.basics), name: NAMES[key], mode: "normal", members, titles };
}

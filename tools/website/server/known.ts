// The teams that everybody knows, for the server: those of the PvX wiki and our own.

import { loadExperiments } from "../src/build-editor/experiments.ts";
import type { Game } from "../src/build-editor/numbers.ts";
import { loadPresets } from "../src/build-editor/presets.ts";
import { shortOf } from "../src/measured/links.ts";
import { loadMeasured, loadMissions, loadOverview } from "../src/measured/measured.ts";
import type { Known } from "../src/team-finder/known.ts";
import { teamsFor } from "../src/team-finder/teams.ts";
import { idOfTeam } from "./leaderboard.ts";

const read = new WeakMap<Game, Promise<Known>>();
export function knownFor(game: Game): Promise<Known> {
  const before = read.get(game);
  if (before) return before;
  const all = Promise.all([loadPresets(), loadExperiments(), loadOverview()]).then(([presets, experiments, overview]): Known => ({ game, presets, experiments, overview, players: null }));
  read.set(game, all);
  return all;
}

const named = new WeakMap<Known, Map<string, { key: string; name: string }>>();
/** By what the leaderboards call the teams, in all sizes. */
export function namesOfKnown(known: Known): Map<string, { key: string; name: string }> {
  const before = named.get(known);
  if (before) return before;
  const all = new Map<string, { key: string; name: string }>();
  const sizes = new Map(known.game.facts.maps.filter((it) => !it.farm).map((it) => [it.party, it]));
  for (const place of sizes.values()) for (const { key, team } of teamsFor(known, place, "hard")) all.set(idOfTeam(team), { key, name: shortOf(team.name) });
  named.set(known, all);
  return all;
}

let ranks: Promise<Map<number, Map<string, number>>> | null = null;
/** For each map and mission that we have measured, the places of the known teams there in hard mode, by their keys. */
export const ranksOfKnown = (): Promise<Map<number, Map<string, number>>> =>
  (ranks ??= loadOverview().then(async (overview) => {
    const missions = (await loadMissions()).filter((it) => it.mode === "hard");
    const all = [...(await Promise.all(Object.keys(overview?.maps ?? {}).map(loadMeasured))), ...missions];
    return new Map(all.flatMap((it) => (it ? [[it.map, new Map(it.teams.map(({ key }, rank) => [key, rank]))]] : [])));
  }));

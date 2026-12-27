// The teams that were measured in the simulation: those of the PvX wiki and our own.

import type { Game } from "../build-editor/numbers";
import { teamOf, type Experiments } from "../build-editor/experiments";
import { teamFrom, type Presets } from "../build-editor/presets";
import { newTeam, type Team } from "../build-editor/team";
import { slugOf } from "../site/data";

export interface Candidate {
  /** Such as "7-hero-heroic-mesmerway-minions". It stays the same for as long as the preset has this name. */
  key: string;
  team: Team;
  /** Of a smaller one: the team it is from, and who is left of it. */
  from?: { key: string; members: number[] };
}

/** Numbers of maps, and how many can go there at most. Everywhere else, eight can come from an outpost further away. */
// https://wiki.guildwars.com/wiki/Vanquisher: "The areas on the Western and Eastern halves of Shing Jea Island can only be vanquished with a
// maximum party size of 4 or 6, respectively." The recorded parties were as large.
const SMALL: Record<number, number> = {
  235: 4, // Panjiang Peninsula
  236: 4, // Kinya Province
  238: 4, // Sunqua Vale
  245: 4, // Minister Cho's Estate
  196: 6, // Jaya Bluffs
  237: 6, // Haiju Lagoon
  313: 6, // Saoshang Trail
};
export const mostOn = (map: number) => SMALL[map] ?? 8;

/** This page has a build for the player that goes with any heroes. The teams without one get it, so that the heroes are what differs. */
const PLAYER_OF = "7 Hero Heroic Mesmerway";

export function candidates(game: Game, presets: Presets, experiments: Experiments, map: number): Candidate[] {
  const before: Team = { ...newTeam(game.basics), map, mode: "hard" };
  const player = presets.teams.find((it) => it.name === PLAYER_OF && it.player)?.player;
  if (!player) throw new Error(`The presets have no player for ${PLAYER_OF}`);
  const all = [
    ...presets.teams.map((it) => teamFrom(game, { ...it, player: it.player ?? player }, before)),
    ...experiments.teams.map((it) => teamOf(game, it, before)),
  ];
  return all.map((team) => ({ key: slugOf(team.name), team }));
}

/** Only with these members, in the order of the whole team, if there are any. */
const only = ({ team }: Candidate, members: number[]): Team => ({ ...team, name: `${team.name}, for ${members.length}`, members: members.map((at) => team.members[at]!) });

/** The team of a link from another page: `linkToTeam` in links.ts. */
export function knownTeam(all: Candidate[], key: string, members: number[] | null): Team | null {
  const found = all.find((it) => it.key === key);
  if (!found || !members) return found?.team ?? null;
  return members.every((at) => found.team.members[at]) ? only(found, members) : null;
}

/** What a member did in the runs of its team, on average. */
export interface Worth {
  damage: number;
  healing: number;
}

/** The player and the heroes that did the most: every third one for its healing, the others for their damage. */
export function smaller({ key, team }: Candidate, most: number, worth: Worth[]): Candidate {
  if (team.members.length <= most) return { key, team };
  const heroes = team.members.map((_, at) => at).slice(1);
  const healers = Math.max(1, Math.floor((most - 1) / 3));
  const by = (what: keyof Worth) => (a: number, b: number) => worth[b]![what] - worth[a]![what] || a - b;
  const healing = [...heroes].sort(by("healing")).slice(0, healers);
  const fighting = heroes.filter((it) => !healing.includes(it)).sort(by("damage")).slice(0, most - 1 - healers);
  const kept = [0, ...healing, ...fighting].sort((a, b) => a - b);
  return { key: `${key}-for-${most}`, team: only({ key, team }, kept), from: { key, members: kept } };
}

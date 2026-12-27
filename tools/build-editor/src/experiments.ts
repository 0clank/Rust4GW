// Teams and builds that were made up here: no page of the PvX wiki has them. experiments.json has what they play and how they did in the
// simulation.

import type { Game } from "./numbers";
import { memberFrom, type Wanted } from "./presets";
import { newTeam, type Team } from "./team";

export type Kind = "strong" | "healer" | "funny";

/** What the same runs in hard mode ended with. */
export interface Measured {
  runs: number;
  cleared: number;
  /** Of the whole party, per run. */
  deaths: number;
  /** Of the whole party, per second of fighting. */
  damage: number;
  taken: number;
  /** Maps that it did not clear in half of the runs. */
  loses: string[];
}

interface Tried {
  name: string;
  kind: Kind;
  /** What is new in it, and what it does. */
  idea: string;
  /** What the player has to know. */
  play?: string;
  measured: Measured;
}

export interface Experiment extends Tried {
  player: Wanted;
  heroes: Wanted[];
}

/** For the player, measured with the heroes of Mesmerway. */
export interface PlayerExperiment extends Tried {
  build: Wanted;
}

export interface Experiments {
  /** On how many maps the runs were. */
  maps: number;
  /** What Mesmerway did in the same runs. */
  mesmerway: Measured;
  teams: Experiment[];
  builds: PlayerExperiment[];
}

/** Only loaded when somebody looks for a preset. */
export const loadExperiments = async () => (await import("./experiments.json")).default as unknown as Experiments;

/** For the teams with Comfort Animal, which only brings a pet that somebody has already. */
// https://wiki.guildwars.com/wiki/Animal_companion
export const ABOUT_PETS =
  "Whoever has Comfort Animal needs a pet of their own first: let each of them use Charm Animal once, for example in the Zaishen " +
  "Menagerie Grounds. After that Comfort Animal alone brings it along.";

/** The team plays where the one before it did. */
export function teamOf(game: Game, { name, idea, play, player, heroes }: Experiment, { map, mode }: Team): Team {
  const all = [player, ...heroes];
  const hasPets = all.some((it) => it.skills.includes("Comfort Animal"));
  const notes = [idea, ...(play ? [play] : []), ...(hasPets ? [ABOUT_PETS] : [])].join("\n");
  return { ...newTeam(game.basics), name, notes, members: all.map((it) => memberFrom(game, it)), map, mode };
}

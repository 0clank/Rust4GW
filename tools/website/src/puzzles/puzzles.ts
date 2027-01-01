// Puzzle fights: one boss, always the same, and odd rules for the team. Whoever beats it fastest is on top. Each can be solved: scripts/puzzles
// plays a team that does, and solved.json has how long it took.

import type { Run } from "../build-editor/runs";
import type { Mode, Team } from "../build-editor/team";
import type { Rule } from "../contest/rules";

/** Every team plays with the same luck, one run for each seed. So nobody can wait for a lucky one. */
export const SEEDS: readonly number[] = [1, 2, 3, 4, 5];

export interface Puzzle {
  /** The part of its address. Results are kept under it, so whoever changes the boss or the rules gives it another one. */
  slug: string;
  name: string;
  /** Its name in the game, as the simulation tells it. */
  boss: string;
  /** What one meets there. */
  about: string;
  map: number;
  mode: Mode;
  /** Where the party comes from, and where the boss stands. Nothing in a mission, which its own bot plays. */
  way: { from: number; to: [x: number, y: number] } | null;
  rules: readonly Rule[];
  /** From 1 to 3. */
  hard: 1 | 2 | 3;
  /** The month that it begins with, such as "2027-02", if it came later than the first ones. In the middle of a month its map would be missing. */
  since?: string;
}

const NO_CONSUMABLES: Rule = { is: "no_consumables" };

export const PUZZLES: readonly Puzzle[] = [
  {
    slug: "no-elites",
    name: "Ordinary people",
    boss: "Rahse Windcatcher",
    about: "Two Blood Drinkers and two Stone Scale Kirin guard this Elementalist. With eight elite skills that is nothing, so this time nobody has one.",
    map: 209,
    mode: "hard",
    way: { from: 287, to: [22992, 6083] },
    rules: [{ is: "no_elites" }, NO_CONSUMABLES],
    hard: 1,
  },
  {
    slug: "four-skills",
    name: "Half a bar",
    boss: "Ritualist's Construct",
    about: "One of Shiro's constructs, with four Afflicted beside it. Everybody takes only the four skills that matter.",
    map: 205,
    mode: "hard",
    way: { from: 298, to: [19200, 12403] },
    rules: [{ is: "skills", most: 4 }, NO_CONSUMABLES],
    hard: 1,
  },
  {
    slug: "no-healers",
    name: "Nobody heals",
    boss: "Scourgewind, Elder Guardian",
    about: "This plant heals itself, and six Rot Wallows stand around it. Nobody heals your team: Monks and Ritualists stay at home.",
    map: 203,
    mode: "hard",
    way: { from: 279, to: [6814, 20713] },
    rules: [{ is: "without", profession: "monk" }, { is: "without", profession: "ritualist" }, NO_CONSUMABLES],
    hard: 2,
  },
  {
    slug: "two-friends",
    name: "Two good friends",
    boss: "Cultist Milthuran",
    about: "A Necromancer with three other Outcasts, and only two heroes at your side.",
    map: 202,
    mode: "hard",
    way: { from: 234, to: [10049, -800] },
    rules: [{ is: "heroes", most: 2 }, NO_CONSUMABLES],
    hard: 1,
  },
  {
    slug: "eight-professions",
    name: "One of each",
    boss: "Bramble Everthorn",
    about: "An Assassin with six guards. Each profession may come along once, so find a place for all eight.",
    map: 128,
    mode: "hard",
    way: { from: 222, to: [-236, 9642] },
    rules: [{ is: "all_different" }, NO_CONSUMABLES],
    hard: 2,
  },
  {
    slug: "only-warriors",
    name: "All warriors",
    boss: "Kayali the Brave",
    about: "The boss is a Warrior with five Outcasts, and everybody whom you bring is a Warrior too. Who keeps them alive?",
    map: 200,
    mode: "hard",
    way: { from: 278, to: [14716, -9423] },
    rules: [{ is: "only", profession: "warrior" }, NO_CONSUMABLES],
    hard: 2,
  },
  {
    slug: "no-mesmers",
    name: "Without the usual ones",
    boss: "Seacrash, Elder Guardian",
    about: "Seven Rot Wallows and an Island Guardian, and a plant that shakes the ground. Our best teams live from Mesmers and Necromancers, and both stay at home.",
    map: 199,
    mode: "hard",
    way: { from: 288, to: [-18204, 5619] },
    rules: [{ is: "without", profession: "mesmer" }, { is: "without", profession: "necromancer" }, NO_CONSUMABLES],
    hard: 2,
  },
  {
    slug: "each-skill-once",
    name: "Nothing twice",
    boss: "Razortongue Frothspit",
    about: "Two Creeping Carp and three Irukandji swim with this Ranger. What one of you plays, nobody else may.",
    map: 198,
    mode: "hard",
    way: { from: 193, to: [3713, 5753] },
    rules: [{ is: "each_skill_once" }, NO_CONSUMABLES],
    hard: 1,
  },
  {
    slug: "alone",
    name: "All alone",
    boss: "Tahkayun Tsi",
    about: "Only you and one insect, an Assassin of level 27. Have an answer to its combo.",
    map: 236,
    mode: "hard",
    way: { from: 251, to: [9543, 15425] },
    rules: [{ is: "heroes", most: 0 }, NO_CONSUMABLES],
    hard: 3,
  },
  {
    slug: "shiro-with-three-heroes",
    name: "Four against Shiro",
    boss: "Shiro Tagachi",
    about: "The end of Factions with half a party. The gate closes behind you, and only Mhenlo comes along.",
    map: 226,
    mode: "hard",
    way: null,
    rules: [{ is: "heroes", most: 3 }, NO_CONSUMABLES],
    hard: 3,
  },
  {
    slug: "kuunavang-without-monks",
    name: "No Monk for the dragon",
    boss: "Kuunavang",
    about: "The dragon flies from gate to gate, and new guards come every two minutes. The helpers of the mission fight as always, but your own team has neither Monk nor Mesmer.",
    map: 204,
    mode: "hard",
    way: null,
    rules: [{ is: "without", profession: "monk" }, { is: "without", profession: "mesmer" }, NO_CONSUMABLES],
    hard: 2,
  },
];

export const puzzleAt = (slug: string) => PUZZLES.find((it) => it.slug === slug);

/** The team as it goes to the boss. What nobody may bring stays at home. */
export const packed = ({ map, mode }: Puzzle, team: Team): Team => ({ ...team, map, farm: null, mode, consumables: [], stones: [] });

/** Minutes. Whoever needs longer has lost. */
const LONGEST = 10;

/** What plays it: straight to the boss, and through whoever is in the way. The usual bot of a mission plays that one. */
export function botOf({ name, map, mode, way }: Puzzle): object | null {
  if (!way) return null;
  const { from, to } = way;
  return {
    format: "BotsHub bot",
    version: 1,
    name,
    category: "Farms",
    duration: LONGEST / 2,
    max_duration: LONGEST,
    start: from,
    mode,
    party: { team: "keep" },
    fight: { loot: false, chests: false },
    actions: [
      // The simulation begins behind the exit
      { do: "leave_outpost", map, way: [to] },
      { do: "route", points: [to] },
      { do: "clear", at: to, range: 2_500 },
    ],
  };
}

/** Seconds until the boss was dead, or `null` if the party has lost. It has one try: once all are dead, the run is over. */
export function beatenAfter({ boss }: Pick<Puzzle, "boss">, { mission, foes, kinds, shrines }: Pick<Run, "mission" | "foes" | "kinds" | "shrines">): number | null {
  const wiped = shrines[0]?.[0] ?? Infinity;
  const died = mission ? mission.won && mission.won * 1_000 : foes.find((it) => kinds[it.kind]?.name === boss)?.died;
  return died && died < wiped ? died / 1_000 : null;
}

// Which bars of the team pages play together. The pages show them in tables for people, with columns for different players and with
// "OR", so somebody has to read them. Bars are counted from 0, from the top of the page.

/** A bar of the overview, or the number of one that is only further down in the page, among all those with attributes. */
export type Part = number | { bar: number; skills?: string[]; hero?: string } | { build: number; skills?: string[] };

export interface Setup {
  /** What is different from the other ones on the same page. */
  variant?: string;
  /** Without one the page leaves it to the reader. */
  player?: Part;
  heroes: Part[];
}

/** So many bars in a row, or every second one of them. */
const from = (first: number, many: number, step = 1): number[] => Array.from({ length: many }, (_, at) => first + at * step);

const forBoth = (first: number, heroes: number, variant = ""): Setup[] => [
  { variant: `${variant}for melee players`, heroes: from(first, heroes, 2) },
  { variant: `${variant}for casters`, heroes: from(first + 1, heroes, 2) },
];
/** With "of the Necromancer" and the like. */
const LENT = "weapons that lend attributes";

/** By the part of the title behind "Build:Team - ". */
export const TEAMS: Record<string, Setup[]> = {
  "2 Hero Jagged Bombers": [{ heroes: [0, 1] }],
  "3 Hero Balanced": [{ heroes: from(0, 3) }],
  "3 Hero Discordway": [{ player: 0, heroes: from(1, 3) }],
  "5 Hero BiP Melee Elementalist Support": [{ player: 0, heroes: from(1, 5) }],
  "5 Hero Dual Mesmer": [
    ...forBoth(0, 5),
    ...forBoth(10, 5, `${LENT}, `),
    { variant: "three mesmers, for melee players", heroes: [0, 2, 4, 6, { build: 4 }] },
    { variant: "three mesmers, for casters", heroes: [1, 3, 5, 7, { build: 4 }] },
  ],
  "6 Hero Dual Melee": [{ heroes: from(0, 6) }],
  "7 Hero Dual Mesmer Discord": [
    { heroes: from(0, 7) },
    { variant: "full backline", heroes: [0, 1, 2, { build: 7 }, { build: 8 }, 5, 6] },
  ],
  "7 Hero Heroic Mesmerway": [
    { variant: "five mesmers", player: 0, heroes: from(1, 7) },
    { variant: `five mesmers, ${LENT}`, player: 8, heroes: from(9, 7) },
    { variant: "minions", player: 16, heroes: from(17, 7) },
    { variant: `minions, ${LENT}`, player: 24, heroes: from(25, 7) },
    { variant: "Splinter Weapon, spear", player: 32, heroes: from(33, 7) },
    { variant: "Splinter Weapon, daggers", player: 40, heroes: from(41, 7) },
    { variant: `Splinter Weapon, spear, ${LENT}`, player: 48, heroes: from(49, 7) },
    { variant: `Splinter Weapon, daggers, ${LENT}`, player: 56, heroes: from(57, 7) },
  ],
  "7 Hero Keystone Discordway": [
    // The page has a player with Assassin's Promise for each profession. This is that of the necromancer
    { variant: "Assassin's Promise", player: { build: 10 }, heroes: [3, 5, 7, 8, 9, 10, 11] },
    { variant: "Assassin's Promise, against fighters", player: { build: 10 }, heroes: [2, 5, 7, 8, 9, 10, 11] },
    { variant: "Fevered Dreams", player: 1, heroes: [4, 6, 7, 8, 9, 10, 11] },
  ],
  "7 Hero Markway": [
    { player: 0, heroes: from(1, 7) },
    { variant: "Ether Renewal", player: 0, heroes: [1, 2, 3, 4, 5, 6, { build: 7 }] },
  ],
  "7 Hero Mesmerway": [
    ...forBoth(0, 7, "two healers, "),
    ...forBoth(14, 7, `two healers, ${LENT}, `),
    ...forBoth(28, 7, "one healer, "),
    ...forBoth(42, 7, `one healer, ${LENT}, `),
  ],
  "7 Hero Paneptitude": [
    { heroes: [0, 1, 2, 3, 5, 6, 7] },
    { variant: "minions", heroes: [0, 1, 2, 4, 5, 6, 7] },
  ],
  // "Use Pyre Fierceshot for this build", because a Charr cannot spread diseases
  "7 Hero Petway": [{ player: 0, heroes: [{ bar: 1, hero: "Pyre Fierceshot" }, 2, 3, 4, 5, 6, 7] }],
  "7 Hero RoJway": [
    {
      variant: "for melee players",
      heroes: [
        { bar: 0, skills: ["Strength of Honor", "Judge's Insight"] },
        1,
        2,
        { bar: 4, skills: ["Shatter Hex", "Flesh of My Flesh"] },
        5,
        { bar: 6, skills: ["Blood Bond"] },
        7,
      ],
    },
    {
      variant: "for casters",
      heroes: [
        { bar: 0, skills: ['"Fall Back!"', '"Stand Your Ground!"'] },
        1,
        3,
        { bar: 4, skills: ["Spiritual Pain", "Empathy"] },
        5,
        { bar: 6, skills: ["Enfeebling Blood"] },
        7,
      ],
    },
  ],
  "7 Hero Soul Taker Mesmerway": [
    { player: 0, heroes: [1, 2, 3, 5, 7, 8, 10] },
    { variant: "without minions", player: 0, heroes: [1, 2, 4, 6, 7, 9, 10] },
  ],
};

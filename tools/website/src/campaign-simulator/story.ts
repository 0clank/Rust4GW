// A whole campaign in the simulation, from a new character to the last mission. `mcp campaign --json` says it line by
// line: crates/gw-simulate/src/campaign/told.rs.

export const SIDES = ["kurzick", "luxon"] as const;
export type Side = (typeof SIDES)[number];
/** Those who can begin in Factions. */
export const BEGINNERS = ["warrior", "ranger", "monk", "necromancer", "mesmer", "elementalist", "assassin", "ritualist"] as const;
export type Beginner = (typeof BEGINNERS)[number];

/** Who plays, and the settings. */
export interface Wanted {
  profession: Beginner;
  side: Side;
  /** Seven mercenary heroes from Kaineng Center on: mercenaries.json. */
  mercenaries: boolean;
  /** Gwen, Vekk, Ogden and M.O.X. */
  quickHeroes: boolean;
  sideQuests: boolean;
  seed: number;
}

export type Kind = "quest" | "mission" | "gear" | "heroes" | "points";
/** Its number, its name and what it is about. */
export type Step = [index: number, name: string, kind: Kind];
/** Seconds since the step began, what happened, and what it was about. */
export type Event = [at: number, kind: "map" | "quest" | "reward" | "level" | "skill" | "gear" | "died" | "defeat" | "again" | "left", what: string | number | null];

export interface Played {
  index: number;
  name: string;
  /** In the game. */
  seconds: number;
  /** Where the character is at its end. */
  map: number;
  /** Of its own, and not the 20 that Eye of the North shows. */
  level: number;
  gold: number;
  stored: number;
  skills: number;
  /** Of the character. */
  deaths: number;
  /** Of the whole party. */
  defeats: number;
  heroes: string[];
  /** Nothing for those whose class nobody has recorded. */
  henchmen: [profession: string | null, level: number][];
  /** Why the party did not get through. The story goes on as if it had. */
  error: string | null;
  events: Event[];
}

export interface Story {
  /** All that are going to be played. */
  steps: Step[];
  played: Played[];
  isOver: boolean;
}

export const NOTHING: Story = { steps: [], played: [], isOver: false };

type Line = ({ is: "story" } & Pick<Story, "steps">) | ({ is: "step" } & Played) | { is: "end" } | { is: "failed"; error: string };

/** The story with one more line of the simulation. */
export function withLine(story: Story, text: string): Story {
  const line = JSON.parse(text) as Line;
  if (line.is === "failed") throw new Error(line.error);
  if (line.is === "story") return { ...NOTHING, steps: line.steps };
  if (line.is === "end") return { ...story, isOver: true };
  const { is: _, ...played } = line;
  return { ...story, played: [...story.played, played] };
}

/** What `mcp campaign` is told. `teams` is the file with mercenaries.json in it. */
export const orderFor = ({ profession, side, mercenaries, quickHeroes, sideQuests, seed }: Wanted, teams: string): string[] => [
  "campaign",
  "Factions",
  "--json",
  ...["--profession", profession, "--side", side, "--seed", String(seed)],
  ...(mercenaries ? ["--teams", teams] : []),
  ...(quickHeroes ? [] : ["--no-quick-heroes"]),
  ...(sideQuests ? ["--side-quests"] : []),
];

/** Why nothing was to be done for it, such as a quest that the settings leave out. `null` if it was played or comes later. */
export function whyLeftOut(played: Played | undefined): string | null {
  const why = played?.events.find(([, kind]) => kind === "left")?.[2];
  return why === undefined ? null : String(why);
}

const CHAPTERS: readonly { last: number; name: (side: Side) => string }[] = [
  { last: 210, name: () => "Shing Jea Island" },
  { last: 289, name: () => "Kaineng City" },
  { last: 300, name: (side) => (side === "kurzick" ? "With the Kurzicks" : "With the Luxons") },
  { last: Infinity, name: () => "The palace" },
];

/** The steps in the parts of the story, by the numbers of bots/campaign. */
export function chaptersOf(steps: readonly Step[], side: Side): { name: string; steps: Step[] }[] {
  const all = CHAPTERS.map(({ name }) => ({ name: name(side), steps: [] as Step[] }));
  for (const step of steps) all[CHAPTERS.findIndex((it) => step[0] <= it.last)]!.steps.push(step);
  return all.filter((it) => it.steps.length > 0);
}

export interface Sum {
  seconds: number;
  level: number;
  deaths: number;
  defeats: number;
  failed: Played[];
}

export const sumOf = (played: readonly Played[]): Sum => ({
  seconds: played.reduce((sum, it) => sum + it.seconds, 0),
  level: played.at(-1)?.level ?? 1,
  deaths: played.reduce((sum, it) => sum + it.deaths, 0),
  defeats: played.reduce((sum, it) => sum + it.defeats, 0),
  failed: played.filter((it) => it.error !== null),
});

/** When the character reached which level, in seconds since the beginning. */
export function levelsOf(played: readonly Played[]): [at: number, level: number][] {
  const levels: [number, number][] = [[0, 1]];
  let began = 0;
  for (const { events, level, seconds } of played) {
    for (const [at, kind, what] of events) if (kind === "level") levels.push([began + at, Number(what)]);
    began += seconds;
    // For a quest that the user has to do
    if (level > levels.at(-1)![1]) levels.push([began, level]);
  }
  return levels;
}

// What each page needs before it can show anything. The loading screen lists it: loading.tsx

import { asksForPlaces, GROUPS, type ToolKey } from "./pages";

/** The names of all steps. Those with a file of the server are called like the file. */
export const STEPS = {
  page: "The page",
  world: "Foes, NPCs and quests",
  ground: "Ground of all maps",
  unpack: "Unpack them",
  draw: "Draw the map",
  maps: "Maps",
  foes: "Foes",
  items: "Items",
  npcs: "NPCs",
  pets: "Pets",
  quests: "Quests",
  runs: "Recorded runs",
  story: "Main quests and missions",
  sources: "Bosses, trainers and quests",
  start: "Names of the skills",
  facts: "Skills, armor and rules",
  teams: "Teams and their results",
  trips: "The shared farms",
  today: "Quests of the day",
  tours: "What is known of each mission",
  puzzles: "Bosses and their rules",
  nick: "What Nicholas wants in each week",
};
export type Step = keyof typeof STEPS;

export const NEEDS = {
  "build-editor": ["facts"],
  "team-finder": ["maps", "facts", "teams"],
  "map-viewer": ["world", "ground", "unpack", "draw"],
  walk: ["maps", "foes", "npcs"],
  "route-planner": ["maps", "foes", "facts"],
  "vanquish-guide": ["maps", "foes", "runs", "facts", "teams"],
  tours: ["tours"],
  "farm-finder": ["maps", "foes", "items", "runs", "trips"],
  progress: ["maps", "story", "start", "facts", "teams"],
  "shopping-list": ["sources", "facts", "teams"],
  "beginner-path": ["facts", "sources"],
  today: ["today"],
  "nicholas-the-traveler": ["nick"],
  leaderboard: ["maps", "facts"],
  tournament: ["maps", "facts"],
  puzzles: ["puzzles", "facts", "teams"],
  cinema: ["facts"],
  routes: ["maps"],
  teams: ["maps"],
  "hero-teams": [],
  builds: ["start"],
  "hero-builds": ["start"],
  collections: ["maps"],
  campaign: ["maps", "story"],
  "campaign-simulator": ["maps"],
  foes: ["maps", "foes", "items", "start"],
  items: ["maps", "foes", "items", "npcs"],
  pets: ["maps", "pets", "npcs"],
  npcs: ["maps", "npcs", "items", "foes"],
  quests: ["maps", "npcs", "quests", "items", "start"],
} as const satisfies Record<ToolKey, readonly Step[]>;

/** The map viewer with one question, such as where an item drops, is a page of its own. */
export const PLACES = ["maps", "foes", "items", "npcs", "pets"] as const satisfies readonly Step[];

export interface Opened {
  /** Such as "the farm finder". */
  what: string;
  /** Besides the page itself, which is always the first one. */
  steps: readonly Step[];
}

export function openedTool(at: ToolKey): Opened {
  if (at === "today") return { what: "the quests of today", steps: NEEDS[at] };
  if (at === "nicholas-the-traveler") return { what: "Nicholas the Traveler", steps: NEEDS[at] };
  if (at === "walk") return { what: "the map on foot", steps: NEEDS[at] };
  if (at === "progress") return { what: "your progress", steps: NEEDS[at] };
  const { name } = GROUPS.flatMap((it) => it.tools).find((it) => it.key === at)!;
  // "NPCs" stays as it is
  const isShort = /^[A-Z]{2}/.test(name);
  return { what: `the ${isShort ? name : name.charAt(0).toLowerCase() + name.slice(1)}`, steps: NEEDS[at] };
}

export const PLACES_OPENED: Opened = { what: "the places", steps: PLACES };

/** What is at an address, before the scripts of the page are there. */
export function openedAt(path: string, search: string): Opened {
  const key = path.split("/")[1] ?? "";
  if (key === "map-viewer" && asksForPlaces(search)) return PLACES_OPENED;
  return key in NEEDS ? openedTool(key as ToolKey) : { what: "the page", steps: [] };
}

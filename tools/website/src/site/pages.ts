// All tools of the website. Their pages are in src/routes.

export interface Tool {
  /** Its address is this with a slash in front. */
  key: string;
  name: string;
  what: string;
}

interface Group {
  name: string;
  tools: Tool[];
}

const ALL = [
  {
    name: "Build tools",
    tools: [
      { key: "build-editor", name: "Build editor", what: "Put a team together and play it" },
      { key: "team-finder", name: "Team finder", what: "Find the best team for a map" },
    ],
  },
  {
    name: "Map tools",
    tools: [
      { key: "map-viewer", name: "Map viewer", what: "Every map, and everything on it" },
      { key: "walk", name: "On foot", what: "Walk through any map in 3D" },
      { key: "route-planner", name: "Route planner", what: "Draw a way and see if you survive it" },
      { key: "vanquish-guide", name: "Vanquish guide", what: "What is dangerous for your team on a map" },
      { key: "tours", name: "Mission tours", what: "A short film for each mission: the way, the doors and the bosses" },
      { key: "farm-finder", name: "Farm finder", what: "What gives the most for your time" },
    ],
  },
  {
    name: "For you",
    tools: [
      { key: "progress", name: "My progress", what: "Tick off what you have done, and see where your team goes next" },
      { key: "shopping-list", name: "Shopping list", what: "What you still need for a team, and where to get it" },
      { key: "beginner-path", name: "Beginner path", what: "New to the game? What to do next, with teams that need no elites" },
    ],
  },
  {
    name: "Community",
    tools: [
      { key: "today", name: "Today", what: "Zaishen mission, bounty and vanquish of today" },
      { key: "nicholas-the-traveler", name: "Nicholas the Traveler", what: "What he wants this week, where to farm it, and the way to him" },
      { key: "leaderboard", name: "Leaderboard", what: "The best teams overall, on each map and in each mission" },
      { key: "tournament", name: "Weekly tournament", what: "Enter your best team, and watch the best eight in the finals" },
      { key: "puzzles", name: "Puzzle fights", what: "One boss, one odd rule: who beats it fastest?" },
      { key: "cinema", name: "Cinema", what: "Watch simulated fights in 3D, of the best teams or of yours" },
      { key: "routes", name: "Routes", what: "Farms by what they give, such as titles or weapons, and the way through each of them" },
      { key: "teams", name: "Teams", what: "Whole teams, and whether they work in the game" },
      { key: "hero-teams", name: "Hero teams", what: "Heroes to take along, whatever you play yourself" },
      { key: "builds", name: "Builds", what: "Builds for you to play, and how good others find them" },
      { key: "hero-builds", name: "Hero builds", what: "Builds for a single hero, to put on one of yours" },
      { key: "collections", name: "Collections", what: "Teams put together in lists, such as one for all of Cantha" },
      { key: "campaign", name: "Campaign", what: "Every main quest and mission, step by step" },
      { key: "campaign-simulator", name: "Campaign simulator", what: "Watch a new character go through all of Factions, step by step" },
    ],
  },
  {
    name: "Database",
    tools: [
      { key: "foes", name: "Foes", what: "Places, skills, loot, elites to capture" },
      { key: "items", name: "Items", what: "Who drops it, and what you get for it" },
      { key: "pets", name: "Pets", what: "Where to find each one, and what it does" },
      { key: "npcs", name: "NPCs", what: "Traders, collectors, crafters and all others" },
      { key: "quests", name: "Quests", what: "What to do, what you get, and what comes next" },
    ],
  },
] as const satisfies Group[];

export type ToolKey = (typeof ALL)[number]["tools"][number]["key"];

export const GROUPS: readonly { name: string; tools: readonly { key: ToolKey; name: string; what: string }[] }[] = ALL;

/** The map viewer with one question, such as `/map-viewer?drops=plague-idol`: places/sought.ts */
export const QUESTIONS = ["drops", "foe", "pet", "npc"] as const;
export type Question = (typeof QUESTIONS)[number];

/** Whether this is behind the `?` of the map viewer. Then a light page answers it. */
export function asksForPlaces(search: string): boolean {
  const asked = new URLSearchParams(search);
  return QUESTIONS.some((it) => asked.has(it));
}

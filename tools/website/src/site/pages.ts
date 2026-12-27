// All pages of the website, and which address belongs to which of them. The server, the builder and the pages themselves use this list.

export interface Tool {
  /** Its address is this with a slash in front, and its file `pages/<key>.html`. */
  key: string;
  name: string;
  what: string;
}

export interface Group {
  name: string;
  tools: Tool[];
}

export const GROUPS = [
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
      { key: "route-planner", name: "Route planner", what: "Draw a way and see if you survive it" },
      { key: "vanquish-guide", name: "Vanquish guide", what: "What kills teams on a map" },
      { key: "farm-finder", name: "Farm finder", what: "What gives the most for your time" },
    ],
  },
  {
    name: "Database",
    tools: [
      { key: "foes", name: "Foes", what: "Places, skills, loot, elites to capture" },
      { key: "items", name: "Items", what: "Who drops it, and what you get for it" },
      { key: "pets", name: "Pets", what: "Where to find each one, and what it does" },
      { key: "npcs", name: "NPCs", what: "Traders, collectors, crafters and all others" },
    ],
  },
] as const satisfies Group[];

export type ToolKey = (typeof GROUPS)[number]["tools"][number]["key"];

/** Planned, but without a page yet. */
const LATER: readonly string[] = ["team-finder", "route-planner", "vanquish-guide", "farm-finder"] satisfies ToolKey[];
export const isThere = (tool: ToolKey) => !LATER.includes(tool);

/** What the bar and the start page show. */
export const SHOWN: { name: string; tools: { key: ToolKey; name: string; what: string }[] }[] = GROUPS.map(({ name, tools }) => ({
  name,
  tools: tools.filter((it) => isThere(it.key)),
})).filter((it) => it.tools.length > 0);

/** The page that opens without anything behind the name of the website. */
export const START = "start";
/** These have a page for each of what they list, such as `/items/plague-idol`. */
const WITH_DETAILS: readonly string[] = ["foes", "items", "pets", "npcs", "vanquish-guide"] satisfies ToolKey[];
const KEYS = SHOWN.flatMap((it) => it.tools.map(({ key }): string => key));

/** The map viewer with one question, such as `/map-viewer?drops=plague-idol`: places/sought.ts */
const PLACES = "map-places";
export const QUESTIONS = ["drops", "foe", "pet", "npc"] as const;
export type Question = (typeof QUESTIONS)[number];

/** The keys of all files in `pages`. */
export const PAGES = [START, ...KEYS, PLACES];

/** The key of the page at an address, or `null` if there is none. `search` is what is behind the `?`. */
export function pageAt(path: string, search = ""): string | null {
  const page = pageOf(path);
  const asked = new URLSearchParams(search);
  return page === "map-viewer" && QUESTIONS.some((it) => asked.has(it)) ? PLACES : page;
}

function pageOf(path: string): string | null {
  const [, key = "", name = "", ...more] = path.split("/");
  if (more.length > 0) return null;
  if (key === "") return path === "/" ? START : null;
  if (!KEYS.includes(key)) return null;
  return name === "" || (WITH_DETAILS.includes(key) && /^[a-z0-9-]+$/.test(name)) ? key : null;
}

/** Where addresses from before the website lead. What is behind the `#` in them goes along by itself. */
export const MOVED: Readonly<Record<string, string>> = { "/maps": "/map-viewer", "/maps/": "/map-viewer" };

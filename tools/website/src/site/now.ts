// What all pages have in common: the map and the mode, the team that is open, and what was done last. The map and the mode are in the
// address, so that a page can be shared, and are kept in this browser for the next page.

import { useEffect, useState } from "preact/hooks";
import type { MapOf } from "./data";
import type { ToolKey } from "./pages";

export type Mode = "normal" | "hard";

export interface Now {
  /** The slug of a map, or nothing if none is chosen. */
  map: string | null;
  mode: Mode;
}

const NOW = "site.now";
const LAST = "site.last";
/** The pages of the build editor write these: build-editor/store.ts. */
const OPEN = "build-editor.open";
const SAVED = "build-editor.saved";

export function readKept(key: string): unknown {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "null");
  } catch {
    return null;
  }
}

export function keep(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Without a place to keep it, the page still works until it is closed
  }
}

const isMode = (it: unknown): it is Mode => it === "normal" || it === "hard";

function first(): Now {
  const kept = (readKept(NOW) ?? {}) as Partial<Now>;
  const address = new URLSearchParams(location.search);
  const mode = address.get("mode");
  return {
    map: address.get("map") ?? (typeof kept.map === "string" ? kept.map : null),
    mode: isMode(mode) ? mode : isMode(kept.mode) ? kept.mode : "hard",
  };
}

let now: Now | null = null;
const listeners = new Set<(now: Now) => void>();

export const readNow = (): Now => (now ??= first());

export function setNow(next: Partial<Now>) {
  now = { ...readNow(), ...next };
  keep(NOW, now);
  for (const listener of listeners) listener(now);
}

export function onNow(listener: (now: Now) => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useNow(): Now {
  const [value, setValue] = useState(readNow);
  useEffect(() => onNow(setValue), []);
  return value;
}

/** Changes what stands behind the `?`, without a new page. `null` takes something away. */
export function setAddress(values: Record<string, string | null>, isStep = false) {
  const all = new URLSearchParams(location.search);
  for (const [name, value] of Object.entries(values)) {
    if (value === null || value === "") all.delete(name);
    else all.set(name, value);
  }
  const text = all.toString();
  const address = `${location.pathname}${text === "" ? "" : `?${text}`}${location.hash}`;
  if (isStep) history.pushState(null, "", address);
  else history.replaceState(null, "", address);
}

/** The address of a tool, such as `/items/plague-idol?mode=hard`. */
export function linkTo(tool: ToolKey, detail: string | null, values: Record<string, string | null | undefined> = {}): string {
  const given = Object.entries(values).filter((it): it is [string, string] => typeof it[1] === "string" && it[1] !== "");
  const text = new URLSearchParams(given).toString();
  return `/${tool}${detail ? `/${detail}` : ""}${text === "" ? "" : `?${text}`}`;
}

/** "Wajjun Bazaar, hard". A map with the name of another one also says what it is. */
export const nameOfMap = ({ name, what }: MapOf): string => (what === null || what === "area" || what === "town" || what === "outpost" ? name : `${name}, ${what}`);

// The team

/** What other pages show of a team. The build editor reads all of it: build-editor/team.ts. */
export interface TeamShown {
  name: string;
  /** The player first, with the numbers of the skills, and 0 for an empty place. */
  members: { name: string; profession: string; skills: number[] }[];
}

/** The team that is open in the build editor. */
export function readOpen(): TeamShown | null {
  const team = readKept(OPEN) as { name?: unknown; members?: unknown } | null;
  if (typeof team?.name !== "string" || !Array.isArray(team.members)) return null;
  const members = team.members.map((it: { name?: unknown; profession?: unknown; skills?: unknown } | null) => ({
    name: String(it?.name ?? ""),
    profession: String(it?.profession ?? ""),
    skills: Array.isArray(it?.skills) ? it.skills.map(Number) : [],
  }));
  return { name: team.name, members };
}

/** Its name. */
export const openTeam = (): string | null => readOpen()?.name ?? null;

export function savedTeams(): { name: string }[] {
  const all = readKept(SAVED);
  return Array.isArray(all) ? all.filter((it): it is { name: string } => typeof (it as { name?: unknown } | null)?.name === "string") : [];
}

/** Opens a saved team, on the next page as well. */
export function chooseTeam(name: string) {
  const team = savedTeams().find((it) => it.name === name);
  if (team) keep(OPEN, team);
}

// What was done last

export interface Done {
  tool: ToolKey;
  title: string;
  note: string;
  link: string;
}

const MOST = 6;

const isDone = (it: unknown): it is Done => {
  const { tool, title, note, link } = (it ?? {}) as Record<keyof Done, unknown>;
  // A link that somebody else put there could lead anywhere
  return [tool, title, note, link].every((one) => typeof one === "string") && String(link).startsWith("/") && !String(link).startsWith("//");
};

export function lastDone(): Done[] {
  const all = readKept(LAST);
  return Array.isArray(all) ? all.filter(isDone) : [];
}

/** The start page offers to go on with it. What leads to the same place is there only once. */
export function remember(done: Done) {
  const others = lastDone().filter((it) => it.link !== done.link);
  keep(LAST, [done, ...others].slice(0, MOST));
}

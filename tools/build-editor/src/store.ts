// Teams that stay in this browser.

import type { Basics } from "./facts";
import { readTeam, type Team } from "./team";

const OPEN = "build-editor.open";
const SAVED = "build-editor.saved";

function read(key: string): unknown {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "null");
  } catch {
    return null;
  }
}

function write(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Without a place to keep it, the page still works until it is closed
  }
}

export const lastTeam = (basics: Basics) => readTeam(basics, read(OPEN));
export const keepOpen = (team: Team) => write(OPEN, team);

export function savedTeams(basics: Basics): Team[] {
  const all = read(SAVED);
  return Array.isArray(all) ? all.map((it) => readTeam(basics, it)).filter((it) => it !== null) : [];
}

/** One with the same name is replaced. */
export function saveTeam(basics: Basics, team: Team): Team[] {
  const others = savedTeams(basics).filter((it) => it.name !== team.name);
  const all = [...others, team].sort((a, b) => a.name.localeCompare(b.name));
  write(SAVED, all);
  return all;
}

export function forgetTeam(basics: Basics, name: string): Team[] {
  const all = savedTeams(basics).filter((it) => it.name !== name);
  write(SAVED, all);
  return all;
}

// What the build editor keeps in this browser: teams, and the last simulations.

import type { Basics } from "./facts";
import { keep, readKept, Shelf } from "../site/kept";
import { HIGHEST_SEED, MOST_RUNS } from "./runs";
import type { Session } from "./simulation";
import { readTeam, type Team } from "./team";

const OPEN = "build-editor.open";
export const SAVED = "build-editor.saved";
const ORDER = "build-editor.order";
/** Simulations that one can compare. */
export const MOST_SESSIONS = 12;

export const lastTeam = (basics: Basics) => readTeam(basics, readKept(OPEN));
export const keepOpen = (team: Team) => keep(OPEN, team);

export function savedTeams(basics: Basics): Team[] {
  const all = readKept(SAVED);
  return Array.isArray(all) ? all.map((it) => readTeam(basics, it)).filter((it) => it !== null) : [];
}

/** One with the same name is replaced. Nothing if the browser does not keep it. */
export function saveTeam(basics: Basics, team: Team): Team[] | null {
  const others = savedTeams(basics).filter((it) => it.name !== team.name);
  const all = [...others, team].sort((a, b) => a.name.localeCompare(b.name));
  return keep(SAVED, all) ? all : null;
}

export function forgetTeam(basics: Basics, name: string): Team[] {
  const all = savedTeams(basics).filter((it) => it.name !== name);
  keep(SAVED, all);
  return all;
}

/** How often to play, with which chance, and whether one can watch it in 3D afterwards. */
export interface Often {
  runs: number;
  seed: number;
  isFilmed: boolean;
}

export function lastOrder(): Often {
  const { runs, seed, isFilmed } = (readKept(ORDER) ?? {}) as Partial<Often>;
  const isWhole = (it: unknown): it is number => Number.isSafeInteger(it) && Number(it) >= 0;
  return {
    runs: isWhole(runs) ? Math.min(MOST_RUNS, Math.max(1, runs)) : 3,
    seed: isWhole(seed) ? Math.min(HIGHEST_SEED, seed) : 1,
    // It is more work for the computer, so somebody has to want it
    isFilmed: isFilmed === true,
  };
}
export const keepOrder = (order: Often) => keep(ORDER, order);

/** The last simulations with all of their runs. `version` changes with what a line of the simulation says: runs.ts. */
const SESSIONS = new Shelf<Session>("build-editor.sessions", { most: MOST_SESSIONS, version: 1 });

export const keepSession = (session: Session) => SESSIONS.keep(String(session.number), { ...session, playing: {} });

/** The newest one first, and no more of them once there are `most` runs: a long run takes more than a megabyte, and a phone closes a page
 *  that has too many. */
export async function* keptSessions(basics: Basics, most: number): AsyncGenerator<Session> {
  let runs = 0;
  for (const key of await SESSIONS.keys()) {
    if (runs >= most) return;
    const session = await SESSIONS.read(key);
    const team = readTeam(basics, session?.team);
    if (!session || !team) continue;
    runs += session.runs.length;
    const isCut = !session.isOver;
    yield { ...session, team, isOver: true, isLoading: false, error: session.error ?? (isCut ? `The page was closed after ${session.runs.length} of ${session.wanted} runs.` : null) };
  }
}

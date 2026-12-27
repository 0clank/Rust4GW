// What the build editor keeps in this browser: teams, and the last simulations.

import type { Basics } from "./facts";
import { keep, readKept, Shelf } from "../site/kept";
import { HIGHEST_SEED, MOST_RUNS } from "./runs";
import type { Session } from "./simulation";
import { readTeam, type Team } from "./team";

const OPEN = "build-editor.open";
const SAVED = "build-editor.saved";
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

/** How often to play, and with which chance. */
export interface Often {
  runs: number;
  seed: number;
}

export function lastOrder(): Often {
  const { runs, seed } = (readKept(ORDER) ?? {}) as Partial<Often>;
  const isWhole = (it: unknown): it is number => Number.isSafeInteger(it) && Number(it) >= 0;
  return { runs: isWhole(runs) ? Math.min(MOST_RUNS, Math.max(1, runs)) : 3, seed: isWhole(seed) ? Math.min(HIGHEST_SEED, seed) : 0 };
}
export const keepOrder = (order: Often) => keep(ORDER, order);

/** The last simulations with all of their runs. `version` changes with what a line of the simulation says: runs.ts. */
const SESSIONS = new Shelf<Session>("build-editor.sessions", { most: MOST_SESSIONS, version: 1 });

export const keepSession = (session: Session) => SESSIONS.keep(String(session.number), { ...session, playing: {} });

/** One after the other, because each of them may be large. The newest one comes first. */
export async function* keptSessions(basics: Basics): AsyncGenerator<Session> {
  for (const key of await SESSIONS.keys()) {
    const session = await SESSIONS.read(key);
    const team = readTeam(basics, session?.team);
    if (!session || !team) continue;
    const isCut = !session.isOver;
    yield { ...session, team, isOver: true, isLoading: false, error: session.error ?? (isCut ? `The page was closed after ${session.runs.length} of ${session.wanted} runs.` : null) };
  }
}

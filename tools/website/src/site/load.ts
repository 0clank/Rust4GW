// Fetches what the server made for the pages, each file once, and keeps how far that is for the loading screen.

import type { Facts } from "../build-editor/facts";
import type { Tour, TourRow } from "../flight/tour";
import type { NickRow, NickWeek } from "../nick/nick";
import { DATA, type Files, type Floor, type Group, type Outline, type OutpostGround } from "./data";
import { read, type Progress } from "./download";

export interface Load {
  /** Null for what is no file. */
  progress: Progress | null;
  /** Milliseconds since the page was opened. */
  began: number;
  ended: number | null;
  failed: boolean;
}

const loads = new Map<string, Load>();
const hearing = new Set<() => void>();
let changes = 0;

/** Undefined as long as nobody has asked for it. */
export const loadOf = (name: string): Load | undefined => loads.get(name);
/** Another number after each change. */
export const loadChanges = () => changes;
export function hearLoads(told: () => void): () => void {
  hearing.add(told);
  return () => void hearing.delete(told);
}

function put(name: string, load: Load) {
  loads.set(name, load);
  changes += 1;
  for (const told of hearing) told();
}

/** Something that takes a while. The loading screen shows it under this name. */
export async function follow<T>(name: string, work: (told: (progress: Progress) => void) => Promise<T>): Promise<T> {
  let now: Load = { progress: null, began: performance.now(), ended: null, failed: false };
  const change = (some: Partial<Load>) => put(name, (now = { ...now, ...some }));
  change({});
  try {
    const made = await work((progress) => change({ progress }));
    change({ ended: performance.now() });
    return made;
  } catch (error) {
    change({ ended: performance.now(), failed: true });
    throw error;
  }
}

const asked = new Map<string, Promise<unknown>>();

function fetched<T>(name: string, address = `${DATA}${name}.json`): Promise<T> {
  let file = asked.get(name) as Promise<T> | undefined;
  if (!file) {
    file = follow(name, async (told) => {
      const answer = await fetch(address);
      if (!answer.ok) throw new Error(`The server did not send ${name} (${answer.status}).`);
      return JSON.parse(new TextDecoder().decode(await read(answer, told))) as T;
    });
    // It can be asked for again
    file.catch(() => asked.delete(name));
    asked.set(name, file);
  }
  return file;
}

export const load = <K extends keyof Files>(name: K): Promise<Files[K]> => fetched(name);

/** Skills, armor, maps and rules, for the teams and the simulation. */
export const loadFacts = (): Promise<Facts> => fetched("facts", "/facts.json");

/** The ground of one map. */
export const loadOutline = (map: number | OutpostGround): Promise<Outline> => fetched(`outlines-${map}`);

/** Where one can walk on a map. Only of those that an exit leads to, and not of outposts. */
export const loadFloor = (map: number): Promise<Floor> => fetched(`floors-${map}`);

/** The groups of foes of a map in hard mode. Only of those on which somebody has recorded some. */
export const loadGroups = (map: number): Promise<Group[]> => fetched(`groups-${map}`);

/** The ground of all maps of a continent, by their numbers. */
export const loadOutlines = (continent: string): Promise<Partial<Record<number, Outline>>> => fetched(`outlines-${continent}`);

/** What Nicholas wants in each of his weeks, and one of them with its farms and ways. */
export const loadNick = (): Promise<NickRow[]> => fetched("nick");
export const loadNickWeek = (week: number): Promise<NickWeek> => fetched(`nick-${week}`);

/** The guided tours of the missions, and one of them with its ways. */
export const loadTours = (): Promise<TourRow[]> => fetched("tours");
export const loadTour = (mission: string): Promise<Tour> => fetched(`tour-${mission}`);

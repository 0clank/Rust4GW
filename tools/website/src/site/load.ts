// Fetches what the server made for the pages of the database, each file once.

import { DATA, type Files, type Floor, type Group, type Outline } from "./data";

const asked = new Map<string, Promise<unknown>>();

function fetched<T>(name: string): Promise<T> {
  let file = asked.get(name) as Promise<T> | undefined;
  if (!file) {
    file = fetch(`${DATA}${name}.json`).then(async (answer) => {
      if (!answer.ok) throw new Error(`The server did not send ${name} (${answer.status}).`);
      return (await answer.json()) as T;
    });
    // It can be asked for again
    file.catch(() => asked.delete(name));
    asked.set(name, file);
  }
  return file;
}

export const load = <K extends keyof Files>(name: K): Promise<Files[K]> => fetched(name);

/** The ground of one map. */
export const loadOutline = (map: number): Promise<Outline> => fetched(`outlines-${map}`);

/** Where one can walk on a map. Only of those that an exit leads to, and not of outposts. */
export const loadFloor = (map: number): Promise<Floor> => fetched(`floors-${map}`);

/** The groups of foes of a map in hard mode. Only of those on which somebody has recorded some. */
export const loadGroups = (map: number): Promise<Group[]> => fetched(`groups-${map}`);

/** The ground of all maps of a continent, by their numbers. */
export const loadOutlines = (continent: string): Promise<Partial<Record<number, Outline>>> => fetched(`outlines-${continent}`);

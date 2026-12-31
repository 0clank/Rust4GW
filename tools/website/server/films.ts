// The first films of the cinema, from when an admin sent them here. Now the browser of the viewer plays each film: src/cinema/link.ts.
// Those that are here stay until an admin deletes them.

import { and, desc, eq } from "drizzle-orm";
import type { FilmInList } from "../src/cinema/film.ts";
import type { Store } from "./store/open.ts";
import { film, filmPart, user } from "./store/tables.ts";

const MOST_SHOWN = 500;

/** The newest first. */
export async function allFilms(store: Store): Promise<FilmInList[]> {
  const rows = await store
    .select({ row: film, by: user.name })
    .from(film)
    .innerJoin(user, eq(user.id, film.userId))
    .orderBy(desc(film.madeAt), desc(film.id))
    .limit(MOST_SHOWN);
  return rows.map(({ row, by }) => ({
    id: row.id,
    name: row.name,
    map: row.map,
    mode: row.mode === "hard" ? "hard" : "normal",
    team: row.team,
    isSuccess: row.isSuccess,
    end: row.ending,
    seconds: row.seconds,
    size: row.size,
    by,
    madeAt: row.madeAt.getTime(),
  }));
}

export async function dropFilm(store: Store, id: string): Promise<void> {
  await store.delete(film).where(eq(film.id, id));
}

/** The packed file, piece by piece. `null` if it is not there. */
export async function openFilm(store: Store, id: string): Promise<{ size: number; body: ReadableStream<Uint8Array> } | null> {
  const [row] = await store.select({ size: film.size }).from(film).where(eq(film.id, id));
  if (!row) return null;
  let number = 0;
  const body = new ReadableStream<Uint8Array>({
    async pull(to) {
      const [part] = await store
        .select({ bytes: filmPart.bytes })
        .from(filmPart)
        .where(and(eq(filmPart.filmId, id), eq(filmPart.number, number++)));
      if (part) to.enqueue(part.bytes);
      else to.close();
    },
  });
  return { size: row.size, body };
}

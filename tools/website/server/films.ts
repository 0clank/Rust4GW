// Films of simulated runs. An admin makes one in the build editor, and it stays here under its own address, also when the simulation
// has changed. src/cinema/film.ts says who may see them.

import { createHash, randomBytes } from "node:crypto";
import { promisify } from "node:util";
import { gunzip } from "node:zlib";
import { and, desc, eq, sql } from "drizzle-orm";
import { z } from "zod";
import { endOf, isSuccess, lengthOf } from "../src/build-editor/runs.ts";
import { FORMAT, MOST_PACKED, type Film, type FilmInList } from "../src/cinema/film.ts";
import { NotTaken, take } from "./recordings.ts";
import type { Store } from "./store/open.ts";
import { film, filmPart, user } from "./store/tables.ts";

const MB = 1024 * 1024;
/** All films together, because the disk of the server has other things on it. */
const MOST_OF_ALL = 500 * MB;
/** What a file may have when it is unpacked. */
const MOST_UNPACKED = 200 * MB;
/** A file lies in the database in pieces of this size, so that nobody has to hold all of it to read it. */
const PIECE = MB;
const MOST_SHOWN = 500;

const unpack = promisify(gunzip);

const time = z.number().min(0);
const id = z.number().int().min(0);
/** What the list and the player cannot do without. The rest is only drawn. */
const whole = z.object({
  format: z.literal(FORMAT),
  name: z.string().min(1).max(100),
  team: z.object({ name: z.string().max(200), map: id, mode: z.enum(["normal", "hard"]), members: z.array(z.unknown()).min(1).max(8) }),
  run: z.object({
    is: z.literal("run"),
    seed: id,
    seconds: time,
    error: z.string().nullable(),
    is_farm: z.boolean(),
    killed: id,
    left: id,
    mission: z
      .object({ won: time.nullable(), reward: z.string().nullable(), lost: z.object({ at: time, why: z.string() }).nullable() })
      .nullable(),
    maps: z.array(z.tuple([time, id])).min(1),
  }),
  film: z.object({
    is: z.literal("film"),
    seed: id,
    who: z.array(z.object({ id, side: z.string(), way: z.array(z.tuple([time, z.number(), z.number(), id])).min(1), health: z.array(z.tuple([time, z.number()])) })).min(1),
    doors: z.array(z.tuple([time, id, z.boolean()])),
    shots: z.array(z.array(z.number()).length(6)),
  }),
});

async function readFilm(packed: Uint8Array): Promise<{ made: Film; hash: string }> {
  const isNone = () => new NotTaken(400, "This is not a film of a simulated run.");
  let bytes: Buffer;
  let made: unknown;
  try {
    bytes = await unpack(packed, { maxOutputLength: MOST_UNPACKED });
    made = JSON.parse(bytes.toString("utf8"));
  } catch {
    throw isNone();
  }
  if (!whole.safeParse(made).success) throw isNone();
  const read = made as Film;
  if (read.run.seed !== read.film.seed) throw isNone();
  return { made: read, hash: createHash("sha256").update(bytes).digest("hex") };
}

/** Checks a packed film and keeps it. The same one is only here once. Throws `NotTaken`. */
export async function keepFilm(store: Store, me: string, body: ReadableStream<Uint8Array> | null): Promise<{ id: string }> {
  const packed = await take(body, MOST_PACKED);
  const { made, hash } = await readFilm(packed);
  const known = async () => (await store.select({ id: film.id }).from(film).where(eq(film.hash, hash)))[0];
  const before = await known();
  if (before) return before;
  const [sum] = await store.select({ size: sql<number>`coalesce(sum(${film.size}), 0)`.mapWith(Number) }).from(film);
  if (sum!.size + packed.length > MOST_OF_ALL) throw new NotTaken(507, "There is no room for more films. Delete some in the Fight cinema first.");
  const { run, team } = made;
  const own = randomBytes(9).toString("base64url");
  const row = {
    id: own,
    userId: me,
    hash,
    name: made.name,
    map: team.map,
    mode: team.mode,
    team: team.name,
    isSuccess: isSuccess(run),
    ending: endOf(run),
    seconds: Math.round(lengthOf(run)),
    size: packed.length,
  };
  const isNew = await store.transaction(async (work) => {
    const [kept] = await work.insert(film).values(row).onConflictDoNothing({ target: film.hash }).returning({ id: film.id });
    if (!kept) return false;
    for (let at = 0; at < packed.length; at += PIECE) await work.insert(filmPart).values({ filmId: own, number: at / PIECE, bytes: packed.subarray(at, at + PIECE) });
    return true;
  });
  // Somebody else was faster with the same one
  return isNew ? { id: own } : (await known())!;
}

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

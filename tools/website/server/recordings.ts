// Recordings that people send in, so that maps get into the simulation that nobody here has recorded. Only who has sent one and the
// admins can read it. An admin downloads it, and adds it to the database of the game by hand: docs/recordings.md

import { createHash, randomBytes, type Hash } from "node:crypto";
import { Readable } from "node:stream";
import { StringDecoder } from "node:string_decoder";
import { createGunzip } from "node:zlib";
import { and, count, desc, eq, sql } from "drizzle-orm";
import { z } from "zod";
import { MOST_FILES, MOST_OF_ONE, MOST_PACKED, type OwnRecording, type SentRecording, type Visit } from "../src/recordings/recordings.ts";
import type { Who } from "./auth.ts";
import type { Store } from "./store/open.ts";
import { recording, recordingPart, user } from "./store/tables.ts";

const MB = 1024 * 1024;
const GB = 1024 * MB;
/** All recordings together, because the disk of the server has other things on it. */
const MOST_OF_ALL = 5 * GB;
/** What a file may have when it is unpacked, and one line of it. The ground of a map is one line in old recordings. */
const MOST_UNPACKED = 600 * MB;
const MOST_LINE = 8 * MB;
/** Longer ones are somebody who left the game running. */
const MOST_VISITS = 200;
/** A file lies in the database in pieces of this size, so that nobody has to hold all of it to read it. */
const PIECE = MB;

/** Why a file is not taken, in words for whoever has sent it. */
export class NotTaken extends Error {
  readonly status: number;
  constructor(status: number, why: string) {
    super(why);
    this.status = status;
  }
}
const isNone = () => new NotTaken(400, "This is not a recording of Rust4GW, or it is damaged.");
const TOO_LARGE = `The file is too large. Packed, it can have ${MOST_PACKED / MB} MB.`;

export interface Read {
  visits: Visit[];
  playedAt: number;
}

const beginning = z.object({ is: z.literal("start"), format: z.literal("Rust4GW recording"), version: z.number(), clock: z.number() });
/** The program is not older than this. */
const FIRST = Date.UTC(2026, 11, 1);
const DAY = 24 * 60 * 60 * 1000;

/** Reads what crates/gw-record/src/entry.rs writes: one object in each line. */
export async function readRecording(lines: AsyncIterable<string>, now = Date.now()): Promise<Read> {
  let playedAt: number | null = null;
  const visits: Visit[] = [];
  let here: { visit: Visit; since: number; foes: Set<number>; dead: Set<number> } | null = null;
  let last = 0;
  let isBroken = false;
  const leave = () => {
    if (!here) return;
    const { visit, since, foes, dead } = here;
    visits.push({ ...visit, seconds: Math.round((last - since) / 1000), foes: foes.size, killed: dead.size });
    here = null;
  };
  for await (const line of lines) {
    if (line.trim() === "") continue;
    // Only the last line can be cut off, if the program was closed while it wrote
    if (isBroken) throw isNone();
    let entry: Record<string, unknown>;
    try {
      entry = JSON.parse(line) as Record<string, unknown>;
    } catch {
      isBroken = true;
      continue;
    }
    if (typeof entry !== "object" || entry === null || typeof entry.t !== "number" || typeof entry.is !== "string") throw isNone();
    if (playedAt === null) {
      const begins = beginning.safeParse(entry);
      if (!begins.success) throw isNone();
      if (begins.data.version !== 1) throw new NotTaken(400, "This recording is from a newer version of the program than this website knows.");
      if (begins.data.clock < FIRST || begins.data.clock > now + DAY) throw isNone();
      playedAt = begins.data.clock;
    }
    last = Math.max(last, entry.t);
    const { is, agent } = entry;
    if (is === "map") {
      leave();
      if (entry.explorable === true && Number.isInteger(entry.id) && visits.length < MOST_VISITS) {
        here = { visit: { map: entry.id as number, isHard: false, seconds: 0, foes: 0, killed: 0, isCleared: false }, since: entry.t, foes: new Set(), dead: new Set() };
      }
    } else if (here) {
      if (is === "party") here.visit.isHard = entry.hard_mode === true;
      else if (is === "seen" && entry.side === "foe" && typeof agent === "number") here.foes.add(agent);
      else if (is === "died" && typeof agent === "number" && here.foes.has(agent)) here.dead.add(agent);
      else if (is === "vanquish") here.visit.isCleared = entry.left === 0 && typeof entry.killed === "number" && entry.killed > 0;
    }
  }
  leave();
  if (playedAt === null) throw isNone();
  const found = visits.filter((it) => it.foes > 0);
  if (found.length === 0) throw new NotTaken(400, "No foe is in this recording, so it would not tell us anything new.");
  return { visits: found, playedAt };
}

/** Unpacks a file line by line. `hash` gets all that is in it. */
async function* linesOf(packed: Uint8Array, hash: Hash): AsyncGenerator<string> {
  const decoder = new StringDecoder("utf8");
  let size = 0;
  let rest = "";
  const unpacked = Readable.from([packed]).pipe(createGunzip({ chunkSize: 256 * 1024 }));
  try {
    for await (const chunk of unpacked as AsyncIterable<Buffer>) {
      size += chunk.length;
      if (size > MOST_UNPACKED) throw new NotTaken(413, `The file is too large. It can have ${MOST_UNPACKED / MB} MB.`);
      hash.update(chunk);
      const [first = "", ...others] = decoder.write(chunk).split("\n");
      rest += first;
      if (rest.length > MOST_LINE) throw isNone();
      if (others.length === 0) continue;
      yield rest;
      rest = others.pop()!;
      yield* others;
    }
  } catch (error) {
    throw error instanceof NotTaken ? error : isNone();
  }
  yield rest + decoder.end();
}

/** Reads all that somebody sends, unless it is too much. */
export async function take(body: ReadableStream<Uint8Array> | null, most = MOST_PACKED): Promise<Uint8Array> {
  const pieces: Uint8Array[] = [];
  let size = 0;
  for await (const piece of body ?? []) {
    size += piece.length;
    if (size > most) throw new NotTaken(413, TOO_LARGE);
    pieces.push(piece);
  }
  return Buffer.concat(pieces);
}

/** Only what a file can be called everywhere. */
function nameOfFile(name: string): string {
  const plain = name.replace(/\.jsonl$/i, "").replace(/[^\p{L}\p{N} ._()-]+/gu, " ").replace(/ {2,}/g, " ").replace(/^[\s.]+/, "").trim().slice(0, 100);
  return `${plain || "recording"}.jsonl`;
}

/** What is stored of somebody, or of all. */
async function stored(store: Store, me?: string): Promise<{ count: number; size: number }> {
  const [sum] = await store
    .select({ count: count(), size: sql<number>`coalesce(sum(${recording.size}), 0)`.mapWith(Number) })
    .from(recording)
    .where(me === undefined ? undefined : eq(recording.userId, me));
  return sum!;
}

/** So many are read at the same time, because each one is in the memory of the server as a whole. */
const MOST_AT_ONCE = 3;
let reading = 0;

/** Checks a packed file and keeps it. Throws `NotTaken`. */
export async function keepRecording(store: Store, me: string, { name, body }: { name: string; body: ReadableStream<Uint8Array> | null }): Promise<OwnRecording> {
  if (reading >= MOST_AT_ONCE) throw new NotTaken(503, "Several others are sending recordings at the moment. Try it again in a minute.");
  reading++;
  try {
    const [own, all] = await Promise.all([stored(store, me), stored(store)]);
    if (own.count >= MOST_FILES) throw new NotTaken(409, `You have ${MOST_FILES} recordings here, and more are not possible. Delete one that is used already.`);
    if (all.size >= MOST_OF_ALL) throw new NotTaken(507, "There is no room for more recordings at the moment. Try it again in a few days.");
    const packed = await take(body);
    if (own.size + packed.length > MOST_OF_ONE) throw new NotTaken(409, `Your recordings can have ${MOST_OF_ONE / MB} MB together. Delete one that is used already.`);
    const hash = createHash("sha256");
    const { visits, playedAt } = await readRecording(linesOf(packed, hash));
    const id = randomBytes(9).toString("base64url");
    return await store.transaction(async (work) => {
      const [row] = await work
        .insert(recording)
        .values({ id, userId: me, hash: hash.digest("hex"), name: nameOfFile(name), size: packed.length, visits, playedAt: new Date(playedAt) })
        .onConflictDoNothing({ target: recording.hash })
        .returning();
      if (!row) throw new NotTaken(409, "This recording is here already.");
      for (let at = 0; at < packed.length; at += PIECE) await work.insert(recordingPart).values({ recordingId: id, number: at / PIECE, bytes: packed.subarray(at, at + PIECE) });
      return shown(row);
    });
  } finally {
    reading--;
  }
}

const shown = (row: typeof recording.$inferSelect): OwnRecording => ({
  id: row.id,
  name: row.name,
  size: row.size,
  visits: row.visits,
  playedAt: row.playedAt.getTime(),
  sentAt: row.sentAt.getTime(),
  isUsed: row.isUsed,
});

/** The newest first. */
export async function recordingsOf(store: Store, me: string): Promise<OwnRecording[]> {
  return (await store.select().from(recording).where(eq(recording.userId, me)).orderBy(desc(recording.sentAt), desc(recording.id))).map(shown);
}

/** So many are shown to an admin at once. */
const MOST_SHOWN = 500;
/** Those that nobody has used yet come first. */
export async function allRecordings(store: Store): Promise<SentRecording[]> {
  const rows = await store
    .select({ row: recording, by: user.name })
    .from(recording)
    .innerJoin(user, eq(user.id, recording.userId))
    .orderBy(recording.isUsed, desc(recording.sentAt), desc(recording.id))
    .limit(MOST_SHOWN);
  return rows.map(({ row, by }) => ({ ...shown(row), by }));
}

/** For the first page of the dashboard. */
export async function sumOfRecordings(store: Store): Promise<{ all: number; waiting: number; size: number }> {
  const [all, [open]] = await Promise.all([stored(store), store.select({ count: count() }).from(recording).where(eq(recording.isUsed, false))]);
  return { all: all.count, waiting: open!.count, size: all.size };
}

export const marking = z.object({ id: z.string().max(40), isUsed: z.boolean() });
export async function markRecording(store: Store, { id, isUsed }: z.infer<typeof marking>): Promise<void> {
  await store.update(recording).set({ isUsed }).where(eq(recording.id, id));
}

/** Of somebody else, only an admin can delete one. */
export async function dropRecording(store: Store, me: Who, id: string): Promise<void> {
  await store.delete(recording).where(and(eq(recording.id, id), me.isAdmin ? undefined : eq(recording.userId, me.id)));
}

/** The packed file, piece by piece. `null` if it is not there, or not for this one. */
export async function openRecording(store: Store, me: Who, id: string): Promise<{ name: string; size: number; body: ReadableStream<Uint8Array> } | null> {
  const [row] = await store.select().from(recording).where(eq(recording.id, id));
  if (!row || (row.userId !== me.id && !me.isAdmin)) return null;
  let number = 0;
  const body = new ReadableStream<Uint8Array>({
    async pull(to) {
      const [part] = await store
        .select({ bytes: recordingPart.bytes })
        .from(recordingPart)
        .where(and(eq(recordingPart.recordingId, id), eq(recordingPart.number, number++)));
      if (part) to.enqueue(part.bytes);
      else to.close();
    },
  });
  return { name: row.name, size: row.size, body };
}

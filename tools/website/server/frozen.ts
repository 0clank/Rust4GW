// The simulation as it was when a contest began. A new version of the website brings another simulation, and then a team would suddenly play
// better or worse than those before it. So its files are copied into the database, and everybody who takes part plays with them.

import { and, count, eq, inArray, notInArray } from "drizzle-orm";
import type { Packed } from "./browser.ts";
import type { Store } from "./store/open.ts";
import { frozen, frozenFile, frozenPart } from "./store/tables.ts";

/** What a browser loads to play on these maps: src/build-editor/equipment.ts */
const namesFor = (maps: readonly number[]) => ["simulation.wasm", "world.db", "texts.json", ...[...new Set(maps)].flatMap((it) => [`${it}/ground.db`, `${it}/props.db`])];

/** Bytes in one row. */
const PIECE = 1_000_000;

/** The simulation of today. */
export interface Source {
  version: () => Promise<string>;
  file: (name: string) => Promise<Packed | null>;
}

async function hasAll(store: Store, version: string, names: readonly string[]): Promise<boolean> {
  const [found] = await store.select({ count: count() }).from(frozenFile).where(and(eq(frozenFile.version, version), inArray(frozenFile.name, [...names])));
  return found!.count === names.length;
}

/** Keeps the simulation of today under this name, unless there is one already. Says which version it is. */
export async function freeze(store: Store, source: Source, name: string, maps: readonly number[]): Promise<string> {
  const names = namesFor(maps);
  const before = await versionOf(store, name);
  // The files can be gone although the name is there: the daily copy of the database does not have them
  if (before !== null && (await hasAll(store, before, names))) return before;
  const version = await source.version();
  await store.transaction(async (work) => {
    for (const it of names) {
      const file = await source.file(it);
      if (!file) throw new Error(`There is no ${it} to play with.`);
      const [isNew] = await work.insert(frozenFile).values({ version, name: it, kind: file.kind, tag: file.tag }).onConflictDoNothing().returning({ name: frozenFile.name });
      for (let at = 0; isNew && at < file.bytes.length; at += PIECE) await work.insert(frozenPart).values({ version, name: it, number: at / PIECE, bytes: file.bytes.subarray(at, at + PIECE) });
    }
    await work.insert(frozen).values({ name, version }).onConflictDoUpdate({ target: frozen.name, set: { version, madeAt: new Date() } });
  });
  return version;
}

/** `null` if there is none with this name. */
export async function versionOf(store: Store, name: string): Promise<string | null> {
  const [row] = await store.select({ version: frozen.version }).from(frozen).where(eq(frozen.name, name));
  return row?.version ?? null;
}

/** The version, if it can still be played. */
export async function playableVersion(store: Store, name: string, map: number): Promise<string | null> {
  const version = await versionOf(store, name);
  return version !== null && (await hasAll(store, version, namesFor([map]))) ? version : null;
}

/** One of its files for a browser. `null` if it is not there, or not any more. */
export async function frozenFileOf(store: Store, name: string, file: string): Promise<(Packed & { version: string }) | null> {
  const version = await versionOf(store, name);
  if (version === null) return null;
  const own = and(eq(frozenFile.version, version), eq(frozenFile.name, file));
  const [row] = await store.select().from(frozenFile).where(own);
  if (!row) return null;
  const parts = await store
    .select({ bytes: frozenPart.bytes })
    .from(frozenPart)
    .where(and(eq(frozenPart.version, version), eq(frozenPart.name, file)))
    .orderBy(frozenPart.number);
  return { kind: row.kind, tag: row.tag, bytes: Buffer.concat(parts.map((it) => it.bytes)), version };
}

/** Deletes the files of all that are not wanted any more. Their names stay, because what was played with them does. */
export async function thaw(store: Store, wanted: readonly string[]): Promise<void> {
  const rows = wanted.length === 0 ? [] : await store.select({ version: frozen.version }).from(frozen).where(inArray(frozen.name, [...wanted]));
  const versions = rows.map((it) => it.version);
  await store.delete(frozenFile).where(versions.length === 0 ? undefined : notInArray(frozenFile.version, versions));
}

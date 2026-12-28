// The database of the website: Postgres where `DATABASE_URL` says so. On the own computer, with `npm run dev`, it is PGlite, which is
// Postgres inside of this program and keeps its files in `data/website`. Without either, the website works, but without accounts.

import { mkdir } from "node:fs/promises";
import { join } from "node:path";
import { sql } from "drizzle-orm";
import type { PgDatabase, PgQueryResultHKT } from "drizzle-orm/pg-core";
import { findHome } from "../home.ts";
import * as tables from "./tables.ts";

export type Store = PgDatabase<PgQueryResultHKT, typeof tables>;

const migrationsFolder = (home: string) => join(home, "tools/website/migrations");

/** `folder` keeps it. Without one it is gone at the end, which is right for tests. */
export async function openOwn(folder?: string): Promise<Store> {
  const { PGlite } = await import("@electric-sql/pglite");
  const { drizzle } = await import("drizzle-orm/pglite");
  const { migrate } = await import("drizzle-orm/pglite/migrator");
  if (folder) await mkdir(folder, { recursive: true });
  const store = drizzle(new PGlite(folder), { schema: tables });
  await migrate(store, { migrationsFolder: migrationsFolder(findHome()) });
  return store;
}

/** So long a page waits for a database that does not answer, in milliseconds. */
const PATIENCE = 3_000;

export async function openPostgres(address: string): Promise<Store> {
  const { Pool } = (await import("pg")).default;
  const { drizzle } = await import("drizzle-orm/node-postgres");
  const { migrate } = await import("drizzle-orm/node-postgres/migrator");
  const pool = new Pool({ connectionString: address, max: 10, connectionTimeoutMillis: PATIENCE, statement_timeout: 20_000 });
  // Without this, a connection that breaks while nobody uses it ends the program
  pool.on("error", (error) => console.error(`The database: ${error.message}`));
  const store = drizzle(pool, { schema: tables });
  try {
    await migrate(store, { migrationsFolder: migrationsFolder(findHome()) });
    return store;
  } catch (error) {
    await pool.end();
    throw error;
  }
}

/** A database that did not open is tried again after so many milliseconds. */
const AGAIN = 5_000;

let opened: { store: Promise<Store | null>; failedAt: number | null } | null = null;

/** The database of this server, or `null` if there is none. It is brought up to date before the first use. */
export function theStore(): Promise<Store | null> {
  if (opened && (opened.failedAt === null || Date.now() - opened.failedAt < AGAIN)) return opened.store;
  const address = process.env.DATABASE_URL;
  const own = import.meta.env.DEV ? join(findHome(), "data/website") : null;
  const opening: NonNullable<typeof opened> = { store: Promise.resolve(null), failedAt: null };
  if (address || own) {
    opening.store = (address ? openPostgres(address) : openOwn(own!)).catch((error: unknown) => {
      console.error("The database cannot be used:", error);
      opening.failedAt = Date.now();
      return null;
    });
  }
  opened = opening;
  return opened.store;
}

/** Whether it answers. */
export const isThere = async (store: Store | null) => store !== null && store.execute(sql`select 1`).then(() => true, () => false);

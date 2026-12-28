// Counts what is asked for on each day, for the page of the admins. Only how often, and never by whom.

import { createHash, randomUUID } from "node:crypto";
import { sql } from "drizzle-orm";
import type { Store } from "./store/open.ts";
import { counted } from "./store/tables.ts";

const waiting = new Map<string, number>();
/** What a visitor writes into an address must not make endless names. */
const MOST_NAMES = 2_000;

export const dayOf = (time: number) => new Date(time).toISOString().slice(0, 10);

export function tally(what: string, count = 1, now = Date.now()): void {
  if (count === 0) return;
  const key = `${dayOf(now)} ${what}`;
  if (waiting.has(key) || waiting.size < MOST_NAMES) waiting.set(key, (waiting.get(key) ?? 0) + count);
}

/** Writes what was counted since the last time. */
export async function writeCounts(store: Store): Promise<void> {
  if (waiting.size === 0) return;
  const rows = [...waiting].map(([key, count]) => ({ day: key.slice(0, 10), what: key.slice(11), count }));
  waiting.clear();
  try {
    await store
      .insert(counted)
      .values(rows)
      .onConflictDoUpdate({ target: [counted.day, counted.what], set: { count: sql`${counted.count} + excluded.count` } });
  } catch (error) {
    for (const { day, what, count } of rows) waiting.set(`${day} ${what}`, (waiting.get(`${day} ${what}`) ?? 0) + count);
    throw error;
  }
}

/** Pages and the public API, by the first part of the address. */
export function countVisit(request: Request, known: ReadonlySet<string>, now = Date.now()): void {
  if (request.method !== "GET") return;
  const [first = "", second = "", third = ""] = new URL(request.url).pathname.split("/").slice(1);
  if (first === "api" && second === "v1") return tally(`api ${third.slice(0, 30)}`, 1, now);
  if (!request.headers.get("accept")?.includes("text/html")) return;
  tally(`page /${known.has(first) ? first : first === "" ? "" : "other"}`, 1, now);
  countVisitor(request.headers.get("x-forwarded-for")?.split(",")[0]?.trim() ?? "", now);
}

/** Changes each day, and with each start of the server. */
let today = { day: "", salt: "", seen: new Set<string>() };
/** Only how many there are is ever written. */
function countVisitor(address: string, now: number): void {
  const day = dayOf(now);
  if (today.day !== day) today = { day, salt: randomUUID(), seen: new Set() };
  const name = createHash("sha256").update(today.salt + address).digest("base64url");
  if (today.seen.has(name)) return;
  today.seen.add(name);
  tally("visitor", 1, now);
}

// What comes with the website is shared by an account of its own, as if that one had pressed "Share": builds, hero builds, teams and routes. So it can be
// rated, changed, hidden and taken back like everything else. A new version of the website only brings what is different in it.
//
// The account is like any other. An admin makes a link for its password at /admin/users, signs in with its email, and can change its name.

import { createHash } from "node:crypto";
import { and, eq, sql } from "drizzle-orm";
import { theGame } from "./game.ts";
import { OURS_ID } from "./shared.ts";
import { sharedPresets } from "./shared-presets.ts";
import { sharedRoutes } from "./shared-routes.ts";
import type { Store } from "./store/open.ts";
import { given, shared, user } from "./store/tables.ts";

/** Nobody can own this address: https://www.rfc-editor.org/rfc/rfc2606 */
const ACCOUNT = { id: OURS_ID, name: "admin", email: "admin@rust4gw.invalid", emailVerified: true };

/** One thing to share. Its `id` is a name, and stays the same. */
export type Gift = Omit<typeof shared.$inferInsert, "userId" | "createdAt" | "changedAt" | "copies" | "isHidden">;

/** Makes the account once. Without one there is nobody to share anything: somebody has deleted it. */
async function hasAccount(store: Store, at: Date): Promise<boolean> {
  const [there] = await store.select({ id: user.id }).from(user).where(eq(user.id, OURS_ID));
  if (there) return true;
  const isNew = await store.insert(given).values({ key: "account", hash: "", at }).onConflictDoNothing().returning({ key: given.key });
  if (isNew.length === 0) return false;
  await store.insert(user).values(ACCOUNT);
  return true;
}

type Given = typeof given.$inferSelect;
export const hashOf = (what: unknown) => createHash("sha256").update(JSON.stringify(what)).digest("hex");

/** Does something as the account, which knows what it has shared before. Nothing happens if somebody has deleted the account. */
export async function asOurs(store: Store, at: Date, share: (work: Store, before: ReadonlyMap<string, Given>, done: (now: Given) => Promise<void>) => Promise<void>): Promise<void> {
  await store.transaction(async (work) => {
    // Two servers run for a moment when a new version begins
    await work.execute(sql`select pg_advisory_xact_lock(4711)`);
    if (!(await hasAccount(work, at))) return;
    const before = new Map((await work.select().from(given)).map((it) => [it.key, it]));
    await share(work, before, async (now) => void (await work.insert(given).values(now).onConflictDoUpdate({ target: given.key, set: now })));
  });
}

/** Shares what is new, and changes what is different now, unless somebody has changed it or taken it back. */
export const give = (store: Store, gifts: readonly Gift[], at = new Date()): Promise<void> =>
  asOurs(store, at, async (work, before, done) => {
    for (const { id, ...row } of gifts) {
      const [key, hash] = [`${row.kind} ${id}`, hashOf(row)];
      // Hero teams were teams at first, until 2027-01-02
      const last = before.get(key) ?? (row.kind === "heroes" ? before.get(`team ${id}`) : undefined);
      if (last?.hash === hash) continue;
      if (last) await work.update(shared).set({ ...row, changedAt: at }).where(and(eq(shared.id, id), eq(shared.changedAt, last.at)));
      else await work.insert(shared).values({ id, userId: OURS_ID, ...row, createdAt: at, changedAt: at });
      await done({ key, hash, at });
    }
  });

/** Waits until this was done once since the server has begun. If it goes wrong, the log says why, the lists have the rest, and the next one tries it again. */
export function onceIn(what: string, work: (store: Store) => Promise<void>): (store: Store) => Promise<void> {
  const done = new WeakMap<Store, Promise<void>>();
  return (store) => {
    const before = done.get(store);
    if (before) return before;
    const now = work(store).catch((error: unknown) => {
      console.error(`${what} could not be shared:`, error);
      done.delete(store);
    });
    done.set(store, now);
    return now;
  };
}

/** Builds, teams and routes only change with the website. */
export const giveOurs = onceIn("What comes with the website", async (store) => give(store, [...(await sharedPresets(await theGame())), ...sharedRoutes()]));

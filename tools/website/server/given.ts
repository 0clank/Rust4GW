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

/** Shares what is new, and changes what is different now, unless somebody has changed it or taken it back. */
export async function give(store: Store, gifts: readonly Gift[], at = new Date()): Promise<void> {
  await store.transaction(async (work) => {
    // Two servers run for a moment when a new version begins
    await work.execute(sql`select pg_advisory_xact_lock(4711)`);
    if (!(await hasAccount(work, at))) return;
    const before = new Map((await work.select().from(given)).map((it) => [it.key, it]));
    for (const { id, ...row } of gifts) {
      const [key, hash] = [`${row.kind} ${id}`, createHash("sha256").update(JSON.stringify(row)).digest("hex")];
      const last = before.get(key);
      if (last?.hash === hash) continue;
      if (last) await work.update(shared).set({ ...row, changedAt: at }).where(and(eq(shared.id, id), eq(shared.changedAt, last.at)));
      else await work.insert(shared).values({ id, userId: OURS_ID, ...row, createdAt: at, changedAt: at });
      await work.insert(given).values({ key, hash, at }).onConflictDoUpdate({ target: given.key, set: { hash, at } });
    }
  });
}

const done = new WeakMap<Store, Promise<void>>();
/** Everything that is ours is there afterwards. If it cannot be, the log says why, and the lists have the rest. */
export function giveOurs(store: Store): Promise<void> {
  const before = done.get(store);
  if (before) return before;
  const giving = theGame()
    .then(async (game) => give(store, [...(await sharedPresets(game)), ...sharedRoutes()]))
    .catch((error: unknown) => {
      console.error("What comes with the website could not be shared:", error);
      done.delete(store);
    });
  done.set(store, giving);
  return giving;
}

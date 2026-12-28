// What an account keeps on all devices: src/account/merge.ts is the other side.

import { and, count, eq, gt, isNotNull, max, sql } from "drizzle-orm";
import { z } from "zod";
import { idOf, KINDS, MOST_AT_ONCE, MOST_LETTERS, MOST_OF_KIND, type Answered, type Asked, type Thing } from "../src/account/things.ts";
import type { Store } from "./store/open.ts";
import { kept, user } from "./store/tables.ts";

const version = z.number().int().nonnegative();
const put = z.object({
  kind: z.enum(KINDS),
  key: z.string().min(1).max(300),
  value: z.unknown().refine((it) => it !== undefined && JSON.stringify(it).length <= MOST_LETTERS, "This is too large for an account."),
  base: version,
});
export const asked = z.object({ since: version, put: z.array(put).max(MOST_AT_ONCE) });

/** Postgres cannot store this letter in JSON. */
const NULL = "\\u0000";

/** Takes what a device has changed, and says what is new to it. */
export async function sync(store: Store, me: string, { since, put }: Asked): Promise<Answered> {
  return store.transaction(async (work) => {
    // One device at a time, so that the versions are in order
    const [is] = await work.select({ id: user.id }).from(user).where(eq(user.id, me)).for("update");
    if (!is) throw new Error("This account does not exist any more.");
    const [last] = await work.select({ version: max(kept.version) }).from(kept).where(eq(kept.userId, me));
    if (since > (last?.version ?? 0)) return { things: [], isBehind: true };
    // With the time in it, a database from a backup does not give the same ones again
    let version = Math.max(last?.version ?? 0, Date.now());
    if (put.length > 0) {
      const rows = await work.select({ kind: kept.kind, key: kept.key, version: kept.version }).from(kept).where(eq(kept.userId, me));
      const versions = new Map(rows.map((it) => [`${it.kind}/${it.key}`, it.version]));
      const changes = put
        .filter((it) => (versions.get(idOf(it)) ?? 0) === it.base && !JSON.stringify(it.value).includes(NULL))
        .map(({ kind, key, value }) => ({ userId: me, kind, key, value, version: ++version, changedAt: new Date() }));
      if (changes.length > 0) {
        await work
          .insert(kept)
          .values(changes)
          .onConflictDoUpdate({
            target: [kept.userId, kept.kind, kept.key],
            set: { value: sql`excluded.value`, version: sql`excluded.version`, changedAt: sql`excluded.changed_at` },
          });
        const all = await work.select({ kind: kept.kind, count: count() }).from(kept).where(and(eq(kept.userId, me), isNotNull(kept.value))).groupBy(kept.kind);
        if (all.some((it) => it.count > MOST_OF_KIND)) throw new Error(`An account has room for ${MOST_OF_KIND} teams and as many ways.`);
      }
    }
    const things = await work
      .select({ kind: kept.kind, key: kept.key, value: kept.value, version: kept.version })
      .from(kept)
      .where(and(eq(kept.userId, me), gt(kept.version, since)))
      .orderBy(kept.version);
    return { things: things as Thing[], isBehind: false };
  });
}

/** All that is in the account, for somebody who wants to have it. */
export async function allOf(store: Store, me: string): Promise<{ kind: string; key: string; value: unknown; changedAt: Date }[]> {
  return store
    .select({ kind: kept.kind, key: kept.key, value: kept.value, changedAt: kept.changedAt })
    .from(kept)
    .where(and(eq(kept.userId, me), isNotNull(kept.value)))
    .orderBy(kept.kind, kept.key);
}

/** How many teams and ways are in the account. */
export async function countOf(store: Store, me: string): Promise<{ teams: number; ways: number }> {
  const all = await store.select({ kind: kept.kind, count: count() }).from(kept).where(and(eq(kept.userId, me), isNotNull(kept.value))).groupBy(kept.kind);
  const of = (kind: Thing["kind"]) => all.find((it) => it.kind === kind)?.count ?? 0;
  return { teams: of("team"), ways: of("way") };
}

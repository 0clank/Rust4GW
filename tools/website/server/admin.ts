// What only admins can see and do: /admin

import { createHash, timingSafeEqual } from "node:crypto";
import { readdir, stat } from "node:fs/promises";
import { join } from "node:path";
import { and, count, countDistinct, desc, eq, gt, gte, inArray, isNotNull, like, or, sql } from "drizzle-orm";
import { z } from "zod";
import { CHANGES, VERDICTS, type Change, type Measure, type Named, type Overview, type ReportedRow, type UserRow } from "../src/admin/admin.ts";
import { forget, isMadeUp } from "./auth.ts";
import { checksIn } from "./checks.ts";
import { dayOf } from "./counting.ts";
import { sumOfRecordings } from "./recordings.ts";
import { idOnly } from "./shared.ts";
import type { Store } from "./store/open.ts";
import { account, collection, collectionReport, comment, commentReport, counted, kept, report, run, session, shared, tested, user } from "./store/tables.ts";

const DAY = 24 * 60 * 60 * 1000;
const WEEK = 7 * DAY;

/** Whether somebody has read the code in Coolify, which makes them an admin. It takes the same time for each wrong one. */
export function isAdminCode(code: string, env: Record<string, string | undefined> = process.env): boolean {
  const right = env.ADMIN_CODE;
  const hashed = (text: string) => createHash("sha256").update(text).digest();
  return !!right && timingSafeEqual(hashed(code.trim()), hashed(right));
}

export async function makeAdmin(store: Store, id: string): Promise<void> {
  await store.update(user).set({ role: "admin" }).where(eq(user.id, id));
}

/** The names and sizes of the copies that backup/backup.sh makes. The website cannot read what is in them. */
export async function lastBackup(folder: string): Promise<Overview["server"]["backup"]> {
  const names = (await readdir(folder).catch(() => [])).filter((it) => it.endsWith(".dump")).sort();
  const last = names.at(-1);
  const about = last === undefined ? null : await stat(join(folder, last)).catch(() => null);
  return about && { at: about.mtimeMs, size: about.size, count: names.length };
}

const most = (all: Map<string, number>): Named[] => [...all].map(([name, count]) => ({ name, count })).sort((a, b) => b.count - a.count || a.name.localeCompare(b.name));

export interface About {
  /** Of the simulation. */
  version: string;
  backups: string;
  has: Overview["has"];
  /** Teams that the server plays again on all maps. */
  wanted?: ReadonlySet<string>;
}

export async function overview(store: Store, span: number, { version, backups, has, wanted }: About, now = Date.now()): Promise<Overview> {
  const days = Array.from({ length: span }, (_, at) => dayOf(now - (span - 1 - at) * DAY));
  const from = new Date(`${days[0]!}T00:00:00Z`);
  const lately = new Date(now - WEEK);
  const day = sql<string>`to_char(${user.createdAt} at time zone 'UTC', 'YYYY-MM-DD')`;
  const [things, joined, ways, [users], [active], stored, [all], [reported], [reportedCollections], [said], [saidReported], [runs], [teams], waiting, recordings, size, backup] = await Promise.all([
    store.select().from(counted).where(gte(counted.day, days[0]!)),
    store.select({ day, count: count() }).from(user).where(gte(user.createdAt, from)).groupBy(day),
    store.select({ by: account.providerId, count: countDistinct(account.userId) }).from(account).groupBy(account.providerId),
    store.select({ all: count(), recent: sql<number>`count(*) filter (where ${gt(user.createdAt, lately)})`.mapWith(Number), blocked: sql<number>`count(*) filter (where ${user.banned})`.mapWith(Number) }).from(user),
    store.select({ count: countDistinct(session.userId) }).from(session).where(gt(session.updatedAt, lately)),
    store.select({ kind: kept.kind, count: count() }).from(kept).where(and(inArray(kept.kind, ["team", "way"]), isNotNull(kept.value))).groupBy(kept.kind),
    store.select({ all: count(), hidden: sql<number>`count(*) filter (where ${shared.isHidden})`.mapWith(Number) }).from(shared),
    store.select({ count: countDistinct(report.sharedId) }).from(report),
    store.select({ count: countDistinct(collectionReport.collectionId) }).from(collectionReport),
    store.select({ all: count(), hidden: sql<number>`count(*) filter (where ${comment.isHidden})`.mapWith(Number) }).from(comment),
    store.select({ count: countDistinct(commentReport.commentId) }).from(commentReport),
    store.select({ all: count(), current: sql<number>`count(*) filter (where ${run.version} = ${version})`.mapWith(Number) }).from(run),
    store.select({ count: count() }).from(tested),
    checksIn(store, version, wanted),
    sumOfRecordings(store),
    store.execute(sql`select pg_database_size(current_database()) as size`),
    lastBackup(backups),
  ]);

  const at = new Map(days.map((it, index) => [it, index]));
  const none = () => days.map(() => 0);
  const perDay: Record<Measure, number[]> = { visitors: none(), views: none(), users: none(), runs: none(), requests: none() };
  const add = (measure: Measure, day: string, count: number) => {
    const index = at.get(day);
    if (index !== undefined) perDay[measure][index]! += count;
  };
  const [pages, api, checks] = [new Map<string, number>(), new Map<string, number>(), { same: 0, different: 0, failed: 0 }];
  for (const { day, what, count } of things) {
    const [kind = "", name = ""] = what.split(" ");
    if (kind === "visitor") add("visitors", day, count);
    if (kind === "run") add("runs", day, count);
    if (kind === "page") {
      add("views", day, count);
      pages.set(name, (pages.get(name) ?? 0) + count);
    }
    if (kind === "api") {
      add("requests", day, count);
      api.set(name, (api.get(name) ?? 0) + count);
    }
    if (kind === "check" && name in checks) checks[name as keyof typeof checks] += count;
  }
  for (const { day, count } of joined) add("users", day, count);

  const by = (provider: string) => ways.find((it) => it.by === provider)?.count ?? 0;
  const kinds = (kind: string) => stored.find((it) => it.kind === kind)?.count ?? 0;
  const { rows } = size as unknown as { rows: { size: string | number }[] };
  const room = process.constrainedMemory();
  return {
    days,
    perDay,
    pages: most(pages),
    api: most(api),
    users: { ...users!, active: active!.count, discord: by("discord"), password: by("credential") },
    stored: { teams: kinds("team"), ways: kinds("way") },
    shared: { ...all!, reported: reported!.count + reportedCollections!.count },
    comments: { ...said!, reported: saidReported!.count },
    recordings,
    simulation: { version, runs: runs!.all, current: runs!.current, teams: teams!.count, waiting: waiting.length, checks },
    server: {
      since: process.uptime() * 1000,
      memory: process.memoryUsage().rss,
      // Without a limit it is a number that no computer has
      room: room > 0 && room < 2 ** 50 ? room : null,
      database: Number(rows[0]!.size),
      backup,
    },
    has,
  };
}

/** So many are shown at once. Whoever looks for somebody else writes a part of the name. */
export const MOST_USERS = 500;

export const searched = z.object({ text: z.string().max(100) });

/** In a query for one table, Drizzle leaves the table away, and then this would be the `id` of whatever is asked inside of it. */
const OF_USER = sql.raw('"user"."id"');

/** Those who were here last come first. */
export async function listUsers(store: Store, { text }: z.infer<typeof searched>): Promise<UserRow[]> {
  const wanted = `%${text.trim().toLowerCase().replace(/[\\%_]/g, "\\$&")}%`;
  const seen = sql<string | null>`(select max(${session.updatedAt}) from ${session} where ${session.userId} = ${OF_USER})`;
  const has = (provider: string) => sql<boolean>`exists (select 1 from ${account} where ${account.userId} = ${OF_USER} and ${account.providerId} = ${provider})`;
  const rows = await store
    .select({
      id: user.id,
      name: user.name,
      email: user.email,
      isConfirmed: user.emailVerified,
      role: user.role,
      banned: user.banned,
      createdAt: user.createdAt,
      seen,
      hasDiscord: has("discord"),
      hasPassword: has("credential"),
      stored: sql<number>`(select count(*) from ${kept} where ${kept.userId} = ${OF_USER} and ${kept.value} is not null)`.mapWith(Number),
      shared: sql<number>`(select count(*) from ${shared} where ${shared.userId} = ${OF_USER})`.mapWith(Number),
    })
    .from(user)
    .where(or(like(sql`lower(${user.name})`, wanted), like(sql`lower(${user.email})`, wanted)))
    .orderBy(sql`${seen} desc nulls last`, sql`${user.createdAt} desc`)
    .limit(MOST_USERS);
  return rows.map(({ email, role, banned, createdAt, seen, ...it }) => ({
    ...it,
    email: isMadeUp(email) ? null : email,
    isAdmin: role === "admin",
    isBlocked: banned === true,
    joined: createdAt.getTime(),
    seen: seen === null ? null : new Date(seen).getTime(),
  }));
}

export const changing = z.object({ id: z.string().max(60), change: z.enum(CHANGES) });

const SETS: Record<Exclude<Change, "delete">, Partial<typeof user.$inferInsert>> = {
  block: { banned: true },
  unblock: { banned: false, banReason: null, banExpires: null },
  "make admin": { role: "admin" },
  "no admin": { role: "user" },
  confirm: { emailVerified: true },
};

/** Nobody does this to themselves: afterwards there could be no admin any more. */
export async function changeUser(store: Store, me: string, { id, change }: z.infer<typeof changing>): Promise<void> {
  if (id === me) throw new Error("You cannot do this with your own account.");
  if (change === "delete") return forget(store, id);
  await store.transaction(async (work) => {
    await work.update(user).set(SETS[change]).where(eq(user.id, id));
    // Otherwise they would be signed in until the cookie is too old
    if (change === "block") await work.delete(session).where(eq(session.userId, id));
  });
}

/** What was reported and what is hidden, the latest report first. */
export async function listReported(store: Store): Promise<ReportedRow[]> {
  const [things, reports, collections, ofCollections] = await Promise.all([
    store
      .select({ id: shared.id, kind: shared.kind, name: shared.name, by: user.name, isHidden: shared.isHidden })
      .from(shared)
      .innerJoin(user, eq(user.id, shared.userId))
      .where(or(eq(shared.isHidden, true), sql`exists (select 1 from ${report} where ${report.sharedId} = ${shared.id})`)),
    store.select({ of: report.sharedId, by: user.name, why: report.why, at: report.createdAt }).from(report).innerJoin(user, eq(user.id, report.userId)).orderBy(desc(report.createdAt)),
    store
      .select({ id: collection.id, name: collection.name, by: user.name, isHidden: collection.isHidden })
      .from(collection)
      .innerJoin(user, eq(user.id, collection.userId))
      .where(or(eq(collection.isHidden, true), sql`exists (select 1 from ${collectionReport} where ${collectionReport.collectionId} = ${collection.id})`)),
    store.select({ of: collectionReport.collectionId, by: user.name, why: collectionReport.why, at: collectionReport.createdAt }).from(collectionReport).innerJoin(user, eq(user.id, collectionReport.userId)).orderBy(desc(collectionReport.createdAt)),
  ]);
  const withReports = (it: Omit<ReportedRow, "reports">, all: typeof reports): ReportedRow => ({ ...it, reports: all.filter((one) => one.of === it.id).map(({ by, why, at }) => ({ by, why, at: at.getTime() })) });
  const rows = [
    ...things.map(({ kind, ...it }) => withReports({ ...it, kind: kind as ReportedRow["kind"] }, reports)),
    ...collections.map((it) => withReports({ ...it, kind: "collection" }, ofCollections)),
  ];
  return rows.sort((a, b) => (b.reports[0]?.at ?? 0) - (a.reports[0]?.at ?? 0));
}

export const judging = z.object({ id: idOnly.shape.id, verdict: z.enum(VERDICTS) });

/** All three answer the reports, so they are gone afterwards. */
export async function judge(store: Store, { id, verdict }: z.infer<typeof judging>): Promise<void> {
  await store.transaction(async (work) => {
    if (verdict !== "keep") await work.update(shared).set({ isHidden: verdict === "hide" }).where(eq(shared.id, id));
    await work.delete(report).where(eq(report.sharedId, id));
  });
}

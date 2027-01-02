// Collections: several teams together in one list, by whoever wants to make one. Those that come with the website are in our-collections.ts.

import { and, asc, count, desc, eq, exists, inArray, isNull, max, ne, or, sql } from "drizzle-orm";
import { z } from "zod";
import type { Game } from "../src/build-editor/numbers.ts";
import type { Mode } from "../src/build-editor/team.ts";
import { MOST_COLLECTION_NAME, MOST_COLLECTION_NOTE, MOST_TEAM_NOTE, MOST_TEAMS_IN, type Collection, type CollectionRow, type OwnCollection, type Source, type TeamIn } from "../src/collections/collections.ts";
import { nameOfTeam } from "../src/leaderboard/words.ts";
import { ANY_MAP, MOST_WHY } from "../src/shared/shared.ts";
import type { judging } from "./admin.ts";
import type { Who } from "./auth.ts";
import { onePlace, teamIn } from "./leaderboard.ts";
import { clean, lineOf, newId, OURS_ID, STARS, withoutNull } from "./shared.ts";
import type { Store } from "./store/open.ts";
import { isShown } from "./store/shown.ts";
import { collection, collectionReport, collectionSaved, collectionTeam, rating, shared, user } from "./store/tables.ts";

/** So many somebody can make. */
export const MOST_COLLECTIONS = 50;
/** So many are in the list, the best ones. */
const MOST_LISTED = 1_000;
/** So many names of collections stand at a team. */
const MOST_NAMED = 10;

const id = z.string().max(40);
const name = z.string().max(MOST_COLLECTION_NAME);
const note = z.string().max(MOST_COLLECTION_NOTE);
export const idOfOne = z.object({ id });
export const making = z.object({ name, note: note.default("") });
export const source = z.union([z.object({ shared: id }), onePlace.extend({ tested: id })]);
export const adding = z.object({ id, team: source });
export const removing = z.object({ id, team: id });
/** The teams in their new order, and those that go. Whatever came in through another tab in the meantime stays, at the end. */
export const changing = z.object({ id, name, note, teams: z.array(z.object({ id, note: z.string().max(MOST_TEAM_NOTE) })).max(MOST_TEAMS_IN), without: z.array(id).max(MOST_TEAMS_IN) });
export const saving = z.object({ id, isSaved: z.boolean() });
export const reportingOne = z.object({ id, why: z.string().trim().min(3).max(MOST_WHY) });

const GONE = "This collection is not there any more.";
const isShownOne = and(eq(collection.isHidden, false), sql`${user.banned} is not true`);

/** The team as the build editor reads it, wherever it is from. */
const CONTENT = sql`coalesce(${shared.content}, ${collectionTeam.content})`;
/** A shared team can be for any map. */
const MAP = sql<number>`case when ${shared.map} = ${ANY_MAP} then ${ANY_MAP} else (${CONTENT} ->> 'map')::int end`;
const MODE = sql<Mode>`${CONTENT} ->> 'mode'`;
const PLAYER = sql<string>`${CONTENT} -> 'members' -> 0 ->> 'profession'`;
/** What an admin has hidden is in no collection either. For a query that has `shared` and its `user`. */
const isThere = or(isNull(collectionTeam.sharedId), isShown);

const linesOf = (store: Store) =>
  store
    .select({
      id: collectionTeam.id,
      name: sql<string>`${CONTENT} ->> 'name'`,
      by: user.name,
      shared: collectionTeam.sharedId,
      tested: collectionTeam.testedId,
      map: MAP,
      farm: sql<string | null>`${CONTENT} ->> 'farm'`,
      mode: MODE,
      classes: sql<string[]>`array(select it ->> 'profession' from jsonb_array_elements(${CONTENT} -> 'members') as it)`,
      stars: STARS,
      ratings: count(rating.stars),
      result: sql<TeamIn["result"]>`${collectionTeam.result}`,
      note: collectionTeam.note,
    })
    .from(collectionTeam)
    .leftJoin(shared, eq(shared.id, collectionTeam.sharedId))
    .leftJoin(user, eq(user.id, shared.userId))
    .leftJoin(rating, eq(rating.sharedId, shared.id))
    .groupBy(collectionTeam.id, shared.id, user.id);

/** What somebody may see of one, without its teams. Theirs are there while they are hidden, and so are all of them for admins. */
async function headOf(store: Store, id: string, me: Who | null) {
  const [row] = await store
    .select({ id: collection.id, name: collection.name, note: collection.note, userId: collection.userId, by: user.name, isHidden: sql<boolean>`not (${isShownOne})`, changedAt: collection.changedAt })
    .from(collection)
    .innerJoin(user, eq(user.id, collection.userId))
    .where(eq(collection.id, id));
  return !row || (row.isHidden && row.userId !== me?.id && !me?.isAdmin) ? null : row;
}

/** One of them, or `null` if it is not there for the one who asks. */
export async function oneCollection(store: Store, id: string, me: Who | null): Promise<Collection | null> {
  const row = await headOf(store, id, me);
  if (!row) return null;
  const [lines, savers] = await Promise.all([
    linesOf(store).where(and(eq(collectionTeam.collectionId, id), isThere)).orderBy(asc(collectionTeam.place), asc(collectionTeam.id)),
    store.select({ userId: collectionSaved.userId }).from(collectionSaved).where(eq(collectionSaved.collectionId, id)),
  ]);
  const { userId, changedAt, ...about } = row;
  const teams = lines.map((it): TeamIn => ({ ...it, stars: it.stars === null ? null : Number(it.stars) }));
  return { ...about, isMine: userId === me?.id, saved: savers.length, isSaved: savers.some((it) => it.userId === me?.id), changedAt: changedAt.getTime(), teams };
}

/** The teams themselves, by their lines in the collection. */
export async function contentsOf(store: Store, id: string, me: Who | null): Promise<Record<string, unknown> | null> {
  if (!(await headOf(store, id, me))) return null;
  const rows = await store
    .select({ id: collectionTeam.id, content: sql<unknown>`${CONTENT}` })
    .from(collectionTeam)
    .leftJoin(shared, eq(shared.id, collectionTeam.sharedId))
    .leftJoin(user, eq(user.id, shared.userId))
    .where(and(eq(collectionTeam.collectionId, id), isThere));
  return Object.fromEntries(rows.map((it) => [it.id, it.content]));
}

/** All that have a team that everybody may see, and one's own. Those that the most people have saved come first, and then the newest. */
export async function listCollections(store: Store, me: string | null): Promise<CollectionRow[]> {
  const [rows, teams, saved] = await Promise.all([
    store
      .select({ id: collection.id, name: collection.name, by: user.name, userId: collection.userId, changedAt: collection.changedAt, saved: count(collectionSaved.userId) })
      .from(collection)
      .innerJoin(user, eq(user.id, collection.userId))
      .leftJoin(collectionSaved, eq(collectionSaved.collectionId, collection.id))
      .where(isShownOne)
      .groupBy(collection.id, user.id)
      .orderBy(desc(count(collectionSaved.userId)), desc(collection.changedAt), asc(collection.name))
      .limit(MOST_LISTED),
    store
      .select({ id: collectionTeam.collectionId, count: count(), maps: sql<number[]>`array_agg(distinct ${MAP})`, modes: sql<Mode[]>`array_agg(distinct ${MODE})`, classes: sql<string[]>`array_agg(distinct ${PLAYER})` })
      .from(collectionTeam)
      .leftJoin(shared, eq(shared.id, collectionTeam.sharedId))
      .leftJoin(user, eq(user.id, shared.userId))
      .where(isThere)
      .groupBy(collectionTeam.collectionId),
    me === null ? [] : store.select({ id: collectionSaved.collectionId }).from(collectionSaved).where(eq(collectionSaved.userId, me)),
  ]);
  const inside = new Map(teams.map(({ id, ...it }) => [id, it]));
  const own = new Set(saved.map((it) => it.id));
  return rows.flatMap(({ userId, changedAt, ...it }): CollectionRow[] => {
    const isMine = userId === me;
    const { count, maps, modes, classes } = inside.get(it.id) ?? { count: 0, maps: [], modes: [], classes: [] };
    return count === 0 && !isMine ? [] : [{ ...it, isMine, teams: count, maps, modes, classes, isSaved: own.has(it.id), changedAt: changedAt.getTime() }];
  });
}

const named = (text: string) => {
  const name = lineOf(text);
  if (!name) throw new Error("It needs a name.");
  return name;
};

export async function makeCollection(store: Store, me: string, { name, note }: z.infer<typeof making>): Promise<string> {
  const values = { id: newId(), userId: me, name: named(name), note: clean(note) };
  const [all] = await store.select({ count: count() }).from(collection).where(eq(collection.userId, me));
  if (all!.count >= MOST_COLLECTIONS) throw new Error(`You can have ${MOST_COLLECTIONS} collections. Delete one first.`);
  await store.insert(collection).values(values);
  return values.id;
}

/** Only the owner changes something. Whoever asks for that of somebody else hears that there is none. */
async function mustBeMine(store: Store, me: string, id: string): Promise<void> {
  const [own] = await store.select({ id: collection.id }).from(collection).where(and(eq(collection.id, id), eq(collection.userId, me))).for("update");
  if (!own) throw new Error(GONE);
}
const changed = (store: Store, id: string) => store.update(collection).set({ changedAt: new Date() }).where(eq(collection.id, id));

/** What `teamFrom` has found for a line. */
export type Line = Pick<typeof collectionTeam.$inferInsert, "sharedId" | "testedId" | "content">;

/** Finds the team, or throws why it cannot be in a collection. `tested` is that of the leaderboards, with its name if it has one. */
export async function teamFrom(store: Store, game: Game, from: Source, tested: (id: string) => Promise<{ team: unknown; name: string | null } | null>): Promise<Line> {
  if ("shared" in from) {
    const [one] = await store.select({ kind: shared.kind }).from(shared).innerJoin(user, eq(user.id, shared.userId)).where(and(eq(shared.id, from.shared), isShown));
    if (one?.kind !== "team") throw new Error("This team is not there any more.");
    return { sharedId: from.shared };
  }
  const { tested: testedId, ...place } = from;
  const found = await tested(testedId);
  const team = found && teamIn(game, place, found.team);
  if (!team) throw new Error("This team is not there any more.");
  return { testedId, content: withoutNull({ ...team, name: nameOfTeam({ name: found.name, members: team.members }) }) };
}

const isSame = (from: Line) =>
  from.sharedId
    ? eq(collectionTeam.sharedId, from.sharedId)
    : and(eq(collectionTeam.testedId, from.testedId!), ...(["map", "farm", "mode"] as const).map((it) => sql`${collectionTeam.content} -> ${it} = ${JSON.stringify((from.content as Record<string, unknown>)[it])}::jsonb`));

/** At the end of the collection. One that is in it already stays where it is. */
export async function addTeam(store: Store, me: string, id: string, line: Line): Promise<string> {
  return store.transaction(async (work) => {
    await mustBeMine(work, me, id);
    const [there] = await work.select({ id: collectionTeam.id }).from(collectionTeam).where(and(eq(collectionTeam.collectionId, id), isSame(line)));
    if (there) return there.id;
    const [all] = await work.select({ count: count(), last: max(collectionTeam.place) }).from(collectionTeam).where(eq(collectionTeam.collectionId, id));
    if (all!.count >= MOST_TEAMS_IN) throw new Error(`There can be ${MOST_TEAMS_IN} teams in a collection.`);
    const team = newId();
    await work.insert(collectionTeam).values({ ...line, id: team, collectionId: id, place: (all!.last ?? -1) + 1, note: "" });
    await changed(work, id);
    return team;
  });
}

export async function removeTeam(store: Store, me: string, { id, team }: z.infer<typeof removing>): Promise<void> {
  await store.transaction(async (work) => {
    await mustBeMine(work, me, id);
    await work.delete(collectionTeam).where(and(eq(collectionTeam.collectionId, id), eq(collectionTeam.id, team)));
    await changed(work, id);
  });
}

export async function changeCollection(store: Store, me: string, { id, name, note, teams, without }: z.infer<typeof changing>): Promise<void> {
  const about = { name: named(name), note: clean(note), changedAt: new Date() };
  await store.transaction(async (work) => {
    await mustBeMine(work, me, id);
    await work.update(collection).set(about).where(eq(collection.id, id));
    if (without.length > 0) await work.delete(collectionTeam).where(and(eq(collectionTeam.collectionId, id), inArray(collectionTeam.id, without)));
    const there = await work.select({ id: collectionTeam.id, note: collectionTeam.note }).from(collectionTeam).where(eq(collectionTeam.collectionId, id)).orderBy(asc(collectionTeam.place), asc(collectionTeam.id));
    const known = new Map(there.map((it) => [it.id, it]));
    const chosen = teams.filter((it) => known.has(it.id)).map((it) => ({ id: it.id, note: clean(it.note) }));
    const isChosen = new Set(chosen.map((it) => it.id));
    for (const [place, it] of [...chosen, ...there.filter((it) => !isChosen.has(it.id))].entries()) {
      await work.update(collectionTeam).set({ place, note: it.note }).where(eq(collectionTeam.id, it.id));
    }
  });
}

export async function deleteCollection(store: Store, me: string, id: string): Promise<void> {
  await store.delete(collection).where(and(eq(collection.id, id), eq(collection.userId, me)));
}

/** The same teams with the same notes in a new one, which whoever has asked for it can change. */
export async function copyCollection(store: Store, me: Who, { name, note, lines }: { name: string; note: string; lines: (Line & { note: string })[] }): Promise<string> {
  return store.transaction(async (work) => {
    const id = await makeCollection(work, me.id, { name, note });
    if (lines.length > 0) await work.insert(collectionTeam).values(lines.map((it, place) => ({ ...it, id: newId(), collectionId: id, place })));
    return id;
  });
}
/** What `copyCollection` needs of one that somebody else has made. */
export async function linesToCopy(store: Store, id: string, me: Who): Promise<Parameters<typeof copyCollection>[2] | null> {
  const row = await headOf(store, id, me);
  if (!row) return null;
  const lines = await store
    .select({ sharedId: collectionTeam.sharedId, testedId: collectionTeam.testedId, content: collectionTeam.content, note: collectionTeam.note })
    .from(collectionTeam)
    .leftJoin(shared, eq(shared.id, collectionTeam.sharedId))
    .leftJoin(user, eq(user.id, shared.userId))
    .where(and(eq(collectionTeam.collectionId, id), isThere))
    .orderBy(asc(collectionTeam.place), asc(collectionTeam.id));
  // A copy of what comes with the website does not change by itself, as the words there say
  return { name: row.name, note: row.userId === OURS_ID ? "" : row.note, lines };
}

/** One's own collections, the last changed first, and whether this team is in them. */
export async function ownCollections(store: Store, me: string, from: Source): Promise<OwnCollection[]> {
  const line: Line = "shared" in from ? { sharedId: from.shared } : { testedId: from.tested, content: { map: from.map, farm: from.farm, mode: from.mode } };
  const has = sql<string | null>`max(${collectionTeam.id}) filter (where ${isSame(line)})`;
  return store
    .select({ id: collection.id, name: collection.name, teams: count(collectionTeam.id), has })
    .from(collection)
    .leftJoin(collectionTeam, eq(collectionTeam.collectionId, collection.id))
    .where(eq(collection.userId, me))
    .groupBy(collection.id)
    .orderBy(desc(collection.changedAt));
}

/** The collections that a shared team is in, those that the most people have saved first. */
export async function collectionsWith(store: Store, sharedId: string): Promise<{ id: string; name: string; by: string }[]> {
  const isIn = exists(store.select({ one: sql`1` }).from(collectionTeam).where(and(eq(collectionTeam.collectionId, collection.id), eq(collectionTeam.sharedId, sharedId))));
  return store
    .select({ id: collection.id, name: collection.name, by: user.name })
    .from(collection)
    .innerJoin(user, eq(user.id, collection.userId))
    .leftJoin(collectionSaved, eq(collectionSaved.collectionId, collection.id))
    .where(and(isShownOne, isIn))
    .groupBy(collection.id, user.id)
    .orderBy(desc(count(collectionSaved.userId)), desc(collection.changedAt))
    .limit(MOST_NAMED);
}

/** So that somebody finds it again. Nobody saves what is their own. */
export async function saveCollection(store: Store, me: Who, { id, isSaved }: z.infer<typeof saving>): Promise<void> {
  if (!isSaved) return void (await store.delete(collectionSaved).where(and(eq(collectionSaved.collectionId, id), eq(collectionSaved.userId, me.id))));
  const [one] = await store.select({ id: collection.id }).from(collection).innerJoin(user, eq(user.id, collection.userId)).where(and(eq(collection.id, id), ne(collection.userId, me.id), isShownOne));
  if (!one) throw new Error(GONE);
  await store.insert(collectionSaved).values({ collectionId: id, userId: me.id }).onConflictDoNothing();
}

export async function reportCollection(store: Store, me: Who, { id, why }: z.infer<typeof reportingOne>): Promise<void> {
  if (!(await headOf(store, id, me))) throw new Error(GONE);
  const row = { why: clean(why), createdAt: new Date() };
  await store.insert(collectionReport).values({ collectionId: id, userId: me.id, ...row }).onConflictDoUpdate({ target: [collectionReport.collectionId, collectionReport.userId], set: row });
}

/** What an admin says to the reports, so they are gone afterwards. */
export async function judgeCollection(store: Store, { id, verdict }: z.infer<typeof judging>): Promise<void> {
  await store.transaction(async (work) => {
    if (verdict !== "keep") await work.update(collection).set({ isHidden: verdict === "hide" }).where(eq(collection.id, id));
    await work.delete(collectionReport).where(eq(collectionReport.collectionId, id));
  });
}

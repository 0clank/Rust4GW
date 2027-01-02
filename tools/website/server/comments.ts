// What players say about a team that they have played in the game: whether it worked, and some words. Each has one voice for a team in a place.

import { and, count, desc, eq, notInArray, or, sql, type SQL } from "drizzle-orm";
import { z } from "zod";
import type { Game } from "../src/build-editor/numbers.ts";
import { placeOf } from "../src/build-editor/places.ts";
import type { Mode, Team } from "../src/build-editor/team.ts";
import { MOST_WORDS, REPORTS_TO_HIDE, type About, type CommentRow, type Comments, type ReportedComment, type Tally } from "../src/comments/comments.ts";
import type { Place } from "../src/leaderboard/leaderboard.ts";
import { ANY_MAP } from "../src/shared/shared.ts";
import type { judging } from "./admin.ts";
import type { Who } from "./auth.ts";
import { onePlace, placeName, testedTeam, type KnownNames } from "./leaderboard.ts";
import { clean, idOnly, newId, oneShared } from "./shared.ts";
import type { Store } from "./store/open.ts";
import { comment, commentReport, shared, user } from "./store/tables.ts";

/** So many are shown, the newest ones. */
const MOST_SHOWN = 100;

/** A shared team knows its place. Only one for any map needs `at`. */
export const about = z.union([z.object({ shared: idOnly.shape.id, at: onePlace.nullable().optional() }), z.object({ team: z.string().max(40), at: onePlace.nullable() })]);
export const said = z.object({ about, worked: z.boolean(), words: z.string().max(MOST_WORDS) });

/** Whoever wants to advertise something needs one of these. */
const LINK = /:\/\/|\bwww\.|\w\.(com|net|org|ru|gg|xyz)\b/i;

const reportsOf = sql`(select count(*) from ${commentReport} where ${commentReport.commentId} = ${comment.id})`;
/** Neither an admin nor several others want it gone, and who wrote it is not blocked. For a query that has `user` too. */
const isSaid = and(eq(comment.isHidden, false), sql`${user.banned} is not true`, sql`${reportsOf} < ${REPORTS_TO_HIDE}`);

/** What a comment is about, as the table knows it. */
interface Subject {
  teamId: string;
  sharedId: string | null;
  known: string | null;
  at: Place | null;
  /** It is for any map, so each place has a voice of its own. */
  isGeneral: boolean;
}

async function subjectOf(store: Store, names: KnownNames, it: About, me: Who | null): Promise<Subject | null> {
  const known = (id: string) => names.get(id)?.key ?? null;
  if (!("shared" in it)) return { teamId: it.team, sharedId: null, known: known(it.team), at: it.at, isGeneral: true };
  const one = await oneShared(store, it.shared, me);
  if (!one?.teamId) return null;
  const isGeneral = one.map === ANY_MAP;
  return { teamId: one.teamId, sharedId: one.id, known: known(one.teamId), at: isGeneral ? (it.at ?? null) : { map: one.map, farm: (one.content as Team).farm, mode: one.mode }, isGeneral };
}

const isAt = ({ mode, ...it }: Place) => and(eq(comment.place, placeName(it)), eq(comment.mode, mode));

/** What was said about it, also before the team was changed. */
function isAbout(names: KnownNames, { teamId, sharedId, known, at, isGeneral }: Subject): SQL | undefined {
  const now = [...names].flatMap(([id, { key }]) => (key === known ? [id] : []));
  const isThis = or(eq(comment.teamId, teamId), known === null ? undefined : and(eq(comment.known, known), notInArray(comment.teamId, now)));
  const here = at ? isAt(at) : undefined;
  return or(and(isThis, here), sharedId === null ? undefined : and(eq(comment.sharedId, sharedId), isGeneral ? here : undefined));
}

type Row = typeof comment.$inferSelect;
const placeIn = ({ map, place, mode }: Pick<Row, "map" | "place" | "mode">): Place => ({ map, farm: place === String(map) ? null : place, mode: mode as Mode });
const isNow = ({ teamId, at }: Subject, row: Row) => row.teamId === teamId && (!at || (row.place === placeName(at) && row.mode === at.mode));

export async function commentsOn(store: Store, names: KnownNames, it: About, me: Who | null): Promise<Comments> {
  const subject = await subjectOf(store, names, it, me);
  if (!subject) return { tally: { worked: 0, all: 0 }, rows: [] };
  const found = await store
    .select({ row: comment, by: user.name, isSaid: sql<boolean>`${isSaid}`, sharer: shared.userId })
    .from(comment)
    .innerJoin(user, eq(user.id, comment.userId))
    .leftJoin(shared, eq(shared.id, comment.sharedId))
    .where(and(isAbout(names, subject), me ? or(isSaid, eq(comment.userId, me.id)) : isSaid))
    .orderBy(desc(comment.changedAt));
  const counting = found.filter((it) => it.isSaid && isNow(subject, it.row));
  const rows = found.map(({ row, by, isSaid, sharer }): CommentRow => ({
    id: row.id,
    by,
    isSharer: row.userId === sharer,
    isMine: row.userId === me?.id,
    worked: row.worked,
    words: row.words,
    at: placeIn(row),
    isEarlier: !isNow(subject, row),
    isHidden: !isSaid,
    changedAt: row.changedAt.getTime(),
  }));
  // Who only votes is counted, and not named
  const shown = rows.filter((it) => it.isMine || it.words !== "").filter((it, at) => it.isMine || at < MOST_SHOWN);
  return { tally: { worked: counting.filter((it) => it.row.worked).length, all: counting.length }, rows: shown };
}

/** Says it, or changes what somebody has said before. Throws why it cannot be. */
export async function say(store: Store, game: Game, names: KnownNames, me: Who, { about: it, worked, words: written }: z.infer<typeof said>): Promise<void> {
  const subject = await subjectOf(store, names, it, me);
  if (!subject) throw new Error("This team is not there any more.");
  const { teamId, sharedId, known, at, isGeneral } = subject;
  if (!at) throw new Error("Say on which map you have played it.");
  // Nobody fills the database with teams and places that do not exist
  if (sharedId === null && !(names.has(teamId) || (await testedTeam(store, teamId)))) throw new Error("This team is not there any more.");
  if (isGeneral && !placeOf(game, at)?.modes[at.mode]) throw new Error("There is no such place.");
  const words = clean(written).replace(/\n{3,}/g, "\n\n");
  if (LINK.test(words)) throw new Error("Links are not possible here. Say it in your own words.");
  const own = (await store.select().from(comment).where(and(eq(comment.userId, me.id), isAbout(names, subject)))) satisfies Row[];
  // What was said about an earlier version is replaced. Whether it is hidden stays, so that nobody brings it back by changing it
  const before = own.find((row) => isNow(subject, row)) ?? own[0];
  const row = { teamId, sharedId: sharedId ?? before?.sharedId ?? null, known, place: placeName(at), map: at.map, mode: at.mode, worked, words, changedAt: new Date() };
  if (before) await store.update(comment).set(row).where(eq(comment.id, before.id));
  else await store.insert(comment).values({ id: newId(), userId: me.id, ...row }).onConflictDoUpdate({ target: [comment.userId, comment.teamId, comment.place, comment.mode], set: row });
}

/** Only who wrote it can. */
export async function unsay(store: Store, me: Who, id: string): Promise<void> {
  await store.delete(comment).where(and(eq(comment.id, id), eq(comment.userId, me.id)));
}

export async function reportComment(store: Store, me: Who, id: string): Promise<void> {
  const [row] = await store.select({ userId: comment.userId }).from(comment).where(eq(comment.id, id));
  if (!row) throw new Error("This is not there any more.");
  if (row.userId === me.id) throw new Error("This is yours. You can take it back.");
  await store.insert(commentReport).values({ commentId: id, userId: me.id }).onConflictDoNothing();
}

// For lists

const TALLY = { worked: sql<number>`count(*) filter (where ${comment.worked})`.mapWith(Number), all: count() };
const byId = (rows: ({ id: string } & Tally)[]): Record<string, Tally> => Object.fromEntries(rows.map(({ id, ...it }) => [id, it]));

/** What players say of each team, in one place or in all of them. */
export async function talliesOf(store: Store, at: Place | null): Promise<Record<string, Tally>> {
  const rows = await store.select({ id: comment.teamId, ...TALLY }).from(comment).innerJoin(user, eq(user.id, comment.userId)).where(and(isSaid, at ? isAt(at) : undefined)).groupBy(comment.teamId);
  return byId(rows);
}

/** The same for each shared team, in the place that it is for. One for any map has those of all places. */
export async function talliesOfShared(store: Store): Promise<Record<string, Tally>> {
  const place = sql`coalesce(${shared.content} ->> 'farm', ${shared.map}::text)`;
  const rows = await store
    .select({ id: shared.id, ...TALLY })
    .from(comment)
    .innerJoin(user, eq(user.id, comment.userId))
    .innerJoin(shared, and(eq(shared.teamId, comment.teamId), or(eq(shared.map, ANY_MAP), and(eq(shared.mode, comment.mode), eq(comment.place, place)))))
    .where(isSaid)
    .groupBy(shared.id);
  return byId(rows);
}

// For admins

/** What was reported and what is hidden, the newest first. */
export async function listReportedComments(store: Store): Promise<ReportedComment[]> {
  const reports = sql<number>`${reportsOf}`.mapWith(Number);
  const rows = await store
    .select({ id: comment.id, by: user.name, worked: comment.worked, words: comment.words, isHidden: comment.isHidden, changedAt: comment.changedAt, reports, sharedId: shared.id, name: shared.name })
    .from(comment)
    .innerJoin(user, eq(user.id, comment.userId))
    .leftJoin(shared, eq(shared.id, comment.sharedId))
    .where(or(eq(comment.isHidden, true), sql`${reportsOf} > 0`))
    .orderBy(desc(comment.changedAt));
  return rows.map(({ sharedId, name, changedAt, ...it }) => ({ ...it, changedAt: changedAt.getTime(), shared: sharedId === null ? null : { id: sharedId, name: name! } }));
}

/** All three answer the reports, so they are gone afterwards. */
export async function judgeComment(store: Store, { id, verdict }: z.infer<typeof judging>): Promise<void> {
  await store.transaction(async (work) => {
    if (verdict !== "keep") await work.update(comment).set({ isHidden: verdict === "hide" }).where(eq(comment.id, id));
    await work.delete(commentReport).where(eq(commentReport.commentId, id));
  });
}

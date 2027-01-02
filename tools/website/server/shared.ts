// Teams, hero teams, ways and builds that people show to everybody, with stars from others.

import { randomInt } from "node:crypto";
import { and, asc, count, desc, eq, inArray, sql, type SQL } from "drizzle-orm";
import { z } from "zod";
import type { Game } from "../src/build-editor/numbers.ts";
import { readTeam, type Member, type Team } from "../src/build-editor/team.ts";
import type { Farmed } from "../src/community/farmed.ts";
import type { BotRoute, RouteLeg } from "../src/community/routes.ts";
import { readWay, type Step, type Way } from "../src/route-planner/way.ts";
import { ofPlayersOnly, readBuild, type Build } from "../src/shared/builds.ts";
import { readHeroes, type HeroTeam } from "../src/shared/heroes.ts";
import { ANY_MAP, isBuild, MOST_NAME, MOST_NOTE, MOST_WHY, SHARED_KINDS, type SharedKind, type SharedOne, type SharedRow } from "../src/shared/shared.ts";
import type { Who } from "./auth.ts";
import { idOfTeam } from "./leaderboard.ts";
import type { Store } from "./store/open.ts";
import { isShown } from "./store/shown.ts";
import { rating, report, shared, user } from "./store/tables.ts";

/** Letters of one as JSON. */
const MOST_LETTERS = 60_000;
/** The account that has shared what comes with the website: given.ts. It can share as much as it wants. */
export const OURS_ID = "admin";
/** So many everybody else can share. */
export const MOST_SHARED = 100;
/** So many are in the list, the best ones. */
const MOST_LISTED = 1_000;

export const sharing = z.object({
  kind: z.enum(SHARED_KINDS),
  content: z.unknown().refine((it) => it !== undefined && JSON.stringify(it).length <= MOST_LETTERS, "This is too large to be shared."),
  note: z.string().max(MOST_NOTE),
});
/** Those of people have nine letters, and ours are names: server/given.ts */
export const idOnly = z.object({ id: z.string().max(100) });
export const rated = idOnly.extend({ stars: z.number().int().min(1).max(5).nullable() });
export const reported = idOnly.extend({ why: z.string().trim().min(3).max(MOST_WHY) });

/** Letters that cannot be seen, and those that turn the direction of a text around. */
export const clean = (text: string) => text.replace(/[^\P{C}\n]/gu, "").trim();
export const lineOf = (text: string) => clean(text).replace(/\s+/g, " ").slice(0, MOST_NAME);

/** Postgres cannot store this letter in JSON. */
export const withoutNull = (value: unknown): unknown => JSON.parse(JSON.stringify(value), (_, it: unknown) => (typeof it === "string" ? it.replaceAll("\0", "") : it));

const LETTERS = "abcdefghijkmnpqrstuvwxyz23456789";
export const newId = () => Array.from({ length: 9 }, () => LETTERS[randomInt(LETTERS.length)]).join("");

/** What a row of the table says about it, besides its name and its note. */
type Read = Pick<typeof shared.$inferInsert, "map" | "mode" | "classes" | "teamId"> & { content: Team | HeroTeam | Way | Build };

/** What the tools can read of it. Everything that they do not know is gone afterwards. Throws why it cannot be shared. */
function readContent(game: Game, kind: z.infer<typeof sharing>["kind"], value: unknown): Read {
  const isEmpty = (it: Member) => it.skills.every((id) => id === 0);
  if (isBuild(kind)) {
    const build = readBuild(game, value, kind);
    if (!build) throw new Error("This build cannot be read.");
    if (isEmpty(build.member)) throw new Error("This build has no skill yet.");
    const [only] = kind === "hero" ? ofPlayersOnly(game, build.member) : [];
    if (only !== undefined) throw new Error(`A hero cannot use ${only}, only you can. Share it as a build for the player.`);
    return { content: build, map: ANY_MAP, mode: "hard", classes: [build.member.profession], teamId: null };
  }
  if (kind === "heroes") {
    const team = readHeroes(game.basics, value);
    if (!team) throw new Error("There is no hero in this team yet.");
    const { heroes } = team;
    if (heroes.every(isEmpty)) throw new Error("None of these heroes has a skill yet.");
    for (const it of heroes) {
      const [only] = ofPlayersOnly(game, it);
      if (only !== undefined) throw new Error(`${it.name} cannot use ${only}, only you can.`);
    }
    return { content: team, map: ANY_MAP, mode: "hard", classes: heroes.map((it) => it.profession), teamId: null };
  }
  const way = kind === "way" ? readWay(game, value) : null;
  const team = way ? way.team : readTeam(game.basics, value);
  const content = kind === "way" ? way : team;
  if (!content || !team) throw new Error(kind === "way" ? "This way cannot be read." : "This team cannot be read.");
  if (way?.steps.length === 0) throw new Error("This way has no steps yet.");
  if (team.members.every(isEmpty)) throw new Error("Nobody in this team has a skill yet.");
  return { content, map: content.map, mode: content.mode, classes: team.members.map((it) => it.profession), teamId: kind === "team" ? idOfTeam(team) : null };
}

type Inserted = typeof shared.$inferInsert;

/** All that the table has to know. Throws why it cannot be shared. */
export function rowFor(game: Game, { kind, content: value, note }: z.infer<typeof sharing>): Omit<Inserted, "id" | "userId"> {
  const { content, ...read } = readContent(game, kind, value);
  const name = lineOf(content.name);
  if (!name) throw new Error("It needs a name.");
  return { kind, name, note: clean(note), content: withoutNull({ ...content, name }), ...read };
}

/** Shows it to everybody, or changes what somebody has shared under the same name. */
export async function share(store: Store, game: Game, me: string, what: z.infer<typeof sharing>): Promise<string> {
  const row = { ...rowFor(game, what), changedAt: new Date() };
  return store.transaction(async (work) => {
    const [all] = await work.select({ count: count() }).from(shared).where(eq(shared.userId, me));
    // What is for any map stays so
    const [general] = await work.select({ map: shared.map }).from(shared).where(and(eq(shared.userId, me), eq(shared.kind, row.kind), eq(shared.name, row.name), eq(shared.map, ANY_MAP)));
    const [done] = await work
      .insert(shared)
      .values({ id: newId(), userId: me, ...row, ...general })
      .onConflictDoUpdate({ target: [shared.userId, shared.kind, shared.map, shared.name], set: { ...row, ...general } })
      .returning({ id: shared.id, isNew: sql<boolean>`xmax = 0` });
    if (done!.isNew && me !== OURS_ID && all!.count >= MOST_SHARED) throw new Error(`You can share ${MOST_SHARED} teams, routes and builds. Take one back first.`);
    return done!.id;
  });
}

export const STARS = sql<string | null>`avg(${rating.stars})`;
/** The mean of all stars, as if two people more had given 3: one friend with 5 stars does not make it the best of all. */
const SCORE = sql`(coalesce(sum(${rating.stars}), 0) + 6) / (count(${rating.stars}) + 2.0)`;

const ROW = {
  id: shared.id,
  kind: shared.kind,
  name: shared.name,
  by: user.name,
  userId: shared.userId,
  map: shared.map,
  mode: shared.mode,
  classes: shared.classes,
  bar: sql<SharedRow["bar"]>`case when ${shared.content} ? 'member' then jsonb_build_object('secondary', ${shared.content} #> '{member,secondary}', 'skills', ${shared.content} #> '{member,skills}') end`,
  stars: STARS,
  ratings: count(rating.stars),
  copies: shared.copies,
  changedAt: shared.changedAt,
};
type Row = { [K in keyof typeof ROW]: (typeof ROW)[K] extends SQL<infer T> ? T : unknown };

const rowOf = (it: Row, me: string | null): SharedRow => ({
  id: it.id as string,
  kind: it.kind as SharedKind,
  name: it.name as string,
  by: it.by as string,
  isMine: it.userId === me,
  map: it.map as number,
  mode: it.mode as SharedRow["mode"],
  classes: it.classes as string[],
  bar: it.bar,
  stars: it.stars === null ? null : Number(it.stars),
  ratings: it.ratings,
  copies: it.copies as number,
  changedAt: (it.changedAt as Date).getTime(),
});

/** All of these kinds that everybody may see, the best ones first. */
export async function listShared(store: Store, me: string | null, ...kinds: SharedKind[]): Promise<SharedRow[]> {
  const rows = await store
    .select(ROW)
    .from(shared)
    .innerJoin(user, eq(user.id, shared.userId))
    .leftJoin(rating, eq(rating.sharedId, shared.id))
    .where(and(isShown, inArray(shared.kind, kinds)))
    .groupBy(shared.id, user.id)
    .orderBy(desc(SCORE), desc(shared.copies), desc(shared.changedAt), asc(shared.name))
    .limit(MOST_LISTED);
  return rows.map((it) => rowOf(it as Row, me));
}

/** The steps of all ways that everybody may see, and the outposts before them. The rest of them is for whoever opens one. */
export async function waysOfShared(store: Store): Promise<Map<string, Pick<Way, "from" | "steps"> & { gives: Farmed | null }>> {
  const rows = await store
    .select({ id: shared.id, from: sql<number>`${shared.content} -> 'from'`, steps: sql<Step[]>`${shared.content} -> 'steps'`, gives: sql<Farmed | null>`${shared.content} ->> 'gives'` })
    .from(shared)
    .innerJoin(user, eq(user.id, shared.userId))
    .where(and(isShown, eq(shared.kind, "way")));
  return new Map(rows.map(({ id, ...way }) => [id, way]));
}

type AboutRoute = Pick<BotRoute, "mode" | "minutes"> & Required<Pick<BotRoute, "gives">> & { legs: Pick<RouteLeg, "map" | "town">[] };
/** What the list says of the routes of bots, without their places. */
export async function aboutBotRoutes(store: Store): Promise<Map<string, AboutRoute>> {
  const about = sql<AboutRoute>`jsonb_build_object(
    'mode', ${shared.content} -> 'mode', 'minutes', ${shared.content} -> 'minutes', 'gives', coalesce(${shared.content} -> 'gives', '[]'),
    'legs', (select jsonb_agg(jsonb_build_object('map', leg -> 'map', 'town', leg -> 'town') order by at) from jsonb_array_elements(${shared.content} -> 'legs') with ordinality as it(leg, at)))`;
  const rows = await store.select({ id: shared.id, about }).from(shared).where(eq(shared.kind, "route"));
  return new Map(rows.map((it) => [it.id, it.about]));
}
/** The whole farms of bots. */
export async function botFarms(store: Store): Promise<Map<string, BotRoute>> {
  const rows = await store.select({ id: shared.id, content: shared.content }).from(shared).where(and(eq(shared.kind, "route"), sql`${shared.content} ->> 'kind' = 'farm'`));
  return new Map(rows.map((it) => [it.id, it.content as BotRoute]));
}

/** One of them, or `null` if it is not there for the one who asks. */
export async function oneShared(store: Store, id: string, me: Who | null): Promise<SharedOne | null> {
  const [row] = await store
    .select({ ...ROW, note: shared.note, content: shared.content, teamId: shared.teamId, isHidden: sql<boolean>`not (${isShown})` })
    .from(shared)
    .innerJoin(user, eq(user.id, shared.userId))
    .leftJoin(rating, eq(rating.sharedId, shared.id))
    .where(eq(shared.id, id))
    .groupBy(shared.id, user.id);
  if (!row || (row.isHidden && row.userId !== me?.id && !me?.isAdmin)) return null;
  const [own] = me ? await store.select({ stars: rating.stars }).from(rating).where(and(eq(rating.sharedId, id), eq(rating.userId, me.id))) : [];
  const { note, content, isHidden } = row;
  // Until 2026-12-31 it was only stored for teams that can be simulated
  const teamId = row.teamId ?? (row.kind === "team" ? idOfTeam(content as Team) : null);
  return { ...rowOf(row as Row, me?.id ?? null), note, content, teamId, isHidden, own: own?.stars ?? null };
}

/** `null` takes the stars back. Nobody rates what is their own. */
export async function rate(store: Store, me: Who, { id, stars }: z.infer<typeof rated>): Promise<void> {
  const one = await oneShared(store, id, me);
  if (!one || one.isMine) throw new Error(one ? "You cannot rate what is yours." : "This is not there any more.");
  if (stars === null) await store.delete(rating).where(and(eq(rating.sharedId, id), eq(rating.userId, me.id)));
  else await store.insert(rating).values({ sharedId: id, userId: me.id, stars }).onConflictDoUpdate({ target: [rating.sharedId, rating.userId], set: { stars } });
}

export async function reportShared(store: Store, me: Who, { id, why }: z.infer<typeof reported>): Promise<void> {
  if (!(await oneShared(store, id, me))) throw new Error("This is not there any more.");
  await store.insert(report).values({ sharedId: id, userId: me.id, why: clean(why) }).onConflictDoUpdate({ target: [report.sharedId, report.userId], set: { why: clean(why), createdAt: new Date() } });
}

/** Somebody has opened it in a tool. */
export async function copied(store: Store, id: string): Promise<void> {
  await store.update(shared).set({ copies: sql`${shared.copies} + 1` }).where(eq(shared.id, id));
}

/** Only the owner can. */
export async function takeBack(store: Store, me: string, id: string): Promise<void> {
  await store.delete(shared).where(and(eq(shared.id, id), eq(shared.userId, me)));
}

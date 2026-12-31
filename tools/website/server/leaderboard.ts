// Runs that visitors have simulated, and which team is the best in each place. What counts is in src/leaderboard/leaderboard.ts.

import { createHash, randomUUID } from "node:crypto";
import { and, count, eq, inArray, lt, max, notExists, sql, type SQL } from "drizzle-orm";
import { z } from "zod";
import type { Game } from "../src/build-editor/numbers.ts";
import { placeOf } from "../src/build-editor/places.ts";
import { warningsOf } from "../src/build-editor/rules.ts";
import { MODES, readTeam, type Mode, type Team } from "../src/build-editor/team.ts";
import {
  isChecked,
  isCounted,
  LEAST_RUNS,
  playing,
  SERIES,
  signOfTeam,
  type Bar,
  type Board,
  type Found,
  type Outcome,
  type Place,
  type Placed,
  type Played,
  type PlaceRow,
  type Sent,
} from "../src/leaderboard/leaderboard.ts";
import { better, type Result } from "../src/measured/results.ts";
import type { Store } from "./store/open.ts";
import { isShown } from "./store/shown.ts";
import { counted, run, session, shared, tested, user, verification } from "./store/tables.ts";

const MOST_LETTERS = 60_000;
/** So many runs come at once. */
export const MOST_SENT = 200;
/** So many teams of each place are kept, the best ones. */
export const MOST_TEAMS = 100;
const DAY = 24 * 60 * 60 * 1_000;

export const onePlace = z.object({ map: z.number().int(), farm: z.string().max(60).nullable(), mode: z.enum(MODES) });

const small = z.number().int().min(0).max(10_000_000);
export const sent = z.object({
  version: z.string().max(40),
  map: small,
  farm: z.string().max(60).nullable(),
  mode: z.enum(MODES),
  teams: z
    .array(
      z.object({
        team: z.unknown().refine((it) => it !== undefined && JSON.stringify(it).length <= MOST_LETTERS, "This is too large for a team."),
        runs: z.array(z.object({ seed: small, isCleared: z.boolean(), seconds: small, deaths: small, left: small })).max(MOST_SENT),
      }),
    )
    .max(MOST_SENT),
});

/** The same for two teams that play the same, whatever they are called. */
export const idOfTeam = (team: Sent["teams"][number]["team"]): string => createHash("sha256").update(signOfTeam(team)).digest("base64url").slice(0, 16);

export const placeName = ({ map, farm }: Pick<Place, "map" | "farm">) => farm ?? String(map);

/** The team without the names that somebody gave, or `null` if the game does not allow it there. */
export function teamIn(game: Game, place: Place, value: unknown): Team | null {
  const read = readTeam(game.basics, value);
  if (!read) return null;
  const heroes = new Map(game.facts.heroes.map((it) => [it.id, it.name]));
  const members = read.members.map((it) => ({ ...it, name: it.hero === null ? "You" : (heroes.get(it.hero) ?? "") }));
  const team: Team = { ...read, ...place, name: "", notes: "", members };
  const isEmpty = members.every((it) => it.skills.every((id) => id === 0));
  if (isEmpty || members.some((it) => it.name === "") || !placeOf(game, place)?.modes[place.mode]) return null;
  return warningsOf(game, team).wrong.length === 0 ? team : null;
}

/** Keeps what a visitor has simulated, and says how many runs were new. Those of another version of the simulation are of no use. */
export async function collect(store: Store, game: Game, version: string, sender: string | null, { teams, ...from }: z.infer<typeof sent>): Promise<number> {
  if (from.version !== version) return 0;
  const { map, farm, mode } = from;
  let kept = 0;
  for (const { team: value, runs } of teams) {
    const counting = runs.filter((it) => isCounted(it.seed));
    const team = counting.length > 0 ? teamIn(game, { map, farm, mode }, value) : null;
    if (!team) continue;
    const id = idOfTeam(team);
    const isHelped = team.consumables.length > 0 || team.stones.length > 0;
    await store
      .insert(tested)
      .values({ id, content: playing(team), isHelped, people: team.members.length })
      .onConflictDoNothing();
    const done = await store
      .insert(run)
      .values(counting.map(({ left, ...it }) => ({ ...it, leftOver: left, place: placeName(team), mode, version, teamId: id, sender, isChecked: sender === null })))
      .onConflictDoNothing()
      .returning({ seed: run.seed });
    kept += done.length;
  }
  return kept;
}

const HOUR = 60 * 60 * 1_000;
/** So long a visitor keeps the made up name. */
const NAMED = 12 * HOUR;
const senders = new Map<string, { name: string; until: number }>();
/** Something that says nothing about the visitor. Only this program knows whose it is, and not for long. */
export function senderOf(visitor: string, now = Date.now()): string {
  const known = senders.get(visitor);
  if (known && known.until > now) return known.name;
  for (const [other, { until }] of senders) if (until <= now) senders.delete(other);
  const name = randomUUID().slice(0, 13);
  senders.set(visitor, { name, until: now + NAMED });
  return name;
}

/** What all runs of a team in one place and version come to. */
export interface Sum {
  place: string;
  mode: Mode;
  version: string;
  teamId: string;
  /** How many are in it, with the player. */
  people: number;
  result: Result;
  checked: number;
  /** When the last run came. */
  at: Date;
}

/** Only runs that follow on each other from the first of a series. A missing one ends it. */
export async function sums(store: Store, where?: SQL): Promise<Sum[]> {
  const isLater = sql`${run.seed} >= ${sql.raw(String(SERIES[1]))}`;
  const all = store
    .select({
      place: run.place,
      mode: run.mode,
      version: run.version,
      teamId: run.teamId,
      isCleared: run.isCleared,
      seconds: run.seconds,
      deaths: run.deaths,
      leftOver: run.leftOver,
      isChecked: run.isChecked,
      at: run.at,
      before: sql<number>`${run.seed} - row_number() over (partition by ${run.place}, ${run.mode}, ${run.version}, ${run.teamId}, ${isLater} order by ${run.seed})`.as("before"),
    })
    .from(run)
    .where(where)
    .as("all_runs");
  const rows = await store
    .select({
      place: all.place,
      mode: all.mode,
      version: all.version,
      teamId: all.teamId,
      people: tested.people,
      runs: count(),
      cleared: sql<number>`count(*) filter (where ${all.isCleared})`.mapWith(Number),
      deaths: sql<number>`avg(${all.deaths})`.mapWith(Number),
      seconds: sql<number | null>`avg(${all.seconds}) filter (where ${all.isCleared})`.mapWith(Number),
      left: sql<number>`avg(${all.leftOver})`.mapWith(Number),
      checked: sql<number>`count(*) filter (where ${all.isChecked})`.mapWith(Number),
      at: max(all.at),
    })
    .from(all)
    .innerJoin(tested, eq(tested.id, all.teamId))
    .where(inArray(all.before, SERIES.map((first) => first - 1)))
    .groupBy(all.place, all.mode, all.version, all.teamId, tested.people);
  return rows.map(({ place, mode, version, teamId, people, checked, at, ...result }) => ({ place, mode: mode as Mode, version, teamId, people, result, checked, at: at! }));
}

const keyOf = ({ place, mode }: { place: string; mode: string }) => `${place} ${mode}`;
export const byPlace = (all: readonly Sum[]) => Map.groupBy(all, keyOf);

/** The one line of each team: in this version, or in the last one in which it was good enough to be shown. */
export function linesOf(all: readonly Sum[], version: string): Sum[] {
  const enough = all.filter((it) => it.result.runs >= LEAST_RUNS && (it.version === version || isChecked(it)));
  const newest = (a: Sum, b: Sum) => Number(b.version === version) - Number(a.version === version) || b.at.getTime() - a.at.getTime();
  return [...Map.groupBy(enough, (it) => it.teamId).values()].map((own) => own.sort(newest)[0]!).sort((a, b) => better(a.result, b.result) || newest(a, b));
}

/** Of the teams that everybody knows: server/known.ts */
export type KnownNames = ReadonlyMap<string, { key: string; name: string }>;

export interface About {
  members: Bar[];
  isHelped: boolean;
  shared: { id: string; name: string; by: string } | null;
}
export const barsOf = ({ members }: Pick<Team, "members">) => members.map(({ hero, profession, secondary, skills }): Bar => ({ hero, profession, secondary, skills }));
export async function aboutTeams(store: Store, ids: string[]): Promise<Map<string, About>> {
  if (ids.length === 0) return new Map();
  const teams = await store.select({ id: tested.id, content: tested.content, isHelped: tested.isHelped }).from(tested).where(inArray(tested.id, ids));
  // The first one who has shared it
  const names = await store
    .select({ teamId: shared.teamId, id: shared.id, name: shared.name, by: user.name })
    .from(shared)
    .innerJoin(user, eq(user.id, shared.userId))
    .where(and(inArray(shared.teamId, ids), isShown, eq(shared.kind, "team")))
    .orderBy(sql`${shared.createdAt} desc`);
  const named = new Map(names.map(({ teamId, ...it }) => [teamId, it]));
  return new Map(teams.map(({ id, content, isHelped }) => [id, { members: barsOf(content as Team), isHelped, shared: named.get(id) ?? null }]));
}

const placedOf = ({ teamId: id, result, checked, version: own }: Sum, version: string, about: ReadonlyMap<string, About>, names: KnownNames): Placed => {
  const { members, isHelped, shared } = about.get(id) ?? { members: [], isHelped: false, shared: null };
  const known = names.get(id)?.name ?? null;
  return { id, members, isHelped, name: known ?? shared?.name ?? null, by: known ? null : (shared?.by ?? null), shared: known ? null : (shared?.id ?? null), result, checked, isEarlier: own !== version };
};

/** Our own runs stay until visitors have simulated as many of the same team. */
function withOurs<T extends { id: string; result: Result }>(placed: readonly T[], ours: readonly Placed[]): (T | Placed)[] {
  const before = new Map(ours.map((it) => [it.id, it.result.runs]));
  const theirs = placed.filter((it) => it.result.runs >= (before.get(it.id) ?? 0));
  const replaced = new Set(theirs.map((it) => it.id));
  return [...theirs, ...ours.filter((it) => !replaced.has(it.id))].sort((a, b) => better(a.result, b.result));
}

/** The leaderboard of one place. `names` are those of the known teams, and `ours` is what we have played there ourselves. */
export async function boardOf(store: Store, version: string, place: Place, names: KnownNames, ours: readonly Placed[] = []): Promise<Board> {
  const lines = linesOf(await sums(store, and(eq(run.place, placeName(place)), eq(run.mode, place.mode))), version);
  const about = await aboutTeams(store, lines.map((it) => it.teamId));
  const all = lines.map((it) => placedOf(it, version, about, names));
  const placed = withOurs(all.filter(isChecked), ours);
  const isPlaced = new Set(placed.map((it) => it.id));
  return { placed, waiting: all.filter((it) => !isChecked(it) && !isPlaced.has(it.id)) };
}

/** All places that can be simulated, with the best team of each. */
export async function placesOf(store: Store, game: Game, version: string, names: KnownNames, oursAt: (place: Place) => readonly Placed[] = () => []): Promise<PlaceRow[]> {
  const all = byPlace(await sums(store));
  const found = game.facts.maps.flatMap(({ id, farm, name, modes }) =>
    MODES.filter((mode) => modes[mode] && (!farm || farm.mode === mode)).map((mode) => {
      const place: Place = { map: id, farm: farm ? name : null, mode };
      const own = all.get(keyOf({ place: placeName(place), mode })) ?? [];
      const lines = withOurs(linesOf(own, version).filter(isChecked).map((sum) => ({ id: sum.teamId, result: sum.result, sum })), oursAt(place));
      return { ...place, runs: own.reduce((sum, it) => sum + it.result.runs, 0), teams: lines.length, first: lines[0] };
    }),
  );
  const about = await aboutTeams(store, found.flatMap(({ first }) => (first && "sum" in first ? [first.id] : [])));
  return found.map(({ first, ...it }) => ({ ...it, best: !first ? null : "sum" in first ? placedOf(first.sum, version, about, names) : first }));
}

/** So many of the best teams go to the team finder, besides those that it knows already. */
const FOR_FINDER = 10;

/** What the team finder can use of one place. */
export async function foundIn(store: Store, version: string, place: Place, names: KnownNames): Promise<Found> {
  const { placed } = await boardOf(store, version, place, names);
  const now = placed.filter((it) => !it.isEarlier);
  const rows = await store.select({ teamId: run.teamId, seed: run.seed }).from(run).where(and(eq(run.place, placeName(place)), eq(run.mode, place.mode), eq(run.version, version)));
  const seeds = Map.groupBy(rows, (it) => it.teamId);
  /** The first seed of the second series that nobody has played yet. */
  const nextOf = (id: string) => {
    const has = new Set(seeds.get(id)?.map((it) => it.seed));
    let next: number = SERIES[1];
    while (has.has(next)) next++;
    return next;
  };
  const known = now.flatMap(({ id, result }) => (names.has(id) ? [{ key: names.get(id)!.key, result, next: nextOf(id) }] : []));
  const others = now.filter((it) => !names.has(it.id)).slice(0, FOR_FINDER);
  const teams = await Promise.all(others.map(async ({ id, name, by, result }) => ({ id, name, by, result, next: nextOf(id), team: await testedTeam(store, id) })));
  return { known, others: teams };
}

/** How such a team plays, for the build editor. Without a name. */
export async function testedTeam(store: Store, id: string): Promise<unknown> {
  const [row] = await store.select({ content: tested.content }).from(tested).where(eq(tested.id, id));
  return row?.content ?? null;
}

// The runs that the server plays again

export const atPlace = ({ place, mode, version, teamId }: Pick<Sum, "place" | "mode" | "version" | "teamId">) =>
  and(eq(run.place, place), eq(run.mode, mode), eq(run.version, version), eq(run.teamId, teamId));

export async function runsOf(store: Store, sum: Pick<Sum, "place" | "mode" | "version" | "teamId">) {
  return store.select().from(run).where(atPlace(sum)).orderBy(run.seed);
}
export type RunRow = Awaited<ReturnType<typeof runsOf>>[number];

export const isSame = (row: RunRow, { isCleared, seconds, deaths, left }: Outcome) =>
  row.isCleared === isCleared && row.seconds === seconds && row.deaths === deaths && row.leftOver === left;

/** The server has played this run. If it ended differently, somebody has invented it, and then nothing that they sent is of any use. */
export async function confirm(store: Store, row: RunRow, outcome: Outcome): Promise<boolean> {
  const { left, ...ended } = outcome;
  const is = isSame(row, outcome);
  await store.transaction(async (work) => {
    const own = and(atPlace({ ...row, mode: row.mode as Mode }), eq(run.seed, row.seed));
    await work.update(run).set({ ...ended, leftOver: left, isChecked: true, ...(is ? {} : { sender: null }) }).where(own);
    if (!is && row.sender !== null) await work.delete(run).where(and(eq(run.sender, row.sender), eq(run.isChecked, false)));
  });
  return is;
}

/** Runs that the server itself has played. */
export async function addOwn(store: Store, { place, mode, teamId }: Pick<Sum, "place" | "mode" | "teamId">, version: string, runs: Played[]): Promise<void> {
  const rows = runs.map(({ left, ...it }) => ({ ...it, leftOver: left, place, mode, version, teamId, sender: null, isChecked: true }));
  if (rows.length > 0) await store.insert(run).values(rows).onConflictDoNothing();
}

/** Runs of an earlier version that end the same in this one belong to it as well. */
export async function carryOver(store: Store, sum: Sum, version: string): Promise<void> {
  await store.transaction(async (work) => {
    await work.delete(run).where(atPlace({ ...sum, version }));
    await work.update(run).set({ version }).where(atPlace(sum));
  });
}

/** Deletes what nobody asks for any more. Of the `wanted` teams everything stays. */
export async function tidy(store: Store, version: string, wanted: ReadonlySet<string> = new Set(), now = Date.now()): Promise<void> {
  const everything = await sums(store);
  const gone: Sum[] = [];
  for (const own of byPlace(everything).values()) {
    const shown = new Set(linesOf(own, version));
    // Of earlier versions, only what is still shown
    gone.push(...own.filter((it) => it.version !== version && !shown.has(it)));
    gone.push(...own.filter((it) => it.version === version).sort((a, b) => better(a.result, b.result)).slice(MOST_TEAMS).filter((it) => !wanted.has(it.teamId)));
  }
  for (const it of gone) await store.delete(run).where(atPlace(it));
  const before = (time: number) => new Date(now - time);
  // Runs that do not follow on another one, and never got the missing one
  const nameOf = (it: Pick<Sum, "place" | "mode" | "version" | "teamId">) => [it.place, it.mode, it.version, it.teamId].join(" ");
  const counting = new Set(everything.map(nameOf));
  const old = await store.selectDistinct({ place: run.place, mode: run.mode, version: run.version, teamId: run.teamId }).from(run).where(lt(run.at, before(DAY)));
  for (const { mode, ...it } of old) {
    const one = { ...it, mode: mode as Mode };
    if (!counting.has(nameOf(one))) await store.delete(run).where(atPlace(one));
  }
  await store.delete(tested).where(and(lt(tested.createdAt, before(HOUR)), notExists(store.select({ one: sql`1` }).from(run).where(eq(run.teamId, tested.id)))));
  await store.delete(session).where(lt(session.expiresAt, new Date(now)));
  await store.delete(verification).where(lt(verification.expiresAt, new Date(now)));
  await store.delete(counted).where(lt(counted.day, before(400 * DAY).toISOString().slice(0, 10)));
}

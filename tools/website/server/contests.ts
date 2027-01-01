// Who takes part in a contest with which team, and who is the best: src/contest/contest.ts. Anybody can send whatever they like, so the server
// plays the runs again that matter.

import { and, eq, sql } from "drizzle-orm";
import { z } from "zod";
import type { Game } from "../src/build-editor/numbers.ts";
import type { Run } from "../src/build-editor/runs.ts";
import type { Team } from "../src/build-editor/team.ts";
import { isOpen, type Contest, type Entered, type Mine, type Ranked } from "../src/contest/contest.ts";
import type { Checkable } from "../src/contest/stored.ts";
import type { Outcome } from "../src/leaderboard/leaderboard.ts";
import { textOf } from "../src/site/same.ts";
import type { Who } from "./auth.ts";
import { versionOf, type Source } from "./frozen.ts";
import { teamIn } from "./leaderboard.ts";
import { lineOf, newId, withoutNull } from "./shared.ts";
import type { Store } from "./store/open.ts";
import { entry, user } from "./store/tables.ts";

const MOST_LETTERS = 60_000;
export const MOST_NAME = 40;
/** Of each entry that is not among the best, so many runs are played again. */
const SAMPLE = 2;

const small = z.number().int().min(0).max(10_000_000);
const object = z.unknown().refine((it) => typeof it === "object" && it !== null && JSON.stringify(it).length <= MOST_LETTERS, "This is too large for a team.");
export const entering = z.object({
  contest: z.string().max(60),
  version: z.string().max(40),
  team: object,
  party: object,
  runs: z.array(z.object({ seed: z.number().int().min(0).max(2 ** 31), isCleared: z.boolean(), seconds: small, deaths: small, left: small })).max(20),
});

/** The same for two teams of the same classes with the same skills. Whoever only gives the heroes other runes has no team of their own. */
export const skillsOfTeam = ({ members }: Pick<Team, "members">): string =>
  members.map(({ profession, skills }) => `${profession} ${skills.filter((it) => it !== 0).sort((a, b) => a - b).join(" ")}`).sort().join(", ");

type Row = typeof entry.$inferSelect;
const isSame = (a: Outcome, b: Outcome) => a.isCleared === b.isCleared && a.seconds === b.seconds && a.deaths === b.deaths && a.left === b.left;
const byRank = ({ better }: Contest) => (a: Row, b: Row) => better(a.runs, b.runs) || a.enteredAt.getTime() - b.enteredAt.getTime();

/** All that count, the best one first. */
async function counting(store: Store, contest: Contest): Promise<{ row: Row; by: string }[]> {
  const version = await versionOf(store, contest.frozen);
  if (version === null) return [];
  const rows = await store
    .select({ row: entry, by: user.name })
    .from(entry)
    .innerJoin(user, eq(user.id, entry.userId))
    .where(and(eq(entry.contest, contest.id), eq(entry.version, version), eq(entry.isRefused, false), sql`${user.banned} is not true`));
  const order = byRank(contest);
  return rows.sort((a, b) => order(a.row, b.row));
}

/** Takes the team with which somebody takes part, with the runs that their browser has played. The better one of two stays. Throws why it cannot be. */
export async function enter(store: Store, game: Game, contest: Contest, me: Who, data: z.infer<typeof entering>, now = Date.now()): Promise<Entered> {
  if (!isOpen(contest, now)) throw new Error("Nobody can enter a team any more.");
  const team = teamIn(game, contest, data.team);
  if (!team) throw new Error("The game would not allow this team here.");
  const why = contest.why(game, team);
  if (why) throw new Error(why);
  const name = lineOf(String((data.team as Partial<Team>).name ?? "")).slice(0, MOST_NAME).trim();
  if (!name) throw new Error("The team needs a name.");
  const party = game.partyFile(team);
  // A page that is open since before the last update of the website can tell the simulation something else
  if (textOf(JSON.parse(JSON.stringify(party))) !== textOf(data.party)) throw new Error("The website has changed since you have opened it. Load the page again.");
  const played = new Map(data.runs.map((it) => [it.seed, it]));
  const runs = contest.seeds.map((seed) => played.get(seed));
  if (played.size !== runs.length || runs.includes(undefined)) throw new Error("Not all runs were played.");
  const version = await versionOf(store, contest.frozen);
  if (version === null || version !== data.version) throw new Error("This was played with another simulation. Load the page again.");
  const skills = skillsOfTeam(team);
  const row = { name, team: withoutNull({ ...team, name }), party, skills, runs: runs.map((it): Checkable => ({ ...it!, isChecked: false })), version, isRefused: false, enteredAt: new Date(now) };
  return store.transaction(async (work) => {
    if (contest.isOneOfEach) {
      // Two who send the same at the same moment come one after the other
      await work.execute(sql`select pg_advisory_xact_lock(hashtext(${contest.id}))`);
      const others = await counting(work, contest);
      if (others.some((it) => it.row.skills === skills && it.row.userId !== me.id)) throw new Error("Somebody else takes part with the same skills already. Change at least one.");
    }
    const own = and(eq(entry.contest, contest.id), eq(entry.userId, me.id));
    const [before] = await work.select().from(entry).where(own);
    const isBetter = !before || before.isRefused || before.version !== version || contest.better(row.runs, before.runs) < 0;
    if (!isBetter) return "kept";
    await work
      .insert(entry)
      .values({ id: newId(), contest: contest.id, userId: me.id, ...row })
      .onConflictDoUpdate({ target: [entry.contest, entry.userId], set: { id: newId(), ...row } });
    return "entered";
  });
}

/** Takes it back, as long as others can still enter. */
export async function withdraw(store: Store, contest: Contest, me: string, now = Date.now()): Promise<void> {
  if (!isOpen(contest, now)) throw new Error("This is over, so your team stays in it.");
  await store.delete(entry).where(and(eq(entry.contest, contest.id), eq(entry.userId, me)));
}

const checkedIn = (runs: readonly Checkable[]) => runs.filter((it) => it.isChecked).length;
const played = (runs: readonly Checkable[]) => runs.map(({ isChecked: _, ...it }) => it);

/** All who take part, the best one first. */
export async function ranking(store: Store, contest: Contest, me: string | null): Promise<Ranked[]> {
  return (await counting(store, contest)).map(({ row, by }) => ({
    id: row.id,
    name: row.name,
    by,
    isMine: row.userId === me,
    classes: (row.team as Team).members.map((it) => it.profession),
    runs: played(row.runs),
    checked: checkedIn(row.runs),
    enteredAt: row.enteredAt.getTime(),
  }));
}

/** What somebody has entered, also if it does not count. */
export async function mineIn(store: Store, contest: Contest, me: string): Promise<Mine | null> {
  const [row] = await store.select().from(entry).where(and(eq(entry.contest, contest.id), eq(entry.userId, me)));
  return row ? { id: row.id, name: row.name, team: row.team, runs: played(row.runs), checked: checkedIn(row.runs), isRefused: row.isRefused } : null;
}

/** An admin does not like the name of a team. Without one, it is called by who has entered it. */
export async function forgetName(store: Store, id: string): Promise<void> {
  await store.update(entry).set({ name: "" }).where(eq(entry.id, id));
}

/** Plays one run of a team of a contest. */
export type PlayIn = (contest: Contest, party: object, seed: number) => Promise<Run>;

/** One run that the server should play again. */
export interface EntryCheck {
  contest: Contest;
  entry: Pick<Row, "id" | "party">;
  run: Checkable;
}

/** What is worth to be played again in a contest, the most important first. An entry that could not be played is in `failed`. */
export async function checksOf(store: Store, contest: Contest, failed: ReadonlySet<string> = new Set(), random: () => number = Math.random): Promise<EntryCheck[]> {
  const rows = (await counting(store, contest)).map(({ row }, rank) => ({ row, rank })).filter(({ row }) => !failed.has(row.id));
  const isWanted = ({ row, rank }: (typeof rows)[number]) => checkedIn(row.runs) < (rank < contest.checked ? row.runs.length : Math.min(SAMPLE, row.runs.length));
  // One of each first, so that whoever invents runs is found soon
  const isNew = ({ row }: (typeof rows)[number]) => checkedIn(row.runs) === 0;
  return rows
    .filter(isWanted)
    .sort((a, b) => Number(isNew(b)) - Number(isNew(a)) || a.rank - b.rank)
    .map(({ row }) => {
      const open = row.runs.filter((it) => !it.isChecked);
      return { contest, entry: { id: row.id, party: row.party }, run: open[Math.floor(random() * open.length)]! };
    });
}

/** Plays it. If it ends differently, somebody has invented it, and then the entry does not count any more. */
export async function checkEntry(store: Store, { contest, entry: { id, party }, run }: EntryCheck, play: PlayIn): Promise<"same" | "different"> {
  const { seed } = run;
  const is = isSame(run, contest.outcomeOf(await play(contest, party as object, seed)));
  await store.transaction(async (work) => {
    // Somebody can have entered another team meanwhile, which has another number
    const [now] = await work.select({ runs: entry.runs }).from(entry).where(eq(entry.id, id)).for("update");
    if (!now) return;
    await work
      .update(entry)
      .set(is ? { runs: now.runs.map((it) => (it.seed === seed ? { ...it, isChecked: true } : it)) } : { isRefused: true })
      .where(eq(entry.id, id));
  });
  return is ? "same" : "different";
}

/** A kind of contest, such as the weekly tournament: server/kinds.ts has all of them. */
export interface Kind {
  /** The ids of all of its contests begin with this and a slash. */
  name: string;
  /** `null` if there is none with this id. */
  find: (store: Store, id: string) => Promise<Contest | null>;
  /** Begins what is to begin at this moment. The server asks each minute. */
  begin: (store: Store, source: Source, game: Game, now: number) => Promise<void>;
  /** Those in which entries still have to be checked. */
  running: (store: Store, now: number) => Promise<Contest[]>;
  /** The names of the simulations that somebody can still play with. */
  frozen: (store: Store, now: number) => Promise<string[]>;
  /** Plays something besides the checks, such as a final. Says whether there was something to play. */
  goOn?: (store: Store, play: PlayIn, now: number) => Promise<boolean>;
}

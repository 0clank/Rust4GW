// The weekly tournament: which map it is played on, who is in the finals, and how those end. src/tournament has the rules.

import { randomInt } from "node:crypto";
import { and, desc, eq, inArray } from "drizzle-orm";
import type { Game } from "../src/build-editor/numbers.ts";
import type { Mode, Team } from "../src/build-editor/team.ts";
import { loadMeasured, loadMissions, loadOverview, type MeasuredTeam } from "../src/measured/measured.ts";
import { contestOf, firstPairs, frozenOf, idOfWeek, RUNS, scoreOf, winnerOf, type Champion, type Duel, type Finalist, type Finals, type Race, type Tournament, type TournamentPage, type Week, type WhichRace } from "../src/tournament/tournament.ts";
import { FINALISTS, isWeek, ROUNDS, timesOf, weekAfter, weekOf, type Round } from "../src/tournament/week.ts";
import type { Who } from "./auth.ts";
import { mineIn, ranking, type Kind, type PlayIn } from "./contests.ts";
import { freeze, playableVersion } from "./frozen.ts";
import type { Store } from "./store/open.ts";
import { duel, entry, tournament } from "./store/tables.ts";

const DAY = 24 * 60 * 60_000;
/** A tournament only begins if there is so much time left to enter. This matters once, when the website gets it in the middle of a week. */
const LEAST_TIME = 2 * DAY;
/** The simulations of so many weeks are kept, so that one can still watch their finals. */
const KEPT_WEEKS = 4;
/** Nobody knows the chances before the tournament begins, and those of the finals before they are played. A link to a film has room for nine digits. */
const HIGHEST = 1_000_000_000;
/** So many people go to each of its maps, so that nobody needs a smaller team. */
const PEOPLE = 8;
/** What takes longer, in seconds, is not played. */
const LONGEST = 30 * 60;
/** Our best team does it nearly always. */
const LEAST_RATE = 0.8;
/** After so many errors, the one who was better before the finals wins. */
const MOST_ERRORS = 3;

const rowOf = ({ week, map, mode, seeds }: typeof tournament.$inferSelect): Week => ({ week, map, mode: mode as Mode, seeds });
const read = async (store: Store, week: string) => (await store.select().from(tournament).where(eq(tournament.week, week)))[0];

/** The maps and missions that are good for a tournament, in hard mode. */
export async function mapsFor(game: Game): Promise<number[]> {
  const overview = await loadOverview();
  const isGood = ({ cleared, runs, seconds }: MeasuredTeam) => cleared / runs >= LEAST_RATE && seconds !== null && seconds <= LONGEST;
  const slugs = Object.entries(overview?.maps ?? {}).filter(([, it]) => it.party === PEOPLE && !it.isPart && isGood(it.best));
  const maps = await Promise.all(slugs.map(async ([slug]) => (await loadMeasured(slug))?.map));
  const missions = (await loadMissions()).filter((it) => it.party === PEOPLE && it.mode === "hard" && it.teams[0] && isGood(it.teams[0])).map((it) => it.map);
  const known = new Set(game.facts.maps.filter((it) => !it.farm && !it.onlyPart && it.modes.hard).map((it) => it.id));
  return [...new Set([...maps, ...missions])].filter((it): it is number => it !== undefined && known.has(it)).sort((a, b) => a - b);
}

const seedsFor = (count: number, random: (below: number) => number) => {
  const seeds = new Set<number>();
  while (seeds.size < count) seeds.add(random(HIGHEST));
  return [...seeds];
};

/** None of the last ones, as long as there are others. */
async function nextMap(store: Store, game: Game, random: (below: number) => number): Promise<number> {
  const maps = await mapsFor(game);
  if (maps.length === 0) throw new Error("There is no map for a tournament.");
  const last = await store.select({ map: tournament.map }).from(tournament).orderBy(desc(tournament.week)).limit(Math.floor(maps.length / 2));
  const fresh = maps.filter((it) => !last.some(({ map }) => map === it));
  return fresh[random(fresh.length)]!;
}

/** Those whose finals are not over. */
async function open(store: Store): Promise<Week[]> {
  return (await store.select().from(tournament).where(eq(tournament.isOver, false)).orderBy(tournament.week)).map(rowOf);
}

const duelsOf = (store: Store, week: string) => store.select().from(duel).where(eq(duel.week, week)).orderBy(desc(duel.round), duel.number);
type DuelRow = Awaited<ReturnType<typeof duelsOf>>[number];
const at = ({ week, round, number }: DuelRow) => and(eq(duel.week, week), eq(duel.round, round), eq(duel.number, number));
const isFreePass = ({ one, other }: Pick<DuelRow, "one" | "other">) => one === null || other === null;
/** Nobody has to play against nobody. */
const winnerOfPass = ({ one, other }: Pick<DuelRow, "one" | "other">) => (one === null && other !== null ? 2 : 1);

const errors = new Map<string, number>();

/** Draws who plays against whom, once all runs of the best teams were played again. */
async function draw(store: Store, week: Week, now: number): Promise<void> {
  const teams = await ranking(store, contestOf(week), null);
  const best = teams.slice(0, FINALISTS);
  const isChecked = best.every((it) => it.checked === it.runs.length);
  // If the server cannot play one of them, the others do not wait forever
  if (!isChecked && now < timesOf(week.week).shown[8]) return;
  const there = isChecked ? best : teams.filter((it) => it.checked > 0).slice(0, FINALISTS);
  const first = firstPairs(there.length);
  if (!first) return void (await store.update(tournament).set({ isOver: true }).where(eq(tournament.week, week.week)));
  await pair(store, week.week, first.round, first.pairs.map((it) => it.map((rank) => (rank === null ? null : there[rank]!.id)) as [string | null, string | null]));
}

async function pair(store: Store, week: string, round: Round, pairs: [string | null, string | null][]): Promise<void> {
  const rows = pairs.map(([one, other], number) => ({ week, round, number, one, other, games: [], winner: isFreePass({ one, other }) ? winnerOfPass({ one, other }) : null }));
  await store.insert(duel).values(rows).onConflictDoNothing();
}

/** One game of a duel: both teams with the same new chance. */
async function playGame(store: Store, week: Week, it: DuelRow, play: PlayIn, random: (below: number) => number): Promise<void> {
  const decide = (winner: 1 | 2, games = it.games) => store.update(duel).set({ winner, games }).where(at(it));
  const rows = await store.select({ id: entry.id, party: entry.party }).from(entry).where(inArray(entry.id, [it.one, it.other].filter((id) => id !== null)));
  const partyOf = (id: string | null) => rows.find((row) => row.id === id)?.party as object | undefined;
  const [one, other] = [partyOf(it.one), partyOf(it.other)];
  if (!one || !other) return void (await decide(winnerOfPass(it)));
  const contest = contestOf(week);
  const seed = random(HIGHEST);
  const name = `${it.week} ${it.round} ${it.number}`;
  try {
    const game = { seed, one: contest.outcomeOf(await play(contest, one, seed)), other: contest.outcomeOf(await play(contest, other, seed)) };
    const games = [...it.games, game];
    await store.update(duel).set({ games, winner: winnerOf(games) }).where(at(it));
  } catch (error) {
    console.error(`A game of ${name} cannot be played:`, error);
    errors.set(name, (errors.get(name) ?? 0) + 1);
    if (errors.get(name)! >= MOST_ERRORS) await decide(1);
  }
}

/** The winners of a round play against each other. The one who was better before the finals is always the first. */
async function nextRound(store: Store, week: Week, all: DuelRow[]): Promise<void> {
  const last = all.filter((it) => it.round === all.at(-1)!.round);
  const round = last[0]!.round / 2;
  if (round < 2) return void (await store.update(tournament).set({ isOver: true }).where(eq(tournament.week, week.week)));
  const ranks = (await ranking(store, contestOf(week), null)).map((it) => it.id);
  const rankOf = (id: string | null) => (id === null || !ranks.includes(id) ? ranks.length : ranks.indexOf(id));
  const winners = last.map(({ one, other, winner }) => (winner === 1 ? one : other));
  const pairs = Array.from({ length: round / 2 }, (_, it) => [winners[2 * it]!, winners[2 * it + 1]!].sort((a, b) => rankOf(a) - rankOf(b)) as [string | null, string | null]);
  await pair(store, week.week, round as Round, pairs);
}

/** Plays one game of the finals. Says whether there was one to play. */
export async function playFinals(store: Store, play: PlayIn, now = Date.now(), random: (below: number) => number = randomInt): Promise<boolean> {
  for (const week of await open(store)) {
    if (now < timesOf(week.week).closes) continue;
    // Each step makes the next one possible, and only a game takes time
    for (let step = 0; step <= 2 * ROUNDS.length; step++) {
      const all = await duelsOf(store, week.week);
      const next = all.find((it) => it.winner === null);
      if (next) {
        await playGame(store, week, next, play, random);
        return true;
      }
      if (all.length > 0) await nextRound(store, week, all);
      else await draw(store, week, now);
    }
  }
  return false;
}

export const TOURNAMENTS: Kind = {
  name: "tournament",
  find: async (store, id) => {
    const row = await read(store, id.slice(idOfWeek("").length));
    return row ? contestOf(rowOf(row)) : null;
  },
  begin: async (store, source, game, now) => {
    const week = weekOf(now);
    const { closes } = timesOf(week);
    const before = await read(store, week);
    if (before) {
      // Nothing happens if its simulation is still there
      if (!before.isOver) await freeze(store, source, frozenOf(week), [before.map]);
    } else if (now < closes - LEAST_TIME) {
      const map = await nextMap(store, game, randomInt);
      await freeze(store, source, frozenOf(week), [map]);
      await store.insert(tournament).values({ week, map, mode: "hard", seeds: seedsFor(RUNS, randomInt) }).onConflictDoNothing();
    }
  },
  running: async (store) => (await open(store)).map(contestOf),
  frozen: async (_, now) => Array.from({ length: KEPT_WEEKS }, (_, ago) => frozenOf(weekAfter(weekOf(now), -ago))),
  goOn: playFinals,
};

// What the pages show

/** When the finals have a smaller first round, nothing is shown before that. */
const isShown = (week: string, round: number, now: number) => now >= timesOf(week).shown[round as Round];

async function finalists(store: Store, week: Week, all: readonly DuelRow[]): Promise<Map<string, Finalist>> {
  if (all.length === 0) return new Map();
  const teams = await ranking(store, contestOf(week), null);
  return new Map(teams.map(({ id, name, by, classes }, rank) => [id, { id, name, by, classes, rank: rank + 1 }]));
}

/** The duels that everybody may know of. Who plays in a round is known once the one before is shown. */
function shownDuels(week: string, all: readonly DuelRow[], who: ReadonlyMap<string, Finalist>, now: number): Duel[] {
  const first = all[0]?.round;
  const nobody = (id: string | null) => (id === null ? null : (who.get(id) ?? null));
  return all
    .filter(({ round }) => round === first || isShown(week, round * 2, now))
    .map(({ round, number, one, other, games, winner }): Duel => {
      const isOver = isShown(week, round, now) && winner !== null;
      return { round: round as Round, number, one: nobody(one), other: nobody(other), games: isOver ? games : [], winner: isOver ? (winner as 1 | 2) : null, isLate: isShown(week, round, now) && winner === null };
    });
}

/** The ones who have won, without the week that still goes on until its final is shown. */
export async function championsOf(store: Store, now = Date.now()): Promise<Champion[]> {
  const rows = (await store.select().from(tournament).where(eq(tournament.isOver, true)).orderBy(desc(tournament.week))).filter((it) => isShown(it.week, 2, now));
  return Promise.all(
    rows.map(async (row) => {
      const last = (await duelsOf(store, row.week)).find((it) => it.round === 2);
      const who = last && (await finalists(store, rowOf(row), [last])).get((last.winner === 1 ? last.one : last.other) ?? "");
      return { week: row.week, map: row.map, mode: row.mode as Mode, name: who?.name ?? null, by: who?.by ?? null };
    }),
  );
}

export async function pageOf(store: Store, week: string, me: Who | null, now = Date.now()): Promise<TournamentPage> {
  const [row, champions] = await Promise.all([isWeek(week) ? read(store, week) : undefined, championsOf(store, now)]);
  if (!row) return { shown: null, champions };
  const own = rowOf(row);
  const contest = contestOf(own);
  const [teams, all, mine, version] = await Promise.all([
    ranking(store, contest, me?.id ?? null),
    duelsOf(store, week),
    me ? mineIn(store, contest, me.id) : null,
    playableVersion(store, contest.frozen, own.map),
  ]);
  const shown: Tournament = { ...own, isPlayable: version !== null, teams, duels: shownDuels(week, all, await finalists(store, own, all), now), mine };
  return { shown, champions };
}

/** `null` if it was not played, or if it is not to be seen yet. */
export async function raceOf(store: Store, { week, round, duel: number, game }: WhichRace, now = Date.now()): Promise<Race | null> {
  const row = isWeek(week) ? await read(store, week) : undefined;
  const all = row ? await duelsOf(store, week) : [];
  const it = all.find((it) => it.round === round && it.number === number);
  const played = it?.games[game];
  if (!row || !it || !played || it.winner === null || !isShown(week, round, now)) return null;
  const who = await finalists(store, rowOf(row), all);
  const rows = await store.select({ id: entry.id, team: entry.team, party: entry.party }).from(entry).where(inArray(entry.id, [it.one, it.other].filter((id) => id !== null)));
  const sideOf = (id: string | null) => {
    const own = rows.find((row) => row.id === id);
    const known = who.get(id ?? "");
    return own && known ? { team: { ...(own.team as Team), name: known.name || `Team of ${known.by}` }, party: own.party as object, by: known.by } : null;
  };
  const [one, other] = [sideOf(it.one), sideOf(it.other)];
  const { id, map, farm, mode, seeds, bot, options, frozen } = contestOf(rowOf(row));
  if (!one || !other) return null;
  return { setting: { id, map, farm, mode, seeds, bot, options, frozen }, seed: played.seed, before: scoreOf(it.games.slice(0, game)), isLast: game === it.games.length - 1, one, other };
}

/** The newest finals of which one can watch something, for the front page of the cinema. */
export async function lastFinals(store: Store, now = Date.now()): Promise<Finals | null> {
  for (const row of await store.select().from(tournament).orderBy(desc(tournament.week)).limit(2)) {
    const week = rowOf(row);
    const all = await duelsOf(store, week.week);
    const duels = shownDuels(week.week, all, await finalists(store, week, all), now).filter((it) => it.games.length > 0 && it.one && it.other);
    if (duels.length > 0 && (await playableVersion(store, frozenOf(week.week), week.map)) !== null) return { ...week, duels };
  }
  return null;
}

/** What a team of the finals is made of. Until then nobody else knows it. */
export async function teamOfFinalist(store: Store, week: string, id: string): Promise<unknown> {
  const all = isWeek(week) ? await duelsOf(store, week) : [];
  if (!all.some((it) => it.one === id || it.other === id)) return null;
  const [row] = await store.select({ team: entry.team }).from(entry).where(eq(entry.id, id));
  return row?.team ?? null;
}

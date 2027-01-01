import { eq } from "drizzle-orm";
import { beforeAll, beforeEach, expect, test } from "vitest";
import type { Packed } from "../server/browser";
import { enter, entering, type PlayIn } from "../server/contests";
import { frozenFileOf, type Source } from "../server/frozen";
import { beginContests, contestWith, playForContests } from "../server/kinds";
import { openOwn, type Store } from "../server/store/open";
import { duel, entry, frozen, frozenFile, tournament, user } from "../server/store/tables";
import { lastFinals, mapsFor, pageOf, raceOf, teamOfFinalist, TOURNAMENTS } from "../server/tournament";
import type { Team } from "../src/build-editor/team";
import type { Outcome } from "../src/leaderboard/leaderboard";
import { mostOn } from "../src/measured/known";
import { contestOf, firstPairs, linkToRace, readRaceLink, scoreOf, timeOf, winnerOf } from "../src/tournament/tournament";
import { isWeek, timesOf, weekAfter, weekOf } from "../src/tournament/week";
import { food, game, member, player, run, team } from "./facts";

let store: Store;
beforeAll(async () => void (store = await openOwn()));
beforeEach(async () => {
  await store.delete(tournament);
  await store.delete(user);
  await store.delete(frozen);
  await store.delete(frozenFile);
});

const WEEK = "2027-01-04";
const at = (time: string) => Date.parse(`2027-01-${time}:00Z`);
const MONDAY = at("04T16:00");
const SATURDAY = at("09T16:00");
const simulation = (version = "v1"): Source => ({ version: async () => version, file: async (name): Promise<Packed> => ({ kind: "text/plain", tag: `"${name}"`, bytes: Buffer.from(`${name} ${version}`) }) });
/** Without the puzzles, which keep simulations of their own. */
const begin = (now: number, version?: string) => beginContests(store, simulation(version), game, now, [TOURNAMENTS]);
const won = (seconds: number, deaths = 0): Outcome => ({ isCleared: true, seconds, deaths, left: 0 });

/** So many skills of a ritualist, so that each team has one of its own. The first one is the name of how fast it is. */
const SKILLS = game.facts.skills.filter((it) => it.profession === "ritualist" && !it.elite).map((it) => it.id);
const teamOf = (number: number): Team => team([player("ritualist", { skills: [SKILLS[number]!, 0, 0, 0, 0, 0, 0, 0] })], { name: `Team ${number}` });
const numberOf = (party: object) => SKILLS.indexOf((party as { members: { skills: number[] }[] }).members[0]!.skills[0]!);
/** In the simulation of these tests, each team always needs the same time, and team 1 is the fastest. */
const secondsOf = (number: number) => 600 + 10 * number;
const play: PlayIn = async (_, party, seed) => run({ seed, seconds: secondsOf(numberOf(party)), members: [member()] });

async function join(number: number, { seconds = secondsOf(number), now = MONDAY + 60_000, own = teamOf(number) }: { seconds?: number; now?: number; own?: Team } = {}) {
  const name = `player-${number}`;
  await store.insert(user).values({ id: name, name, email: `${name}@mail.example` }).onConflictDoNothing();
  const contest = (await contestWith(store, `tournament/${WEEK}`))!;
  const data = { contest: contest.id, version: "v1", team: own, party: JSON.parse(JSON.stringify(game.partyFile(own))) as object, runs: contest.seeds.map((seed) => ({ seed, ...won(seconds) })) };
  return enter(store, game, contest, { id: name, name, email: null, isAdmin: false }, entering.parse(data), now);
}
/** The server plays until there is nothing left to play. */
async function playAll(now: number, how = play) {
  const all = [];
  const failed = new Set<string>();
  for (let done = await playForContests(store, how, failed, now); done !== null; done = await playForContests(store, how, failed, now)) all.push(done);
  return all;
}
const shown = async (now: number) => (await pageOf(store, WEEK, null, now)).shown!;
const pairs = async (now: number) => (await shown(now)).duels.map((it) => [it.round, it.one?.name ?? null, it.other?.name ?? null, it.winner]);

test("a week goes from Monday to Monday at 16:00 UTC, when a day of the game begins", () => {
  expect(weekOf(MONDAY - 1)).toBe("2026-12-28");
  expect(weekOf(MONDAY)).toBe(WEEK);
  expect(weekOf(at("11T15:59"))).toBe(WEEK);
  expect(weekAfter(WEEK, -1)).toBe("2026-12-28");
  expect(timesOf(WEEK)).toEqual({ opens: MONDAY, closes: SATURDAY, shown: { 8: at("09T20:00"), 4: at("10T16:00"), 2: at("10T19:00") }, ends: at("11T16:00") });
  expect([isWeek(WEEK), isWeek("2027-01-05"), isWeek("2027-13-01"), isWeek("next")]).toEqual([true, false, false, false]);
});

test("the two best can only meet in the final, and the best ones have a free pass", () => {
  expect(firstPairs(0)).toBeNull();
  expect(firstPairs(1)).toEqual({ round: 2, pairs: [[0, null]] });
  expect(firstPairs(3)).toEqual({ round: 4, pairs: [[0, null], [1, 2]] });
  expect(firstPairs(5)).toEqual({ round: 8, pairs: [[0, null], [3, 4], [1, null], [2, null]] });
  expect(firstPairs(20)).toEqual({ round: 8, pairs: [[0, 7], [3, 4], [1, 6], [2, 5]] });
});

test("a death is a minute, a lost run is far worse, and two won games win a duel", () => {
  expect(timeOf([won(600), won(700, 2)])).toBe(710);
  expect(timeOf([{ isCleared: false, seconds: 100, deaths: 8, left: 10 }])).toBe(100 + 480 + 1_800 + 300);
  const first = { one: won(600), other: won(601) };
  const second = { one: won(600, 1), other: won(601) };
  const draw = { one: won(600), other: won(540, 1) };
  expect([winnerOf([]), winnerOf([first]), winnerOf([first, second]), winnerOf([first, second, second]), winnerOf([first, first])]).toEqual([null, null, null, 2, 1]);
  expect(scoreOf([first, second, draw])).toEqual([1, 1]);
  // As good as each other: the one who was better before the finals
  expect([winnerOf([first, second, draw]), winnerOf([draw, draw, draw]), winnerOf([draw, draw, second])]).toEqual([1, 1, 2]);
});

test("there are enough maps for eight people, and each can be simulated", async () => {
  const maps = await mapsFor(game);
  expect(maps.length).toBeGreaterThan(15);
  for (const id of maps) expect(mostOn(game.facts.maps.find((it) => it.id === id && !it.farm)!)).toBe(8);
});

test("each week has one tournament on a map that was not there for long", async () => {
  await begin(MONDAY);
  const [first] = await store.select().from(tournament);
  expect(first).toMatchObject({ week: WEEK, mode: "hard", isOver: false });
  expect(new Set(first!.seeds).size).toBe(10);
  await begin(MONDAY + 60_000, "v2");
  expect(await store.select().from(tournament)).toEqual([first]);
  expect((await frozenFileOf(store, `tournament-${WEEK}`, "world.db"))!.version).toBe("v1");
  const maps = [first!.map];
  for (let week = 1; week < 8; week++) {
    await begin(timesOf(weekAfter(WEEK, week)).opens, "v2");
    maps.push((await store.select().from(tournament).where(eq(tournament.week, weekAfter(WEEK, week))))[0]!.map);
  }
  expect(new Set(maps).size).toBe(8);
  // Nobody can watch the finals of the first one any more, but those of the last weeks
  expect(await frozenFileOf(store, `tournament-${WEEK}`, "world.db")).toBeNull();
  expect(await frozenFileOf(store, `tournament-${weekAfter(WEEK, 4)}`, "world.db")).not.toBeNull();
});

test("none begins if there is hardly time left to enter", async () => {
  await begin(SATURDAY - 47 * 60 * 60_000);
  expect(await store.select().from(tournament)).toEqual([]);
  expect((await pageOf(store, WEEK, null)).shown).toBeNull();
});

test("consumables are not allowed", async () => {
  await begin(MONDAY);
  await expect(join(1, { own: { ...teamOf(1), consumables: [food("Essence of Celerity")] } })).rejects.toThrow(/uses consumables/);
  await expect(join(1, { own: { ...teamOf(1), stones: [game.facts.stones[0]!] } })).rejects.toThrow(/uses consumables/);
  expect(await join(1)).toBe("entered");
});

test("the best eight play the finals, and each round is shown when its time has come", async () => {
  await begin(MONDAY);
  for (const number of [9, 3, 1, 4, 8, 2, 7, 6, 5]) await join(number);
  // While others can still enter, the server only checks
  expect(new Set(await playAll(SATURDAY - 1))).toEqual(new Set(["same"]));
  expect((await shown(SATURDAY - 1)).teams.map((it) => [it.name, it.checked])).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9].map((it) => [`Team ${it}`, it === 9 ? 2 : 10]));
  await expect(join(10, { now: SATURDAY })).rejects.toThrow(/any more/);
  // Seven duels with two games each
  expect(await playAll(SATURDAY)).toEqual(Array(14).fill("played"));
  const first = [[8, "Team 1", "Team 8"], [8, "Team 4", "Team 5"], [8, "Team 2", "Team 7"], [8, "Team 3", "Team 6"]];
  const open = (all: unknown[][]) => all.map((it) => [...it, null]);
  const over = (all: unknown[][]) => all.map((it) => [...it, 1]);
  const semi = [[4, "Team 1", "Team 4"], [4, "Team 2", "Team 3"]];
  expect(await pairs(SATURDAY + 1)).toEqual(open(first));
  expect(await pairs(at("09T20:00"))).toEqual([...over(first), ...open(semi)]);
  expect(await pairs(at("10T16:00"))).toEqual([...over(first), ...over(semi), [2, "Team 1", "Team 2", null]]);
  expect((await pageOf(store, WEEK, null, at("10T18:59"))).champions).toEqual([]);
  // Nobody can find out before that how the final ends, and the cinema only offers what is shown
  expect(await lastFinals(store, SATURDAY + 1)).toBeNull();
  expect((await lastFinals(store, at("10T18:59")))!.duels.map((it) => it.round)).toEqual([8, 8, 8, 8, 4, 4]);
  expect((await lastFinals(store, at("10T19:00")))!.duels.at(-1)).toMatchObject({ round: 2, one: { name: "Team 1" } });
  const final = { week: WEEK, round: 2, duel: 0, game: 0 } as const;
  expect((await shown(at("10T18:59"))).duels.at(-1)!.games).toEqual([]);
  expect(await raceOf(store, final, at("10T18:59"))).toBeNull();
  const { shown: page, champions } = await pageOf(store, WEEK, null, at("10T19:00"));
  expect(champions).toMatchObject([{ week: WEEK, name: "Team 1", by: "player-1" }]);
  expect(page!.duels.at(-1)).toMatchObject({ winner: 1, one: { rank: 1 }, other: { rank: 2 }, games: [{ one: won(610), other: won(620) }, {}] });
  const race = (await raceOf(store, final, at("10T19:00")))!;
  expect(race).toMatchObject({ seed: page!.duels.at(-1)!.games[0]!.seed, setting: { frozen: `tournament-${WEEK}`, mode: "hard" }, one: { team: { name: "Team 1" }, by: "player-1" }, other: { team: { name: "Team 2" } } });
  expect([numberOf(race.one.party), numberOf(race.other.party)]).toEqual([1, 2]);
  expect([race.before, race.isLast]).toEqual([[0, 0], false]);
  expect(await raceOf(store, { ...final, game: 1 }, at("10T19:00"))).toMatchObject({ before: [1, 0], isLast: true });
  expect(await raceOf(store, { ...final, game: 2 }, at("10T19:00"))).toBeNull();
  // Only the finalists have to show what they have played
  const ids = new Map(page!.teams.map((it) => [it.name, it.id]));
  expect(await teamOfFinalist(store, WEEK, ids.get("Team 8")!)).toMatchObject({ name: "Team 8" });
  expect(await teamOfFinalist(store, WEEK, ids.get("Team 9")!)).toBeNull();
  expect(await playAll(at("10T20:00"))).toEqual([]);
});

test("whoever is out because of an invented run is not in the finals", async () => {
  await begin(MONDAY);
  for (const number of [1, 2, 3]) await join(number);
  await join(4, { seconds: 100 });
  await playAll(SATURDAY);
  expect((await pairs(at("10T19:00"))).map(([round, one, other]) => [round, one, other])).toEqual([[4, "Team 1", null], [4, "Team 2", "Team 3"], [2, "Team 1", "Team 2"]]);
});

test("a tournament ends with one team, or with none", async () => {
  await begin(MONDAY);
  await join(1);
  expect((await playAll(SATURDAY)).filter((it) => it === "played")).toEqual([]);
  expect((await pageOf(store, WEEK, null, at("10T19:00"))).champions).toMatchObject([{ name: "Team 1" }]);
  await store.delete(duel);
  await store.delete(entry);
  await store.update(tournament).set({ isOver: false });
  expect(await playAll(SATURDAY)).toEqual([]);
  expect((await pageOf(store, WEEK, null, at("10T19:00"))).champions).toMatchObject([{ name: null, by: null }]);
});

test("who deletes the account during the finals gives the duel to the other one", async () => {
  await begin(MONDAY);
  for (const number of [1, 2]) await join(number);
  await playAll(SATURDAY - 1);
  expect(await playForContests(store, play, new Set(), SATURDAY)).toBe("played");
  await store.delete(user).where(eq(user.id, "player-1"));
  await playAll(SATURDAY);
  expect((await shown(at("10T19:00"))).duels).toMatchObject([{ round: 2, one: null, other: { name: "Team 2" }, winner: 2 }]);
  expect((await pageOf(store, WEEK, null, at("10T19:00"))).champions).toMatchObject([{ name: "Team 2" }]);
});

test("a server that cannot play a team does not hold up the finals forever", async () => {
  await begin(MONDAY);
  for (const number of [1, 2, 3]) await join(number);
  const broken: PlayIn = async (contest, party, seed) => (numberOf(party) === 2 ? Promise.reject(new Error("no memory")) : play(contest, party, seed));
  await playAll(at("09T19:59"), broken);
  expect(await pairs(at("09T19:59"))).toEqual([]);
  await playAll(at("09T20:00"), broken);
  expect(await pairs(at("10T19:00"))).toEqual([[2, "Team 1", "Team 3", 1]]);
});

test("the rules are the same for the page and for the server", () => {
  const contest = contestOf({ week: WEEK, map: 239, mode: "hard", seeds: [1, 2] });
  expect(contest).toMatchObject({ id: `tournament/${WEEK}`, opensAt: MONDAY, closesAt: SATURDAY, checked: 8, isOneOfEach: true });
  expect(contest.better([won(600)], [won(560, 1)])).toBeLessThan(0);
});

test("a link to a game of the finals can be read again, and nothing else", () => {
  const which = { week: WEEK, round: 4, duel: 1, game: 2 } as const;
  const link = linkToRace(which);
  expect(link).toMatch(/^\/cinema#/);
  expect(readRaceLink(link.slice(link.indexOf("#")))).toEqual(which);
  for (const other of ["", "#team=abc&chance=1", "#tournament=2027-01-05&round=2&duel=0&game=0", "#tournament=2027-01-04&round=3&duel=0&game=0", "#tournament=2027-01-04&round=2"]) expect(readRaceLink(other)).toBeNull();
});

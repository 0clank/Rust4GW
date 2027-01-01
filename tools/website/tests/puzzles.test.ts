import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { preparedFiles } from "../server/prepared";
import { enter, entering } from "../server/contests";
import type { Source } from "../server/frozen";
import { PUZZLE_FIGHTS, puzzlePage, puzzlesPage } from "../server/puzzles";
import { openOwn, type Store } from "../server/store/open";
import { user } from "../server/store/tables";
import { warningsOf } from "../src/build-editor/rules";
import type { Run } from "../src/build-editor/runs";
import { newTeam, readTeam } from "../src/build-editor/team";
import { wrongWith } from "../src/contest/rules";
import { whyLost } from "../src/puzzles/lost";
import { keepBest, ownBests } from "../src/puzzles/own";
import { beatenAfter, packed, PUZZLES, puzzleAt, type Puzzle } from "../src/puzzles/puzzles";
import { byScore, contestOf, contestWithId, isSolved, monthBefore, monthOf, outcomeOf, puzzlesIn, scoreOf, timesOf } from "../src/puzzles/season";
import { solvedIn } from "../src/puzzles/solved";
import { exactly } from "../src/puzzles/words";
import { FIGHTS, fightOf, fightsFile } from "../scripts/puzzles/fights";
import type { Files } from "../src/site/data";
import { game, hero, player, skill, team } from "./facts";

let store: Store;
let files: Pick<Files, "maps" | "foes">;
beforeAll(async () => {
  store = await openOwn();
  for (const name of ["ann", "bob", "carl"]) await store.insert(user).values({ id: name, name, email: `${name}@mail.example` });
  const prepared = preparedFiles(resolve(import.meta.dirname, "../../.."));
  const read = async (name: string) => JSON.parse(gunzipSync((await prepared(`${name}.json`))!.bytes).toString()) as never;
  files = { maps: await read("maps"), foes: await read("foes") };
}, 120_000);

const solutions = JSON.parse(readFileSync(resolve(import.meta.dirname, "../scripts/puzzles/solutions.json"), "utf8")) as Record<string, unknown>;
const alone = puzzleAt("alone")!;

/** A run against Tahkayun Tsi, who died after so many milliseconds. */
const runWith = ({ died, wiped = [], deaths = 0, mission = null }: { died: number | null; wiped?: number[]; deaths?: number; mission?: Run["mission"] }) =>
  ({
    mission,
    kinds: [{ name: "Mantis Hunter" }, { name: "Tahkayun Tsi" }],
    foes: [{ kind: 0, died: 1_000 }, { kind: 1, died }],
    shrines: wiped.map((t) => [t, [0, 0]]),
    members: [{ deaths }],
    seconds: 600,
  }) as unknown as Run;

test("the time is the moment when the boss dies, whoever else is dead or alive", () => {
  expect(beatenAfter(alone, runWith({ died: 42_500 }))).toBe(42.5);
  expect(beatenAfter(alone, runWith({ died: null }))).toBeNull();
});

test("the party has one try", () => {
  expect(beatenAfter(alone, runWith({ died: 42_500, wiped: [20_000] }))).toBeNull();
  expect(beatenAfter(alone, runWith({ died: 42_500, wiped: [60_000] }))).toBe(42.5);
});

test("a mission is over when it is won, also if the boss of it never dies", () => {
  const mission = (won: number | null) => ({ won, reward: null, lost: won ? null : { at: 90, why: "the whole party died" }, goals: [], steps: [] });
  expect(beatenAfter(alone, runWith({ died: null, mission: mission(508) }))).toBe(508);
  expect(beatenAfter(alone, runWith({ died: 30_000, mission: mission(null) }))).toBeNull();
});

test("a lost run says when and by whom, and nothing of what came after it", () => {
  const death = (t: number, by: string, name: string | null) => ({ t, member: 0, by, skill: name === null ? 0 : skill(name).id, hits: [] });
  const lost = (more: object) => whyLost(game, { shrines: [], mission: null, seconds: 600, error: null, looks: { every: 1, at: [], health: [], energy: [] }, members: [{}, {}], fights: [], ...more } as unknown as Run);
  const fights = [
    { deaths: [death(8_000, "Tahkayun Tsi", "Nine Tail Strike"), death(9_000, "Mantis Hunter", null)] },
    { deaths: [death(10_000, "Tahkayun Tsi", "Nine Tail Strike"), death(90_000, "Mantis Hunter", null), death(91_000, "Mantis Hunter", null)] },
  ];
  expect(lost({ shrines: [[10_000, [0, 0]], [91_000, [0, 0]]], fights })).toEqual(["The whole party was dead after 0:10.", "Tahkayun Tsi killed 2 of 3 who died, mostly with Nine Tail Strike."]);
  expect(lost({ shrines: [[10_000, [0, 0]]], members: [{}], fights: [{ deaths: [death(10_000, "Mantis Hunter", null)] }] })).toEqual(["You were dead after 0:10.", "Mantis Hunter did it with plain attacks."]);
  expect(lost({ mission: { won: null, lost: { at: 75, why: "the whole party died" } } })).toEqual(["The mission was lost after 1:15, because the whole party died."]);
  expect(lost({})).toEqual(["The boss was still alive after 10:00."]);
});

test("who wins more runs is better, then who is faster, then who has fewer deaths", () => {
  const won = [10_000, 20_000, 30_000, 40_000, 50_000].map((died) => runWith({ died }));
  const score = scoreOf(won.map((it) => outcomeOf(alone, it)));
  expect(score).toEqual({ won: 5, seconds: 30, deaths: 0 });
  expect(isSolved(score)).toBe(true);
  const four = scoreOf([...won.slice(0, 4), runWith({ died: null, deaths: 1 })].map((it) => outcomeOf(alone, it)));
  expect(four).toEqual({ won: 4, seconds: 25, deaths: 0.2 });
  expect(isSolved(four)).toBe(false);
  expect(byScore(score, four)).toBeLessThan(0);
  expect(byScore(score, { won: 5, seconds: 30, deaths: 1 })).toBeLessThan(0);
  expect(byScore(score, { won: 5, seconds: 29, deaths: 4 })).toBeGreaterThan(0);
});

test("a team goes to the map of the puzzle without what nobody may bring", () => {
  const own = { ...newTeam(game.basics), farm: "Vaettirs", consumables: [game.facts.consumables[0]!.effect] };
  const ready = packed(alone, own);
  expect(ready).toMatchObject({ map: 236, farm: null, mode: "hard", consumables: [], stones: [] });
  expect(wrongWith(game, ready, alone.rules)).toEqual([]);
});

test("each puzzle has its own address", () => {
  expect(new Set(PUZZLES.map((it) => it.slug)).size).toBe(PUZZLES.length);
  for (const { slug } of PUZZLES) expect(slug).toMatch(/^[a-z]+(-[a-z]+)*$/);
});

const NOW = Date.parse("2027-01-15T12:00:00Z");
const knows = { file: async <K extends keyof Files>(name: K) => files[name as "maps"] as Files[K] };

test.each(PUZZLES.map((it) => [it.slug, it] as const))("%s has a boss that stands where the team goes, and a way from the outpost", async (slug, puzzle: Puzzle) => {
  const { shown } = (await puzzlePage(store, knows, slug, null, puzzle.since ? timesOf(puzzle.since).opens : NOW))!;
  expect(shown.boss.level).toBeGreaterThanOrEqual(20);
  expect(shown.boss.skills.length).toBeGreaterThan(0);
  const boss = files.foes.foes.find((it) => it.slug === shown.boss.slug)!;
  const places = boss.spots.filter(([map, hard]) => map === puzzle.map && hard === (puzzle.mode === "hard" ? 1 : 0));
  const far = Math.min(...places.map(([, , , x, y]) => Math.hypot(x - shown.at[0], y - shown.at[1])));
  expect(far).toBeLessThan(500);
  if (puzzle.way) expect(files.maps.maps.find((it) => it.id === puzzle.map)!.from?.map((it) => it.outpost)).toContain(puzzle.way.from);
});

test("a month begins and ends at midnight UTC, also at the end of a year", () => {
  expect([monthOf(Date.parse("2027-01-31T23:59:59Z")), monthOf(Date.parse("2027-02-01T00:00:00Z"))]).toEqual(["2027-01", "2027-02"]);
  expect(timesOf("2027-12")).toEqual({ opens: Date.parse("2027-12-01T00:00:00Z"), closes: Date.parse("2028-01-01T00:00:00Z") });
  expect([monthBefore("2027-01"), monthBefore("2027-12")]).toEqual(["2026-12", "2027-11"]);
});

test("only puzzles of a month have a contest", () => {
  const found = contestWithId("puzzle/2027-01/alone")!;
  expect(found).toMatchObject({ map: 236, mode: "hard", seeds: [1, 2, 3, 4, 5], opensAt: timesOf("2027-01").opens, closesAt: timesOf("2027-01").closes });
  for (const id of ["puzzle/2026-12/alone", "puzzle/2027-13/alone", "puzzle/2027-01/nobody", "puzzle/2027-01", "puzzle/2027-01/alone/2", "tournament/2027-01/alone", ""]) {
    expect(contestWithId(id)).toBeNull();
  }
  expect(contestOf({ ...alone, slug: "other" }, "2027-02").id).toBe("puzzle/2027-02/other");
});

test("a team that breaks a rule cannot take part, and hears why", () => {
  const contest = contestOf(alone, "2027-01");
  const [you, gwen] = [player("warrior"), hero("Gwen")];
  expect(contest.why(game, team([you]))).toBeNull();
  expect(contest.why(game, team([you, gwen]))).toBe("You have to go alone, and 1 hero is in the team");
  expect(contest.why(game, team([you], { stones: ["Legionnaire Summoning Crystal"] }))).toMatch(/consumables/);
});

const simulation: Source = { version: async () => "v1", file: async (name) => ({ kind: "text/plain", tag: name, bytes: Buffer.from(name) }) };
const begin = (now: number) => PUZZLE_FIGHTS.begin(store, simulation, game, now);
/** Each of the five runs ends like this. */
const enters = async (who: string, seconds: number[], now: number) => {
  const own = team([player("ranger", { skills: [skill("Melandru's Shot").id, 0, 0, 0, 0, 0, 0, 0] })], { name: `Team of ${who}`, map: alone.map, mode: "hard" });
  const runs = seconds.map((it, at) => ({ seed: at + 1, isCleared: it > 0, seconds: it, deaths: 0, left: it > 0 ? 0 : 1 }));
  const contest = contestOf(alone, monthOf(now));
  const data = entering.parse({ contest: contest.id, version: "v1", team: own, party: JSON.parse(JSON.stringify(game.partyFile(own))) as object, runs });
  return enter(store, game, contest, { id: who, name: who, email: null, isAdmin: false }, data, now);
};

test("who wins all runs is above somebody who is faster in fewer, and the next month begins anew", async () => {
  await begin(NOW);
  await enters("ann", [50, 50, 50, 50, 0], NOW);
  await enters("bob", [90, 90, 90, 90, 90], NOW);
  const page = (await puzzlePage(store, knows, "alone", "ann", NOW))!;
  expect(page.teams.map((it) => it.by)).toEqual(["bob", "ann"]);
  expect(page).toMatchObject({ month: "2027-01", isPlayable: true, mine: { name: "Team of ann", checked: 0 }, before: { month: "2026-12", teams: [] } });
  // Nobody hears what a team is made of
  expect(page.mine).not.toHaveProperty("team");
  const line = (await puzzlesPage(store, knows, "ann", NOW)).puzzles.find((it) => it.slug === "alone")!;
  expect(line).toMatchObject({ teams: 2, first: { by: "bob" }, mine: { rank: 2 } });

  const later = timesOf("2027-02").opens;
  await expect(enters("carl", [10, 10, 10, 10, 10], later)).rejects.toThrow(/another simulation/);
  expect((await puzzlePage(store, knows, "alone", null, later))!.isPlayable).toBe(false);
  await begin(later);
  const next = (await puzzlePage(store, knows, "alone", null, later))!;
  expect(next).toMatchObject({ isPlayable: true, teams: [], mine: null, before: { month: "2027-01" } });
  expect(next.before.teams.map((it) => it.by)).toEqual(["bob", "ann"]);
});

test("entries of the last minutes of a month are still checked, and its films can be watched for another month", async () => {
  const months = async (now: number) => new Set((await PUZZLE_FIGHTS.running(store, now)).map((it) => it.id.split("/")[1]));
  const { opens } = timesOf("2027-02");
  expect(await months(opens + 60_000)).toEqual(new Set(["2027-02", "2027-01"]));
  expect(await months(opens + 5 * 24 * 60 * 60_000)).toEqual(new Set(["2027-02"]));
  expect(await PUZZLE_FIGHTS.frozen(store, opens)).toEqual(["puzzles-2027-02", "puzzles-2027-01"]);
  expect((await PUZZLE_FIGHTS.running(store, NOW)).map((it) => it.map)).toEqual(puzzlesIn("2027-01").map((it) => it.map));
});

test.each(PUZZLES.map((it) => [it.slug, it] as const))("our team for %s keeps all rules, and has solved it", (slug, puzzle) => {
  const own = readTeam(game.basics, solutions[slug]);
  expect(own && wrongWith(game, own, puzzle.rules)).toEqual([]);
  expect(warningsOf(game, packed(puzzle, own!)).wrong).toEqual([]);
  expect(solvedIn(slug)?.seconds).toBeGreaterThan(0);
});

test("cargo test plays the puzzles as they are now, each with our team", () => {
  const all = PUZZLES.map((it) => fightOf(game, it, readTeam(game.basics, solutions[it.slug])!));
  // Otherwise: npm run puzzles
  expect(readFileSync(FIGHTS, "utf8")).toBe(fightsFile(all));
});

afterEach(() => vi.unstubAllGlobals());

test("the browser keeps only the best result of each puzzle, and only of this month", () => {
  const kept = new Map<string, string>([["puzzles.best", '{"alone":"broken"}']]);
  vi.stubGlobal("localStorage", { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => void kept.set(key, value) });
  expect(ownBests("2027-01")).toEqual({});
  const lost = { won: 3, seconds: 20, deaths: 1 };
  const solved = { won: 5, seconds: 40, deaths: 0 };
  expect([lost, solved, lost].map((it) => keepBest("2027-01", "alone", it))).toEqual([lost, solved, solved]);
  keepBest("2027-01", "no-elites", lost);
  expect(ownBests("2027-01")).toEqual({ alone: solved, "no-elites": lost });
  expect(ownBests("2027-02")).toEqual({});
  keepBest("2027-02", "alone", lost);
  expect(ownBests("2027-02")).toEqual({ alone: lost });
});

test("times are told to a tenth of a second", () => {
  expect([exactly(42.4), exactly(59.96), exactly(151.25), exactly(508)]).toEqual(["0:42.4", "1:00.0", "2:31.3", "8:28.0"]);
});

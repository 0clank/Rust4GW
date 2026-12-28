import { eq } from "drizzle-orm";
import { beforeAll, beforeEach, expect, test } from "vitest";
import { check, checksIn, type PlayAgain } from "../server/checks";
import { countVisit, writeCounts } from "../server/counting";
import { boardOf, collect, foundIn, idOfTeam, MOST_TEAMS, placesOf, senderOf, sent, teamIn, testedTeam, tidy } from "../server/leaderboard";
import { share } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { counted, run as runs, shared, tested, user } from "../server/store/tables";
import type { Team } from "../src/build-editor/team";
import type { Heard } from "../src/leaderboard/heard";
import type { Outcome, Place, Placed, Played } from "../src/leaderboard/leaderboard";
import { partsOf } from "../src/leaderboard/send";
import { skillsOf } from "../src/leaderboard/skills";
import { nameOfTeam } from "../src/leaderboard/words";
import { food, game, hero, member, player, run, skill, team } from "./facts";

let store: Store;
beforeAll(async () => void (store = await openOwn()));
beforeEach(async () => {
  await store.delete(tested);
  await store.delete(user);
  await store.delete(counted);
  await store.insert(user).values({ id: "ann", name: "Ann", email: "ann@mail.example" });
});

const WAJJUN: Place = { map: 239, farm: null, mode: "hard" };
/** A team of its own for each number. */
const plays = (number = 0, more: Partial<Team> = {}): Team =>
  team([player("ritualist", { skills: [skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0, 0], points: { "Channeling Magic": number % 12 }, headgear: number < 12 ? null : `of ${number}` })], more);
const good: Outcome = { isCleared: true, seconds: 1_500, deaths: 0, left: 0 };
const bad: Outcome = { isCleared: false, seconds: 900, deaths: 8, left: 40 };
const series = (count: number, outcome: Outcome = good, first = 1): Played[] => Array.from({ length: count }, (_, at) => ({ seed: first + at, ...outcome }));
const send = (own: Team, played: Played[], { sender = "bob", version = "v1", place = WAJJUN }: { sender?: string | null; version?: string; place?: Place } = {}) =>
  collect(store, game, version, sender, sent.parse({ version, ...place, teams: [{ team: own, runs: played }] }));
const board = (version = "v1", place = WAJJUN) => boardOf(store, version, place, new Map());
/** Plays all that is worth to be checked, as the server does. */
async function checkAll(play: PlayAgain, version = "v1") {
  const found = [];
  for (let [one] = await checksIn(store, version); one; [one] = await checksIn(store, version)) found.push(await check(store, game, version, one, play));
  return found;
}
/** A simulation in which each run ends like this. */
const ends =
  (of: (team: Team, seed: number) => Outcome): PlayAgain =>
  async (team, seed) => {
    const { isCleared, seconds, deaths, left } = of(team, seed);
    return run({ seed, seconds, left: isCleared ? 0 : left, error: isCleared ? null : "the party was wiped", members: [member({ deaths })] });
  };

test("runs of the same team belong together, whatever it is called", async () => {
  const mine = plays(1, { name: "Ann's team", notes: "Secret" });
  mine.members[0]!.name = "Ann Somebody";
  expect(await send(mine, series(3))).toBe(3);
  // Two visitors can play the same run, and it is still one
  expect(await send(plays(1), series(4), { sender: "carl" })).toBe(1);
  const all = await store.select().from(tested);
  expect(all).toHaveLength(1);
  expect(JSON.stringify(all)).not.toMatch(/Ann|Secret/);
  // The build editor can still read it
  expect(teamIn(game, WAJJUN, await testedTeam(store, all[0]!.id))!.members[0]!.skills).toEqual(plays(1).members[0]!.skills);
  expect(idOfTeam(plays(2))).not.toBe(idOfTeam(plays(1)));
});

test("only what the simulation of today can have played is kept", async () => {
  const old = sent.parse({ version: "v0", ...WAJJUN, teams: [{ team: plays(), runs: series(3) }] });
  expect(await collect(store, game, "v1", "bob", old)).toBe(0);
  expect(await send(plays(), series(3), { place: { ...WAJJUN, map: 1 } })).toBe(0);
  expect(await send(plays(), series(3), { place: { ...WAJJUN, farm: "Unicorns" } })).toBe(0);
  // Two elites on one bar, and nobody with a skill
  const [one, other] = game.facts.skills.filter((it) => it.elite && it.profession === "ritualist");
  expect(await send(team([player("ritualist", { skills: [one!.id, other!.id, 0, 0, 0, 0, 0, 0] })]), series(3))).toBe(0);
  expect(await send(team([player("ritualist")]), series(3))).toBe(0);
  expect(await send(plays(), series(3, good, 500_000))).toBe(0);
  expect(await store.select().from(tested)).toEqual([]);
  for (const seconds of [-1, 1.5, "1", Number.NaN]) expect(sent.safeParse({ version: "v1", ...WAJJUN, teams: [{ team: plays(), runs: [{ seed: 1, ...good, seconds }] }] }).success).toBe(false);
});

test("nobody can send only the lucky runs: a missing one ends the series", async () => {
  await send(plays(1), [...series(5), ...series(20, good, 7), ...series(2, bad, 1_001), ...series(9, good, 1_004)]);
  const [placed] = (await board()).waiting;
  expect(placed!.result).toEqual({ runs: 7, cleared: 5, deaths: expect.closeTo(16 / 7), seconds: 1_500, left: expect.closeTo(80 / 7) });
  // The missing one makes the others count
  await send(plays(1), series(1, bad, 6));
  expect((await board()).waiting[0]!.result.runs).toBe(28);
});

test("a team is on the leaderboard once the server has played some of its runs again", async () => {
  await send(plays(1), series(10));
  await send(plays(2), series(10, { ...good, deaths: 2 }));
  await send(plays(3), series(4));
  expect((await board()).placed).toEqual([]);
  expect((await board()).waiting.map((it) => it.id)).toEqual([idOfTeam(plays(1)), idOfTeam(plays(2))]);
  const asked: string[] = [];
  const results = await checkAll(ends((own, seed) => (asked.push(`${idOfTeam(own)} ${seed}`), { ...good, deaths: idOfTeam(own) === idOfTeam(plays(2)) ? 2 : 0 })));
  expect(new Set(results)).toEqual(new Set(["same"]));
  // Each run only once
  expect(new Set(asked).size).toBe(asked.length);
  const { placed, waiting } = await board();
  expect(waiting).toEqual([]);
  expect(placed.map((it) => [it.id, it.result.deaths, it.isEarlier])).toEqual([[idOfTeam(plays(1)), 0, false], [idOfTeam(plays(2)), 2, false]]);
  expect(placed.every((it) => it.checked >= 3)).toBe(true);
  const rows = await placesOf(store, game, "v1", new Map());
  expect(rows.find((it) => it.map === 239 && !it.farm && it.mode === "hard")).toMatchObject({ runs: 24, teams: 2, best: { id: idOfTeam(plays(1)) } });
  expect(rows.find((it) => it.map === 239 && !it.farm && it.mode === "normal")).toMatchObject({ runs: 0, teams: 0, best: null });
});

test("whoever invents runs loses all of theirs, and nobody else does", async () => {
  await send(plays(1), series(10), { sender: "liar" });
  await send(plays(2), series(10), { sender: "liar" });
  await send(plays(3), series(10, bad), { sender: "bob" });
  const results = await checkAll(ends(() => bad));
  expect(results.filter((it) => it === "different")).toHaveLength(1);
  const { placed } = await board();
  expect(placed.map((it) => [it.id, it.result.cleared])).toEqual([[idOfTeam(plays(3)), 0]]);
  expect((await store.select().from(runs).where(eq(runs.sender, "liar"))).length).toBe(0);
});

test("a run that cannot be played again proves nothing", async () => {
  await send(plays(1), series(10));
  const [one] = await checksIn(store, "v1");
  expect(await check(store, game, "v1", one!, () => Promise.reject(new Error("no memory")))).toBe("failed");
  expect((await board()).waiting).toHaveLength(1);
});

test("after a change of the simulation, results stay if the first runs still end the same", async () => {
  await send(plays(1), series(10));
  await send(plays(2), series(10));
  await checkAll(ends(() => good));
  expect((await board("v2")).placed.map((it) => it.isEarlier)).toEqual([true, true]);
  // The new version has made the second team worse
  const worse = ends((own) => (idOfTeam(own) === idOfTeam(plays(2)) ? bad : good));
  await checkAll(worse, "v2");
  const now = (await board("v2")).placed;
  expect(now.map((it) => [it.id, it.isEarlier, it.result.runs])).toEqual([[idOfTeam(plays(1)), false, 10], [idOfTeam(plays(2)), true, 10]]);
  // Until it has enough runs of its own there
  await send(plays(2), series(6, bad), { version: "v2" });
  await checkAll(worse, "v2");
  expect((await board("v2")).placed.find((it) => it.id === idOfTeam(plays(2)))).toMatchObject({ isEarlier: false, result: { runs: 6, cleared: 0 } });
});

test("the name on a leaderboard is that of a known team, or of the first one who shares it", async () => {
  await send(plays(1), series(5));
  await store.insert(user).values({ id: "bob", name: "Bob", email: "bob@mail.example" });
  const id = await share(store, game, "ann", { kind: "team", content: { ...plays(1), ...WAJJUN, name: "Spirits" }, note: "" });
  await share(store, game, "bob", { kind: "team", content: { ...plays(1), ...WAJJUN, name: "Copy" }, note: "" });
  expect((await board()).waiting[0]).toMatchObject({ name: "Spirits", by: "Ann", shared: id });
  await store.update(shared).set({ isHidden: true });
  expect((await board()).waiting[0]).toMatchObject({ name: null, by: null, shared: null });
  expect((await boardOf(store, "v1", WAJJUN, new Map([[idOfTeam(plays(1)), { key: "spiritway", name: "Spiritway" }]]))).waiting[0]).toMatchObject({ name: "Spiritway", by: null });
});

test("food is not hidden", async () => {
  await send(plays(1, { consumables: [food("Essence of Celerity")] }), series(5));
  expect((await board()).waiting[0]!.isHelped).toBe(true);
});

test("only the best teams of each place are kept", async () => {
  for (let number = 0; number < MOST_TEAMS + 3; number++) await send(plays(number), series(1, number < 3 ? bad : good));
  await send(plays(500), series(5, good, 1_002));
  const later = Date.now() + 26 * 60 * 60 * 1_000;
  await tidy(store, "v1");
  expect(await store.select().from(tested)).toHaveLength(MOST_TEAMS + 4);
  await tidy(store, "v1", new Set(), later);
  const left = (await store.select({ id: tested.id }).from(tested)).map((it) => it.id);
  expect(left).toHaveLength(MOST_TEAMS);
  // The bad ones, and the one whose first run never came
  for (const number of [0, 1, 2, 500]) expect(left).not.toContain(idOfTeam(plays(number)));
});

test("an earlier version is deleted when nobody is shown it any more", async () => {
  await send(plays(1), series(5));
  await send(plays(2), series(5));
  await checkAll(ends(() => good));
  await send(plays(1), series(5, bad), { version: "v2" });
  await tidy(store, "v2");
  const left = await store.selectDistinct({ team: runs.teamId, version: runs.version }).from(runs);
  expect(left).toHaveLength(2);
  expect(left).toEqual(expect.arrayContaining([{ team: idOfTeam(plays(1)), version: "v2" }, { team: idOfTeam(plays(2)), version: "v1" }]));
});

test("a sender is a made up name that is gone after some hours", () => {
  const name = senderOf("203.0.113.7", 0);
  expect(senderOf("203.0.113.7", 60_000)).toBe(name);
  expect(name).not.toContain("203");
  expect(senderOf("203.0.113.8", 0)).not.toBe(name);
  expect(senderOf("203.0.113.7", 13 * 60 * 60 * 1_000)).not.toBe(name);
});

test("the browser sends runs by place and version, without names", () => {
  const own = { ...plays(1), name: "Ann's team", ...WAJJUN, members: [...plays(1).members, hero("Norgu", { name: "Mr. Norgu" })] };
  const heard = (seed: number, more: Partial<Heard> = {}): Heard => ({ team: own, run: run({ seed, seconds: 61.4, members: [member({ deaths: 2 }), member({ deaths: 1 })] }), version: "v1", ...more });
  const parts = partsOf([heard(1), heard(2), heard(1, { version: "v2" }), heard(3, { version: null }), heard(5_000), heard(1, { team: { ...own, mode: "normal" } })]);
  expect(parts.map((it) => [it.version, it.mode, it.teams.map((one) => one.runs.length)])).toEqual([["v1", "hard", [2]], ["v2", "hard", [1]], ["v1", "normal", [1]]]);
  expect(parts[0]!.teams[0]!.runs[0]).toEqual({ seed: 1, isCleared: true, seconds: 61, deaths: 3, left: 0 });
  expect(JSON.stringify(parts)).not.toMatch(/Ann|Mr\./);
  expect(sent.safeParse(parts[0]).success).toBe(true);
});

test("visits are counted by day, without saying who it was", async () => {
  const day = Date.UTC(2026, 11, 28);
  const visit = (path: string, from: string, now = day, accept = "text/html") => countVisit(new Request(`http://localhost${path}`, { headers: { accept, "x-forwarded-for": from } }), new Set(["foes"]), now);
  visit("/foes/mantis?mode=hard", "203.0.113.7");
  visit("/", "203.0.113.7");
  visit("/wp-login.php", "203.0.113.8");
  visit("/data/foes.json", "203.0.113.9", day, "*/*");
  visit("/api/v1/foes", "203.0.113.9", day, "*/*");
  await writeCounts(store);
  visit("/foes", "203.0.113.7", day + 24 * 60 * 60 * 1_000);
  visit("/foes", "203.0.113.7");
  await writeCounts(store);
  const all = Object.fromEntries((await store.select().from(counted)).map((it) => [`${it.day} ${it.what}`, it.count]));
  expect(all).toMatchObject({ "2026-12-28 page /foes": 2, "2026-12-28 page /": 1, "2026-12-28 page /other": 1, "2026-12-29 page /foes": 1, "2026-12-29 visitor": 1 });
  expect(all["2026-12-28 visitor"]).toBeGreaterThanOrEqual(2);
  // What programs load is no page
  expect(all["2026-12-28 visitor"]).toBeLessThan(4);
  expect(JSON.stringify(all)).not.toMatch(/203\.0|api|data/);
});

test("which hero of a class it is makes no difference", () => {
  const [norgu, gwen] = [hero("Norgu"), hero("Gwen")];
  expect(idOfTeam(team([player("ritualist"), norgu]))).toBe(idOfTeam(team([player("ritualist"), gwen])));
  expect(idOfTeam(team([player("ritualist"), norgu, hero("Goren")]))).not.toBe(idOfTeam(team([player("ritualist"), hero("Goren"), norgu])));
});

test("the team finder hears of checked teams, and with which seed it can go on", async () => {
  await send(plays(1), series(6, good, 1_001));
  await send(plays(2), [...series(10), ...series(2, bad, 1_002)]);
  await send(plays(3), series(9));
  const names = new Map([[idOfTeam(plays(2)), { key: "two", name: "Two" }]]);
  expect(await foundIn(store, "v1", WAJJUN, names)).toEqual({ known: [], others: [] });
  await checkAll(ends((own, seed) => (idOfTeam(own) === idOfTeam(plays(2)) && seed > 1_000 ? bad : good)));
  const { known, others } = await foundIn(store, "v1", WAJJUN, names);
  expect(known).toEqual([{ key: "two", result: expect.objectContaining({ runs: 10, cleared: 10 }), next: 1_001 }]);
  expect(others.map((it) => [it.id, it.next])).toEqual([[idOfTeam(plays(3)), 1_001], [idOfTeam(plays(1)), 1_007]]);
  // What is from an earlier version says nothing about the simulation of today
  expect(await foundIn(store, "v2", WAJJUN, names)).toEqual({ known: [], others: [] });
});

test("skills are ranked by how much better the teams with them do", () => {
  const placed = (skills: number[], cleared: number): Placed => ({
    id: `${skills}`, members: [{ hero: null, profession: "monk", secondary: null, skills }], isHelped: false, name: null, by: null, shared: null, checked: 3, isEarlier: false,
    result: { runs: 10, cleared, deaths: 0, seconds: 100, left: 0 },
  });
  const all = [placed([1, 3, 9], 10), placed([1, 3, 9], 8), placed([1, 2, 9], 9), placed([2, 0, 9], 1), placed([2, 3, 9], 2), placed([4, 3, 9], 3)];
  // 4 is only in one team, and 9 in all of them
  expect(skillsOf(all).map((it) => [it.id, it.teams, it.with.cleared, it.without.cleared])).toEqual([[1, 3, 27, 6], [2, 3, 12, 21]]);
});

test("a team without a name is called by its classes", () => {
  const of = (...professions: string[]) => nameOfTeam({ name: null, members: professions.map((profession) => ({ profession })) });
  expect(of("paragon", "mesmer", "mesmer", "mesmer", "necromancer", "necromancer")).toBe("3 mesmers and 2 necromancers");
  expect(of("paragon", "mesmer")).toBe("Everybody of another class");
});

import { eq } from "drizzle-orm";
import { beforeAll, beforeEach, expect, test } from "vitest";
import type { Packed } from "../server/browser";
import { checkEntry, checksOf, enter, entering, forgetName, mineIn, ranking, withdraw, type PlayIn } from "../server/contests";
import { freeze, frozenFileOf, playableVersion, thaw, versionOf, type Source } from "../server/frozen";
import { openOwn, type Store } from "../server/store/open";
import { entry, frozen, frozenFile, frozenPart, user } from "../server/store/tables";
import type { Member, Team } from "../src/build-editor/team";
import type { Contest } from "../src/contest/contest";
import { asItKnows } from "../src/contest/older";
import { whyNot } from "../src/contest/may";
import { outcomeOf, type Outcome } from "../src/leaderboard/leaderboard";
import { game, member, player, run, skill, team } from "./facts";

let store: Store;
beforeAll(async () => void (store = await openOwn()));
beforeEach(async () => {
  await store.delete(user);
  await store.delete(frozen);
  await store.delete(frozenFile);
  for (const name of ["ann", "bob", "carl"]) await store.insert(user).values({ id: name, name, email: `${name}@mail.example` });
  await freeze(store, simulation("v1"), "spring", [239]);
});

/** A simulation whose files say which one it is. The program is longer than a piece. */
const simulation = (version: string): Source => ({
  version: async () => version,
  file: async (name): Promise<Packed> => ({ kind: "text/plain", tag: `"${name} ${version}"`, bytes: Buffer.from(`${name} ${version}`.padEnd(name.endsWith(".wasm") ? 2_500_000 : 0, ".")) }),
});
const me = (id: string) => ({ id, name: id, email: null, isAdmin: false });
const SEEDS = [70, 80, 90];
const meanTime = (runs: readonly Outcome[]) => runs.reduce((sum, it) => sum + it.seconds, 0);
const contest = (more: Partial<Contest> = {}): Contest => ({
  id: "puzzle/one",
  map: 239,
  farm: null,
  mode: "hard",
  seeds: SEEDS,
  bot: null,
  options: [],
  frozen: "spring",
  opensAt: 1_000,
  closesAt: 9_000,
  why: () => null,
  outcomeOf,
  better: (a, b) => meanTime(a) - meanTime(b),
  checked: 1,
  isOneOfEach: false,
  ...more,
});
const with_ = (name: string, skills: string[] = ["Signet of Spirits"], more: Partial<Member> = {}): Team => {
  const ids = skills.map((it) => skill(it).id);
  return team([player("ritualist", { skills: [...ids, ...Array<number>(8 - ids.length).fill(0)], ...more })], { name, map: 239 });
};
const ending = (seconds: number): Outcome => ({ isCleared: true, seconds, deaths: 0, left: 0 });
const sendingOf = (own: Team, seconds: number, more: object = {}) =>
  entering.parse({ contest: "puzzle/one", version: "v1", team: own, party: JSON.parse(JSON.stringify(game.partyFile(own))) as object, runs: SEEDS.map((seed) => ({ seed, ...ending(seconds) })), ...more });
const send = (who: string, own: Team, seconds: number, { to = contest(), now = 5_000, more = {} }: { to?: Contest; now?: number; more?: object } = {}) => enter(store, game, to, me(who), sendingOf(own, seconds, more), now);
const names = async (to = contest()) => (await ranking(store, to, null)).map((it) => it.name);
/** A simulation in which every run takes so long. */
const takes =
  (of: (party: { members: { skills: number[] }[] }, seed: number) => number): PlayIn =>
  async (_, party, seed) =>
    run({ seed, seconds: of(party as never, seed), members: [member()] });
async function checkAll(play: PlayIn, to = contest()) {
  const all = [];
  for (let [one] = await checksOf(store, to); one; [one] = await checksOf(store, to)) all.push([one.entry.id, one.run.seed, await checkEntry(store, one, play)]);
  return all;
}

test("a contest keeps its simulation when the website gets another one", async () => {
  expect(await freeze(store, simulation("v2"), "spring", [239])).toBe("v1");
  const program = (await frozenFileOf(store, "spring", "simulation.wasm"))!;
  expect(program).toMatchObject({ version: "v1", kind: "text/plain", tag: '"simulation.wasm v1"' });
  expect(program.bytes.length).toBe(2_500_000);
  expect(program.bytes.toString("utf8", 0, 18)).toBe("simulation.wasm v1");
  expect(await frozenFileOf(store, "spring", "1/ground.db")).toBeNull();
  // The next one has the new one, and two of the same version need its files only once
  expect(await freeze(store, simulation("v2"), "summer", [239, 196])).toBe("v2");
  expect(await freeze(store, simulation("v2"), "autumn", [239])).toBe("v2");
  expect(await store.select({ name: frozenFile.name }).from(frozenFile).where(eq(frozenFile.version, "v2"))).toHaveLength(7);
});

test("what nobody plays any more is deleted, but not which version it was", async () => {
  await freeze(store, simulation("v2"), "summer", [239]);
  await thaw(store, ["summer"]);
  expect([await versionOf(store, "spring"), await playableVersion(store, "spring", 239), await playableVersion(store, "summer", 239)]).toEqual(["v1", null, "v2"]);
  expect(new Set((await store.select({ version: frozenPart.version }).from(frozenPart)).map((it) => it.version))).toEqual(new Set(["v2"]));
});

test("after a copy of the database without these files, the contest goes on with the simulation of today", async () => {
  await send("ann", with_("Old"), 100);
  await store.delete(frozenFile);
  expect(await freeze(store, simulation("v2"), "spring", [239])).toBe("v2");
  // Nobody can play the runs of before again, so they do not count, and anything new does
  expect(await names()).toEqual([]);
  expect(await send("ann", with_("New"), 200, { more: { version: "v2" } })).toBe("entered");
  expect(await names()).toEqual(["New"]);
});

test("the better team of somebody counts, and who was first if two are as good", async () => {
  expect(await send("ann", with_("Spirits"), 300)).toBe("entered");
  expect(await send("bob", with_("Others", ["Painful Bond"]), 300, { now: 6_000 })).toBe("entered");
  expect(await names()).toEqual(["Spirits", "Others"]);
  expect(await send("bob", with_("Worse", ["Bloodsong"]), 400)).toBe("kept");
  expect(await names()).toEqual(["Spirits", "Others"]);
  expect(await send("bob", with_("Faster", ["Bloodsong"]), 200)).toBe("entered");
  const [first] = await ranking(store, contest(), "bob");
  expect(first).toMatchObject({ name: "Faster", by: "bob", isMine: true, classes: ["ritualist"], checked: 0, runs: SEEDS.map((seed) => ({ seed, ...ending(200) })) });
  // Nobody hears what the team is made of, except for who has entered it
  expect(JSON.stringify(first)).not.toContain(String(skill("Bloodsong").id));
  expect((await mineIn(store, contest(), "bob"))!.team).toMatchObject({ name: "Faster", members: [{ skills: [skill("Bloodsong").id, 0, 0, 0, 0, 0, 0, 0] }] });
});

test("only a team that may take part comes in, with all of its runs", async () => {
  const own = with_("Mine");
  const why = (sending: Promise<unknown>) => sending.then(() => "", (error: Error) => error.message);
  const runs = sendingOf(own, 100).runs;
  expect(await why(send("ann", own, 100, { now: 9_000 }))).toMatch(/any more/);
  expect(await why(send("ann", own, 100, { now: 999 }))).toMatch(/any more/);
  expect(await why(send("ann", own, 100, { to: contest({ why: (_, it) => (it.members.length < 2 ? "Too few people." : null) }) }))).toBe("Too few people.");
  expect(await why(send("ann", with_("Empty", []), 100))).toMatch(/would not allow/);
  expect(await why(send("ann", with_("  "), 100))).toMatch(/needs a name/);
  expect(await why(send("ann", own, 100, { more: { version: "v0" } }))).toMatch(/another simulation/);
  expect(await why(send("ann", own, 100, { more: { runs: runs.slice(1) } }))).toMatch(/Not all runs/);
  expect(await why(send("ann", own, 100, { more: { runs: [...runs.slice(1), { ...runs[0], seed: 71 }] } }))).toMatch(/Not all runs/);
  // The simulation was told of more health than the team has
  const party = sendingOf(own, 100).party as { members: { health: number }[] };
  party.members[0]!.health += 100;
  expect(await why(send("ann", own, 100, { more: { party } }))).toMatch(/has changed/);
  expect(await names()).toEqual([]);
});

test("nobody can take part with the team of somebody else, if the contest wants that", async () => {
  const to = contest({ isOneOfEach: true });
  await send("ann", with_("Mine", ["Signet of Spirits", "Bloodsong"]), 300, { to });
  // Another order and other points are no other team
  const copy = with_("Copy", ["Bloodsong", "Signet of Spirits"], { points: { "Channeling Magic": 12 } });
  await expect(send("bob", copy, 200, { to })).rejects.toThrow(/same skills/);
  expect(await send("bob", copy, 200)).toBe("entered");
  expect(await send("ann", with_("Mine 2", ["Bloodsong", "Signet of Spirits"]), 250, { to: contest({ id: "puzzle/two", isOneOfEach: true }) })).toBe("entered");
});

test("the server plays all runs of the best again, and some of the others", async () => {
  await send("ann", with_("First"), 100);
  await send("bob", with_("Second", ["Bloodsong"]), 200);
  const done = await checkAll(takes(({ members }) => (members[0]!.skills.includes(skill("Bloodsong").id) ? 200 : 100)));
  expect(done.map((it) => it[2])).toEqual(Array(5).fill("same"));
  // One of each comes first
  expect(done[0]![0]).not.toBe(done[1]![0]);
  expect((await ranking(store, contest(), null)).map((it) => it.checked)).toEqual([3, 2]);
});

test("whoever invents a run is out, and can enter again", async () => {
  await send("ann", with_("Honest"), 100);
  await send("bob", with_("Invented", ["Bloodsong"]), 20);
  await checkAll(takes(() => 100));
  expect(await names()).toEqual(["Honest"]);
  expect(await mineIn(store, contest(), "bob")).toMatchObject({ name: "Invented", isRefused: true });
  // Also with a team that is worse than the invented one
  expect(await send("bob", with_("Real", ["Bloodsong"]), 110)).toBe("entered");
  expect(await names()).toEqual(["Honest", "Real"]);
  expect((await mineIn(store, contest(), "bob"))!.isRefused).toBe(false);
});

test("a check says nothing about a team that was entered meanwhile", async () => {
  await send("ann", with_("Before"), 100);
  const [check] = await checksOf(store, contest());
  await send("ann", with_("After", ["Bloodsong"]), 90);
  expect(await checkEntry(store, check!, takes(() => 500))).toBe("different");
  expect((await ranking(store, contest(), null)).map((it) => [it.name, it.checked])).toEqual([["After", 0]]);
});

test("what cannot be played is left alone, and nobody is out because of it", async () => {
  await send("ann", with_("Broken"), 100);
  const [check] = await checksOf(store, contest());
  await expect(checkEntry(store, check!, () => Promise.reject(new Error("no memory")))).rejects.toThrow("no memory");
  expect(await checksOf(store, contest(), new Set([check!.entry.id]))).toEqual([]);
  expect(await names()).toEqual(["Broken"]);
});

test("one can leave while others still come in, and a blocked user is gone", async () => {
  await send("ann", with_("Ann's"), 100);
  await send("bob", with_("Bob's", ["Bloodsong"]), 200);
  await expect(withdraw(store, contest(), "ann", 9_500)).rejects.toThrow(/over/);
  await withdraw(store, contest(), "ann", 8_000);
  expect(await names()).toEqual(["Bob's"]);
  await forgetName(store, (await ranking(store, contest(), null))[0]!.id);
  expect(await names()).toEqual([""]);
  await store.update(user).set({ banned: true }).where(eq(user.id, "bob"));
  expect(await names()).toEqual([]);
  expect(await store.select().from(entry)).toHaveLength(1);
});

test("the page says why a team cannot take part before it plays", () => {
  expect(whyNot(game, contest(), with_("Spirits"))).toBeNull();
  expect(whyNot(game, contest(), team([player("monk")]))).toBe("Nobody has a skill");
  expect(whyNot(game, contest(), with_("Two elites", ["Signet of Spirits", "Soul Twisting"]))).toMatch(/elite/);
  expect(whyNot(game, contest({ why: () => "No ritualists" }), with_("Spirits"))).toBe("No ritualists");
});

test("a simulation from before plays without what it does not know", async () => {
  const party = { stones: [], banner: 1, members: [{ health: 480, mood: "good" }, { health: 500, mood: "bad" }] };
  const old = async (it: object) => {
    for (const field of ["banner", "mood"]) if (JSON.stringify(it).includes(`"${field}"`)) throw new Error(`party.json: unknown field \`${field}\`, expected one of \`stones\`, \`members\``);
    return it;
  };
  expect(await asItKnows(party, old)).toEqual({ stones: [], members: [{ health: 480 }, { health: 500 }] });
  // That is about something else than the party
  await expect(asItKnows(party, async () => Promise.reject(new Error("bot.json: unknown field `walk`")))).rejects.toThrow(/walk/);
  await expect(asItKnows(party, async () => Promise.reject(new Error("The map has no ground")))).rejects.toThrow(/ground/);
});

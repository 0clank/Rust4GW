import { beforeAll, beforeEach, expect, test } from "vitest";
import type { Team } from "../src/build-editor/team";
import { REPORTS_TO_HIDE, type About } from "../src/comments/comments";
import type { Place } from "../src/leaderboard/leaderboard";
import { ANY_MAP } from "../src/shared/shared";
import { changeUser } from "../server/admin";
import { forget, type Who } from "../server/auth";
import { commentsOn, judgeComment, listReportedComments, reportComment, said, say, talliesOf, talliesOfShared, unsay } from "../server/comments";
import { give } from "../server/given";
import { collect, idOfTeam } from "../server/leaderboard";
import { rowFor, share, takeBack } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { comment, given, tested, user } from "../server/store/tables";
import { game, player, skill, team } from "./facts";

let store: Store;
beforeAll(async () => void (store = await openOwn()));
const who = (id: string, isAdmin = false): Who => ({ id, name: id.toUpperCase(), email: null, isAdmin });
const [ann, bob, carl, dora, root] = [who("ann"), who("bob"), who("carl"), who("dora"), who("root", true)];
beforeEach(async () => {
  await store.delete(user);
  await store.delete(tested);
  await store.delete(given);
  await store.insert(user).values([ann, bob, carl, dora, root].map(({ id, name }) => ({ id, name, email: `${id}@mail.example` })));
});

const WAJJUN: Place = { map: 239, farm: null, mode: "hard" };
const KINYA: Place = { map: 236, farm: null, mode: "hard" };
const plays = (elite: string, more: Partial<Team> = {}): Team => ({ ...team([player("ritualist", { skills: [skill(elite).id, 0, 0, 0, 0, 0, 0, 0] })]), name: "Spirits", map: WAJJUN.map, mode: WAJJUN.mode, ...more });
const [spirits, others] = [plays("Signet of Spirits"), plays("Soul Twisting")];
const shareTeam = (by: Who, content = spirits) => share(store, game, by.id, { kind: "team", content, note: "" });
const NOBODY = new Map<string, { key: string; name: string }>();
const tell = (me: Who, about: About, worked: boolean, words = "", names = NOBODY) => say(store, game, names, me, { about, worked, words });
const on = (about: About, me: Who | null = null, names = NOBODY) => commentsOn(store, names, about, me);
/** Somebody has simulated it, so it can be on a leaderboard. */
const simulate = (it: Team) => collect(store, game, "v1", null, { version: "v1", ...WAJJUN, teams: [{ team: it, runs: [{ seed: 1, isCleared: true, seconds: 900, deaths: 0, left: 0 }] }] });

test("everybody has one voice for a team, and can change it and take it back", async () => {
  const about = { shared: await shareTeam(ann) };
  await tell(bob, about, true, "  Easy with\0 the tank. \n\n\n\n Pull left. ");
  await tell(carl, about, false);
  const { tally, rows } = await on(about, carl);
  expect(tally).toEqual({ worked: 1, all: 2 });
  expect(rows).toMatchObject([
    { by: "CARL", worked: false, words: "", isMine: true, isEarlier: false, isHidden: false, at: WAJJUN },
    { by: "BOB", worked: true, words: "Easy with the tank. \n\n Pull left.", isMine: false },
  ]);
  // Nobody sees who it is, or their email
  expect(JSON.stringify(rows)).not.toMatch(/mail\.example|"bob"/);

  await tell(carl, about, true, "Now it did.");
  expect(await on(about)).toMatchObject({ tally: { worked: 2, all: 2 }, rows: [{ by: "CARL", words: "Now it did." }, { by: "BOB" }] });
  await unsay(store, bob, rows[0]!.id);
  expect((await on(about)).tally.all).toBe(2);
  await unsay(store, carl, rows[0]!.id);
  expect((await on(about)).rows.map((it) => it.by)).toEqual(["BOB"]);
});

test("who only votes is counted, and nobody else reads the name", async () => {
  const about = { shared: await shareTeam(ann) };
  await tell(bob, about, true);
  expect(await on(about, carl)).toEqual({ tally: { worked: 1, all: 1 }, rows: [] });
  expect((await on(about, bob)).rows).toMatchObject([{ by: "BOB", isMine: true, worked: true, words: "" }]);
});

test("who has shared the team can say how it went, and one sees that it is theirs", async () => {
  const about = { shared: await shareTeam(ann) };
  await tell(ann, about, true, "Mine.");
  await tell(bob, about, true, "Yours.");
  expect((await on(about)).rows.map((it) => [it.by, it.isSharer])).toEqual([["BOB", false], ["ANN", true]]);
});

test("it belongs to the team, so the leaderboard and all who share the team have it", async () => {
  await simulate(spirits);
  const id = idOfTeam(spirits);
  await tell(bob, { team: id, at: WAJJUN }, true, "From the leaderboard.");
  const about = { shared: await shareTeam(ann) };
  expect(await on(about)).toMatchObject({ tally: { worked: 1, all: 1 }, rows: [{ words: "From the leaderboard.", isEarlier: false }] });
  await tell(carl, about, false, "From the page.");
  expect(await on({ team: id, at: WAJJUN })).toMatchObject({ tally: { worked: 1, all: 2 } });
  // It is the same voice, wherever somebody changes it
  await tell(bob, about, false);
  expect((await on({ team: id, at: WAJJUN })).tally).toEqual({ worked: 0, all: 2 });
  expect((await on({ team: idOfTeam(others), at: WAJJUN })).rows).toEqual([]);
});

test("another map or mode is another voice", async () => {
  await simulate(spirits);
  const id = idOfTeam(spirits);
  await tell(bob, { team: id, at: WAJJUN }, true);
  await tell(bob, { team: id, at: KINYA }, false);
  await tell(bob, { team: id, at: { ...WAJJUN, mode: "normal" } }, true);
  expect((await on({ team: id, at: WAJJUN })).tally).toEqual({ worked: 1, all: 1 });
  expect((await on({ team: id, at: null })).tally).toEqual({ worked: 2, all: 3 });
  expect(await talliesOf(store, KINYA)).toEqual({ [id]: { worked: 0, all: 1 } });
  expect(await talliesOf(store, null)).toEqual({ [id]: { worked: 2, all: 3 } });
  await expect(tell(bob, { team: id, at: null }, true)).rejects.toThrow("which map");
});

test("who has played a team for any map says where, and has a voice for each place", async () => {
  await store.insert(user).values({ id: "admin", name: "admin", email: "admin@rust4gw.invalid" });
  await give(store, [{ id: "spirits", ...rowFor(game, { kind: "team", content: spirits, note: "" }), map: ANY_MAP }]);
  const about = { shared: "spirits" };
  await expect(tell(bob, about, true)).rejects.toThrow("which map");
  await expect(tell(bob, { ...about, at: { ...WAJJUN, map: 999_999 } }, true)).rejects.toThrow("no such place");
  await tell(bob, { ...about, at: WAJJUN }, true, "Easy.");
  await tell(bob, { ...about, at: KINYA }, true, "Hard.");
  await tell(bob, { ...about, at: KINYA }, false, "Too hard.");
  expect(await on(about)).toMatchObject({ tally: { worked: 1, all: 2 }, rows: [{ words: "Too hard.", at: KINYA }, { words: "Easy.", at: WAJJUN }] });
  expect(await talliesOfShared(store)).toEqual({ spirits: { worked: 1, all: 2 } });
  // Who shares the same team for one of the maps has what was said there
  expect((await on({ shared: await shareTeam(ann) })).tally).toEqual({ worked: 1, all: 1 });
});

test("after the team has changed, what was said before stays but does not count", async () => {
  const about = { shared: await shareTeam(ann) };
  await tell(bob, about, true, "Great.");
  await tell(carl, about, true, "Good.");
  expect(await talliesOfShared(store)).toEqual({ [about.shared]: { worked: 2, all: 2 } });
  await shareTeam(ann, { ...others, name: "Spirits" });
  expect(await on(about)).toMatchObject({ tally: { worked: 0, all: 0 }, rows: [{ isEarlier: true }, { isEarlier: true }] });
  expect(await talliesOfShared(store)).toEqual({});
  // What they say now takes the place of it
  await tell(bob, about, false, "Worse now.");
  expect(await on(about)).toMatchObject({ tally: { worked: 0, all: 1 }, rows: [{ by: "BOB", words: "Worse now.", isEarlier: false }, { by: "CARL", isEarlier: true }] });
});

test("a known team keeps what was said about it when we change its build", async () => {
  const [before, after] = [spirits, others].map((it) => new Map([[idOfTeam(it), { key: "spiritway", name: "Spiritway" }]])) as [typeof NOBODY, typeof NOBODY];
  await tell(bob, { team: idOfTeam(spirits), at: WAJJUN }, true, "Fine.", before);
  expect(await on({ team: idOfTeam(others), at: WAJJUN }, null, after)).toMatchObject({ tally: { all: 0 }, rows: [{ words: "Fine.", isEarlier: true }] });
  // The same team for fewer people has the same key, and what is said about it stays there
  const both = new Map([...before, ...after]);
  expect((await on({ team: idOfTeam(others), at: WAJJUN }, null, both)).rows).toEqual([]);
});

test("nobody writes about what does not exist, or advertises something", async () => {
  await expect(tell(bob, { team: "made up", at: WAJJUN }, true)).rejects.toThrow("not there");
  await expect(tell(bob, { shared: "made up" }, true)).rejects.toThrow("not there");
  await simulate(spirits);
  await expect(tell(bob, { team: idOfTeam(spirits), at: { ...WAJJUN, map: 999_999 } }, true)).rejects.toThrow("no such place");
  const about = { shared: await shareTeam(ann) };
  for (const words of ["Gold at https://gold.example", "WWW.gold.example", "cheap: gold-shop.com!"]) await expect(tell(bob, about, true, words)).rejects.toThrow("Links");
  // Codes for the game, and dots without a space
  await tell(bob, about, true, "Better with OwFTYxPzxz1.5+Lk. 2.5 min faster.Commands help.");
  expect(said.safeParse({ about, worked: true, words: "x".repeat(501) }).success).toBe(false);
  expect(said.safeParse({ about, words: "" }).success).toBe(false);
});

test("several reports hide a comment until an admin has decided", async () => {
  const about = { shared: await shareTeam(ann) };
  await tell(bob, about, false, "Rude words.");
  const { id } = (await on(about)).rows[0]!;
  await expect(reportComment(store, bob, id)).rejects.toThrow("yours");
  // Whoever reports it again does not count twice
  for (const it of [ann, ann, carl]) await reportComment(store, it, id);
  expect(REPORTS_TO_HIDE).toBe(3);
  expect((await on(about)).rows).toHaveLength(1);
  expect(await listReportedComments(store)).toMatchObject([{ id, by: "BOB", words: "Rude words.", reports: 2, isHidden: false, shared: { id: about.shared, name: "Spirits" } }]);
  await reportComment(store, dora, id);
  expect(await on(about)).toEqual({ tally: { worked: 0, all: 0 }, rows: [] });
  expect(await talliesOf(store, WAJJUN)).toEqual({});
  expect((await on(about, bob)).rows).toMatchObject([{ isHidden: true, isMine: true }]);

  await judgeComment(store, { id, verdict: "keep" });
  expect(await listReportedComments(store)).toEqual([]);
  expect((await on(about)).tally.all).toBe(1);
  await judgeComment(store, { id, verdict: "hide" });
  expect(await listReportedComments(store)).toMatchObject([{ id, isHidden: true, reports: 0 }]);
  // Changing it does not bring it back
  await tell(bob, about, false, "Rude again.");
  expect(await on(about)).toEqual({ tally: { worked: 0, all: 0 }, rows: [] });
  await judgeComment(store, { id, verdict: "show" });
  expect((await on(about)).tally.all).toBe(1);
});

test("comments go with whoever wrote them, and with the page that they were written on", async () => {
  const about = { shared: await shareTeam(ann) };
  await tell(bob, about, true, "Good.");
  await tell(carl, about, true, "Good.");
  await changeUser(store, root.id, { id: bob.id, change: "block" });
  expect((await on(about)).rows.map((it) => it.by)).toEqual(["CARL"]);
  expect(await talliesOfShared(store)).toEqual({ [about.shared]: { worked: 1, all: 1 } });
  await forget(store, carl.id);
  expect((await on(about)).rows).toEqual([]);
  await takeBack(store, ann.id, about.shared);
  expect(await store.select().from(comment)).toEqual([]);
});

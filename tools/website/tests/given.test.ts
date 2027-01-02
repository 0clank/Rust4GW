import { and, eq } from "drizzle-orm";
import { beforeAll, beforeEach, expect, test } from "vitest";
import { authFor, forget, linkForPassword, type Who } from "../server/auth";
import { give, type Gift } from "../server/given";
import { knownFor } from "../server/known";
import { idOfTeam } from "../server/leaderboard";
import { listShared, MOST_SHARED, oneShared, rate, rowFor, share, takeBack } from "../server/shared";
import { sharedPresets } from "../server/shared-presets";
import { sharedRoutes } from "../server/shared-routes";
import { openOwn, type Store } from "../server/store/open";
import { given, shared, user } from "../server/store/tables";
import { readTeam, type Team } from "../src/build-editor/team";
import { candidates } from "../src/measured/known";
import { readBuild } from "../src/shared/builds";
import { heroesOf } from "../src/shared/heroes";
import { game, hero, player, skill, team } from "./facts";

let store: Store;
beforeAll(async () => void (store = await openOwn()));
const who = (id: string): Who => ({ id, name: id, email: null, isAdmin: false });
const [admin, bob] = [who("admin"), who("bob")];
beforeEach(async () => {
  await store.delete(user);
  await store.delete(given);
  await store.insert(user).values({ id: "bob", name: "Bob", email: "bob@mail.example" });
});

const spirits = (name: string, elite = "Signet of Spirits"): Team => ({ ...team([player("ritualist", { skills: [skill(elite).id, 0, 0, 0, 0, 0, 0, 0] })]), name });
const gift = (id: string, content = spirits(id), note = ""): Gift => ({ id, ...rowFor(game, { kind: "team", content, note }), map: 0 });
const names = async () => (await listShared(store, null, "team")).map((it) => it.name);
const noteOf = async (id: string) => (await oneShared(store, id, null))?.note;

test("what comes with the website is shared by an account that is like any other", async () => {
  await give(store, [gift("first"), gift("second")]);
  expect(await listShared(store, null, "team")).toMatchObject([{ id: "first", by: "admin", map: 0 }, { id: "second", by: "admin" }]);
  await rate(store, bob, { id: "first", stars: 5 });
  expect(await oneShared(store, "first", bob)).toMatchObject({ stars: 5, own: 5, isMine: false });

  // With another name, everything has that one
  await store.update(user).set({ name: "Rust4GW" }).where(eq(user.id, "admin"));
  await give(store, [gift("first"), gift("second")]);
  expect((await listShared(store, null, "team")).map((it) => it.by)).toEqual(["Rust4GW", "Rust4GW"]);
});

test("somebody can sign in with that account once an admin has made a link for its password", async () => {
  await give(store, []);
  const auth = authFor(store, { secret: "a secret that is long enough for a test", discord: null, send: null });
  const link = await linkForPassword(auth, "admin", "http://localhost");
  await auth.api.resetPassword({ body: { token: new URL(link).searchParams.get("reset")!, newPassword: "correct horse" } });
  const { user } = await auth.api.signInEmail({ body: { email: "admin@rust4gw.invalid", password: "correct horse" } });
  expect(user).toMatchObject({ id: "admin", name: "admin" });
});

test("what was shared as a team, and is one of heroes now, keeps its address and its stars", async () => {
  const both = team([player("ritualist"), hero("Gwen", { skills: [skill("Panic").id] })], { name: "panic" });
  await give(store, [gift("panic", both), gift("mine", { ...both, name: "mine" })]);
  await rate(store, bob, { id: "panic", stars: 4 });
  await takeBack(store, "admin", "mine");
  const heroes = (id: string): Gift => ({ id, ...rowFor(game, { kind: "heroes", content: heroesOf({ ...both, name: id }), note: "" }) });
  for (let times = 0; times < 2; times++) await give(store, [heroes("panic"), heroes("mine")], new Date(Date.now() + 1_000));
  expect(await names()).toEqual([]);
  expect(await listShared(store, null, "heroes")).toMatchObject([{ id: "panic", stars: 4, classes: ["mesmer"] }]);
});

test("a new version of the website only changes what is different in it", async () => {
  await give(store, [gift("same"), gift("other")]);
  await rate(store, bob, { id: "other", stars: 4 });
  const before = await oneShared(store, "same", null);
  await give(store, [gift("same"), gift("other", spirits("other"), "Now with a note."), gift("new")], new Date(Date.now() + 1_000));
  expect(await oneShared(store, "same", null)).toEqual(before);
  expect(await oneShared(store, "other", null)).toMatchObject({ note: "Now with a note.", stars: 4 });
  expect(await names()).toContain("new");
});

test("what the account has changed or taken back stays like that", async () => {
  await give(store, [gift("changed"), gift("gone")]);
  // Under the same name it is a change, and it stays for any map
  expect(await share(store, game, "admin", { kind: "team", content: spirits("changed"), note: "My own words." })).toBe("changed");
  expect(await oneShared(store, "changed", null)).toMatchObject({ map: 0 });
  await takeBack(store, admin.id, "gone");
  for (const note of ["", "One", "Two"]) await give(store, [gift("changed", spirits("changed"), note), gift("gone", spirits("gone"), note)], new Date(Date.now() + 1_000));
  expect([await noteOf("changed"), await names()]).toEqual(["My own words.", ["changed"]]);
});

test("without the account nothing is shared again", async () => {
  await give(store, [gift("first")]);
  await forget(store, "admin");
  await give(store, [gift("first"), gift("second")]);
  expect(await names()).toEqual([]);
  expect(await store.select().from(user)).toMatchObject([{ id: "bob" }]);
});

test("everything that comes with the website has an address of its own", async () => {
  const ids = [...(await sharedPresets(game)), ...sharedRoutes()].map((it) => it.id);
  expect(ids.filter((it, at) => ids.indexOf(it) !== at)).toEqual([]);
});

test("all builds and teams of the PvX wiki can be shared", async () => {
  const all = await sharedPresets(game);
  const byKind = Map.groupBy(all, (it) => it.kind);
  expect([...byKind.keys()].sort()).toEqual(["build", "hero", "heroes", "team"]);
  for (const [kind, some] of byKind) expect([kind, new Set(some.map((it) => it.name)).size]).toEqual([kind, some.length]);
  expect(all.filter((it) => !/^[a-z0-9-]{3,100}$/.test(it.id) || !/From the PvX wiki: https:\/\/gwpvx\.fandom\.com\/wiki\/Build:\S+$/m.test(it.note))).toEqual([]);

  await give(store, all);
  await give(store, await sharedPresets(game));
  // More than anybody else can share
  expect(all.length).toBeGreaterThan(MOST_SHARED);
  expect(await store.select({ id: shared.id }).from(shared).where(eq(shared.userId, "admin"))).toHaveLength(all.length);

  // The leaderboards know the teams by what is stored. Those whose page has no build for the player are teams of heroes
  const known = await knownFor(game);
  const isWhole = (at: number) => known.presets.teams[at]!.player !== undefined;
  const ids = candidates(game, known.presets, 239).filter((_, at) => isWhole(at)).map((it) => idOfTeam(it.team));
  expect((await listShared(store, null, "heroes")).map((it) => it.classes.length).sort()).toEqual(known.presets.teams.filter((_, at) => !isWhole(at)).map((it) => it.heroes.length).sort());
  const rows = await store.select().from(shared).where(and(eq(shared.userId, "admin"), eq(shared.kind, "team")));
  expect(rows.map((it) => it.teamId).sort()).toEqual(ids.sort());
  for (const it of rows) expect(idOfTeam(readTeam(game.basics, it.content)!)).toBe(it.teamId);
  const twisting = (await listShared(store, null, "hero")).find((it) => it.name.startsWith("Soul Twisting Prot"))!;
  expect(readBuild(game, (await oneShared(store, twisting.id, null))!.content, "hero")!.member.skills).toContain(skill("Soul Twisting").id);
}, 60_000);

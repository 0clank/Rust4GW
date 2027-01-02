import { resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import { eq } from "drizzle-orm";
import { beforeAll, beforeEach, expect, test } from "vitest";
import type { Who } from "../server/auth";
import { forget } from "../server/auth";
import {
  addTeam,
  changeCollection,
  changing,
  collectionsWith,
  contentsOf,
  copyCollection,
  deleteCollection,
  judgeCollection,
  linesToCopy,
  listCollections,
  makeCollection,
  MOST_COLLECTIONS,
  oneCollection,
  ownCollections,
  removeTeam,
  reportCollection,
  saveCollection,
  teamFrom,
} from "../server/collections";
import { listReported } from "../server/admin";
import { idOfTeam } from "../server/leaderboard";
import { knownFor } from "../server/known";
import type { Knows } from "../server/knows";
import { everythingOf } from "../server/mine";
import { linesOfOurs, ourCollections, rowOf } from "../server/our-collections";
import { measuredFor } from "../server/overall";
import { preparedFiles } from "../server/prepared";
import { rate, share, takeBack } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { collectionTeam, shared, user } from "../server/store/tables";
import type { Team } from "../src/build-editor/team";
import { MOST_TEAMS_IN, type Source } from "../src/collections/collections";
import { newTeams } from "../src/collections/take";
import { loadTeams } from "../src/measured/measured";
import { ANY_MAP } from "../src/shared/shared";
import type { Files } from "../src/site/data";
import { game, player, skill, team } from "./facts";

const WAJJUN = 239;
const SUNQUA = 238;

let store: Store;
let files: Pick<Files, "maps">;
beforeAll(async () => {
  store = await openOwn();
  const maps = await preparedFiles(resolve(import.meta.dirname, "../../.."))("maps.json");
  files = { maps: JSON.parse(gunzipSync(maps!.bytes).toString()) as Files["maps"] };
}, 120_000);
const who = (id: string, isAdmin = false): Who => ({ id, name: id.toUpperCase(), email: null, isAdmin });
const [ann, bob, root] = [who("ann"), who("bob"), who("root", true)];
beforeEach(async () => {
  await store.delete(user);
  await store.insert(user).values([ann, bob, root].map(({ id, name }) => ({ id, name, email: `${id}@mail.example` })));
});

const spirits = (name = "Spirits", more: Partial<Team> = {}): Team => ({ ...team([player("ritualist", { skills: [skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0, 0] })]), name, map: WAJJUN, mode: "hard", ...more });
const shareTeam = (by: Who, name?: string, more?: Partial<Team>) => share(store, game, by.id, { kind: "team", content: spirits(name, more), note: "" });
const make = (by: Who, name = "All of Cantha", note = "") => makeCollection(store, by.id, { name, note });
const TESTED = idOfTeam(spirits());
const add = async (by: Who, id: string, from: Source) => addTeam(store, by.id, id, await teamFrom(store, game, from, async (it) => (it === TESTED ? { team: spirits(), name: "Known spirits" } : null)));
const names = async (id: string, me: Who | null = null) => (await oneCollection(store, id, me))?.teams.map((it) => it.name);

test("everybody sees a collection with its teams in their order, whoever has shared them", async () => {
  const [first, second] = [await shareTeam(ann, "First"), await shareTeam(bob, "Second", { map: SUNQUA, mode: "normal" })];
  const id = await make(ann, " All \n of Cantha ", "One after the other.");
  await add(ann, id, { shared: second });
  await add(ann, id, { shared: first });
  await add(ann, id, { tested: TESTED, map: SUNQUA, farm: null, mode: "hard" });
  await rate(store, bob, { id: first, stars: 4 });

  const one = await oneCollection(store, id, null);
  expect(one).toMatchObject({ name: "All of Cantha", note: "One after the other.", by: "ANN", isMine: false, isHidden: false, saved: 0 });
  expect(one!.teams).toMatchObject([
    { name: "Second", by: "BOB", shared: second, tested: null, map: SUNQUA, mode: "normal", stars: null },
    { name: "First", by: "ANN", shared: first, map: WAJJUN, mode: "hard", stars: 4, ratings: 1, classes: ["ritualist"] },
    { name: "Known spirits", by: null, shared: null, tested: TESTED, map: SUNQUA, farm: null, mode: "hard", classes: ["ritualist"] },
  ]);
  const [row] = await listCollections(store, null);
  expect(row).toMatchObject({ id, teams: 3, classes: ["ritualist"], isMine: false });
  expect([row!.maps.toSorted(), row!.modes.toSorted()]).toEqual([[SUNQUA, WAJJUN], ["hard", "normal"]]);
  // Nobody sees who it is, or their email
  expect(JSON.stringify([row, one])).not.toMatch(/mail\.example|"ann"/);

  const contents = (await contentsOf(store, id, null))!;
  expect(one!.teams.map((it) => (contents[it.id] as Team).members[0]!.skills[0])).toEqual(Array(3).fill(skill("Signet of Spirits").id));
  // It is opened where it was put in for
  expect(contents[one!.teams[2]!.id]).toMatchObject({ name: "Known spirits", map: SUNQUA, mode: "hard" });
});

test("a team for any map is for no map of the collection", async () => {
  const [id, first] = [await make(ann), await shareTeam(bob)];
  await store.update(shared).set({ map: ANY_MAP }).where(eq(shared.id, first));
  await add(ann, id, { shared: first });
  await add(ann, id, { tested: TESTED, map: SUNQUA, farm: null, mode: "hard" });
  expect((await oneCollection(store, id, null))!.teams.map((it) => it.map)).toEqual([ANY_MAP, SUNQUA]);
  expect((await listCollections(store, null))[0]!.maps.toSorted()).toEqual([ANY_MAP, SUNQUA]);
});

test("a team is only once in a collection, but one of a leaderboard can be there for several maps", async () => {
  const [id, first] = [await make(ann), await shareTeam(bob)];
  const on = (map: number): Source => ({ tested: TESTED, map, farm: null, mode: "hard" });
  const line = await add(ann, id, { shared: first });
  expect(await add(ann, id, { shared: first })).toBe(line);
  const known = await add(ann, id, on(WAJJUN));
  expect(await add(ann, id, on(WAJJUN))).toBe(known);
  await add(ann, id, on(SUNQUA));
  expect(await names(id)).toEqual(["Spirits", "Known spirits", "Known spirits"]);

  const other = await make(ann, "Empty");
  const has = async (from: Source) => new Map((await ownCollections(store, ann.id, from)).map((it) => [it.id, [it.teams, it.has]]));
  expect(await has(on(WAJJUN))).toEqual(new Map([[id, [3, known]], [other, [0, null]]]));
  expect((await has({ shared: first })).get(id)).toEqual([3, line]);
  expect(await ownCollections(store, bob.id, { shared: first })).toEqual([]);
});

test("what is not there is not put into one", async () => {
  const id = await make(ann);
  const hidden = await shareTeam(bob);
  await store.update(shared).set({ isHidden: true }).where(eq(shared.id, hidden));
  for (const from of [{ shared: hidden }, { shared: "nothing" }, { tested: "nothing", map: WAJJUN, farm: null, mode: "hard" }, { tested: TESTED, map: 9_999, farm: null, mode: "hard" }] as Source[]) {
    await expect(add(ann, id, from)).rejects.toThrow("not there");
  }
  expect(await names(id)).toEqual([]);
});

test("a team that is hidden or taken back is not in the collection any more, and a changed one is as it is now", async () => {
  const id = await make(ann);
  const [stays, hidden, gone] = [await shareTeam(bob, "Stays"), await shareTeam(bob, "Hidden"), await shareTeam(bob, "Gone")];
  for (const it of [stays, hidden, gone]) await add(ann, id, { shared: it });
  await store.update(shared).set({ isHidden: true }).where(eq(shared.id, hidden));
  await takeBack(store, bob.id, gone);
  await shareTeam(bob, "Stays", { mode: "normal" });
  expect((await oneCollection(store, id, ann))!.teams.map((it) => [it.name, it.mode])).toEqual([["Stays", "normal"]]);
  expect(Object.keys((await contentsOf(store, id, ann))!)).toHaveLength(1);
  expect(await listCollections(store, null)).toMatchObject([{ teams: 1 }]);
  // With somebody who is blocked, everything goes that they share
  await store.update(user).set({ banned: true }).where(eq(user.id, bob.id));
  expect(await names(id)).toEqual([]);
});

test("the owner changes the order, the notes and the name, and what came in through another tab stays", async () => {
  const id = await make(ann);
  const lines: string[] = [];
  for (const it of ["A", "B", "C"]) lines.push(await add(ann, id, { shared: await shareTeam(ann, it) }));
  const [a, b, c] = lines as [string, string, string];
  await add(ann, id, { shared: await shareTeam(ann, "Late") });
  const change = { id, name: "Cheap teams", note: "Few elites.", teams: [{ id: c, note: " The easiest one. " }, { id: a, note: "" }, { id: "of another one", note: "" }], without: [b] };
  await changeCollection(store, ann.id, change);
  expect(await oneCollection(store, id, null)).toMatchObject({ name: "Cheap teams", note: "Few elites.", teams: [{ name: "C", note: "The easiest one." }, { name: "A" }, { name: "Late" }] });
  await expect(changeCollection(store, ann.id, { ...change, name: "\u200b" })).rejects.toThrow("name");
  expect(changing.safeParse({ ...change, teams: [{ id: c, note: "x".repeat(301) }] }).success).toBe(false);
  await removeTeam(store, ann.id, { id, team: c });
  expect(await names(id)).toEqual(["A", "Late"]);
});

test("nobody changes the collection of somebody else", async () => {
  const [id, first] = [await make(ann), await shareTeam(bob)];
  const line = await add(ann, id, { shared: first });
  await expect(add(bob, id, { shared: first })).rejects.toThrow("not there");
  await expect(removeTeam(store, bob.id, { id, team: line })).rejects.toThrow("not there");
  await expect(changeCollection(store, bob.id, { id, name: "Mine", note: "", teams: [], without: [line] })).rejects.toThrow("not there");
  await deleteCollection(store, bob.id, id);
  // Not through one's own either
  await removeTeam(store, bob.id, { id: await make(bob), team: line });
  expect(await names(id)).toEqual(["Spirits"]);
  await deleteCollection(store, ann.id, id);
  expect(await oneCollection(store, id, ann)).toBeNull();
  expect(await store.select().from(collectionTeam)).toEqual([]);
});

test("a copy belongs to whoever has made it", async () => {
  const id = await make(ann, "Cantha", "By Ann.");
  await add(ann, id, { shared: await shareTeam(ann) });
  await add(ann, id, { tested: TESTED, map: WAJJUN, farm: null, mode: "hard" });
  const copy = await copyCollection(store, bob, (await linesToCopy(store, id, bob))!);
  expect(copy).not.toBe(id);
  expect(await oneCollection(store, copy, bob)).toMatchObject({ name: "Cantha", by: "BOB", isMine: true, teams: [{ name: "Spirits" }, { name: "Known spirits" }] });
  await deleteCollection(store, ann.id, id);
  expect(await names(copy)).toEqual(["Spirits", "Known spirits"]);
});

test("those that many have saved come first, and empty ones are only there for their owner", async () => {
  const first = await shareTeam(ann);
  const [old, newer, empty] = [await make(ann, "Old"), await make(ann, "Newer"), await make(ann, "Empty")];
  await add(ann, old, { shared: first });
  await add(ann, newer, { shared: first });
  const listed = async (me: Who | null) => (await listCollections(store, me?.id ?? null)).map((it) => it.name);
  expect(await listed(null)).toEqual(["Newer", "Old"]);
  await saveCollection(store, bob, { id: old, isSaved: true });
  await saveCollection(store, bob, { id: old, isSaved: true });
  expect(await listed(null)).toEqual(["Old", "Newer"]);
  expect((await listCollections(store, bob.id))[0]).toMatchObject({ name: "Old", saved: 1, isSaved: true });
  expect(await listed(ann)).toContain("Empty");
  expect((await collectionsWith(store, first)).map((it) => it.name)).toEqual(["Old", "Newer"]);
  await saveCollection(store, bob, { id: old, isSaved: false });
  expect(await oneCollection(store, old, bob)).toMatchObject({ saved: 0, isSaved: false });
  for (const id of [empty, "nothing"]) await expect(saveCollection(store, ann, { id, isSaved: true })).rejects.toThrow("not there");
});

test("an admin sees what was reported, and hides it from everybody else", async () => {
  const [id, first] = [await make(ann, "Rude"), await shareTeam(ann)];
  await add(ann, id, { shared: first });
  await reportCollection(store, bob, { id, why: "The name is rude." });
  expect(await listReported(store)).toMatchObject([{ id, kind: "collection", name: "Rude", by: "ANN", isHidden: false, reports: [{ by: "BOB", why: "The name is rude." }] }]);
  await judgeCollection(store, { id, verdict: "hide" });
  expect(await listReported(store)).toMatchObject([{ id, isHidden: true, reports: [] }]);
  expect([await listCollections(store, null), await collectionsWith(store, first), await oneCollection(store, id, bob), await contentsOf(store, id, bob), await linesToCopy(store, id, bob)]).toEqual([[], [], null, null, null]);
  await expect(saveCollection(store, bob, { id, isSaved: true })).rejects.toThrow("not there");
  expect(await oneCollection(store, id, ann)).toMatchObject({ isHidden: true, isMine: true });
  expect(await oneCollection(store, id, root)).toMatchObject({ isHidden: true });
  await judgeCollection(store, { id, verdict: "show" });
  expect(await names(id)).toEqual(["Spirits"]);
});

test("the data of somebody has their collections, and all of it goes with the account", async () => {
  const id = await make(ann, "Mine");
  await add(ann, id, { shared: await shareTeam(bob) });
  const his = await make(bob, "His");
  await saveCollection(store, ann, { id: his, isSaved: true });
  expect(await everythingOf(store, ann)).toMatchObject({ collections: [{ id, name: "Mine", teams: [{ name: "Spirits", note: "" }] }], savedCollections: [{ id: his }] });
  await forget(store, ann.id);
  expect(await oneCollection(store, id, null)).toBeNull();
  expect(await oneCollection(store, his, null)).toMatchObject({ saved: 0 });
});

test("nobody fills the list alone", async () => {
  for (let at = 0; at < MOST_COLLECTIONS; at++) await make(ann, `Collection ${at}`);
  await expect(make(ann, "One more")).rejects.toThrow(String(MOST_COLLECTIONS));
  const id = await make(bob);
  await store.insert(collectionTeam).values(Array.from({ length: MOST_TEAMS_IN }, (_, place) => ({ id: `team-${place}`, collectionId: id, testedId: "x", content: spirits(`Team ${place}`), place, note: "" })));
  await expect(add(bob, id, { shared: await shareTeam(bob) })).rejects.toThrow(String(MOST_TEAMS_IN));
});

test("ours have the best team for each map that somebody has played, and name the others", async () => {
  const known = await knownFor(game);
  const measured = await measuredFor(known);
  const knows: Knows = {
    file: async <K extends keyof Files>(name: K) => files[name as "maps"] as Files[K],
    // Without the leaderboards there is still what we have measured
    board: async () => Promise.reject(new Error("The database does not answer.")),
    overall: async () => ({ maps: [], ranked: [] }),
    game: async () => game,
    known: async () => known,
    measured: loadTeams,
    tested: async (id) => measured.teams.get(id)?.team,
  };
  const all = await ourCollections(knows);
  const cantha = all.find((it) => it.about.id === "vanquish-cantha")!;
  const { teams, missing } = cantha.about;
  // https://wiki.guildwars.com/wiki/Canthan_Vanquisher
  expect(teams.length + missing.length).toBe(33);
  expect(new Set(teams.map((it) => it.map)).size).toBe(teams.length);
  expect(teams.every((it) => it.result!.cleared > 0 && it.mode === "hard" && it.by === null)).toBe(true);
  expect(rowOf(cantha)).toMatchObject({ name: "Vanquish all of Cantha", by: null, teams: teams.length, changedAt: null });

  // Whoever wants to change it gets the same teams
  const id = await copyCollection(store, ann, linesOfOurs(cantha));
  const copy = (await oneCollection(store, id, ann))!;
  expect(copy.teams.map((it) => [it.name, it.map, it.mode])).toEqual(teams.map((it) => [it.name, it.map, "hard"]));
  const line = copy.teams[0]!;
  expect(await teamFrom(store, game, { tested: line.tested!, map: line.map, farm: null, mode: "hard" }, async (id) => measured.teams.get(id) ?? null)).toMatchObject({ content: { name: line.name } });
}, 120_000);

test("saving all teams keeps those that somebody already has, and leaves out the same ones", () => {
  const other = (name: string): Team => ({ ...spirits(name), members: team([player("monk")]).members });
  const names = (before: Team[], teams: Team[]) => newTeams(before, teams).map((it) => it.name);
  expect(names([], [spirits("A"), other("B")])).toEqual(["A", "B"]);
  expect(names([spirits("A")], [spirits("A"), other("B")])).toEqual(["B"]);
  // Another team with that name is not lost
  const before = [other("A")];
  const added = newTeams(before, [spirits("A")]);
  expect(added.map((it) => it.name)).toEqual(["A (2)"]);
  // And a second time nothing is new
  expect(names([...before, ...added], [spirits("A")])).toEqual([]);
  // Two different ones of one collection can have the same name as well
  expect(names([], [spirits("A"), other("A"), spirits("A")])).toEqual(["A", "A (2)"]);
});

import { beforeAll, beforeEach, expect, test } from "vitest";
import type { Team } from "../src/build-editor/team";
import type { Way } from "../src/route-planner/way";
import type { Who } from "../server/auth";
import { forget } from "../server/auth";
import { Limit } from "../server/limits";
import { copied, listShared, MOST_SHARED, oneShared, rate, rated, reportShared, share, sharing, takeBack } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { report, shared, user } from "../server/store/tables";
import { eq } from "drizzle-orm";
import { readBuild } from "../src/shared/builds";
import { heroesOf, readHeroes, withHeroes } from "../src/shared/heroes";
import { piecesOf } from "../src/shared/notes";
import { game, hero, held, player, runes, skill, team } from "./facts";

let store: Store;
beforeAll(async () => void (store = await openOwn()));
const who = (id: string, isAdmin = false): Who => ({ id, name: id.toUpperCase(), email: null, isAdmin });
const [ann, bob, carl, root] = [who("ann"), who("bob"), who("carl"), who("root", true)];
beforeEach(async () => {
  await store.delete(user);
  await store.insert(user).values([ann, bob, carl, root].map(({ id, name }) => ({ id, name, email: `${id}@mail.example` })));
});

const skilled = (name = "Spirits"): Team => ({ ...team([player("ritualist", { skills: [skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0, 0] })]), name });
const way = (name = "Short"): Way => ({ name, map: 239, mode: "hard", from: 51, steps: [{ name: "", parts: [{ do: "walk", points: [[1, 2]] }] }], isStill: false, team: skilled() });
const shareTeam = (by: Who, name?: string, note = "") => share(store, game, by.id, { kind: "team", content: skilled(name), note });
const names = async (me: string | null = null) => (await listShared(store, me, "team")).map((it) => it.name);

test("everybody sees what somebody shares, and a tool can open it again", async () => {
  const id = await shareTeam(ann, "  My \n Spirits ", "Stay behind the tank.");
  const [row] = await listShared(store, null, "team");
  expect(row).toMatchObject({ id, kind: "team", name: "My Spirits", by: "ANN", isMine: false, stars: null, ratings: 0, copies: 0, classes: [skilled().members[0]!.profession] });
  const one = await oneShared(store, id, null);
  expect(one).toMatchObject({ note: "Stay behind the tank.", own: null });
  expect((one!.content as Team).members).toEqual(skilled().members);
  // Nobody sees who it is, or their email
  expect(JSON.stringify([row, one])).not.toMatch(/mail\.example|"ann"/);

  const other = await share(store, game, ann.id, { kind: "way", content: way(), note: "" });
  expect((await oneShared(store, other, null))!.content).toEqual(way());
});

test("sharing it again under the same name changes it, and it keeps its stars", async () => {
  const id = await shareTeam(ann);
  await rate(store, bob, { id, stars: 4 });
  expect(await shareTeam(ann, "Spirits", "Better now.")).toBe(id);
  expect(await oneShared(store, id, bob)).toMatchObject({ note: "Better now.", stars: 4, own: 4 });
  // That of somebody else with the same name is another one
  expect(await shareTeam(bob)).not.toBe(id);
});

const bar = (...names: string[]) => Array.from({ length: 8 }, (_, at) => (names[at] ? skill(names[at]).id : 0));

test("builds for the player and for heroes are in two lists, and say nothing of whom they are from", async () => {
  const spirits = player("ritualist", { secondary: "paragon", skills: bar("Signet of Spirits", "Bloodsong"), points: { "Channeling Magic": 12 }, otherSets: [{ main: held("staff", "Channeling Magic"), off: null, uses: ["danger"], skills: [] }] });
  const id = await share(store, game, ann.id, { kind: "build", content: { name: " Signet \n of Spirits ", notes: "", member: spirits }, note: "Stay back." });
  const gwen = await share(store, game, ann.id, { kind: "hero", content: { name: "Panic", notes: "", member: hero("Gwen", { skills: bar("Panic") }) }, note: "" });

  expect(await listShared(store, null, "build")).toMatchObject([{ id, kind: "build", name: "Signet of Spirits", by: "ANN", map: 0, classes: ["ritualist"], bar: { secondary: "paragon", skills: bar("Signet of Spirits", "Bloodsong") } }]);
  expect(await listShared(store, null, "hero")).toMatchObject([{ id: gwen, name: "Panic", bar: { secondary: null, skills: bar("Panic") } }]);
  expect(await names()).toEqual([]);
  const one = await oneShared(store, id, null);
  expect(one).toMatchObject({ note: "Stay back.", teamId: null });
  expect(readBuild(game, one!.content, "build")).toEqual({ name: "Signet of Spirits", notes: "", member: spirits });
  expect(readBuild(game, (await oneShared(store, gwen, null))!.content, "hero")!.member).toMatchObject({ hero: null, name: "You", skills: bar("Panic") });

  // The same name again is a change, but a hero build with it is another one
  expect(await share(store, game, ann.id, { kind: "build", content: { name: "Signet of Spirits", notes: "", member: spirits }, note: "" })).toBe(id);
  expect(await share(store, game, ann.id, { kind: "hero", content: { name: "Signet of Spirits", notes: "", member: spirits }, note: "" })).not.toBe(id);
});

test("a team of heroes is in a list of its own, without the player", async () => {
  const panic = hero("Gwen", { skills: bar("Panic"), armor: runes("Superior Domination Magic") });
  const all = team([player("ritualist", { skills: bar("Signet of Spirits") }), panic, hero("Norgu", { skills: bar("Energy Surge") })], { name: "Two mesmers", notes: "For casters." });
  const id = await share(store, game, ann.id, { kind: "heroes", content: heroesOf(all), note: "Stay back." });
  expect(await listShared(store, null, "heroes")).toMatchObject([{ id, name: "Two mesmers", by: "ANN", map: 0, classes: ["mesmer", "mesmer"], bar: null }]);
  expect(await names()).toEqual([]);
  const one = (await oneShared(store, id, null))!;
  expect(one).toMatchObject({ note: "Stay back.", teamId: null });
  expect(JSON.stringify(one.content)).not.toContain("ritualist");

  // Whoever takes them keeps the own build and the map
  const own = team([player("monk", { skills: bar("Word of Healing") }), hero("Dunkoro")], { name: "Mine", map: 239, mode: "normal" });
  const taken = withHeroes(own, readHeroes(game.basics, one.content)!);
  expect(taken).toEqual({ ...own, name: "Two mesmers", notes: "For casters.", members: [own.members[0], ...all.members.slice(1)] });
});

test("heroes that nobody could use are not shared", async () => {
  const shareHeroes = (...heroes: unknown[]) => share(store, game, ann.id, { kind: "heroes", content: { name: "Bad", notes: "", heroes }, note: "" });
  await expect(shareHeroes()).rejects.toThrow("no hero");
  await expect(shareHeroes(player("monk", { skills: bar("Word of Healing") }))).rejects.toThrow("no hero");
  await expect(shareHeroes(hero("Gwen"), hero("Norgu"))).rejects.toThrow("None of these heroes has a skill");
  await expect(shareHeroes(hero("Norgu", { skills: bar("Panic") }), hero("Gwen", { skills: bar("Energy Surge", "Cry of Pain") }))).rejects.toThrow("Gwen cannot use Cry of Pain");
  await expect(share(store, game, ann.id, { kind: "heroes", content: null, note: "" })).rejects.toThrow("no hero");
  // Seven are the most, and nobody comes twice
  const many = ["Gwen", "Gwen", "Norgu", "Dunkoro", "Tahlkora", "Koss", "Melonni", "Olias", "Xandra"].map((it) => hero(it, { skills: bar("Panic") }));
  const id = await shareHeroes(...many);
  expect((await oneShared(store, id, null))!.classes).toHaveLength(7);
});

test("a build that nobody could use is not shared", async () => {
  const shareBuild = (kind: "build" | "hero", member: unknown) => share(store, game, ann.id, { kind, content: { name: "Bad", notes: "", member }, note: "" });
  await expect(shareBuild("build", player("ritualist"))).rejects.toThrow("no skill");
  await expect(shareBuild("build", { ...player("ritualist"), profession: "jester" })).rejects.toThrow("read");
  await expect(shareBuild("build", null)).rejects.toThrow("read");
  // https://wiki.guildwars.com/wiki/PvE-only_skill: heroes cannot use them
  const cry = { skills: bar("Energy Surge", "Cry of Pain") };
  await expect(shareBuild("hero", hero("Gwen", cry))).rejects.toThrow("A hero cannot use Cry of Pain");
  await shareBuild("build", player("mesmer", cry));
});

test("only pages of the two wikis become links in what somebody writes", () => {
  const page = "https://gwpvx.fandom.com/wiki/Build:Me/any_Energy_Surge";
  expect(piecesOf(`From ${page}. It is good.`)).toEqual(["From ", page, ". It is good."]);
  for (const bad of ["https://example.com/wiki/A", "https://gwpvx.fandom.com.example.com/wiki/A", "javascript:alert(1)", "https://example.com/?https:gwpvx.fandom.com/wiki/A"]) expect(piecesOf(bad)).toEqual([bad]);
});

test("what no tool could open is not shared", async () => {
  const empty = { ...skilled(), members: [player("ritualist")] };
  await expect(share(store, game, ann.id, { kind: "team", content: empty, note: "" })).rejects.toThrow("skill");
  await expect(share(store, game, ann.id, { kind: "team", content: { members: "all" }, note: "" })).rejects.toThrow("read");
  await expect(share(store, game, ann.id, { kind: "way", content: { ...way(), steps: [] }, note: "" })).rejects.toThrow("steps");
  await expect(shareTeam(ann, "\u200b\u202e")).rejects.toThrow("name");
  const strange = { ...skilled(), notes: "a\0b", script: "<script>" };
  const id = await share(store, game, ann.id, { kind: "team", content: strange, note: "" });
  expect((await oneShared(store, id, null))!.content).toMatchObject({ notes: "ab" });
  expect(JSON.stringify(await oneShared(store, id, null))).not.toContain("script");
  expect(sharing.safeParse({ kind: "team", content: { a: "x".repeat(70_000) }, note: "" }).success).toBe(false);
});

test("one friend with five stars does not beat many with four", async () => {
  const [friend, many] = [await shareTeam(ann, "Friend"), await shareTeam(ann, "Many")];
  await rate(store, bob, { id: friend, stars: 5 });
  for (const it of [bob, carl, root]) await rate(store, it, { id: many, stars: 5 });
  await rate(store, bob, { id: many, stars: 4 });
  await shareTeam(ann, "Nobody rated it");
  expect(await names()).toEqual(["Many", "Friend", "Nobody rated it"]);
  const [first] = await listShared(store, null, "team");
  expect(first).toMatchObject({ ratings: 3, stars: expect.closeTo(14 / 3) });

  await rate(store, bob, { id: friend, stars: null });
  expect(await oneShared(store, friend, bob)).toMatchObject({ stars: null, ratings: 0 });
  await expect(rate(store, ann, { id: many, stars: 5 })).rejects.toThrow("yours");
  for (const stars of [0, 6, 2.5]) expect(rated.safeParse({ id: many, stars }).success).toBe(false);
});

test("what an admin has hidden is only there for its owner and for admins", async () => {
  const id = await shareTeam(ann);
  await reportShared(store, bob, { id, why: "This is an advertisement." });
  await reportShared(store, bob, { id, why: "This really is one." });
  expect((await store.select().from(report)).map((it) => it.why)).toEqual(["This really is one."]);
  await store.update(shared).set({ isHidden: true }).where(eq(shared.id, id));
  expect(await names()).toEqual([]);
  expect(await oneShared(store, id, null)).toBeNull();
  expect(await oneShared(store, id, bob)).toBeNull();
  expect(await oneShared(store, id, ann)).toMatchObject({ isHidden: true, isMine: true });
  expect(await oneShared(store, id, root)).toMatchObject({ isHidden: true });
  await expect(rate(store, bob, { id, stars: 5 })).rejects.toThrow("not there");
});

test("only the owner takes something back, and all of it goes with the account", async () => {
  const id = await shareTeam(ann);
  await copied(store, id);
  await copied(store, id);
  await takeBack(store, bob.id, id);
  expect(await oneShared(store, id, null)).toMatchObject({ copies: 2 });
  await takeBack(store, ann.id, id);
  expect(await names()).toEqual([]);

  const his = await shareTeam(bob);
  await rate(store, ann, { id: his, stars: 1 });
  await forget(store, ann.id);
  expect(await oneShared(store, his, null)).toMatchObject({ ratings: 0 });
  await forget(store, bob.id);
  expect(await names()).toEqual([]);
});

test("nobody fills the list alone", async () => {
  for (let at = 0; at < MOST_SHARED; at++) await shareTeam(ann, `Team ${at}`);
  await expect(shareTeam(ann, "One more")).rejects.toThrow(String(MOST_SHARED));
  expect(await names()).toHaveLength(MOST_SHARED);
  // Changing one is still possible
  await shareTeam(ann, "Team 1", "new");
});

test("a limit counts for each one, and begins anew after its time", () => {
  const limit = new Limit(2, 1);
  expect([limit.allows("a", 1, 0), limit.allows("a", 1, 1), limit.allows("a", 1, 2)]).toEqual([true, true, false]);
  expect(limit.allows("b", 1, 2)).toBe(true);
  expect(limit.allows("b", 5, 3)).toBe(false);
  expect(limit.allows("a", 1, 60_001)).toBe(true);
});

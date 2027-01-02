import { beforeAll, beforeEach, expect, test } from "vitest";
import { knownFor, namesOfKnown } from "../server/known";
import { collect, idOfTeam } from "../server/leaderboard";
import { share } from "../server/shared";
import { openOwn, type Store } from "../server/store/open";
import { tested, user } from "../server/store/tables";
import { HandedOut, workFor, type Asking } from "../server/work";
import type { Known } from "../src/team-finder/known";
import { randomFrom } from "../src/team-finder/change";
import type { Outcome, Work } from "../src/leaderboard/leaderboard";
import { candidates } from "../src/measured/known";
import { game, player, skill, team } from "./facts";

let store: Store;
let known: Known;
beforeAll(async () => {
  store = await openOwn();
  known = await knownFor(game);
});
beforeEach(async () => {
  await store.delete(tested);
  await store.delete(user);
});

const HERE = { map: 239, mode: "hard" as const };
const good: Outcome = { isCleared: true, seconds: 1_500, deaths: 0, left: 0 };
const bad: Outcome = { isCleared: false, seconds: 900, deaths: 8, left: 40 };
const ask = (more: Partial<Asking> = {}) => workFor({ store, known, version: "v1", out: new HandedOut(), runs: 12, at: HERE, random: randomFrom(1), ...more });
const send = (work: Work, of: (id: string) => Outcome, version = "v1") =>
  collect(store, game, version, "bob", { version, map: work.map, farm: null, mode: work.mode, teams: work.jobs.map(({ team, seed }) => ({ team, runs: [{ seed, ...of(idOfTeam(team)) }] })) });
const idsOf = (work: Work | null) => [...new Set(work!.jobs.map((it) => idOfTeam(it.team)))];

test("where nobody has played, the known teams get a first look", async () => {
  const work = (await ask())!;
  expect(work).toMatchObject({ map: 239, mode: "hard" });
  expect(work.jobs).toHaveLength(12);
  expect(idsOf(work)).toHaveLength(6);
  const names = namesOfKnown(known);
  for (const { team, seed } of work.jobs) {
    expect(names.get(idOfTeam(team))!.name).toBe(team.name);
    expect(team).toMatchObject({ map: 239, mode: "hard" });
    expect([1_001, 1_002]).toContain(seed);
  }
});

test("a shared team gets a look too, and one that is known already does not get two", async () => {
  await store.insert(user).values({ id: "ann", name: "Ann", email: "ann@mail.example" });
  const mine = { ...team([player("ritualist", { skills: [skill("Signet of Spirits").id, 0, 0, 0, 0, 0, 0, 0] })]), name: "Alone", map: 239 };
  const same = candidates(game, known.presets, 239)[0]!.team;
  for (const content of [mine, { ...same, name: "The same" }]) await share(store, game, "ann", { kind: "team", content, note: "" });
  const names = (await ask({ runs: 400 }))!.jobs.map((it) => it.team.name);
  expect(names).toContain("Alone");
  expect(names).not.toContain("The same");
});

test("two who help at the same time do not play the same", async () => {
  const out = new HandedOut(1_000);
  const keys = (work: Work | null) => work!.jobs.map((it) => `${idOfTeam(it.team)} ${it.seed}`);
  const first = keys(await ask({ out, now: 0 }));
  expect(keys(await ask({ out, now: 10 })).filter((it) => first.includes(it))).toEqual([]);
  // Unless the first one has left
  expect(keys(await ask({ out, now: 2_000 }))).toEqual(first);
});

test("whoever does well plays more, and in the end something new is tried", async () => {
  const winner = idsOf(await ask())[2]!;
  let last: Work | null = null;
  const rounds = new Map<string, number>();
  const names = namesOfKnown(known);
  const isNew = ({ team }: Work["jobs"][number]) => !names.has(idOfTeam(team));
  for (let round = 0; round < 60; round++) {
    last = await ask({ runs: 40 });
    for (const { team } of last!.jobs) rounds.set(idOfTeam(team), (rounds.get(idOfTeam(team)) ?? 0) + 1);
    await send(last!, (id) => (id === winner ? good : bad));
    if (last!.jobs.some(isNew)) break;
  }
  expect(rounds.get(winner)).toBe(30);
  expect([...rounds].filter(([id, runs]) => names.has(id) && runs === 2).length).toBeGreaterThan(5);
  expect(last!.jobs.some(isNew)).toBe(true);
}, 60_000);

test("it goes where the least is known", async () => {
  const first = (await ask({ at: null }))!;
  await send(first, () => good);
  const second = (await ask({ at: null }))!;
  expect([second.map, second.mode]).not.toEqual([first.map, first.mode]);
  // Also if the results are not there yet
  const out = new HandedOut();
  const places = new Set<string>();
  for (let round = 0; round < 5; round++) {
    const work = (await ask({ at: null, out }))!;
    places.add(`${work.map} ${work.mode}`);
  }
  expect(places.size).toBe(5);
});

test("whoever helps in missions gets nothing else, one mission after the other", async () => {
  const missions = game.facts.maps.filter((it) => it.isMission).map((it) => it.id);
  const out = new HandedOut();
  const places = new Set<string>();
  for (let round = 0; round < missions.length * 2; round++) {
    const work = (await ask({ at: "missions", out }))!;
    expect(missions).toContain(work.map);
    places.add(`${work.map} ${work.mode}`);
  }
  expect(places.size).toBe(missions.length * 2);
});

test("after a change of the simulation, the best teams from before come first", async () => {
  const work = (await ask({ runs: 2 }))!;
  const [first] = idsOf(work);
  const { team } = work.jobs[0]!;
  await collect(store, game, "v1", null, { version: "v1", ...HERE, farm: null, teams: [{ team, runs: Array.from({ length: 6 }, (_, at) => ({ seed: 1_001 + at, ...good })) }] });
  const next = (await ask({ version: "v2", runs: 5 }))!;
  expect(idsOf(next)).toEqual([first]);
  expect(next.jobs.map((it) => it.seed)).toEqual([1_001, 1_002, 1_003, 1_004, 1_005]);
});

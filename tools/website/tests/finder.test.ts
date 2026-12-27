import { expect, test } from "vitest";
import type { Run } from "../src/build-editor/runs";
import type { Member, Team } from "../src/build-editor/team";
import { costOf, isSurelyLower, joined, NOTHING, resultOf } from "../src/measured/results";
import { changed, randomFrom, signOf, type Pool } from "../src/team-finder/change";
import { cast, fit, isFitting } from "../src/team-finder/fit";
import { EVERYTHING, inAddress, readHave, type Have } from "../src/team-finder/have";
import { leftIn, leftInAll, ranked, ROUNDS, tryAll, tryChanges, withRun, type Entry, type Job, type Play } from "../src/team-finder/search";
import { game, hero, member, player, run, skill, team } from "./facts";

const have = (more: Partial<Have> = {}): Have => ({ ...EVERYTHING, ...more });
const NONE: ReadonlySet<string> = new Set();
const bar = (...names: string[]) => Array.from({ length: 8 }, (_, at) => (names[at] ? skill(names[at]).id : 0));
const names = (all: Member[] | { class: string; count: number }) => (Array.isArray(all) ? all.map((it) => it.name) : all);

// What somebody has

test("a link says what its sender has", () => {
  const mine = have({ classes: ["monk", "mesmer"], without: ["miku", "ghost-of-althea"], mercenaries: 0, pve: false, onlyMine: true });
  const address = Object.entries(inAddress(mine)).map(([name, value]) => `${name}=${value}`);
  expect(readHave(`?map=bay&${address.join("&")}`)).toEqual(mine);
  // What everybody has is not worth a word
  expect(Object.values(inAddress(EVERYTHING)).every((it) => it === null)).toBe(true);
  expect(readHave("?mercenaries=99").mercenaries).toBe(8);
});

// The team for it

test("a hero that is missing is replaced by one of the same class, and then by a mercenary", () => {
  const builds = [hero("Gwen"), hero("Norgu"), hero("Livia")];
  expect(names(cast(game, builds, have()))).toEqual(["Gwen", "Norgu", "Livia"]);
  expect(names(cast(game, builds, have({ without: ["gwen"] })))).toEqual(["Ghost of Althea", "Norgu", "Livia"]);
  expect(names(cast(game, builds, have({ without: ["gwen", "ghost-of-althea"] })))).toEqual(["Mercenary Hero 1", "Norgu", "Livia"]);
  expect(cast(game, builds, have({ without: ["gwen", "ghost-of-althea"], mercenaries: 0 }))).toEqual({ class: "mesmer", count: 2 });
  // A mercenary of the known team is not needed if somebody of the class is free
  expect(names(cast(game, [hero("Mercenary Hero 1", { profession: "mesmer" })], have({ mercenaries: 0 })))).toEqual(["Norgu"]);
});

const surge = hero("Gwen", { skills: bar("Energy Surge") });
const known = { key: "all", team: team([player("paragon", { skills: bar('"Stand Your Ground!"') }), surge], { name: "All" }) };
const monk = { key: "nun", name: "Angry nun", member: player("monk", { skills: bar("Smite Hex") }) };

test("a class one does not play is replaced by the best build for one's own", () => {
  const as = (it: Partial<Have>, mine = NONE) => fit(game, known, have(it), mine, [{ ...monk, key: "ray", name: "Ray", member: player("monk", { skills: bar("Ray of Judgment", "Radiation Field") }) }, monk]);
  expect(as({})).toMatchObject({ key: "all", isMeasured: true });
  // Radiation Field is only for PvE, so without such skills it is the second build
  expect(as({ classes: ["monk"] })).toMatchObject({ key: "all+ray", from: "all", name: "All, with Ray", isMeasured: false });
  expect(as({ classes: ["monk"], pve: false })).toMatchObject({ key: "all+angry-nun" });
  expect(as({ classes: ["ranger"] })).toMatchObject({ why: "no build for you" });
  expect(as({ onlyMine: true })).toMatchObject({ why: "needs Energy Surge" });
  expect(isFitting(as({ onlyMine: true }, new Set(["energy-surge"])))).toBe(true);
});

// Changes

test("a change keeps the team allowed, and says what it is", () => {
  const start = team([player("mesmer"), hero("Gwen", { skills: bar("Energy Surge", "Mistrust"), points: { "Domination Magic": 12 } }), hero("Livia", { skills: bar("Death Nova"), points: { "Death Magic": 12 } })]);
  const pool: Pool = {
    players: [monk],
    heroes: [
      { name: "another mesmer", member: hero("Norgu", { skills: bar("Energy Surge", "Shatter Hex", "Empathy"), points: { "Domination Magic": 12 } }) },
      { name: "a monk", member: hero("Ogden", { skills: bar("Word of Healing"), points: { "Healing Prayers": 12 } }) },
    ],
  };
  const all = new Map<string, Team>();
  const random = randomFrom(1);
  for (let times = 0; times < 2_000; times++) {
    const next = changed(game, start, pool, { have: have({ classes: ["monk"] }), mine: NONE, canHave: (it) => it !== "Word of Healing" }, random);
    if (next) all.set(next.words, next.team);
  }
  const words = [...all.keys()];
  expect(words).toContain("You with Angry nun");
  expect(words).toContain("Gwen with Shatter Hex for Mistrust");
  // Nobody has this elite, a second elite is not allowed, and Livia has no ranks for it
  expect(words.filter((it) => /monk|Energy Surge for|Livia with (Shatter|Empathy)/.test(it))).toEqual([]);
  for (const it of all.values()) expect(it.members.filter((own, at) => signOf(team([own])) !== signOf(team([start.members[at]!])))).toHaveLength(1);
});

test("who of a class the heroes are makes no other team", () => {
  expect(signOf(team([player("monk"), surge]))).toBe(signOf(team([player("monk"), hero("Norgu", { skills: [...surge.skills].reverse() })])));
});

// Results

test("results of two sorts of runs go together by how many there are", () => {
  const a = { runs: 3, cleared: 2, deaths: 1, seconds: 100, left: 4 };
  // Deaths (3 * 1 + 1 * 5) / 4, left (3 * 4 + 0) / 4, and time (2 * 100 + 1 * 400) / 3
  expect(joined(a, { runs: 1, cleared: 1, deaths: 5, seconds: 400, left: 0 })).toEqual({ runs: 4, cleared: 3, deaths: 2, seconds: 200, left: 3 });
  expect(joined(a, NOTHING)).toEqual(a);
  expect(resultOf(run({ error: "the party was wiped", left: 7, members: [member({ deaths: 2 })] }))).toEqual({ runs: 1, cleared: 0, deaths: 2, seconds: null, left: 7 });
  // 60 seconds, 2 deaths for 60 each, and 1,800 with 7 foes for 30 each
  expect(costOf(run({ seconds: 60, members: [member({ deaths: 2 })] }))).toBe(180);
  expect(costOf(run({ seconds: 60, error: "the party was wiped", left: 7, members: [member({ deaths: 2 })] }))).toBe(2_190);
});

test("a little less can be chance, and much less is not", () => {
  expect(isSurelyLower([90, 110, 95, 105], [100, 104, 96, 101])).toBe(false);
  expect(isSurelyLower([50, 55, 52, 48], [100, 104, 96, 101])).toBe(true);
  expect(isSurelyLower([1], [100, 100])).toBe(false);
});

// The search

const entry = (key: string, more: Partial<Entry> = {}): Entry => ({ key, name: key, team: team([player("monk", { name: key })]), known: NOTHING, hint: NOTHING, own: NOTHING, costs: [], changes: [], ...more });
/** Every run of a team takes as long as `seconds` says, and a little more or less. */
const playing = (seconds: (job: Job) => number) => {
  const jobs: Job[] = [];
  const play: Play = async (all, hear) => {
    for (const job of all) {
      jobs.push(job);
      hear(job, run({ seconds: seconds(job) + (job.seed % 3) }));
    }
  };
  return { jobs, play };
};

test("all teams play a little, and the better ones more often", async () => {
  // t10 is the fastest, and t0 has been measured already
  let entries = Array.from({ length: 30 }, (_, at) => entry(`t${at}`, at === 0 ? { known: { runs: 10, cleared: 10, deaths: 0, seconds: 1_000, left: 0 } } : {}));
  const { jobs, play } = playing((job) => 100 + 10 * Math.abs(Number(job.key.slice(1)) - 10));
  expect(leftIn(ROUNDS[0]!, entries)).toHaveLength(29 * 3);
  await tryAll(() => entries, play, (job, own) => (entries = entries.map((it) => (it.key === job.key ? withRun(it, own) : it))), new AbortController().signal);
  const played = Map.groupBy(jobs, (it) => it.key);
  expect(ranked(entries).slice(0, 5).map((it) => it.key).sort()).toEqual(["t10", "t11", "t12", "t8", "t9"]);
  expect(played.get("t10")).toHaveLength(50);
  expect(played.get("t13")).toHaveLength(10);
  expect(played.get("t29")).toHaveLength(3);
  expect(played.has("t0")).toBe(false);
  // Each run is another one, and none of them is one of those that were measured
  expect(new Set(played.get("t10")!.map((it) => it.seed)).size).toBe(50);
  expect(jobs.every((it) => it.seed > 10)).toBe(true);
  expect(leftInAll(entries)).toBe(0);
  // Whoever has played nothing yet comes last, and among those the one with the better hint first
  const good = { runs: 1, cleared: 1, deaths: 0, seconds: 9, left: 0 };
  expect(ranked([entry("a"), entry("b", { hint: good }), entry("c", { own: { ...good, cleared: 0 } })]).map((it) => it.key)).toEqual(["c", "b", "a"]);
});

test("a change stays only if it is surely better, and the next one builds on it", async () => {
  const skills = ["Shatter Hex", "Empathy", "Backfire"].map((it) => skill(it).id);
  // The second change saves 50 seconds, the third one 2, which can be chance, and the first one costs 50
  const seconds = (it: Team) => 1_000 + (it.members[0]!.skills.includes(skills[0]!) ? 50 : 0) - (it.members[0]!.skills.includes(skills[1]!) ? 50 : 0) - (it.members[0]!.skills.includes(skills[2]!) ? 0.5 : 0);
  const { jobs, play } = playing((job) => seconds(job.team));
  let next = 0;
  const change = (it: Team) => {
    const at = next++ % 3;
    const [own] = it.members;
    return own!.skills.includes(skills[at]!) ? null : { team: { ...it, members: [{ ...own!, skills: own!.skills.with(at, skills[at]!) }] }, words: `change ${at}` };
  };
  const found: Entry[] = [];
  const heard: Run[] = [];
  await tryChanges(entry("first"), { change, play, hear: (_, run) => heard.push(run), tell: () => {}, found: (it) => found.push(it), atOnce: 1 }, new AbortController().signal);
  expect(found.map((it) => it.changes)).toEqual([["change 1"]]);
  expect(found[0]).toMatchObject({ name: "first, changed", own: { runs: 10 } });
  // The best ones play 20 times: the first one, and the other half of the runs of the second one
  expect(heard).toHaveLength(30);
  // A change that is slower in its first three runs is dropped
  expect(jobs.filter((it) => it.team.members[0]!.skills[0] === skills[0] && !it.team.members[0]!.skills.includes(skills[1]!))).toHaveLength(3);
});

test("it ends when somebody stops it", async () => {
  const stop = new AbortController();
  const play: Play = async (_, __, signal) => {
    stop.abort(new Error("stopped"));
    signal.throwIfAborted();
  };
  await expect(tryAll(() => [entry("a")], play, () => {}, stop.signal)).rejects.toThrow("stopped");
});

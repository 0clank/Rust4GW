import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, test } from "vitest";
import type { Foe, Run } from "../src/build-editor/runs";
import { endOf as endOfRun, healthOf, killedIn, legAt, nameOfWanted, pieces, usualRun, verdictOf } from "../src/route-planner/result";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { me, meIs, NOBODY } from "../src/account/me";
import { MakeBot } from "../src/route-planner/bot";
import { changed, endOf, exitStep, placeBefore, placeFor } from "../src/route-planner/change";
import { FILES } from "../src/route-planner/examples";
import { drawn, fromBot, legsOf, placesOf, readWay, secondsOf, toBot, type Part, type Point, type Step, type Way } from "../src/route-planner/way";
import { entrancesFrom } from "../server/database";
import { fight, game, hero, player, run, team } from "./facts";

const home = resolve(import.meta.dirname, "../../..");
const mantids = JSON.parse(readFileSync(resolve(home, "bots/farms/mantids.json"), "utf8")) as { actions: Record<string, unknown>[] };
const MAPS = [{ id: 239, name: "Wajjun Bazaar" }];
const entrance = { outpost: 216, name: "Nahpui Quarter", out: [-21_656, 13_762] as [number, number], back: [9_064, -20_030] as [number, number] };

const wayOf = (steps: Step[], more: Partial<Way> = {}): Way => ({
  name: "Test",
  map: 239,
  mode: "hard",
  from: 216,
  isStill: false,
  team: team([player("ranger"), hero("General Morgahn")]),
  steps,
  ...more,
});
const step = (...parts: Part[]): Step => ({ name: "", parts });

describe("a way as a bot", () => {
  test("a bot that is opened and saved again does the same", () => {
    const { way, party } = fromBot(mantids, MAPS);
    expect(way).toMatchObject({ name: "Mantids", map: 239, mode: "hard", from: 216, isStill: true });
    // What the notes of the bot say, one after the other
    expect(way.steps.map((it) => it.name)).toEqual([
      "The shouts that make faster",
      "Running to the mantids",
      "Getting ready",
      "Shadow Form",
      "The hero stays behind",
      "Pulling the first group",
      "Pulling the second group",
      "Pulling the third group",
      "To where the monks come close too",
      "Shadow Form again",
      "Bringing them together",
      "Killing them",
      "Picking up the loot",
      "Opening chests",
    ]);
    expect(party.map((it) => [it.hero, it.build])).toEqual([
      [null, "OgcTYxr+5B5ozOgFHCIuT4AdAA"],
      ["General Morgahn", "OQijEqmMKODbe8OmEbi7x3YWMA"],
    ]);
    const { bot, stepOf } = toBot(game, wayOf(way.steps, { isStill: true }), entrance);
    const [leaves, ...actions] = bot.actions as Record<string, unknown>[];
    expect(leaves).toEqual({ do: "leave_outpost", map: 239, way: [[-21_656, 13_762]], back: [[9_064, -20_030]] });
    expect(actions).toEqual(mantids.actions.slice(1));
    expect(bot).toMatchObject({ start: 216, mode: "hard", ends_with_death: true, party: { team: "bot", heroes: [{ hero: "General Morgahn", disabled_skills: "all" }] } });
    // The first action is the way out of the outpost, and the first step has four
    expect([stepOf[1], stepOf[2], stepOf[5], stepOf[6], stepOf.length]).toEqual([undefined, 0, 0, 1, mantids.actions.length + 1]);
  });

  test("options become what the bot understands", () => {
    const steps = [
      step({ do: "walk", points: [[1, 2]], within: 2, heal: { slot: 3, below: 50 } }),
      step({ do: "wait", seconds: 5, until: 250 }, { do: "fight", at: [5, 6] }),
      step({ do: "skill", who: 1, slot: 4 }, { do: "skill", who: 1, slot: 2, onYou: true, after: 0 }, { do: "come" }),
    ];
    const { bot } = toBot(game, wayOf(steps, { mode: "normal" }), entrance, 1.24);
    expect(bot).toMatchObject({ start: 216, mode: "normal", duration: 1.2 });
    expect((bot.actions as unknown[]).slice(1)).toEqual([
      { do: "run_past", points: [[1, 2]], precision: 2, heal: { slot: 3, below: 50 } },
      { do: "pause", seconds: 5, until_foes_within: 250 },
      { do: "clear", at: [5, 6] },
      { do: "hero_skill", hero: 1, slot: 4 },
      { do: "hero_skill", hero: 1, slot: 2, target: "player", after: 0 },
      { do: "unflag" },
    ]);
    // The hero leaves the skills of the steps alone
    expect(bot.party).toMatchObject({ heroes: [{ disabled_skills: [2, 4] }] });
    const { bot: alone } = toBot(game, wayOf([], { team: team([player("monk")]) }), entrance);
    expect(alone.party).toEqual({ team: "none" });
  });

  test("a bot that does more than a way can is refused with the reason", () => {
    const bot = (...actions: object[]) => ({ ...mantids, actions: [mantids.actions[0], ...actions] });
    expect(() => fromBot(bot({ do: "talk", at: [0, 0] }), MAPS)).toThrow('action 2 of this file, "talk"');
    expect(() => fromBot(bot({ do: "hero_skill", hero: 2, slot: 1 }), MAPS)).toThrow("action 2");
    expect(() => fromBot({ ...mantids, actions: [] }, MAPS)).toThrow("leaving an outpost");
    expect(() => fromBot([1, 2], MAPS)).toThrow("not the file of a way");
  });

  test("each farm that is a way is an example", () => {
    const farms = readdirSync(resolve(home, "bots/farms")).filter((it) => it.endsWith(".json")).map((it) => JSON.parse(readFileSync(resolve(home, "bots/farms", it), "utf8")) as unknown);
    const isWay = (farm: unknown) => {
      try {
        fromBot(farm, MAPS);
        return true;
      } catch (error) {
        // The map of a new one is not in MAPS
        return String(error).includes("leaving an outpost") && (farm as typeof mantids).actions?.[0]?.do === "leave_outpost";
      }
    };
    expect(FILES).toEqual(farms.filter(isWay));
  });

  test("a broken link is no way", () => {
    const way = wayOf([step({ do: "pull", at: [1, 2], range: "earshot" })]);
    expect(readWay(game, JSON.parse(JSON.stringify(way)))).toEqual(way);
    expect(readWay(game, { ...way, steps: [step({ do: "pull", at: [1], range: "earshot" } as unknown as Part)] })).toBeNull();
    expect(readWay(game, { ...way, steps: [step({ do: "pull", at: [1, 2], range: "toString" } as unknown as Part)] })).toBeNull();
    // There is only one hero
    expect(readWay(game, { ...way, steps: [step({ do: "skill", who: 2, slot: 1 })] })).toBeNull();
    expect(readWay(game, { ...way, steps: [{ name: "", parts: [] }] })).toBeNull();
    expect(readWay(game, null)).toBeNull();
  });

  test("a step without a place happens where the one before it ended", () => {
    const steps = [step({ do: "loot", rounds: 1 }), step({ do: "walk", points: [[1, 1], [2, 2]] }), step({ do: "wait", seconds: 1 }), step({ do: "pull", at: [9, 9], range: 100 })];
    expect(placesOf(steps, [0, 0])).toEqual([[0, 0], [2, 2], [2, 2], [9, 9]]);
    expect(drawn(steps, [0, 0])).toEqual([[0, 0], [1, 1], [2, 2], [9, 9]]);
  });
});

test("only admins can make a bot out of a way", () => {
  const way = wayOf([step({ do: "walk", points: [[1, 2]] })]);
  const shown = () => renderToStaticMarkup(createElement(MakeBot, { game, way, entrance, seconds: 60, said: () => {} }));
  const user = { id: "ann", name: "Ann", email: null, isAdmin: false };
  expect(shown()).toBe("");
  meIs({ ...me(), user });
  expect(shown()).toBe("");
  meIs({ ...me(), user: { ...user, isAdmin: true } });
  expect(shown()).toContain("Save as a file");
  meIs(NOBODY);
});

test("a way that nobody has played takes as long as walking it and waiting", () => {
  // 2,880 at 288 in a second, and there and back again
  const steps = [step({ do: "walk", points: [[0, 1_440], [0, 2_880]] }, { do: "wait", seconds: 3 }), step({ do: "loot", rounds: 1 }, { do: "fight", at: [0, 0] })];
  expect(secondsOf({ map: 239, steps }, [0, 0])).toBe(23);
});

describe("a way over several maps", () => {
  // connections.txt: 238 -20004 7332 236 16860 1188
  const exit: Part = { do: "exit", at: [16_860, 1_188], map: 238 };
  const back: Part = { do: "exit", at: [-20_004, 7_332], map: 236 };
  const steps = [step({ do: "walk", points: [[1, 2]] }), step({ do: "walk", points: [[3, 4]] }, exit), step({ do: "pull", at: [5, 6], range: "area" })];
  const way = wayOf(steps, { map: 236, from: 251 });

  test("each map has its own steps and begins behind the exit", () => {
    expect(legsOf(way)).toEqual([
      { map: 236, first: 0, steps: steps.slice(0, 2), start: null },
      { map: 238, first: 2, steps: steps.slice(2), start: [-20_004, 7_332] },
    ]);
    // There and back again, and nothing is done there
    expect(legsOf({ map: 236, steps: [step(exit), step(back)] }).map((it) => [it.map, it.first, it.steps.length])).toEqual([[236, 0, 1], [238, 1, 1], [236, 2, 0]]);
  });

  test("a bot that is opened and saved again takes the same exits", () => {
    const { bot, stepOf } = toBot(game, way, entrance);
    const actions = bot.actions as Record<string, unknown>[];
    expect(actions[3]).toEqual({ do: "exit", at: [16_860, 1_188], map: 238 });
    expect(stepOf).toEqual([undefined, undefined, 0, 1, 1, 2]);
    // Notes that are the same on both sides of an exit do not make one step of both maps
    const noted = { ...mantids, actions: [{ do: "leave_outpost", map: "KINYA_PROVINCE" }, ...actions.slice(1).map((it) => ({ ...it, note: "Running" }))] };
    (noted.actions[3] as Record<string, unknown>).map = "SUNQUA_VALE";
    const names = [{ id: 236, name: "Kinya Province" }, { id: 238, name: "Sunqua Vale" }];
    const opened = fromBot(noted, names).way;
    expect(legsOf(opened).map((it) => [it.map, it.steps.length])).toEqual([[236, 1], [238, 1]]);
    expect(() => fromBot({ ...noted, actions: [noted.actions[0], { do: "exit", at: [0, 0], map: 251 }] }, names)).toThrow("into an outpost");
    expect(() => fromBot({ ...noted, actions: [noted.actions[0], { do: "exit", at: [0, 0], map: 238, part: true }] }, names)).toThrow('"exit"');
  });

  test("nobody can go where no exit leads", () => {
    const kept = (steps: Step[]) => readWay(game, JSON.parse(JSON.stringify({ ...way, steps })));
    expect(kept(steps)).toEqual(way);
    expect(kept([step({ ...exit, map: 239 } as Part)])).toBeNull();
    expect(kept([step(exit), step(exit)])).toBeNull();
    expect(kept([step(exit, { do: "come" })])).toBeNull();
    expect(kept([1, 2, 3].flatMap(() => [step(exit), step(back)]))).toBeNull();
  });

  test("a bot has time for a long way before it gives up", () => {
    // 288 a second: 10 minutes. Twice of it, and a minute for the fight
    const long = [step({ do: "walk", points: [[entrance.back[0], entrance.back[1] + 288 * 600]] }, { do: "fight", at: [entrance.back[0], entrance.back[1] + 288 * 600] })];
    expect(toBot(game, wayOf(long), entrance).bot.duration).toBe(21);
    expect(toBot(game, wayOf([step({ do: "come" })]), entrance).bot.duration).toBe(2);
  });

  /** Straight ahead, but around a corner at 0, 0. */
  const walkTo = (_: Point, to: Point): Point[] => [[0, 0], to];
  const first = () => legsOf(way)[0]!;

  test("the walk to an exit ends where it is only straight ahead", () => {
    const [walk, last] = exitStep([500, 500], { at: [0, 4_000], map: 238 }, walkTo).parts;
    expect(last).toEqual({ do: "exit", at: [0, 4_000], map: 238 });
    const [corner, stop] = (walk as Part & { do: "walk" }).points;
    expect([corner, stop![0]]).toEqual([[0, 0], 0]);
    // 1,500 before it
    expect(Math.abs(stop![1] - 2_500)).toBeLessThan(5);
    // Close to it, walking would already lead through it
    expect(exitStep([1_000, 0], { at: [0, 200], map: 238 }, walkTo).parts).toEqual([{ do: "exit", at: [0, 200], map: 238 }]);
    expect(exitStep([1_000, 0], { at: [0, 1_000], map: 238 }, walkTo).parts[0]).toEqual({ do: "walk", points: [[0, 0]] });
  });

  test("new steps stay on their map, before its exit", () => {
    expect([endOf(first()), placeFor(first(), null), placeFor(first(), 0), placeFor(first(), 1), placeFor(first(), 2)]).toEqual([1, 1, 1, 1, 1]);
    const second = legsOf(way)[1]!;
    expect([placeFor(second, null), placeFor(second, 0), placeFor(second, 2)]).toEqual([3, 3, 3]);
    expect(placeBefore(first(), 1, [9, 9])).toEqual([1, 2]);
    expect(placeBefore(first(), 0, [9, 9])).toEqual([9, 9]);
  });

  test("the way to the exit begins where the step before it ends", () => {
    const more = first().steps.toSpliced(1, 0, step({ do: "walk", points: [[100, 100]] }));
    const all = changed(steps, first(), more, [9, 9], walkTo);
    expect(all).toHaveLength(4);
    const [walk, last] = all[2]!.parts;
    expect(last).toEqual(exit);
    // Around the corner, and no more on the old way
    expect(walk).toMatchObject({ do: "walk", points: [[0, 0], expect.anything()] });
    expect(all[3]).toEqual(steps[2]);
    // It stays as it is if somebody only waits there
    expect(changed(steps, first(), first().steps.toSpliced(1, 0, step({ do: "wait", seconds: 1 })), [9, 9], walkTo)[2]).toEqual(steps[1]);
  });
});

describe("the runs of a way", () => {
  const foe = (kind: number, more: Partial<Foe> = {}): Foe => ({ kind, way: [[0, 0, 0]], died: 9_000, by: { member: 0 }, ...more });
  const kinds = ["Mantid Drone", "Mantid Monitor", "Am Fah Healer"].map((name) => ({ name, level: 26, to_party: 0, to_others: 0, kills: 0, skills: {} }));
  const looks = (...health: number[]) => ({ every: 1_000, at: health.map((_, at): [number, number] => [at * 100, 0]), health: health.map((it) => [it]), energy: health.map(() => [20]) });
  const steps = [step({ do: "walk", points: [[1, 1]] }), step({ do: "pull", at: [1, 1], range: "earshot" }, { do: "wait", seconds: 3 })];
  const stepOf = [undefined, undefined, 0, 1, 1];
  const actions: Run["actions"] = [[0, 1], [0, 2], [2_000, 3], [4_000, 4]];
  const good = run({ is_farm: true, seconds: 60, kinds, foes: [foe(0), foe(1), foe(2, { aside: true, died: null })], looks: looks(100, 80, 40, 10), actions });
  const slow = { ...good, seconds: 80, looks: looks(100, 100, 50, 30) };
  const half = { ...good, seconds: 70, foes: [foe(0), foe(1, { died: null })], left: 1, looks: looks(100, 90, 60, 20) };
  const death = { t: 4_500, member: 0, by: "Mantid Monitor", skill: 281, hits: [] };
  const dead = run({
    ...good,
    seconds: 20,
    error: "action 4 (Bringing them together) failed: the player died",
    foes: [foe(0), foe(1, { died: null })],
    left: 1,
    fights: [{ ...fight(0), deaths: [{ ...death, member: 1 }, death] }],
    looks: looks(100, 0),
  });

  test("count who survives and who kills all that the way is after", () => {
    const verdict = verdictOf(steps, [good, slow, half, dead])!;
    expect(verdict).toMatchObject({ runs: 4, through: 3, dead: 1, wanted: 2, complete: 2, seconds: [60, 80], lowest: 10 });
    // 2 + 2 + 1 + 1 foes in 230 seconds
    expect(verdict.inAnHour).toBeCloseTo(93.91, 2);
    expect(killedIn(half)).toBe(1);
    expect(verdictOf(steps, [])).toBeNull();
    // Whoever only runs past is not after anybody
    expect(verdictOf([steps[0]!], [good])).toMatchObject({ wanted: null, complete: 0 });
  });

  test("tell in which step the player died, and of what", () => {
    expect(endOfRun(good, stepOf)).toBeNull();
    expect(endOfRun(dead, stepOf)).toEqual({ step: 1, time: 4_500, death, why: "the player died", left: 1 });
    // Without a number, the time of the death tells it
    expect(endOfRun({ ...dead, error: null, members: [{ ...good.members[0]!, deaths: 1 }] }, stepOf)).toMatchObject({ step: 1 });
  });

  test("the health is that of the run in the middle, between the best and the worst that came through", () => {
    expect(usualRun([slow, dead, good, half])).toBe(half);
    expect(healthOf([slow, dead, good, half])).toEqual({ every: 1_000, usual: [100, 90, 60, 20], least: [100, 80, 40, 10], most: [100, 100, 60, 30] });
    expect(healthOf([dead])).toMatchObject({ usual: [100, 0], least: [100, 0] });
  });

  test("the way is cut where the health changes its color", () => {
    expect(pieces(good)).toEqual([
      { level: "good", points: [[0, 0], [100, 0], [200, 0]] },
      { level: "fair", points: [[200, 0], [300, 0]] },
      { level: "bad", points: [[300, 0]] },
    ]);
  });

  test("on the next map the way goes on somewhere else", () => {
    const over = { ...good, maps: [[0, 236], [1_500, 238]] as Run["maps"] };
    expect([0, 1_499, 1_500, 9_000].map((it) => legAt(over, it))).toEqual([0, 0, 1, 1]);
    expect(pieces(over, 0)).toEqual([{ level: "good", points: [[0, 0], [100, 0]] }]);
    expect(pieces(over, 1).map((it) => it.points)).toEqual([[[200, 0], [300, 0]], [[300, 0]]]);
    // Two mantids of the next map are left if the run did not come there
    expect(verdictOf(steps, [{ ...dead, left: 3 }])).toMatchObject({ wanted: 4 });
  });

  test("foes are called by the word that they share", () => {
    expect(nameOfWanted(good)).toBe("mantids");
    expect(nameOfWanted({ ...good, foes: [foe(0)] })).toBe("drones");
    expect(nameOfWanted({ ...good, foes: [foe(0), foe(2)] })).toBe("foes");
  });
});

test("the exits of outposts are listed by the map behind them, in both directions of the list", () => {
  const found = entrancesFrom("# map x y\n216 -21656 13762 239 9064 -20030\n195 -16578 -6935 239 17214 -10007\n239 1 2 303 3 4\n303 5 6 239 7 8\n");
  expect(found.get(239)).toEqual([
    entrance,
    // The second exit of The Marketplace to the same map is left out
    { outpost: 303, name: "The Marketplace", out: [3, 4], back: [1, 2] },
  ]);
  // Drazach Thicket is no outpost, and nothing leads to an outpost
  expect(found.has(195)).toBe(false);
  expect(found.has(216)).toBe(false);
});

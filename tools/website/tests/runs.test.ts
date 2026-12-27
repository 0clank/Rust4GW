import { afterEach, expect, test, vi } from "vitest";
import { endOf, findings, isSuccess, lengthOf, listOf, placeOf, simulate, type Foe, type Line, type Mission, type Run } from "../src/build-editor/runs";
import type { Use } from "../src/build-editor/team";
import { attack, fight, game, held, hero, member, player, run, skill, team } from "./facts";

test("says why a party died", () => {
  const died = (at: number) => ({ t: 5_000, member: at, by: "Yeti", skill: 0, hits: [] });
  const all = team([player("warrior"), hero("Gwen")]);
  const found = findings(
    game,
    all,
    run({
      error: "action 1 (sweep) failed: the party was wiped",
      left: 2,
      members: [member({ deaths: 1, taken: 1_000, was_healed: 100 }), member({ deaths: 4, without_energy: 45 })],
      fights: [{ ...fight(65_000), killed: { Yeti: 1 }, deaths: [died(0), died(1)] }],
      kinds: [{ name: "Yeti", level: 24, to_party: 900, to_others: 0, kills: 2, skills: { 0: { ...attack, damage: 900 } } }],
      foes: [
        { kind: 0, way: [[0, 0, 0]], died: 70_000, by: { member: 1 } },
        { kind: 0, way: [[0, 0, 0]], died: null, by: null },
        { kind: 0, way: [[0, 0, 0]], died: null, by: null },
      ],
    }),
  );
  expect(found.filter((it) => it.is === "bad").map((it) => it.text)).toEqual([
    "The whole party died once. The first time was in the fight at 1:05, after it had killed 1 Yeti.",
    "2 foes are still alive: 2 Yeti.",
    "Yeti did 90% of the damage to the party, mostly with plain attacks.",
    "The party lost 1,000 health in hits, and was healed for only 100.",
    "Died most often: Gwen (4 times).",
    "Gwen had fewer than 5 energy for 45% of the time in fights.",
  ]);
});

test("a player whom nobody can resurrect is not a party that died", () => {
  const all = team([player("warrior"), hero("Gwen")]);
  const alone = run({
    error: "action 1 (sweep) failed: the party was wiped",
    members: [member({ deaths: 1 }), member({})],
    fights: [{ ...fight(65_000), deaths: [{ t: 5_000, member: 0, by: "Yeti", skill: 0, hits: [] }] }],
    looks: { every: 1_000, at: [], health: [[100, 100], [0, 80]], energy: [] },
  });
  expect(findings(game, all, alone)[0]!.text).toBe("You died, and none of the heroes who were still alive can resurrect, so the run was over. Give more of them a skill for it.");
  const wiped = { ...alone, looks: { ...alone.looks, health: [[100, 100], [0, 0]] } };
  expect(findings(game, all, wiped)[0]!.text).toMatch(/^The whole party died once/);
});

test("a mission is won by its goals, not by killing every foe", () => {
  const lone = team([player("warrior")]);
  const goals = [{ name: "Kill Shiro Tagachi", reached: 74 }];
  const won: Mission = { won: 74, reward: "Expert's reward", lost: null, goals, steps: [] };
  const good = run({ mission: won, left: 3 });
  expect([isSuccess(good), endOf(good)]).toEqual([true, "Won, expert's reward"]);
  expect(findings(game, lone, good).map((it) => it.text)).toEqual([
    "The mission was won after 1:14. That gives the expert's reward.",
    "Nobody died.",
  ]);

  // The party goes on after a single death, but not after that of Master Togo
  const lost = { at: 65, why: "Master Togo died" };
  const missed = [{ name: "Kill Shiro Tagachi", reached: null }];
  const deaths = [{ t: 5_000, member: 0, by: "Yeti", skill: 0, hits: [] }];
  const bad = run({ mission: { won: null, reward: null, lost, goals: missed, steps: [] }, fights: [{ ...fight(0), deaths }] });
  expect([isSuccess(bad), endOf(bad)]).toEqual([false, "Lost, because Master Togo died"]);
  // Then the party waits
  expect(lengthOf({ ...bad, seconds: 248 })).toBe(65);
  expect(findings(game, lone, bad).map((it) => it.text)).toEqual([
    "The mission was lost after 1:05, because Master Togo died.",
    "Not reached: Kill Shiro Tagachi.",
  ]);
});

test("a foe is where it walked to, and lies where it died", () => {
  const foe: Foe = {
    kind: 0,
    // It comes out after 1 s, waits until second 3, and walks on after the time at which it dies
    way: [
      [1_000, 0, 0],
      [3_000, 0, 0],
      [5_000, 600, 300],
      [9_000, 600, 1_100],
    ],
    died: 7_000,
    by: null,
  };
  const at = [0, 2_000, 4_000, 5_000, 6_000, 8_000, 60_000].map((t) => placeOf(foe, t));
  expect(at).toEqual([
    [0, 0],
    [0, 0],
    [300, 150],
    [600, 300],
    [600, 500],
    [600, 700],
    [600, 700],
  ]);
  expect(placeOf({ ...foe, died: null }, 60_000)).toEqual([600, 1_100]);
});

test("names skills that nobody uses, but not one for the dead if nobody died", () => {
  const skills = [skill("Shelter").id, skill("Flesh of My Flesh").id, skill("Union").id, 0, 0, 0, 0, 0];
  const own = member({ skills: { [skill("Union").id]: { ...attack, used: 3 } } });
  const found = findings(game, team([player("ritualist", { skills })]), run({ members: [own], fights: [0, 1, 2].map(fight) }));
  expect(found.map((it) => it.text)).toContain("You hardly used Shelter.");
  expect(found.map((it) => it.text)).toContain("Nobody died.");
});

test("lists names with the most frequent first", () => {
  expect(listOf({ a: 1, b: 3, c: 2, d: 1, e: 1 })).toBe("3 b, 2 c, 1 a and 2 others");
  expect(listOf({})).toBe("nobody");
});

afterEach(() => vi.unstubAllGlobals());

test("lines of the simulation can arrive in pieces", async () => {
  const text = '{"is":"progress","seed":1,"seconds":30,"killed":0,"left":5}\n{"is":"end","missing":{}}\n';
  const parts = [text.slice(0, 20), text.slice(20, 70), text.slice(70)];
  const body = new ReadableStream({
    start(stream) {
      for (const part of parts) stream.enqueue(new TextEncoder().encode(part));
      stream.close();
    },
  });
  vi.stubGlobal("fetch", () => Promise.resolve(new Response(body)));
  const heard: Line[] = [];
  await simulate(game, team([player("monk")]), { runs: 1, seed: 1 }, (it) => heard.push(it), new AbortController().signal);
  expect(heard.map((it) => it.is)).toEqual(["progress", "end"]);
});

test("a weapon set that is never taken stands out", () => {
  const set = (weapon: string, ...uses: Use[]) => ({ main: held(weapon, "Healing Prayers"), off: null, uses, skills: [] });
  const own = team([player("monk", { otherSets: [set("wand", "spells"), set("staff", "enchantments"), set("spear", "danger")] })]);
  const fights = [fight(0), fight(20_000), fight(40_000)];
  const said = (more: Partial<Run>) => findings(game, own, run({ fights, ...more })).filter((it) => it.text.includes("weapon set"));
  const sets = { 1: { taken: 2, worn: 70 }, 2: { taken: 2, worn: 30 } };
  expect(said({ members: [member({ sets })] }).map((it) => it.text)).toEqual(["You never took weapon set 3, staff."]);
  expect(said({ members: [member({ sets })], fights: fights.slice(1) })).toEqual([]);
});

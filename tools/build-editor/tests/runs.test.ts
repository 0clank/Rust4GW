import { afterEach, expect, test, vi } from "vitest";
import { findings, listOf, simulate, type Line, type OfMember, type Run } from "../src/runs";
import type { Use } from "../src/team";
import { game, held, hero, player, skill, team } from "./facts";

const attack = { used: 0, failed: 0, hits: 10, damage: 500, worn_down: 0, healing: 0, energy_paid: 0, energy_got: 0 };
const member = (more: Partial<OfMember> = {}): OfMember => ({
  deaths: 0,
  interrupted: 0,
  knocked_down: 0,
  taken: 0,
  was_healed: 0,
  mean_energy: 20,
  most_energy: 30,
  without_energy: 0,
  skills: { 0: attack },
  effects: {},
  sets: {},
  ...more,
});
const fight = (from: number) => ({
  from,
  to: from + 10_000,
  at: [0, 0] as [number, number],
  dealt: 0,
  taken: 0,
  healed: 0,
  killed: {},
  deaths: [],
  used: [],
});
const run = (more: Partial<Run>): Run => ({
  is: "run",
  seed: 0,
  error: null,
  seconds: 60,
  way: 0,
  killed: 1,
  left: 0,
  hidden: 0,
  members: [member()],
  fights: [fight(0)],
  kinds: [],
  foes: [],
  shrines: [],
  looks: { every: 2_000, at: [], health: [] },
  ...more,
});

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
        { kind: 0, at: [0, 0], died: 70_000 },
        { kind: 0, at: [0, 0], died: null },
        { kind: 0, at: [0, 0], died: null },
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

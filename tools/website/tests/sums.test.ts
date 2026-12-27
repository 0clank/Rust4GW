import { expect, test } from "vitest";
import { damageInFights, partOf, type Details, type Seen, type SideOf } from "../src/build-editor/events";
import type { Fight, Run } from "../src/build-editor/runs";
import {
  across,
  damageBySkill,
  effects,
  EMPTY_USAGE,
  energyBySkill,
  followers,
  foes,
  healingBySkill,
  interruptions,
  ofMembers,
  openings,
  usage,
} from "../src/build-editor/sums";
import { fight, member, NOTHING, run } from "./facts";

// Members have the numbers 1 and 2, and all others follow
const [FIRST, SECOND, SPIRIT, YETI, CLAW, ITS_SPIRIT] = [1, 2, 3, 4, 5, 6];
const [STRIKE, BIND, HEAL, ICE] = [10, 20, 30, 40];

const somebody = (id: number, side: SideOf, more: Partial<Seen> = {}): Seen => {
  return { id, side, level: 20, kind: null, name: null, by: null, skill: null, ...more };
};
const all = [
  somebody(FIRST, "party"),
  somebody(SECOND, "party"),
  somebody(SPIRIT, "spirit", { by: FIRST, skill: BIND }),
  somebody(YETI, "foe", { kind: 0, name: "Yeti" }),
  somebody(CLAW, "foe", { kind: 1, name: "Claw" }),
  somebody(ITS_SPIRIT, "spirit_of_foe", { by: YETI, skill: BIND }),
];
const kinds = ["Yeti", "Claw"].map((name) => ({ name, level: 20, to_party: 0, to_others: 0, kills: 0, skills: {} }));
/** One fight in the first ten seconds, if nothing else is said. */
const played = (details: Partial<Details>, fights: Fight[] = [fight(0)]): Run =>
  run({ members: [member(), member()], fights, kinds, seen: all, details: { ...NOTHING, ...details } });
const whole = (details: Partial<Details>, fights?: Fight[]) => partOf(played(details, fights), null);

test("spirits count for whoever made them, and only what is done to the other side is damage", () => {
  const part = whole({
    hurt: [
      [1_000, SPIRIT, YETI, 0, 50, 0, 0],
      [1_100, SECOND, YETI, STRIKE, 30, 5, 1],
      [1_200, FIRST, ITS_SPIRIT, 0, 99, 0, 0],
      [1_300, YETI, SPIRIT, 0, 40, 0, 0],
      [1_400, YETI, SECOND, 0, 20, 0, 0],
      [1_500, YETI, CLAW, 0, 70, 0, 0],
    ],
    lost_to_arrows: [
      [2_000, YETI, SECOND, STRIKE, 6],
      [2_000, SECOND, YETI, STRIKE, 4],
    ],
  });
  const members = ofMembers(part).map(({ values }) => [values.damage, values.taken, values.worn_down]);
  expect(members).toEqual([
    [50, 0, 0],
    [36, 20, 4],
  ]);
  const skills = damageBySkill(part).filter((it) => it.of.by.is === "member");
  expect(skills.map(({ of, values }) => [of.by.member, of.skill, values.points, values.hits, values.highest])).toEqual([
    [0, BIND, 50, 1, 50],
    // Also what was more than the foe had left
    [1, STRIKE, 36, 1, 35],
  ]);
  const yeti = foes(part).find((it) => it.of.foe.name === "Yeti")!.values;
  expect([yeti.to_party, yeti.to_others, yeti.taken]).toEqual([24, 40, 86]);
});

test("what the ground does is neither help nor the work of a foe", () => {
  const part = whole({
    hurt: [[1_000, FIRST, FIRST, ICE, 25, 0, 0]],
    on: [
      [0, 5_000, FIRST, FIRST, ICE, null],
      [0, 5_000, FIRST, FIRST, HEAL, null],
    ],
    of_ground: [ICE],
  });
  expect(ofMembers(part)[0]!.values).toMatchObject({ damage: 0, taken: 25 });
  expect(foes(part).map((it) => it.values.to_party)).toEqual([0, 0]);
  expect(effects(part, "member", true).map((it) => [it.of.skill, it.of.isFriendly])).toEqual([
    [ICE, false],
    [HEAL, true],
  ]);
});

test("an effect is up in parts of the time in fights in which its bearer lived", () => {
  const part = whole({
    died: [[4_000, FIRST]],
    revived: [[7_000, FIRST]],
    on: [
      // From two others at once, and until after the fight
      [2_000, 8_000, FIRST, SECOND, HEAL, null],
      [3_000, 4_000, FIRST, FIRST, HEAL, null],
      [9_000, 20_000, FIRST, FIRST, HEAL, null],
    ],
  });
  expect(ofMembers(part)[0]!.values).toMatchObject({ alive: 70, deaths: 1 });
  const [own] = effects(part, "member", true);
  // 2 to 4, 7 to 8 and 9 to 10 seconds, of 7 that it lived
  expect(own!.values.up).toBeCloseTo((100 * 4) / 7);
  expect(own!.values.times).toBe(3);
  // The other one never had it
  expect(effects(part, "member", false)[0]!.values.up).toBeCloseTo((100 * 4) / 17);
});

test("an effect on foes counts for each of them, only while they fought", () => {
  const part = whole({
    awake: [
      [0, 10_000, YETI],
      [0, 5_000, CLAW],
    ],
    on: [
      [1_000, 4_000, YETI, FIRST, STRIKE, null],
      [1_000, 4_000, CLAW, SECOND, STRIKE, "Bleeding"],
      [1_000, 4_000, CLAW, SECOND, STRIKE, null],
    ],
  });
  const up = (by: number | null) => effects(part, "foe", false, by).map((it) => [it.of.condition, it.values.up]);
  expect(up(null)).toEqual([
    [null, 40],
    ["Bleeding", 20],
  ]);
  expect(up(0)).toEqual([[null, 20]]);
});

test("tells how long a skill was used, recharged, could not be paid, and waited", () => {
  const part = whole({
    used: [
      [0, 1_000, FIRST, YETI, STRIKE, 5, "done"],
      [9_000, 10_000, FIRST, YETI, STRIKE, 5, "interrupted"],
      // Everything after the end of the only fight belongs to the run, but not to the time in fights
      [30_000, 31_000, FIRST, YETI, STRIKE, 5, "failed"],
    ],
    recharging: [[1_000, 6_000, 0, STRIKE]],
    unpaid: [[6_000, 8_000, 0, STRIKE]],
    attacks: [[8_500, FIRST, YETI]],
    lost_shots: [[8_600, FIRST, YETI]],
  });
  const [strike, never, attacks] = usage(part, [[STRIKE, HEAL, 0]]).map((it) => it.values);
  expect(strike).toMatchObject({ used: 1, stopped: 1, failed: 1, using: 20, recharging: 50, unpaid: 20, ready: 10, energy: 15 });
  expect(strike).toMatchObject({ recharge: 5, cast: 1, gap: 9, first: 0, in_fights: 100, each_minute: 6 });
  expect(never).toMatchObject({ used: 0, ready: 100, recharge: null, first: null, in_fights: 0 });
  expect(attacks).toMatchObject({ used: 1, failed: 1 });
});

test("the mean of runs, and how far they are from it", () => {
  const first = usage(whole({ used: [[0, 0, FIRST, FIRST, STRIKE, 0, "done"]], recharging: [[0, 4_000, 0, STRIKE]] }), [[STRIKE]]);
  const second = usage(whole({}), [[STRIKE]]);
  const [strike] = across([first, second], EMPTY_USAGE);
  expect(strike!.mean.used).toBe(0.5);
  expect(strike!.spread.used).toBeCloseTo(Math.SQRT1_2);
  // A run without any recharge says nothing about how long it lasts
  expect([strike!.mean.recharge, strike!.spread.recharge]).toEqual([4, 0]);
  // A skill that only occurs in one run was not used in the other one
  expect(across([first, []], EMPTY_USAGE)[0]!.mean.used).toBe(0.5);
});

test("what happens shortly before or after a fight belongs to it", () => {
  const hits = [15_000, 20_000, 23_000].map((t): Details["hurt"][number] => [t, FIRST, YETI, 0, 10, 0, 0]);
  const fights = [fight(0), fight(30_000)];
  const played_ = played({ hurt: hits }, fights);
  const damage = (at: number | null) => ofMembers(partOf(played_, at === null ? null : fights[at]!))[0]!.values.damage;
  // 20 is more than eight seconds away from both
  expect([damage(0), damage(1), damage(null)]).toEqual([10, 10, 30]);
});

test("damage in each fight counts for whoever did it, and not what was done to the party", () => {
  const hits: Details["hurt"] = [
    [1_000, FIRST, YETI, STRIKE, 10, 0, 0],
    [2_000, SPIRIT, YETI, 0, 5, 0, 0],
    [31_000, SECOND, CLAW, STRIKE, 7, 0, 0],
    [32_000, YETI, FIRST, 0, 100, 0, 0],
    // Between the fights
    [20_000, FIRST, YETI, STRIKE, 50, 0, 0],
  ];
  expect(damageInFights(played({ hurt: hits }, [fight(0), fight(30_000)]))).toEqual([
    [15, 0],
    [0, 7],
  ]);
});

test("the order of skills, in which only those count that worked", () => {
  const use = (t: number, skill: number, end: "done" | "failed" = "done"): Details["used"][number] => [t, t, FIRST, YETI, skill, 0, end];
  const used = [use(0, STRIKE), use(1_000, HEAL), use(2_000, STRIKE), use(29_000, STRIKE), use(31_000, HEAL, "failed"), use(32_000, BIND)];
  const part = whole({ used }, [fight(0), fight(30_000)]);
  expect(openings(part, 0, 3).map((it) => Object.fromEntries(it))).toEqual([{ [STRIKE]: 2 }, { [HEAL]: 1, [BIND]: 1 }, { [STRIKE]: 1 }]);
  const next = [...followers(part, 0)].map(([skill, it]) => [skill, Object.fromEntries(it)]);
  expect(next).toEqual([
    [STRIKE, { [HEAL]: 1, [BIND]: 1 }],
    [HEAL, { [STRIKE]: 1 }],
  ]);
});

test("healing that was too much, energy from others, and who was interrupted", () => {
  const part = whole({
    healed: [
      [1_000, FIRST, SECOND, HEAL, 100, 25],
      [2_000, FIRST, SECOND, HEAL, 100, 75],
    ],
    energised: [[1_000, SECOND, STRIKE, 4]],
    energised_by_arrows: [[1_000, SECOND, FIRST, HEAL, 3]],
    used: [[1_000, 1_000, SECOND, YETI, STRIKE, 10, "done"]],
    interrupted: [
      [1_000, SECOND, YETI, BIND, STRIKE],
      [3_000, SECOND, YETI, BIND, STRIKE],
    ],
  });
  expect(healingBySkill(part)[0]!.values).toMatchObject({ points: 200, useful: 100, needless: 50, times: 2 });
  const energy = energyBySkill(part).map(({ of, values }) => [of.skill, of.by.member, values.balance]);
  expect(energy).toEqual([
    [STRIKE, 1, -6],
    [HEAL, 0, 3],
  ]);
  const [stopped] = interruptions(part);
  expect(stopped).toMatchObject({ of: { by: { member: 1 }, target: { name: "Yeti" }, skill: BIND, because: STRIKE }, values: { times: 2 } });
});

test("how long a foe lived after it had noticed somebody", () => {
  const part = whole({ awake: [[2_000, 7_000, YETI]], died: [[7_000, YETI]] });
  const [yeti, claw] = foes(part).map((it) => it.values);
  expect(yeti).toMatchObject({ all: 1, killed: 1, lived: 5 });
  expect(claw).toMatchObject({ all: 1, killed: 0, lived: null });
});

test("a foe killed by other foes is no kill of the party", () => {
  const foe = (kind: number, died: number | null, by: Run["foes"][number]["by"]) => ({ kind, way: [], died, by });
  const later = { ...fight(20_000), to: 30_000 };
  const war = {
    ...played({ died: [[2_000, YETI], [25_000, CLAW]] }, [fight(0), later]),
    foes: [foe(0, 2_000, { kind: 1 }), foe(1, 25_000, { member: 1 }), foe(1, null, null)],
  };
  const killsIn = (fight: Fight | null) => ofMembers(partOf(war, fight)).map((it) => it.values.kills);
  expect(killsIn(null)).toEqual([0, 1]);
  expect(killsIn(war.fights[0]!)).toEqual([0, 0]);
  const [yeti, claw] = foes(partOf(war, null)).map((it) => it.values);
  expect(yeti).toMatchObject({ killed: 1, by_foes: 1 });
  expect(claw).toMatchObject({ killed: 1, by_foes: 0 });
});

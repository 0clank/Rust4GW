import { resolve } from "node:path";
import { readFacts } from "../server/facts";
import type { Details } from "../src/build-editor/events";
import { Game } from "../src/build-editor/numbers";
import type { Fight, OfMember, Run } from "../src/build-editor/runs";
import { newMember, newTeam, type Held, type Member, type Team } from "../src/build-editor/team";

/** The real database: names and numbers of the game are not written down a second time for the tests. */
export const game = new Game(await readFacts(resolve(import.meta.dirname, "../../.."), "server"));

export const mod = (name: string, kind = "runes") => game.facts.upgrades.find((it) => it.kind === kind && it.name === name)!.mod;
export const skill = (name: string) => game.facts.skills.find((it) => it.name === name)!;
export const food = (name: string) => game.facts.consumables.find((it) => it.item === name)!.effect;

export const player = (profession: string, more: Partial<Member> = {}): Member => ({
  ...newMember(null, "You", profession),
  ...more,
});
export const hero = (name: string, more: Partial<Member> = {}): Member => {
  const known = game.facts.heroes.find((it) => it.name === name)!;
  return { ...newMember(known.id, name, known.profession ?? "warrior"), ...more };
};
export const team = (members: Member[], more: Partial<Team> = {}): Team => ({ ...newTeam(game.basics), members, ...more });

export const held = (weapon: string, attribute: string, more: Partial<Held> = {}): Held => ({
  weapon,
  attribute,
  needs: 9,
  prefix: null,
  suffix: null,
  inscription: null,
  inherent: null,
  customised: true,
  ...more,
});

export function runes(...names: (string | null)[]): Member["armor"] {
  const worn = (at: number) => ({ insignia: null, rune: names[at] ? mod(names[at]) : null });
  return { head: worn(0), chest: worn(1), hands: worn(2), legs: worn(3), feet: worn(4) };
}

/** What a run without anything in it tells. */
export const NOTHING: Details = {
  hurt: [],
  healed: [],
  energised: [],
  used: [],
  attacks: [],
  lost_shots: [],
  interrupted: [],
  knocked_down: [],
  died: [],
  revived: [],
  sets: [],
  lost_to_arrows: [],
  healed_by_arrows: [],
  energised_by_arrows: [],
  on: [],
  awake: [],
  recharging: [],
  unpaid: [],
  of_ground: [],
};

export const attack = { used: 0, failed: 0, hits: 10, damage: 500, worn_down: 0, healing: 0, energy_paid: 0, energy_got: 0 };
export const member = (more: Partial<OfMember> = {}): OfMember => ({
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
export const fight = (from: number): Fight => ({
  from,
  to: from + 10_000,
  at: [0, 0],
  dealt: 0,
  taken: 0,
  healed: 0,
  killed: {},
  deaths: [],
  used: [],
});
export const run = (more: Partial<Run>): Run => ({
  is: "run",
  seed: 0,
  error: null,
  mission: null,
  is_farm: false,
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
  maps: [[0, 239]],
  actions: [],
  looks: { every: 1_000, at: [], health: [], energy: [] },
  seen: [],
  details: NOTHING,
  ...more,
});

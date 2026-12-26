import { resolve } from "node:path";
import { readFacts } from "../server/facts";
import { Game } from "../src/numbers";
import { newMember, newTeam, type Held, type Member, type Team } from "../src/team";

/** The real database: names and numbers of the game are not written down a second time for the tests. */
export const game = new Game(await readFacts(resolve(import.meta.dirname, "../../..")));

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

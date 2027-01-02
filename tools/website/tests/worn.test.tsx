import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import type { Member } from "../src/build-editor/team";
import { Worn } from "../src/shared/worn";
import { game, held, hero, mod, player, skill } from "./facts";

/** What is read there, with a line for each cell and each paragraph. */
const readOf = (member: Member) =>
  renderToStaticMarkup(<Worn game={game} member={member} />)
    .replace(/<\/(?:td|th|p|li|h3|dt|dd|small)>|<small>/g, "\n")
    .replace(/<[^>]*>/g, "")
    .replaceAll("&#x27;", "'")
    .split("\n")
    .filter((it) => it !== "");
const piece = (insignia: string, rune: string) => ({ insignia: mod(insignia, "insignias"), rune: mod(rune) });

const armor = {
  head: piece("Survivor", "Superior Domination Magic"),
  chest: piece("Survivor", "Superior Vigor"),
  hands: piece("Survivor", "Vitae"),
  legs: piece("Survivor", "Vitae"),
  feet: { insignia: null, rune: mod("Vitae") },
};
const mesmer = { points: { "Domination Magic": 12, "Fast Casting": 10 }, armor };

test("shows each rank with what it is made of, and the health that is left by the runes", () => {
  const lines = readOf(player("mesmer", { ...mesmer, headgear: "Domination Magic" }));
  expect(lines.slice(lines.indexOf("Attributes") + 1).slice(0, 5)).toEqual(["16", "Domination Magic", "12 + 3 Superior Domination Magic + 1 Headgear", "10", "Fast Casting"]);
  // https://wiki.guildwars.com/wiki/Survivor_Insignia: 15 on the chest, 10 on the legs, and 5 on the head and the hands. A superior rune takes 75
  expect(lines[lines.indexOf("Health") + 1]).toBe(String(480 + 50 + 3 * 10 + 15 + 10 + 5 + 5 - 75));
});

test("names what is on each piece, and what it gives only once", () => {
  const lines = readOf(player("mesmer", mesmer));
  const all = lines.slice(lines.indexOf("Armor", lines.indexOf("Attributes")), lines.indexOf("Weapons"));
  expect(all.filter((it) => ["Head", "Chest", "Hands", "Legs", "Feet"].includes(it))).toEqual(["Head", "Chest", "Hands", "Legs", "Feet"]);
  expect(all.slice(all.indexOf("Hands"))).toEqual(["Hands", "Survivor", "Vitae", "+10 health", "Legs", "Survivor", "Vitae", "Feet", "None", "Vitae"]);
});

test("the headgear of a hero goes by the rune on it", () => {
  const norgu = { ...hero("Norgu"), ...mesmer };
  expect(readOf(norgu)).toContain("+1 Domination Magic");
  expect(readOf(player("mesmer", mesmer))).not.toContain("+1 Domination Magic");
});

test("shows every weapon set with its upgrades, what it is for, and a rank that is missing", () => {
  const staff = { ...held("staff", "Domination Magic"), suffix: mod("of Enchanting", "suffixes") };
  const member = player("mesmer", { ...mesmer, skills: [skill("Energy Surge").id], main: staff, otherSets: [{ main: held("sword", "Swordsmanship"), off: null, uses: ["danger"], skills: [skill("Energy Surge").id] }] });
  const text = readOf(member).join("\n");
  expect(text).toMatch(/Weapon set 1\nStaff needs 9 Domination Magic\n[^]*of Enchanting enchantments last 20% longer[^]*Weapon set 2\nFor: Less than half of the health[^\n]*; Energy Surge\nSword needs 9 Swordsmanship\n/);
  expect(text).toMatch(/It needs 9 Swordsmanship, and the rank is 0\./);
});

test("says so if nothing is chosen, and only names a pet that a skill calls", () => {
  const plain = readOf(player("ranger"));
  expect(plain).toEqual(expect.arrayContaining(["No insignias or runes chosen.", "None chosen."]));
  expect(plain).not.toContain("Pet");
  expect(readOf(player("ranger", { skills: [skill("Charm Animal").id] })).slice(-2)).toEqual(["Pet", "Elder Wolf"]);
});

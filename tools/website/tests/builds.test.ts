import { expect, test } from "vitest";
import { buildOf, nameFor, takersOf, teamWith } from "../src/shared/builds";
import { game, held, hero, player, skill, team } from "./facts";

const bar = (...names: string[]) => Array.from({ length: 8 }, (_, at) => (names[at] ? skill(names[at]).id : 0));
const surge = buildOf("Energy Surge", "", player("mesmer", { secondary: "monk", skills: bar("Energy Surge") }), "hero");
const pain = buildOf("Cry of Pain", "", player("mesmer", { skills: bar("Energy Surge", "Cry of Pain") }), "build");
const idOf = (name: string) => game.facts.heroes.find((it) => it.name === name)!.id;
const mine = team([player("warrior", { skills: bar("Dragon Slash") }), hero("Dunkoro"), { ...hero("Gwen"), name: "Gwen, interrupts" }]);

test("a hero build goes to heroes of its class first, then to those who could join, and last to the player", () => {
  const takers = takersOf(game, mine, surge, "hero");
  expect(takers[0]).toEqual({ hero: idOf("Gwen"), name: "Gwen, interrupts", isNew: false });
  expect(takers.at(-1)).toEqual({ hero: null, name: "You", isNew: false });
  const joining = takers.filter((it) => it.isNew).map((it) => it.name);
  // https://wiki.guildwars.com/wiki/Mercenary_Hero: those can be anything
  expect(joining[0]).toBe("Norgu");
  expect(joining.at(-1)).toMatch(/^Mercenary Hero/);
  expect(joining).not.toContain("Gwen");
  expect(joining).not.toContain("Dunkoro");
});

test("with skills that only players can use, nobody else gets a build", () => {
  expect(takersOf(game, mine, pain, "build")).toEqual([{ hero: null, name: "You", isNew: false }]);
  expect(teamWith(game, mine, pain, "build", idOf("Gwen"))).toBeNull();
});

test("who gets a build keeps the name, and everybody else stays as they are", () => {
  const { team: next, at } = teamWith(game, mine, surge, "hero", idOf("Gwen"))!;
  expect(at).toBe(2);
  expect(next.members[2]).toMatchObject({ hero: idOf("Gwen"), name: "Gwen, interrupts", secondary: "monk", skills: bar("Energy Surge") });
  expect(next.members.slice(0, 2)).toEqual(mine.members.slice(0, 2));

  const own = teamWith(game, mine, pain, "build", null)!;
  expect(own.team.members[0]).toMatchObject({ hero: null, name: "You", profession: "mesmer" });
  expect(teamWith(game, mine, surge, "hero", idOf("Dunkoro"))).toBeNull();
});

test("a hero joins the team as long as there is room", () => {
  const joined = teamWith(game, mine, surge, "hero", idOf("Norgu"))!;
  expect([joined.at, joined.team.members[3]!.name, joined.team.members[3]!.skills]).toEqual([3, "Norgu", bar("Energy Surge")]);
  const full = team([player("warrior"), ...["Dunkoro", "Tahlkora", "Koss", "Melonni", "Olias", "Xandra", "Livia"].map((it) => hero(it))]);
  expect(takersOf(game, full, surge, "hero").map((it) => it.name)).toEqual(["You"]);
  expect(teamWith(game, full, surge, "hero", idOf("Norgu"))).toBeNull();
});

test("only the player changes weapons", () => {
  const sets = [{ main: held("staff", "Domination Magic"), off: null, uses: ["danger" as const], skills: [] }];
  const build = buildOf("Two sets", "", player("mesmer", { skills: bar("Energy Surge"), otherSets: sets }), "build");
  expect(teamWith(game, mine, build, "build", null)!.team.members[0]!.otherSets).toEqual(sets);
  expect(teamWith(game, mine, build, "build", idOf("Gwen"))!.team.members[2]!.otherSets).toEqual([]);
});

test("a build without a name is called like its elite skill and its class", () => {
  expect(nameFor(game, surge.member)).toBe("Energy Surge Mesmer");
  expect(nameFor(game, player("monk", { skills: bar("Patient Spirit") }))).toBe("Monk");
});

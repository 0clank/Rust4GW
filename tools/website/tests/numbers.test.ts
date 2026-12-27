import { expect, test } from "vitest";
import { food, game, held, hero, mod, player, runes, skill, team } from "./facts";

const of = (member: Parameters<typeof game.numbers>[1], more = {}) => game.numbers(team([member], more), member);

test("characters of level 20 have the health and energy of their profession", () => {
  // https://wiki.guildwars.com/wiki/Energy: 20 and 2 for everybody, and what armor adds
  const all = { warrior: [20, 2], ranger: [25, 3], monk: [30, 4], ritualist: [30, 4] };
  for (const [name, [energy, arrows]] of Object.entries(all)) {
    const numbers = of(player(name));
    expect([name, numbers.health.total, numbers.energy.total, numbers.energyArrows.total]).toEqual([name, 480, energy, arrows]);
  }
});

test("each rank of Energy Storage gives 3 energy", () => {
  expect(of(player("elementalist", { points: { "Energy Storage": 10 } })).energy.total).toBe(60);
});

test("only the best rune of an attribute counts, but each one costs health", () => {
  const numbers = of(
    player("ritualist", {
      points: { Communing: 12 },
      headgear: "Communing",
      armor: runes("Superior Communing", "Major Communing", "Minor Communing"),
    }),
  );
  // https://wiki.guildwars.com/wiki/Rune: +3 for 75 health, +2 for 35, and +1 for nothing
  expect(numbers.ranks.Communing!.total).toBe(12 + 3 + 1);
  expect(numbers.health.total).toBe(480 - 75 - 35);
});

test("only the best Rune of Vigor counts, and every Rune of Vitae", () => {
  const numbers = of(player("monk", { armor: runes("Superior Vigor", "Major Vigor", "Vitae", "Vitae") }));
  expect(numbers.health.total).toBe(480 + 50 + 10 + 10);
});

test("the headgear of heroes goes by the rune on it", () => {
  const points = { "Domination Magic": 12, "Fast Casting": 9 };
  const worn = runes("Minor Domination Magic", "Superior Fast Casting");
  const ranks = of(hero("Gwen", { points, armor: worn, headgear: "Fast Casting" })).ranks;
  expect(ranks["Domination Magic"]!.total).toBe(12 + 1 + 1);
  expect(ranks["Fast Casting"]!.total).toBe(9 + 3);
});

test("sweets are for the player, and a Grail of Might is for all", () => {
  const you = player("warrior", { points: { Strength: 9 } });
  const gwen = hero("Gwen", { points: { "Fast Casting": 9 } });
  const both = team([you, gwen], { consumables: [food("Birthday Cupcake"), food("Grail of Might")], blessings: ["luxon"] });
  const own = game.numbers(both, you);
  const hers = game.numbers(both, gwen);
  expect([own.health.total, own.energy.total, own.ranks.Strength!.total]).toEqual([480 + 200 + 25, 20 + 20, 10]);
  expect([hers.health.total, hers.energy.total, hers.ranks["Fast Casting"]!.total]).toEqual([480 + 100, 30 + 10, 10]);
});

test("a weapon of the Necromancer gives five ranks of Soul Reaping to others", () => {
  const main = {
    weapon: "spear",
    attribute: "Spear Mastery",
    needs: 9,
    prefix: null,
    suffix: mod("of the Necromancer", "suffixes"),
    inscription: null,
    inherent: null,
    customised: true,
  };
  expect(of(player("ritualist", { main })).ranks["Soul Reaping"]?.total).toBe(5);
  expect(of(player("necromancer", { main, points: { "Soul Reaping": 12 } })).ranks["Soul Reaping"]?.total).toBe(12);
});

test("the simulation is told what the page shows", () => {
  const bow = {
    weapon: "recurve bow",
    attribute: "Marksmanship",
    needs: 9,
    prefix: mod("Vampiric", "prefixes"),
    suffix: null,
    inscription: mod("I have the power!", "inscriptions"),
    inherent: null,
    customised: true,
  };
  const member = player("ranger", { points: { Marksmanship: 12 }, main: bow, armor: runes("Superior Vigor") });
  const all = team([member], { blessings: ["kurzick"], stones: ["AMBER_SUMMON"] });
  const { members, endless, stones } = game.partyFile(all) as {
    members: Record<string, any>[];
    endless: number[];
    stones: string[];
  };
  const [own] = members;
  // simulate.rs, `BLESSINGS`
  expect(endless).toEqual([593]);
  expect(stones).toEqual(["AMBER_SUMMON"]);
  expect(own).toMatchObject({ hero: null, profession: "ranger", health: 480 + 50 + 25, energy: 30, energy_without_weapon: 25 });
  expect(own!.bow).toBe("recurve bow");
  expect(own!.ranks).toMatchObject({ Marksmanship: 12, "Allegiance rank": 12 });
  const held = own!.worn.at(-1);
  // GWA2.au3, GetItemReq: 09 for the rank, and 19 for 25, which is Marksmanship
  expect(held.mods.startsWith("09199827")).toBe(true);
  expect(held.upgrades).toContain(bow.prefix);
});

test("another weapon set brings its own ranks, health, energy and weapons, and the skills of the bar that it is for", () => {
  const [bond, protection] = [skill("Life Bond").id, skill("Protective Spirit").id];
  const main = held("spear", "Spear Mastery", { suffix: mod("of the Necromancer", "suffixes") });
  const other = {
    main: held("wand", "Healing Prayers"),
    off: held("focus", "Healing Prayers", { suffix: mod("of Fortitude", "suffixes") }),
    uses: ["spells" as const],
    skills: [bond, protection],
  };
  const points = { "Healing Prayers": 12 };
  const you = player("monk", { main, points, skills: [bond, 0, 0, 0, 0, 0, 0, 0], otherSets: [other] });
  const { members } = game.partyFile(team([you, hero("Gwen")])) as { members: Record<string, any>[] };
  const [own, gwen] = members;
  // https://wiki.guildwars.com/wiki/Focus_item: 12 energy with the rank, and a focus of Fortitude has 30 health
  expect(own).toMatchObject({ health: 480, energy: 30, ranks: { "Soul Reaping": 5, "Healing Prayers": 12 } });
  const [set] = own!.other_sets;
  expect(set).toMatchObject({ health: 480 + 30, energy: 30 + 12, bow: null, uses: ["spells"], skills: [bond] });
  expect(set.ranks).not.toHaveProperty("Soul Reaping");
  // Five pieces of armor and both hands: gw-data, item_types.rs
  expect(set.worn.map((it: { kind: number }) => it.kind).slice(5)).toEqual([22, 12]);
  expect(gwen!.other_sets).toEqual([]);
});

test("whoever has a skill for a pet has the chosen one", () => {
  const charm = [skill("Charm Animal").id, 0, 0, 0, 0, 0, 0, 0];
  const pet = { kind: "Raven", evolution: "Dire" };
  expect(game.petOf(player("ranger", { pet }))).toBe(null);
  // https://wiki.guildwars.com/wiki/Animal_companion and https://wiki.guildwars.com/wiki/Raven
  const raven = game.petOf(player("ranger", { skills: charm, pet }))!;
  expect([raven.health, raven.damageType, raven.evolution.damage]).toEqual([480 - 60, "slashing", [20, 32]]);
  expect(game.petOf(player("ranger", { skills: charm, pet: { ...pet, evolution: "Hearty" } }))!.damageType).toBe("piercing");
  const petOf = (member: ReturnType<typeof player>) => (game.partyFile(team([member])) as { members: { pet?: object }[] }).members[0]!.pet;
  expect(petOf(player("ranger", { skills: charm, pet }))).toEqual(pet);
  expect(petOf(player("ranger", { skills: charm }))).toEqual({ kind: "Wolf", evolution: "Elder" });
  expect(petOf(player("ranger", { skills: charm, pet: { kind: "Dragon", evolution: "Huge" } }))).toEqual({ kind: "Wolf", evolution: "Elder" });
  for (const name of ["Predator's Pounce", "Comfort Animal", "Heal as One", "Strike as One"]) expect([name, skill(name).needsPet]).toEqual([name, true]);
  expect(skill("Dual Shot").needsPet).toBe(undefined);
});

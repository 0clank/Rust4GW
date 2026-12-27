import { expect, test } from "vitest";
import { teamOfFarm } from "../src/build-editor/farms";
import { placeOf } from "../src/build-editor/places";
import { mistakes, templateOf } from "../src/build-editor/rules";
import { endOf, findings, isSuccess } from "../src/build-editor/runs";
import { readTemplate } from "../src/build-editor/template";
import { fight, game, member, mod, run, skill } from "./facts";

const place = game.facts.maps.find((it) => it.farm && it.name === "Mantids")!;
const team = teamOfFarm(game, place, place.farm!);

test("the bot Mantids brings its own party, ready to play", () => {
  expect(placeOf(game, team)).toBe(place);
  expect(placeOf(game, { map: place.id, farm: null })!.name).toBe("Wajjun Bazaar");
  expect(team).toMatchObject({ map: 239, farm: "Mantids", mode: "hard" });
  expect(team.members.map((it) => it.name)).toEqual(["You", "General Morgahn"]);
  expect(team.members.flatMap((it) => mistakes(game, it))).toEqual([]);
  // As in the file of the bot
  const builds = ["OgcTYxr+5B5ozOgFHCIuT4AdAA", "OQijEqmMKODbe8OmEbi7x3YWMA"];
  expect(team.members.map((it) => readTemplate(templateOf(game, it)))).toEqual(builds.map(readTemplate));
});

test("the player of Mantids wears what the bot asks for", () => {
  const [you] = team.members;
  const { ranks, energy } = game.numbers(team, you!);
  expect(ranks["Expertise"]!.total).toBe(14);
  expect(ranks["Shadow Arts"]!.total).toBe(12);
  expect(you!.skills[1]).toBe(skill("Shadow Form").id);
  expect(you!.armor.head).toEqual({ insignia: mod("Blessed", "insignias"), rune: mod("Superior Expertise") });
  expect(you!.main).toMatchObject({ suffix: mod("of Enchanting", "suffixes"), inscription: mod("I have the power!", "inscriptions") });
  expect(you!.off).toMatchObject({ weapon: "shield", inscription: mod("Through Thick and Thin", "inscriptions") });
  const without = game.numbers(team, { ...you!, main: null }).energy.total;
  expect(energy.total - without).toBe(5);
});

test("a farm went well if its bot came to the end, and only its own foes are missed", () => {
  const kinds = ["Mantid Drone", "Am Fah Assassin"].map((name) => ({ name, level: 25, to_party: 0, to_others: 0, kills: 0, skills: {} }));
  const foe = (kind: number, aside: boolean) => ({ kind, way: [], died: null, by: null, ...(aside ? { aside } : {}) });
  const done = run({ is_farm: true, killed: 19, left: 1, kinds, foes: [foe(0, false), foe(1, true)] });
  expect(isSuccess(done)).toBe(true);
  expect(endOf(done)).toBe("Done");
  const texts = findings(game, team, done).map((it) => it.text);
  expect(texts).toContain("1 foe is still alive: 1 Mantid Drone.");
  const died = { ...done, error: "action 39 (Picking up the loot) failed: the player died" };
  expect(isSuccess(died)).toBe(false);
  expect(endOf(died)).toBe("Died");
  const death = { t: 5_000, member: 0, by: "Mantid Drone", skill: 0, hits: [] };
  const you = member({ deaths: 1, taken: 455, was_healed: 611 });
  const why = findings(game, team, { ...died, members: [you], fights: [{ ...fight(0), deaths: [death] }] });
  expect(why.map((it) => it.text)).toContain('The bot stopped at "Picking up the loot": the player died.');
  expect(why.filter((it) => it.is === "good")).toEqual([]);
  expect(endOf({ ...done, killed: 0, left: 20 })).toBe("Nobody killed");
  // On a map it counts whether foes are left
  expect(isSuccess({ ...done, is_farm: false })).toBe(false);
});

import { expect, test } from "vitest";
import { loadExperiments, teamOf } from "../src/build-editor/experiments";
import { loadPresets, memberFrom, type Wanted } from "../src/build-editor/presets";
import { mistakes } from "../src/build-editor/rules";
import { newTeam } from "../src/build-editor/team";
import { game, player } from "./facts";

const { teams, builds } = await loadExperiments();
const presets = await loadPresets();
const before = { ...newTeam(game.basics), members: [player("monk")], map: 196 };

test("the game would take every team, with seven heroes that everybody can have", () => {
  const all = teams.flatMap((it) => {
    const { name, members } = teamOf(game, it, before);
    const heroes = members.flatMap((own) => own.hero ?? []);
    const hired = members.filter((own) => own.name.startsWith("Mercenary Hero"));
    return [
      ...(new Set(heroes).size === 7 && members.length === 8 ? [] : ["not seven different heroes"]),
      ...(hired.length === 0 ? [] : ["a mercenary"]),
      ...members.flatMap((own) => mistakes(game, own)),
    ].map((wrong) => `${name}: ${wrong}`);
  });
  expect(all).toEqual([]);
});

test("the game would take every build for the player", () => {
  const all = builds.flatMap(({ name, build }) => mistakes(game, memberFrom(game, build)).map((it) => `${name}: ${it}`));
  expect(all).toEqual([]);
});

test("no page of the PvX wiki has these builds", () => {
  const known = [
    ...presets.builds.map((it) => it.build),
    ...presets.teams.flatMap(({ player: own, heroes }) => [...(own ? [own] : []), ...heroes]),
  ].map((it) => it.skills.filter((name) => name));
  const elites = new Set(known.flat().filter((name) => game.facts.skills.find((it) => it.name === name)?.elite));
  const made: [string, Wanted][] = [
    ...builds.map((it): [string, Wanted] => [it.name, it.build]),
    ...teams.flatMap(({ name, player: own, heroes }) => [own, ...heroes].map((it): [string, Wanted] => [`${name}, ${it.hero ?? "you"}`, it])),
  ];
  const all = made.flatMap(([name, { skills }]) => [
    ...skills.filter((it) => elites.has(it)).map((it) => `${name}: ${it} is the elite skill of a page`),
    ...known.filter((it) => it.filter((own) => skills.includes(own)).length > 4).map((it) => `${name}: too close to ${it.join(", ")}`),
  ]);
  expect(all).toEqual([]);
});

const eliteOf = (own: Wanted) => own.skills.find((name) => game.facts.skills.find((it) => it.name === name)?.elite);

test("no team is another one with a few other heroes", () => {
  const all = teams.flatMap((one, at) =>
    teams.slice(at + 1).flatMap((other) => {
      const shared = one.heroes.filter((own) => other.heroes.some((it) => it.hero === own.hero && eliteOf(it) === eliteOf(own)));
      return shared.length > 3 ? [`${one.name} and ${other.name} share ${shared.map((it) => it.hero).join(", ")}`] : [];
    }),
  );
  expect(all).toEqual([]);
});

test("at most one team has mesmers, and none a ritualist who heals", () => {
  const all = teams.map(({ name, player: own, heroes }) => ({ name, bars: [own, ...heroes] }));
  expect(all.filter(({ bars }) => bars.some((it) => it.profession === "mesmer")).length).toBeLessThanOrEqual(1);
  const healing = ["Preservation", "Mend Body and Soul", "Spirit Light", "Life"];
  expect(all.filter(({ bars }) => bars.some((it) => it.skills.some((name) => healing.includes(name)))).map((it) => it.name)).toEqual([]);
});

test("there is a strong, a funny and a healing build for the player", () => {
  expect(new Set(builds.map((it) => it.kind))).toEqual(new Set(["strong", "healer", "funny"]));
});

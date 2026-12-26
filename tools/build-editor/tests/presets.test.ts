import { expect, test } from "vitest";
import { loadPresets, memberFrom, teamFrom, type BuildPreset } from "../src/presets";
import { mistakes } from "../src/rules";
import { newTeam, type Member, type Team } from "../src/team";
import { game, player } from "./facts";

const { builds, teams } = await loadPresets();

/** Some hold a weapon only for what is on it, so its attribute may be too low. */
const wrong = (team: Team, member: Member) => mistakes(game, team, member).filter((it) => !/^The [\w ]+ needs 9 /.test(it));

test("the game would take every single build", () => {
  const all = builds.flatMap(({ name, page, build }: BuildPreset) => {
    const member = memberFrom(game, build);
    return wrong({ ...newTeam(game.basics), members: [member] }, member).map((it) => `${page}, ${name}: ${it}`);
  });
  expect(all).toEqual([]);
});

test("the game would take every team, and no hero is in it twice", () => {
  const before = { ...newTeam(game.basics), members: [player("monk")], map: 196 };
  const all = teams.flatMap((preset) => {
    const team = teamFrom(game, preset, before);
    const heroes = team.members.flatMap((it) => it.hero ?? []);
    const twice = heroes.length === new Set(heroes).size ? [] : ["a hero is there twice"];
    return [...twice, ...team.members.flatMap((it) => wrong(team, it))].map((it) => `${team.name}: ${it}`);
  });
  expect(all).toEqual([]);
});

test("a team without a build for the player keeps the own character", () => {
  const before = { ...newTeam(game.basics), members: [player("monk", { name: "Me" })] };
  const mesmerway = teams.find((it) => it.name === "7 Hero Mesmerway")!;
  const { members } = teamFrom(game, mesmerway, before);
  expect(members[0]).toBe(before.members[0]);
  expect(members).toHaveLength(8);
});

test("when all heroes of a profession are taken, a mercenary comes", () => {
  const [name, build] = ["mesmer", { profession: "mesmer", skills: [], points: {} }];
  const heroes = Array.from({ length: 7 }, () => build);
  const { members } = teamFrom(game, { name, page: "Build:Team - Mesmers", heroes }, newTeam(game.basics));
  const mesmers = game.facts.heroes.filter((it) => it.profession === "mesmer").map((it) => it.name);
  expect(members.slice(1, 1 + mesmers.length).map((it) => it.name)).toEqual(mesmers);
  expect(members.slice(1 + mesmers.length).every((it) => it.name.startsWith("Mercenary Hero") && it.profession === "mesmer")).toBe(true);
});

test("somebody with a rank of 8 holds a shield that needs no more", () => {
  const build = (Tactics: number) => ({ profession: "warrior", skills: [], points: { Tactics }, off: { weapon: "shield", attribute: "Tactics" } });
  expect(memberFrom(game, build(8)).off!.needs).toBe(8);
  expect(memberFrom(game, build(12)).off!.needs).toBe(9);
});

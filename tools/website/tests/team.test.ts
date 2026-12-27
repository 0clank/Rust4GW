import { expect, test } from "vitest";
import { game } from "./facts";
import { newMember, newTeam, readTeam } from "../src/build-editor/team";

const { basics } = game;

test("titles have their highest rank until somebody chooses another one, which is kept", () => {
  // https://wiki.guildwars.com/wiki/Title
  const team = newTeam(basics);
  expect(team.titles).toMatchObject({ "Lightbringer rank": 8, "Allegiance rank": 12, "Asura rank": 10 });
  const chosen = { ...team, titles: { ...team.titles, "Asura rank": 0, "Norn rank": 4 } };
  expect(readTeam(basics, chosen)).toEqual(chosen);
  const without = { ...chosen, titles: undefined };
  expect(readTeam(basics, without)!.titles).toEqual(team.titles);
});

test("what is wrong in a file does not reach the page", () => {
  expect(readTeam(basics, "team")).toBe(null);
  expect(readTeam(basics, { members: [] })).toBe(null);
  const gwen = newMember(24, "Gwen", "mesmer");
  expect(readTeam(basics, { members: [gwen] })).toBe(null);
  const read = readTeam(basics, {
    members: [gwen, { hero: null, profession: "monk", skills: [1, "2", -3], points: { "Healing Prayers": 99 } }, gwen],
    titles: { "Norn rank": 50, Nonsense: 3 },
    map: "196",
    mode: "easy",
  })!;
  expect(read.members.map((it) => it.name)).toEqual(["You", "Gwen"]);
  expect(read.members[0]!.skills).toEqual([1, 0, 0, 0, 0, 0, 0, 0]);
  expect(read.members[0]!.points).toEqual({ "Healing Prayers": 12 });
  expect(read.titles["Norn rank"]).toBe(10);
  expect(read.titles).not.toHaveProperty("Nonsense");
  expect(read).toMatchObject({ map: 196, mode: "hard" });
});

test("weapon sets and pets that cannot be are left out", () => {
  const set = { main: { weapon: "wand" }, uses: ["dinner", "danger"], skills: [1, "2", 1] };
  const read = (more: object) => readTeam(basics, { members: [{ hero: null, profession: "monk", ...more }] })!.members[0]!;
  const [first, ...others] = read({ otherSets: [set, "set", null, set, set, set] }).otherSets;
  expect(others).toHaveLength(2);
  expect(first).toMatchObject({ main: { weapon: "wand" }, off: null, uses: ["danger"], skills: [1] });
  expect(read({})).toMatchObject({ otherSets: [], pet: { kind: "Wolf", evolution: "Elder" } });
  expect(read({ pet: { kind: "Raven", evolution: 3 } }).pet).toEqual({ kind: "Raven", evolution: "Elder" });
  const gwen = { hero: 24, profession: "mesmer", otherSets: [set] };
  expect(readTeam(basics, { members: [newMember(null, "You", "monk"), gwen] })!.members[1]!.otherSets).toEqual([]);
});

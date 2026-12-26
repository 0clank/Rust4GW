import { expect, test } from "vitest";
import { packed, unpacked } from "../src/store";
import { game } from "./facts";
import { newMember, newTeam, readTeam } from "../src/team";

const { basics } = game;

test("a team comes back out of a link as it was", async () => {
  const team = { ...newTeam(basics), name: "Füße & co", members: [newMember(null, "You", "monk"), newMember(24, "Gwen", "mesmer")] };
  const code = await packed(team);
  expect(code).toMatch(/^[\w-]+$/);
  expect(await unpacked(basics, code)).toEqual(team);
  expect(await unpacked(basics, code.slice(0, 20))).toBe(null);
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
  })!;
  expect(read.members.map((it) => it.name)).toEqual(["You", "Gwen"]);
  expect(read.members[0]!.skills).toEqual([1, 0, 0, 0, 0, 0, 0, 0]);
  expect(read.members[0]!.points).toEqual({ "Healing Prayers": 12 });
  expect(read.titles["Norn rank"]).toBe(10);
  expect(read.titles).not.toHaveProperty("Nonsense");
  expect(read.map).toBe(196);
});

import { deflateRawSync } from "node:zlib";
import { expect, test } from "vitest";
import { linkTo, readLink } from "../src/build-editor/link";
import { loadPresets, teamFrom } from "../src/build-editor/presets";
import { game, held, hero, player, skill, team } from "./facts";

const presets = await loadPresets();
const full = teamFrom(game, presets.teams.find((it) => it.name === "7 Hero Mesmerway")!, team([player("monk")]));
const packed = (value: unknown) => deflateRawSync(JSON.stringify(value)).toString("base64url");
const lone = team([player("monk")]);

test("a team comes back out of a link as it was", async () => {
  const own = {
    ...full,
    name: "Füße & co",
    notes: "+1 = 2",
    titles: { ...full.titles, "Asura rank": 0 },
    consumables: game.facts.consumables.slice(0, 2).map((it) => it.effect),
    blessings: ["luxon" as const],
    stones: ["AMBER_SUMMON"],
  };
  const skills = [skill("Life Bond").id, 0, skill("Protective Spirit").id, 0, 0, 0, 0, 0];
  const set = { main: held("wand", "Healing Prayers"), off: null, uses: ["spells" as const, "danger" as const], skills: [skills[2]!] };
  const raven = { kind: "Raven", evolution: "Dire" };
  const more = team([
    player("monk", { skills, otherSets: [set, { ...set, main: null, uses: [], skills: [] }] }),
    hero("Pyre Fierceshot", { pet: raven }),
  ]);
  const easier = { ...full, mode: "normal" as const };
  const farm = { ...lone, map: 239, farm: "Mantids" };
  for (const shared of [full, own, more, easier, farm, { ...farm, mode: "normal" as const }, team([player("warrior"), hero("Gwen", { secondary: "monk" })])]) {
    const link = await linkTo(game, { team: shared, simulation: null });
    expect(link).toMatch(/^#team=[\w-]+$/);
    expect(await readLink(game, link)).toEqual({ team: shared, simulation: null });
  }
});

test("a link to a simulation has the numbers of its runs, and fits into a message", async () => {
  for (const preset of presets.teams) {
    const shared = { team: teamFrom(game, preset, lone), simulation: { runs: 5, seed: 1234 } };
    const link = await linkTo(game, shared);
    // Discord takes 2,000, and there is the address of the page before it
    expect([preset.name, link.length < 1_800]).toEqual([preset.name, true]);
    expect(await readLink(game, link)).toEqual(shared);
  }
});

test("links from before weapon sets, pets and normal mode still work", async () => {
  // Version 2 as it was then: hero, name, template, headgear, armor and hands
  const armor = Array<number>(10).fill(0);
  const [monk] = lone.members;
  const old = packed([2, "Old", "", 196, [], [], [], {}, [[null, "Me", "OwAAAAAAAAAAAAAA", null, armor, null, null]]]);
  const read = await readLink(game, `#team=${old}`);
  expect(read).toMatchObject({ team: { name: "Old", mode: "hard", members: [{ ...monk, name: "Me" }] } });
});

test("links from before this format still work", async () => {
  expect(await readLink(game, `#team=${packed(full)}`)).toEqual({ team: full, simulation: null });
});

test("a link that somebody has changed does no harm", async () => {
  expect(await readLink(game, "")).toBe(null);
  expect(await readLink(game, "#simulation")).toBe(null);
  const { length } = await linkTo(game, { team: full, simulation: null });
  const link = await linkTo(game, { team: full, simulation: null });
  for (const broken of [link.slice(0, length / 2), "#team=", "#team=%%%", `#team=${packed([2])}`, `#team=${packed([2, 0, 0, 0, 0, 0, 0, 0, [1]])}`]) {
    expect([broken.slice(0, 30), await readLink(game, broken)]).toEqual([broken.slice(0, 30), "broken"]);
  }
  const simulation = async (numbers: string) => {
    const read = await readLink(game, `${link}${numbers}`);
    return read && read !== "broken" && read.simulation;
  };
  expect(await simulation("&runs=9999&chance=99999999")).toEqual({ runs: 20, seed: 1_000_000 });
  expect(await simulation("&runs=0")).toEqual({ runs: 1, seed: 0 });
  expect(await simulation("&runs=-3&chance=1")).toBe(null);
  expect(await simulation("&runs=1e3")).toBe(null);
});

test("a small link that would become huge is not unpacked", async () => {
  const huge = { ...lone, notes: "a".repeat(50_000_000) };
  const code = packed(huge);
  expect(code.length).toBeLessThan(100_000);
  expect(await readLink(game, `#team=${code}`)).toBe("broken");
});

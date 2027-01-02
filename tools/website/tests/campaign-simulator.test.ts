import { readFileSync } from "node:fs";
import { join } from "node:path";
import { beforeAll, expect, test } from "vitest";
import { readDatabase } from "../server/database";
import { askFirst, FIRST } from "../src/campaign-simulator/first";
import { BEGINNERS, chaptersOf, levelsOf, NOTHING, orderFor, SIDES, sumOf, whyLeftOut, withLine, type Played, type Story } from "../src/campaign-simulator/story";
import { slugOf } from "../src/site/data";

const home = join(import.meta.dirname, "../../..");
const played = (index: number, more: Partial<Played> = {}): Played => ({
  index, name: `Step ${index}`, seconds: 60, map: 194, level: 1, gold: 0, stored: 0, skills: 8, deaths: 0, defeats: 0, heroes: [], henchmen: [], error: null, events: [],
  ...more,
});
const line = (is: string, more: object = {}) => JSON.stringify({ is, ...more });

test("the lines of the simulation make up the story, and a failure ends it", () => {
  const begun = withLine(NOTHING, line("story", { steps: [[10, "First", "quest"], [20, "Second", "mission"]] }));
  const half = withLine(begun, line("step", played(10)));
  expect(half).toEqual({ steps: [[10, "First", "quest"], [20, "Second", "mission"]], played: [played(10)], isOver: false });
  expect(withLine(half, line("end", { seconds: 60, failed: 0, problems: [] })).isOver).toBe(true);
  expect(() => withLine(half, line("failed", { error: "no such class" }))).toThrow("no such class");
});

test("the sums count all steps, and a step that failed is named", () => {
  const lost = played(20, { deaths: 2, defeats: 1, error: "the party was wiped", level: 5 });
  expect(sumOf([played(10, { deaths: 1 }), lost])).toEqual({ seconds: 120, level: 5, deaths: 3, defeats: 1, failed: [lost] });
  expect(whyLeftOut(played(30, { events: [[0, "left", "side quests are switched off"]] }))).toBe("side quests are switched off");
  expect(whyLeftOut(lost)).toBeNull();
});

test("a level counts from when it was reached, or from the end of a step that says nothing about it", () => {
  const steps = [played(10, { level: 2, events: [[30, "level", 2]] }), played(20, { level: 2 }), played(30, { level: 4, events: [[10, "level", 3]] })];
  expect(levelsOf(steps)).toEqual([[0, 1], [30, 2], [130, 3], [180, 4]]);
});

test("the settings are told to the simulation only where it does something else by itself", () => {
  expect(orderFor(FIRST, "teams.json").join(" ")).toBe("campaign Factions --json --profession warrior --side kurzick --seed 1 --teams teams.json");
  const other = { profession: "monk", side: "luxon", mercenaries: false, quickHeroes: false, sideQuests: true, seed: 7 } as const;
  expect(orderFor(other, "teams.json").join(" ")).toBe("campaign Factions --json --profession monk --side luxon --seed 7 --no-quick-heroes --side-quests");
});

const all = SIDES.flatMap((side) => BEGINNERS.map((profession) => ({ side, profession })));
let quests: Set<string>;
let maps: Set<number>;
let stories: (Story | null)[];
beforeAll(async () => {
  const files = await readDatabase(home);
  quests = new Set(files.quests.quests.map((it) => it.slug));
  maps = new Set(files.maps.maps.map((it) => it.id));
  stories = await Promise.all(all.map((it) => askFirst({ ...FIRST, ...it })));
}, 120_000);

test("there is a whole story of each class on both sides, up to the last mission", () => {
  for (const [at, story] of stories.entries()) {
    const { side } = all[at]!;
    expect(story?.played.map((it) => it.index)).toEqual(story?.steps.map(([index]) => index));
    expect(story?.played.at(-1)).toMatchObject({ name: "Imperial Sanctum", error: null, level: 20 });
    expect(chaptersOf(story!.steps, side).map((it) => it.name)).toEqual(["Shing Jea Island", "Kaineng City", side === "luxon" ? "With the Luxons" : "With the Kurzicks", "The palace"]);
  }
});

test("everything that a story links to is there", () => {
  const lost = new Set<string>();
  const tours = new Set((JSON.parse(readFileSync(join(home, "tools/website/src/community/bots.json"), "utf8")) as { routes: { id: string }[] }).routes.map((it) => it.id));
  for (const { steps, played } of stories.flatMap((it) => it ?? [])) {
    for (const [, name, kind] of steps) if (kind === "mission" && !tours.has(slugOf(name))) lost.add(`tour ${name}`);
    for (const [, kind, what] of played.flatMap((it) => it.events)) {
      if ((kind === "quest" || kind === "reward") && !quests.has(slugOf(String(what)))) lost.add(`quest ${what}`);
      if (kind === "map" && !maps.has(Number(what))) lost.add(`map ${what}`);
    }
  }
  expect([...lost]).toEqual([]);
});

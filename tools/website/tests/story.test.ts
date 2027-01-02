import { join } from "node:path";
import { beforeAll, expect, test } from "vitest";
import { partsFor, type Story } from "../src/campaign/story";
import { readDatabase } from "../server/database";
import { stepSaid } from "../server/quest-words";
import { give } from "../server/given";
import { OURS } from "../server/ours";
import { listRoutes, playedBy, playedQuests } from "../server/routes";
import { sharedRoutes } from "../server/shared-routes";
import { openOwn } from "../server/store/open";

let story: Story;
beforeAll(async () => void ({ story } = await readDatabase(join(import.meta.dirname, "../../.."))), 120_000);
const campaign = (slug: string) => story.campaigns.find((it) => it.slug === slug)!;
const all = () => story.campaigns.flatMap((it) => it.chapters.flatMap((chapter) => chapter.parts));

test("each campaign goes from its first quest to its last mission", () => {
  expect(story.campaigns.map((it) => it.name)).toEqual(["Prophecies", "Factions", "Nightfall", "Eye of the North"]);
  // The places in the story that bots/missions/factions has, 1 to 13
  const missions = campaign("factions").chapters.flatMap((it) => it.parts).filter((it) => it.isMission).map((it) => it.name);
  expect(missions).toEqual([
    "Minister Cho's Estate", "Zen Daijun", "Vizunah Square", "Nahpui Quarter", "Tahnnakai Temple", "Arborstone", "Boreas Seabed", "Sunjiang District",
    "The Eternal Grove", "Gyala Hatchery", "Unwaking Waters", "Raisu Palace", "Imperial Sanctum",
  ]);
  // Two pages of the wiki are about this name, and both are in the story
  const surmia = all().filter((it) => it.name === "Ruins of Surmia");
  expect(surmia.map((it) => [it.slug, it.isMission])).toEqual([["ruins-of-surmia-quest", false], ["ruins-of-surmia", true]]);
  expect(new Set(all().map((it) => it.slug)).size).toBe(all().length);
});

test("a class only sees its own quests, and nobody sees notes of the wiki", () => {
  const [island] = campaign("factions").chapters;
  const numbers = [null, "monk"].map((it) => partsFor(island!, it).length);
  expect(numbers[1]! - numbers[0]!).toBe(6);
  const steps = all().flatMap((it) => it.steps);
  expect(steps.filter((it) => /\[(\d|s\]| ?sic)/.test(it))).toEqual([]);
  expect(["You have [3..0] group[s] remaining.", "[0..6]/6 Oberan's Minions slain.", "[10 of 10 groups remaining.", "See Greywind [Skills].", "Reach [ sic ] it."].map(stepSaid)).toEqual([
    "You have 3 to 0 groups remaining.", "0/6 Oberan's Minions slain.", "10 of 10 groups remaining.", "See Greywind [Skills].", "Reach it.",
  ]);
});

test("every route of our bots for the campaign is at one of its quests or missions, and not in the list of routes", async () => {
  const there = new Set(all().map((it) => it.slug));
  const ofCampaign = OURS.routes.filter((it) => it.kind === "campaign");
  const lost = ofCampaign.filter((it) => !it.quests?.some((quest) => there.has(quest)) && !there.has(it.before ?? ""));
  expect(lost.map((it) => it.id)).toEqual([]);
  // One quest, and two steps of the bot: on foot to Sifhalla, and then what happens there
  expect(playedBy("tracking-the-nornbear").map((it) => it.route.id)).toEqual(["travel-to-sifhalla", "tracking-the-nornbear"]);
  expect(there.has("dasha-vestibule")).toBe(true);
  expect(playedBy("dasha-vestibule")).toEqual([]);
  // A mission has the way of its own bot, and a quest that of the step, also where the step has another name
  expect(playedBy("chahbek-village").map((it) => [it.route.file, it.route.before])).toEqual([["campaign/0030_Nightfall_All_Never Fight Alone", "chahbek-village"], ["missions/nightfall/chahbek_village", undefined]]);
  expect(playedBy("journey-to-the-master").map((it) => it.route.name)).toEqual(["The Road Less Traveled"]);
  // Py4GW has these for each class. Everybody else gets those of the own one
  expect(playedBy("stale-mate").map((it) => it.route.profession)).toEqual(["monk"]);
  expect(playedBy("primary-training").map((it) => it.route.profession)).toEqual(["dervish", "elementalist", "mesmer", "monk", "necromancer", "paragon", "ranger", "warrior"]);
  // What only the player can do has no way
  expect(playedQuests()).not.toContain("a-second-profession");
  const kinds = new Map(OURS.routes.map((it) => [it.id, it.kind]));
  const store = await openOwn();
  await give(store, sharedRoutes());
  const { rows } = await listRoutes(store, null);
  expect(rows.filter((it) => kinds.get(it.id) === "campaign")).toEqual([]);
  expect(new Set(rows.map((it) => it.kind))).toEqual(new Set(["farm", "vanquish"]));
  expect(rows.find((it) => it.id === "mantids")).toBeDefined();
  expect(playedQuests()).toContain("the-iron-truth");
});

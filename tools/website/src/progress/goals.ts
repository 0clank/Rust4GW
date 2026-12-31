// What there is to do and to have in the game, in the order in which the page shows it. What of it somebody has is in site/owned.ts.

import type { Story } from "../campaign/story";
import { slugOf, type MapOf, type Start } from "../site/data";
import { ROTATIONS, type Zaishen } from "../today/rotation";
import { placeOf } from "../today/places";
import { CLASSES } from "../site/words";

export interface Goal {
  /** What is ticked, by the name in today/rotation.ts. */
  slug: string;
  name: string;
  map: MapOf;
  region: string | null;
  campaign: string | null;
  /** Its page in the campaign, if that has another name. */
  step?: string;
}

/** Goals that lie together: those of a region, or all missions of a campaign. */
export interface Part {
  name: string;
  goals: Goal[];
}

export interface Campaign {
  name: string;
  /** What one gets for all of them, in normal and in hard mode. */
  titles: { normal?: string; hard?: string };
  parts: Part[];
}

// https://wiki.guildwars.com/wiki/Vanquisher, https://wiki.guildwars.com/wiki/Protector and https://wiki.guildwars.com/wiki/Guardian_(title)
const CAMPAIGNS = [
  { name: "Prophecies", of: "Tyria", vanquisher: "Tyrian Vanquisher" },
  { name: "Factions", of: "Cantha", vanquisher: "Canthan Vanquisher" },
  { name: "Nightfall", of: "Elona", vanquisher: "Elonian Vanquisher" },
  { name: "Eye of the North", of: null, vanquisher: null },
] as const;

/** Areas that our list of maps has without a region, from the pages of the wiki (`area` of world/world.db). */
const LIES_IN: Record<string, [region: string, campaign: string]> = {
  "Ascalon Foothills": ["Ascalon", "Prophecies"],
  "Tahnnakai Temple": ["Kaineng City", "Factions"],
  "The Eternal Grove": ["Echovald Forest", "Factions"],
  "Unwaking Waters": ["The Jade Sea", "Factions"],
  "Gyala Hatchery": ["The Jade Sea", "Factions"],
  "Cliffs of Dohjok": ["Istan", "Nightfall"],
  "Lahtenda Bog": ["Istan", "Nightfall"],
  "Plains of Jarin": ["Istan", "Nightfall"],
  "The Floodplain of Mahnkelon": ["Kourna", "Nightfall"],
};

/** The Zaishen quests go through all vanquishes and all missions of the game, each once. */
const goalsOf = (kind: Exclude<Zaishen, "bounty">, maps: readonly MapOf[]): Goal[] =>
  ROTATIONS[kind].names.flatMap((name) => {
    const { map } = placeOf(kind, name, maps, { foes: [], places: [] });
    if (!map) return [];
    const [region, campaign] = map.region ? [map.region, map.campaign] : (LIES_IN[name] ?? [null, map.campaign]);
    return [{ slug: slugOf(name), name, map, region, campaign }];
  });

export function vanquishes(maps: readonly MapOf[]): Campaign[] {
  const all = goalsOf("vanquish", maps);
  return CAMPAIGNS.map(({ name, vanquisher }) => {
    const parts = Map.groupBy(all.filter((it) => it.campaign === name), (it) => it.region ?? name);
    return {
      name,
      titles: vanquisher ? { hard: vanquisher } : {},
      parts: [...parts].map(([name, goals]) => ({ name, goals: goals.sort((a, b) => a.name.localeCompare(b.name)) })).sort((a, b) => a.name.localeCompare(b.name)),
    };
  });
}

/** In the order of the story. The missions of Eye of the North are quests there. */
export function missions(maps: readonly MapOf[], story: Story): Campaign[] {
  const all = goalsOf("mission", maps);
  return CAMPAIGNS.map(({ name, of }) => {
    const steps = story.campaigns.find((it) => it.name === name)?.chapters.flatMap((it) => it.parts) ?? [];
    const goals = steps.flatMap(({ slug }) => {
      const goal = all.find((it) => it.slug === slug || slugOf(it.map.name) === slug);
      return goal ? [goal.slug === slug ? goal : { ...goal, step: slug }] : [];
    });
    return { name, titles: of ? { normal: `Protector of ${of}`, hard: `Guardian of ${of}` } : {}, parts: [{ name, goals }] };
  });
}

export const goalsIn = (campaigns: readonly Campaign[]): Goal[] => campaigns.flatMap((it) => it.parts).flatMap((it) => it.goals);

export interface Elite {
  slug: string;
  name: string;
  profession: string;
}

/** Those that one can capture. The others belong to nobody's class, such as the bear of Ursan Blessing. */
export function elites(skills: Start["skills"]): Map<string, Elite[]> {
  const all = skills.flatMap(([, name, profession, elite]) => (elite && profession ? [{ slug: slugOf(name), name, profession }] : []));
  const byName = (a: Elite, b: Elite) => a.name.replace(/^\W+/, "").localeCompare(b.name.replace(/^\W+/, ""));
  return new Map(CLASSES.map((profession) => [profession, all.filter((it) => it.profession === profession).sort(byName)]));
}

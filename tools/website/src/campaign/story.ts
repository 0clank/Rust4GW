// The story of the four campaigns: every main quest and mission in its order, as the wiki has it, and which routes of our bots play it.

export interface StoryPart {
  /** Its part of the address: `/campaign/vizunah-square`. The page of the quest has the same. */
  slug: string;
  name: string;
  isMission: boolean;
  /** What the quest log says, one after the other. */
  steps: string[];
  /** Only this class has it. */
  profession: string | null;
  /** `true`: only for characters who began in this campaign, `false`: only for all others. */
  isNative: boolean | null;
  /** When it is part of the way, if it is not always. */
  onlyIf: string | null;
}

export interface Chapter {
  name: string;
  parts: StoryPart[];
}

export interface Campaign {
  slug: string;
  name: string;
  chapters: Chapter[];
}

export interface Story {
  campaigns: Campaign[];
}

export const CAMPAIGNS = ["Prophecies", "Factions", "Nightfall", "Eye of the North"];

/**
 * The routes of bots/campaign that play a quest with another name, or more than one quest. All others are called as their quest or
 * mission. A quest without a route here and without one of its name is not played by any of our bots yet.
 */
const PLAYED_BY: Record<string, string[]> = {
  "i-feel-the-earth-move-under-canthas-feet": ["kaineng-to-boreal-station"],
  "against-the-destroyers": ["boreal-station-to-eotn", "hall-of-monuments"],
  "the-knowledgeable-asura": ["travel-to-vloxs-falls"],
  "lab-space": ["travel-to-rata-sum", "lab-space"],
  "genius-operated-living-enchanted-manifestation": ["g-o-l-e-m"],
  "the-missing-vanguard": ["travel-to-longeyes-ledge"],
  "search-for-the-ebon-vanguard": ["against-the-charr"],
  "the-dawn-of-rebellion": ["travel-to-doomlore-shrine"],
  "northern-allies": ["travel-to-gunnars-hold"],
  "tracking-the-nornbear": ["travel-to-sifhalla", "tracking-the-nornbear"],
  "flames-of-the-bear-spirit": ["blood-washes-blood"],
  "vision-of-the-raven-spirit": ["travel-to-olafstead", "vision-of-the-raven-spirit"],
  "heart-of-the-shiverpeaks-quest": ["the-final-vision", "heart-of-the-shiverpeaks"],
};

/** The numbers of the routes of a quest or mission, one after the other. */
export const routesOf = (slug: string, isThere: (id: string) => boolean): string[] => (PLAYED_BY[slug] ?? [slug]).filter(isThere);

/** Where the story goes on for a route: the first quest or mission that it plays. */
export function partOf(story: Story, route: string): StoryPart | null {
  const isIt = (it: string) => it === route;
  return story.campaigns.flatMap((it) => it.chapters.flatMap((chapter) => chapter.parts)).find((it) => routesOf(it.slug, isIt).length > 0) ?? null;
}

/** Those of all classes and of this one. `null`: those of no class. */
export const partsFor = ({ parts }: Chapter, profession: string | null): StoryPart[] => parts.filter((it) => it.profession === null || it.profession === profession);

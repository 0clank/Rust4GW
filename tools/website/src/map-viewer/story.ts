// The way through a campaign for one class.

import type { MainQuest } from "./world";

const CORE = ["warrior", "ranger", "monk", "necromancer", "mesmer", "elementalist"];
/** The classes that can begin in each campaign. Nobody begins in Eye of the North. */
const BEGIN: Record<string, string[]> = {
  Prophecies: CORE,
  Factions: [...CORE, "assassin", "ritualist"],
  Nightfall: [...CORE, "paragon", "dervish"],
};

/** In the order they came out. */
export const CAMPAIGNS = ["Prophecies", "Factions", "Nightfall", "Eye of the North"];
export const CLASSES = [...CORE, "assassin", "ritualist", "paragon", "dervish"];

/** Whether somebody of this class can begin in the campaign. If not, they come from another one. */
export const canBegin = (campaign: string, profession: string) => BEGIN[campaign]?.includes(profession) ?? false;

/** `began` is whether the character began in this campaign. */
export function wayOf(all: MainQuest[], campaign: string, profession: string, began: boolean): { chapter: string; quests: MainQuest[] }[] {
  const chapters: { chapter: string; quests: MainQuest[] }[] = [];
  for (const one of all) {
    if (one.campaign !== campaign) continue;
    if (one.profession !== null && one.profession !== profession) continue;
    if (one.native !== null && one.native !== began) continue;
    const last = chapters.at(-1);
    // The way comes back to some regions later
    if (last?.chapter === one.chapter) last.quests.push(one);
    else chapters.push({ chapter: one.chapter, quests: [one] });
  }
  return chapters;
}

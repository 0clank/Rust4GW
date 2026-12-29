// The story of the four campaigns: every main quest and mission in its order, as the wiki has it. Which of our bots play it is in their routes, see src/community/routes.ts.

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

/** Those of all classes and of this one. `null`: those of no class. */
export const partsFor = ({ parts }: Chapter, profession: string | null): StoryPart[] => parts.filter((it) => it.profession === null || it.profession === profession);

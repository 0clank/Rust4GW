// Where everything is from that a team needs: elites from bosses, other skills from trainers and quests, runes from traders. The server makes
// it out of the lists of foes, NPCs and quests, so that the page does not have to load all of them: server/sources.ts.

/** A place with somebody who teaches or sells. */
export interface Town {
  name: string;
  /** The slug of its map, if there is one. */
  map: string | null;
  /** 0 for a town, and more the harder it is to get there. */
  effort: number;
}

export interface Seller {
  slug: string;
  name: string;
  /** By their place in `towns`, the easiest one first. */
  towns: number[];
  /** Teaches for hero skill points, and not for gold: https://wiki.guildwars.com/wiki/Hero_skill_trainer */
  forHeroPoints: boolean;
}

export interface Capture {
  /** The boss. */
  name: string;
  slug: string;
  map: { id: number; slug: string; name: string; region: string | null };
  /** When it is there, and in which mode if not in both. */
  words: string;
  /** 0 if it is always there. */
  effort: number;
  /** Not only in a quest or sometimes, and at a known place. */
  isSure: boolean;
}

export interface FromQuest {
  slug: string;
  name: string;
  /** Who gives the quest, and where. */
  from: string | null;
  at: string | null;
}

/** Skills go by their slugs. */
export interface Sources {
  towns: Town[];
  sellers: Seller[];
  /** Who teaches it, by their place in `sellers`. */
  taught: Record<string, number[]>;
  quests: Record<string, FromQuest[]>;
  captures: Record<string, Capture[]>;
  /** By their place in `sellers`. */
  runeTraders: number[];
  /** Gold for a rune or an insignia, by its `mod`, as a rune trader once asked for it. */
  prices: Record<string, number>;
}

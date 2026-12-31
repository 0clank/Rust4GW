// What the page and the bot of Discord show of the Zaishen quests of a day. The server puts it together: server/today.ts

import type { Mode } from "../build-editor/team";
import type { Result } from "../measured/results";
import type { Point } from "../site/board";
import type { Glyph } from "../site/glyphs";
import type { Zaishen } from "./rotation";

export const KINDS: Record<Zaishen, { name: string; what: string }> = {
  mission: { name: "Mission", what: "Zaishen mission" },
  bounty: { name: "Bounty", what: "Zaishen bounty" },
  vanquish: { name: "Vanquish", what: "Zaishen vanquish" },
};

export const SIGN_OF: Record<Zaishen, Glyph> = { mission: "flag", bounty: "skull", vanquish: "swords" };

/** Where one has to go, if it is one of our maps. */
export interface MapOfQuest {
  id: number;
  slug: string;
  name: string;
  hasGround: boolean;
}

/** Somebody whom a bounty is on. */
export interface Target {
  slug: string;
  name: string;
  profession: string | null;
  /** The name of its picture in the wiki. */
  picture: string | null;
  /** Its elite skills. */
  elites: { name: string; profession: string | null }[];
}

export interface TeamOfDay {
  name: string;
  mode: Mode;
  result: Result;
  /** Its page here. */
  link: string;
  members: { name: string; profession: string; skills: { name: string; profession: string | null; elite: boolean }[] }[];
  /** It played on this very map. Otherwise it is the best one of all maps that we know. */
  isFromHere: boolean;
}

export interface QuestOfDay {
  kind: Zaishen;
  name: string;
  /** Such as "Bogroot Growths". It can be a place of which we have no map. */
  where: string;
  map: MapOfQuest | null;
  /** How many levels a dungeon has. The map is the first one. */
  levels: number;
  targets: Target[];
  /** Where the targets are on the map. */
  marks: Point[];
  /** The marks are from a list, and nobody has recorded them. */
  isAboutRight: boolean;
  /** Where foes were recorded in hard mode. */
  foes: Point[];
  /** The page of the mission here. */
  page: string | null;
  wiki: string;
  /** Whether our simulation can play there. */
  isPlayable: boolean;
  team: TeamOfDay | null;
}

export interface Today {
  day: string;
  quests: QuestOfDay[];
}

/** "in Bogroot Growths, 2 levels". Nothing for one level if the quest is called like the place. */
export function whereIs({ name, where, levels }: Pick<QuestOfDay, "name" | "where" | "levels">): string {
  return [where === name ? "" : `in ${where}`, levels > 1 ? `${levels} levels` : ""].filter(Boolean).join(", ");
}

/** "3 h 12 min", rounded up, so that it never says that there is no time left. */
export function timeLeft(milliseconds: number): string {
  const all = Math.max(1, Math.ceil(milliseconds / 60_000));
  const [hours, minutes] = [Math.floor(all / 60), all % 60];
  return [hours > 0 ? `${hours} h` : "", minutes > 0 ? `${minutes} min` : ""].filter(Boolean).join(" ");
}

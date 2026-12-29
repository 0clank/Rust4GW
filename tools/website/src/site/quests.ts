// How all pages call the kinds of quests.

import type { QuestKind } from "./data";

export const QUEST_NAMES: Record<QuestKind, { one: string; many: string }> = {
  main: { one: "Main quest", many: "Main quests" },
  side: { one: "Side quest", many: "Side quests" },
  mission: { one: "Mission", many: "Missions" },
  festival: { one: "Festival quest", many: "Festival quests" },
};

/** In the order they came out. */
export const CAMPAIGNS = ["Prophecies", "Factions", "Nightfall", "Eye of the North"];

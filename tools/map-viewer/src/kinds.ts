// What kinds of NPCs there are, how each one is drawn, and which quests are marked at them.

import type { Npc } from "./world";

interface Look {
  name: string;
  color: string;
  /** Drawn in white on the color, 24 wide and high, with the rule "evenodd". Missing for those who only have the letters of their class */
  icon?: string;
}

/** By their names in npc_kind of world.db, which decides who is of which kind. */
export const KINDS = {
  storage: { name: "Storage", color: "#6d4c33", icon: "M5 5h14a3 3 0 0 1 3 3v3h-8v-1h-4v1H2V8a3 3 0 0 1 3-3zM2 13h8v2h4v-2h8v7H2z" },
  merchant: { name: "Merchants", color: "#b35900", icon: "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM12 6a6 6 0 1 1 0 12a6 6 0 1 1 0-12zM11 8h2v8h-2z" },
  materials: { name: "Material traders", color: "#4a6b2a", icon: "M12 2l5 3v5l-5 3-5-3V5zM6 12l4.700 2.700V20L6 22.500 1.300 20v-5.300zM18 12l4.700 2.700V20L18 22.500 13.300 20v-5.300z" },
  runes: { name: "Rune traders", color: "#8e2a8e", icon: "M12 1l9 11-9 11L3 12zM12 7l-4 5 4 5 4-5z" },
  dyes: { name: "Dye traders", color: "#c2347a", icon: "M12 2c4 6 7 9 7 13a7 7 0 0 1-14 0c0-4 3-7 7-13z" },
  scrolls: { name: "Scroll traders", color: "#6b6240", icon: "M5 3h14v18H5zM8 7v2h8V7zM8 11v2h8v-2zM8 15v2h5v-2z" },
  weapons: { name: "Weaponsmiths", color: "#5b4b8a", icon: "M21 3v3.500l-9.500 9.500-3.500-3.500L17.500 3zM6 12l6 6-1.800 1.800-2-2L5 21l-2-2 3.200-3.200-2-2z" },
  armor: { name: "Armorers", color: "#3f5fa8", icon: "M12 2l8 3v6c0 5-3.400 9-8 11-4.600-2-8-6-8-11V5z" },
  crafters: { name: "Other crafters", color: "#8c4a2f", icon: "M4 4h11l5 5-3 2-2.500-2.500H13V21H9V10H4z" },
  collector: { name: "Collectors", color: "#7a5c00", icon: "M8 8V7a4 4 0 0 1 8 0v1h3l1 13H4L5 8zM10 8h4V7a2 2 0 0 0-4 0z" },
  skills: { name: "Skill and class trainers", color: "#005f9e", icon: "M2 5c3-1.500 7-1.500 9 .5V20c-2-2-6-2-9-.5zM22 5c-3-1.500-7-1.500-9 .5V20c2-2 6-2 9-.5z" },
  travel: { name: "Missions, gates and travel", color: "#00727f", icon: "M4 4h14l4 3.500-4 3.500h-5v11h-2V11H4z" },
  guild: { name: "Guild and faction", color: "#7b2d3b", icon: "M5 2h2v2h13l-4 5 4 5H7v8H5z" },
  pets: { name: "Pet tamers", color: "#2b6e4f", icon: "M12 11c3 0 6 4 6 7s-3 3-6 3-6 0-6-3 3-7 6-7zM4.500 8a2 2.600 0 1 1 0 5.200a2 2.600 0 1 1 0-5.200zM9 3a2 2.800 0 1 1 0 5.600a2 2.800 0 1 1 0-5.600zM15 3a2 2.800 0 1 1 0 5.600a2 2.800 0 1 1 0-5.600zM19.500 8a2 2.600 0 1 1 0 5.200a2 2.600 0 1 1 0-5.200z" },
  clothes: { name: "Costumes and hats", color: "#a0408f", icon: "M8 5c0-2.500 8-2.500 8 0l1.500 9c3 .3 5.500 1.300 5.500 3 0 2-5 3.500-11 3.500S1 19 1 17c0-1.700 2.500-2.700 5.500-3z" },
  henchmen: { name: "Henchmen and heroes", color: "#2f7d32", icon: "M9 4a4 4 0 1 1 0 8a4 4 0 1 1 0-8zM1.500 20.500c0-4.500 3-7 7.500-7s7.500 2.500 7.500 7zM17.500 6a3 3 0 1 1 0 6a3 3 0 1 1 0-6zM18.500 20.500c0-2.500-.6-4.500-2-6.300 3.500-.8 6 1.800 6 6.300z" },
  guard: { name: "Guards", color: "#55646c", icon: "M12 2a8 8 0 0 1 8 8v11h-6v-7h2v-3H8v3h2v7H4V10a8 8 0 0 1 8-8z" },
  others: { name: "Other NPCs", color: "#00796b" },
} satisfies Record<string, Look>;

export type Kind = keyof typeof KINDS;
export const kinds = Object.keys(KINDS) as Kind[];

export const isKind = (name: string): name is Kind => name in KINDS;
export const lookOf = (kind: Kind): Look => KINDS[kind];

// Quests

export const QUESTS = {
  questsMain: { name: "Main quests", sign: "!", color: "#f0b400", ink: "#26343b" },
  questsSide: { name: "Side quests", sign: "!", color: "#2458a6", ink: "#ffffff" },
  questsClass: { name: "Quests of a class", sign: "★", color: "#2458a6", ink: "#ffffff" },
  questsOn: { name: "Goes on or ends here", sign: "?", color: "#ffffff", ink: "#26343b" },
} as const;

export type QuestLayer = keyof typeof QUESTS;
export const questLayers = Object.keys(QUESTS) as QuestLayer[];

export interface Marks {
  layers: QuestLayer[];
  /** For whom the quests of a class are */
  classes: string[];
  /** One of the quests of a class is a main quest too */
  isClassMain: boolean;
}

/** Which marks an NPC gets. With a class, quests of the others do not count. */
export function marksOf({ wiki }: Pick<Npc, "wiki">, profession: string | null): Marks {
  const quests = (wiki?.quests ?? []).flatMap((quest) => {
    const { classes } = quest;
    const isFor = profession === null || classes.length === 0 || classes.includes(profession);
    return isFor && quest.kind !== "Mission" ? [{ quest, classes }] : [];
  });
  const given = quests.filter(({ quest }) => quest.gives);
  const classes = [...new Set(given.flatMap((one) => one.classes))].filter((one) => profession === null || one === profession);
  const has: Record<QuestLayer, boolean> = {
    questsMain: given.some(({ quest }) => quest.kind === "Primary quest"),
    questsSide: given.some(({ quest }) => quest.kind !== "Primary quest"),
    questsClass: classes.length > 0,
    questsOn: quests.some(({ quest }) => !quest.gives),
  };
  const isClassMain = given.some((one) => one.classes.length > 0 && one.quest.kind === "Primary quest");
  return { layers: questLayers.filter((layer) => has[layer]), classes, isClassMain };
}

// The quests of an NPC, in words.

import type { WikiQuest } from "./world";

export interface Told {
  name: string;
  /** What matters before one opens it: whether it is a main quest, and who can do it */
  short: string;
  facts: { title: string; rows: string[] }[];
  source: string | null;
}

const upper = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);

/** The wiki calls main quests primary, and the others secondary. */
function kindOf({ kind }: WikiQuest): string[] {
  if (!kind) return [];
  return [kind === "Primary quest" ? "Main quest" : kind === "Secondary quest" ? "Side quest" : kind];
}

/** Those that the NPC gives come first, and main quests before the others. */
export function questsOf(quests: WikiQuest[]): Told[] {
  const rank = (quest: WikiQuest) => (quest.gives ? 0 : 2) + (quest.kind === "Primary quest" ? 0 : 1);
  return [...quests].sort((a, b) => rank(a) - rank(b)).map(told);
}

function told(quest: WikiQuest): Told {
  const of = (...kinds: string[]) => quest.needs.filter(({ kind }) => kinds.includes(kind)).map(({ text }) => text);
  const professions = of("profession").join(" or ");
  const needs = [
    ...(professions ? [upper(professions)] : []),
    ...of("character", "level", "campaign", "other"),
    ...of("hero").map((hero) => `${hero} in the party`),
    ...(quest.alone ? ["Without a party"] : []),
  ];
  const rewards = quest.rewards.map(({ what, amount, onlyIf }) => {
    const reward = amount === 1 ? what : `${amount.toLocaleString("en")} ${what}`;
    return onlyIf ? `${reward} (${onlyIf})` : reward;
  });
  const facts = [
    { title: "Needs", rows: needs },
    { title: "Comes after", rows: quest.before },
    { title: "Follow-up", rows: quest.after },
    { title: "To do", rows: quest.steps },
    { title: "Reward", rows: rewards },
  ];
  return {
    name: quest.name,
    short: [
      ...kindOf(quest),
      ...(professions ? [upper(professions)] : []),
      ...of("level"),
      ...(quest.master ? ["difficult"] : []),
      ...(quest.repeatable ? ["repeatable"] : []),
      ...(quest.gives ? ["starts here"] : []),
    ].join(", "),
    facts: facts.filter(({ rows }) => rows.length > 0),
    source: quest.source,
  };
}

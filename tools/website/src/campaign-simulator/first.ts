// What the page shows at first: results/ has a whole campaign of each class on both sides with these settings. scripts/campaign/play.ts
// plays them.

import { NOTHING, type Story, type Wanted } from "./story";

export const FIRST: Wanted = { profession: "warrior", side: "kurzick", mercenaries: true, quickHeroes: true, sideQuests: false, seed: 1 };

export const fileOf = ({ profession, side }: Pick<Wanted, "profession" | "side">) => `${side}-${profession}.json`;

const PLAYED = import.meta.glob<{ default: Pick<Story, "steps" | "played"> }>("./results/*.json");

/** Whether there is a file for it, and it does not have to be played. */
export const isFirst = ({ mercenaries, quickHeroes, sideQuests, seed }: Wanted) =>
  mercenaries === FIRST.mercenaries && quickHeroes === FIRST.quickHeroes && sideQuests === FIRST.sideQuests && seed === FIRST.seed;

/** `null` if nobody has played it before. */
export async function askFirst(wanted: Wanted): Promise<Story | null> {
  const file = isFirst(wanted) && PLAYED[`./results/${fileOf(wanted)}`];
  return file ? { ...NOTHING, ...(await file()).default, isOver: true } : null;
}

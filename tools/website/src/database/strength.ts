// How strong a foe is in each mode, from the wiki, from recordings, or from what others of its level have.

import type { FoeOf, Level } from "../site/data";
import type { Mode } from "../site/now";
import { levelsIn } from "./model";

/** Armor grows with the level only up to here: decision 349. */
const ARMORED = 20;
const PER_LEVEL = 3;
const WEAPONS = ["blunt", "piercing", "slashing"];

/** Its armor by what hits it, in as few words as possible, and whether it is only what most foes of its level have. */
export function armorOf(foe: Pick<FoeOf, "armor" | "armorLevel" | "levels" | "spots">, mode: Mode, levels: readonly Level[]): { all: [name: string, armor: number][]; isGuess: boolean } {
  const level = levelsIn(foe, mode).at(-1);
  if (level === undefined) return { all: [], isGuess: false };
  if (foe.armor.length === 0) {
    const usual = levels.find((it) => it.level === (mode === "hard" ? Math.min(level, ARMORED) : level))?.armor;
    return { all: usual === undefined ? [] : [["Armor", usual]], isGuess: true };
  }
  // The wiki has the armor of normal mode
  const known = foe.armorLevel ?? levelsIn(foe, "normal").at(-1) ?? level;
  const more = Math.max(0, Math.min(level, ARMORED) - Math.min(known, ARMORED)) * PER_LEVEL;
  const byKind = new Map(foe.armor.map(([kind, armor]) => [kind, armor + more]));
  if (byKind.has("all")) return { all: [["Armor", byKind.get("all")!]], isGuess: false };
  const groups = Map.groupBy([...byKind], ([kind]) => (WEAPONS.includes(kind) ? "weapons" : "elements"));
  const all = [...groups].flatMap(([group, kinds]): [string, number][] => {
    const same = kinds.every(([, armor]) => armor === kinds[0]![1]);
    return same ? [[`Armor against ${group}`, kinds[0]![1]]] : kinds.map(([kind, armor]) => [`Armor against ${kind}`, armor]);
  });
  return { all, isGuess: false };
}

/** Its health in recordings, or what foes of its level have. Bosses have more than others, so nothing is said of them without a recording. */
export function healthOf(foe: Pick<FoeOf, "health" | "levels" | "spots" | "boss">, mode: Mode, levels: readonly Level[]): { health: number; isGuess: boolean } | null {
  const level = levelsIn(foe, mode).at(-1);
  if (level === undefined) return null;
  const seen = mode === "hard" ? foe.health.find(([it]) => it === level)?.[1] : undefined;
  if (seen !== undefined) return { health: seen, isGuess: false };
  const usual = levels.find((it) => it.level === level);
  return !usual || foe.boss ? null : { health: usual.health + (mode === "hard" ? usual.moreInHardMode : 0), isGuess: true };
}

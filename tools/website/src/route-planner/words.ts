// How steps are called, and what they say about themselves.

import type { Game } from "../build-editor/numbers";
import type { Team } from "../build-editor/team";
import type { Glyph } from "../site/glyphs";
import { exitOf, RANGES, type Doing, type OfSkill, type Part, type Point, type Range, type Step } from "./way";

/** Doing them is what a step with several parts is for, the most important one first. */
const FIRST: Doing[] = ["exit", "fight", "pull", "loot", "chests", "among", "walk", "skill", "stay", "come", "wait"];

export const mainOf = ({ parts }: Step): Part => parts.toSorted((a, b) => FIRST.indexOf(a.do) - FIRST.indexOf(b.do))[0]!;

const SIGNS: Record<Doing, Glyph> = {
  walk: "route",
  pull: "pull",
  among: "swords",
  fight: "swords",
  skill: "spark",
  wait: "clock",
  stay: "flag",
  come: "flag",
  loot: "bag",
  chests: "bag",
  exit: "right",
};
export const signOf = (step: Step): Glyph => SIGNS[mainOf(step).do];

export const NAMES: Record<Doing, string> = {
  walk: "Walk",
  pull: "Pull",
  among: "Go among them",
  fight: "Fight",
  skill: "Use skills",
  wait: "Wait",
  stay: "The heroes stay behind",
  come: "The heroes come back",
  loot: "Pick up the loot",
  chests: "Open chests",
  exit: "Go to the next map",
};

/** What the page says about a part below its name. */
export const ABOUT: Record<Exclude<Doing, "skill">, string> = {
  walk: "Straight from point to point, past all foes and without fighting back.",
  pull: "Goes towards the nearest foe of the circle until it notices you.",
  among: "Goes into the middle of the group that is nearest to this point.",
  fight: "Goes there and kills everything in the circle, with the whole team and all its skills.",
  wait: "Stands still, also while foes attack.",
  stay: "Sends all heroes to this point, away from the foes.",
  come: "The heroes follow you again.",
  loot: "Picks up what your loot settings want.",
  chests: "Opens the chests around you.",
  exit: "Goes past all foes to the exit and through it. All steps behind it are on the next map.",
};

/** How a map is called, by its number. */
export type NameOf = (map: number) => string;

export const pointOf = ([x, y]: Point) => `${Math.round(x)}, ${Math.round(y)}`;
export const wordsOfRange = (range: Range) => (typeof range === "number" ? String(range) : `${range} range`);
export const RANGE_NAMES = Object.keys(RANGES) as (keyof typeof RANGES)[];

export function skillOf(game: Game, team: Team, { who, slot }: OfSkill): { id: number; name: string } {
  const id = team.members[who]?.skills[slot - 1] ?? 0;
  return { id, name: id ? game.skillName(id) : `empty slot ${slot}` };
}

/** `from` is the outpost or the map that the player comes from, for the first step on a map. */
export function titleOf(step: Step, from: string | null, nameOf: NameOf): string {
  if (step.name) return step.name;
  const main = mainOf(step);
  if (main.do === "exit") return `Go to ${nameOf(main.map)}`;
  return from && main.do === "walk" ? `Run in from ${from}` : NAMES[main.do];
}

const MOST_WORDS = 3;

/** "to 700, -16700, Shadow Form, 2 s". Few words, so that they fit into one line. */
export function aboutOf(game: Game, team: Team, step: Step): string {
  const words: string[] = [];
  const exit = exitOf(step);
  if (exit) words.push(`through the exit at ${pointOf(exit.at)}`);
  for (const part of step.parts) {
    // Everybody has to walk to an exit
    if (part.do === "walk" && exit) continue;
    if (part.do === "walk") words.push(`${words.some((it) => it.startsWith("to ")) ? "then" : "to"} ${pointOf(part.points.at(-1)!)}`);
    else if (part.do === "pull") words.push(`the foes at ${pointOf(part.at)}`);
    else if (part.do === "fight") words.push(`all at ${pointOf(part.at)}`);
    else if (part.do === "among") words.push(`to the foes at ${pointOf(part.at)}`);
    else if (part.do === "skill") words.push(skillOf(game, team, part).name);
    else if (part.do === "wait") words.push(part.until === undefined ? (part.while === undefined ? `wait ${part.seconds} s` : "until they are dead") : "until they are close");
    else if (part.do === "stay") words.push(`at ${pointOf(part.at)}`);
  }
  const shown = words.slice(0, MOST_WORDS).join(", ");
  return words.length > MOST_WORDS ? `${shown} and ${words.length - MOST_WORDS} more` : shown;
}

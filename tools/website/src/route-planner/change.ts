// Changes to the steps of a way. Each step stays on its map, and the exit is the last thing that happens there.

import { toExit } from "./path";
import { exitOf, placesOf, type Leg, type OfExit, type Part, type Point, type Step } from "./way";

/** Around the walls of a map. */
export type WalkTo = (from: Point, to: Point) => Point[];

/** Behind the last step on a map, but before the one that leaves it. */
export function endOf({ first, steps }: Leg): number {
  const last = steps.at(-1);
  return first + steps.length - (last && exitOf(last) ? 1 : 0);
}

/** Where new steps go: behind the chosen one if it is on this map, and otherwise to its end. */
export const placeFor = (leg: Leg, chosen: number | null): number => (chosen === null || chosen < leg.first || chosen >= endOf(leg) ? endOf(leg) : chosen + 1);

/** Where the player is before the step at `place`. `start` is where one comes in. */
export const placeBefore = ({ first, steps }: Leg, place: number, start: Point): Point => placesOf(steps, start)[place - first - 1] ?? start;

/** The walk to an exit from somewhere, and through it. The bot goes straight for the last piece. */
export function exitStep(from: Point, { at, map }: Omit<OfExit, "do">, walkTo: WalkTo): Step {
  const points = toExit(from, walkTo(from, at), at);
  const walk: Part[] = points.length > 0 ? [{ do: "walk", points }] : [];
  return { name: "", parts: [...walk, { do: "exit", at, map }] };
}

/** All steps of a way when those on one of its maps are others. If it is somewhere else at the end of them, it finds a new way to the exit. */
export function changed(all: readonly Step[], leg: Leg, steps: readonly Step[], start: Point, walkTo: WalkTo): Step[] {
  const next = { ...leg, steps: [...steps] };
  const last = steps.at(-1);
  const exit = last && exitOf(last);
  if (exit) {
    const [before, after] = [placeBefore(leg, endOf(leg), start), placeBefore(next, endOf(next), start)];
    if (before[0] !== after[0] || before[1] !== after[1]) {
      const [first, ...others] = last.parts;
      const [walk] = exitStep(after, exit, walkTo).parts;
      // How it walks stays the same, such as when to heal
      const parts: Part[] = walk?.do === "walk" ? [first?.do === "walk" ? { ...first, points: walk.points } : walk] : [];
      next.steps[next.steps.length - 1] = { ...last, parts: [...parts, ...(first?.do === "walk" ? others : last.parts)] };
    }
  }
  return [...all.slice(0, leg.first), ...next.steps, ...all.slice(leg.first + leg.steps.length)];
}

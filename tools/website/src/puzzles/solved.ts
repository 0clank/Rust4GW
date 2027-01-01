// How our own teams did in the puzzle fights, as a proof that each can be solved. scripts/puzzles/play.ts writes the numbers.

import all from "./solved.json";

export interface Solved {
  /** On average, until the boss was dead. */
  seconds: number;
  deaths: number;
}

export const solvedIn = (slug: string): Solved | undefined => (all as Record<string, Solved>)[slug];

// The best that somebody has done in the puzzle fights of this month, as this browser remembers it. So one can see it without an account.

import { z } from "zod";
import { keep, readKept } from "../site/kept";
import { byScore, type Score } from "./season";

const BEST = "puzzles.best";

const kept = z.object({ month: z.string(), best: z.record(z.string(), z.object({ won: z.number(), seconds: z.number(), deaths: z.number() })) });

/** By the slugs of the puzzles. Each month has its own simulation, so the times of another one say nothing. */
export function ownBests(month: string): Record<string, Score> {
  const read = kept.safeParse(readKept(BEST));
  return read.success && read.data.month === month ? read.data.best : {};
}

/** Keeps it if it is better than what was there, and says what is the best now. */
export function keepBest(month: string, slug: string, score: Score): Score {
  const best = ownBests(month);
  const before = best[slug];
  if (before && byScore(before, score) <= 0) return before;
  keep(BEST, { month, best: { ...best, [slug]: score } });
  return score;
}

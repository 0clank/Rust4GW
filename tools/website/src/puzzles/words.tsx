// Small words that both pages of the puzzle fights share.

import { Sign } from "../site/ui";
import { count } from "../site/words";
import { SEEDS, type Puzzle } from "./puzzles";
import { isSolved, timesOf, type Score } from "./season";

/** "1:31.4". A mean of five runs is between two seconds, and somebody else can be there too. */
export function exactly(seconds: number): string {
  const all = Math.round(seconds * 10);
  return `${Math.floor(all / 600)}:${String(Math.floor(all / 10) % 60).padStart(2, "0")}.${all % 10}`;
}

export const resultOf = (score: Score) => (isSolved(score) ? exactly(score.seconds) : `won ${score.won} of ${SEEDS.length}`);

const nameOf = new Intl.DateTimeFormat("en-GB", { month: "long", timeZone: "UTC" });
/** "January" */
export const nameOfMonth = (month: string) => nameOf.format(timesOf(month).opens);

const DAY = 24 * 60 * 60_000;
/** "3 days", and "1 day" until the end. */
export const daysLeft = (month: string, now: number) => count(Math.max(1, Math.ceil((timesOf(month).closes - now) / DAY)), "day");

const HOW_HARD = { 1: "Easy", 2: "Medium", 3: "Hard" } as const;
export const Hard = ({ of }: { of: Puzzle["hard"] }) => (
  <span className="how-hard" title={`${HOW_HARD[of]} to solve`}>
    <span className="unseen">{HOW_HARD[of]} to solve</span>
    {[1, 2, 3].map((it) => (
      <i key={it} className={it <= of ? "is-on" : undefined}>
        <Sign of="skull" size={15} />
      </i>
    ))}
  </span>
);

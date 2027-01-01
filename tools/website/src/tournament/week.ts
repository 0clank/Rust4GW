// When a tournament begins and ends. All times are in UTC, and 16:00 is when a day of the game begins: src/today/rotation.ts

const HOUR = 60 * 60_000;
const DAY = 24 * HOUR;
const WEEK = 7 * DAY;
/** 5 January 1970 was a Monday. */
const FIRST = Date.UTC(1970, 0, 5, 16);

/** So many go to the finals. */
export const FINALISTS = 8;
/** A round of the finals, by how many teams are still in it. */
export const ROUNDS = [8, 4, 2] as const;
export type Round = (typeof ROUNDS)[number];
export const isRound = (it: number): it is Round => ROUNDS.some((round) => round === it);
export const NAME_OF: Record<Round, string> = { 8: "Quarter-finals", 4: "Semi-finals", 2: "Final" };

export interface Times {
  /** Monday, 16:00. */
  opens: number;
  /** Saturday, 16:00. */
  closes: number;
  /** From then on everybody can see how a round has ended. The server needs the hours before it to play. */
  shown: Record<Round, number>;
  /** The next one begins. */
  ends: number;
}

/** The Monday on which the week of this moment began: "2027-01-04". */
export const weekOf = (now: number): string => new Date(FIRST + Math.floor((now - FIRST) / WEEK) * WEEK).toISOString().slice(0, 10);

export function timesOf(week: string): Times {
  const opens = Date.parse(`${week}T16:00:00Z`);
  const closes = opens + 5 * DAY;
  return { opens, closes, shown: { 8: closes + 4 * HOUR, 4: closes + DAY, 2: closes + DAY + 3 * HOUR }, ends: opens + WEEK };
}

export const weekAfter = (week: string, weeks = 1): string => new Date(timesOf(week).opens + weeks * WEEK).toISOString().slice(0, 10);

export const isWeek = (text: string): boolean => /^\d{4}-\d\d-\d\d$/.test(text) && !Number.isNaN(Date.parse(text)) && weekOf(timesOf(text).opens) === text;

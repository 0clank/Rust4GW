// How the pages of the tournament write its times and its teams.

import { timeLeft } from "../today/today";
import { clock } from "../site/words";
import type { Finalist } from "./tournament";

const DAY = 24 * 60 * 60_000;
// In the time of whoever looks at the page
const weekday = new Intl.DateTimeFormat("en-GB", { weekday: "long" });
const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long" });
const hour = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });

/** "Saturday, 17:00" */
export const momentOf = (time: number) => `${weekday.format(time)}, ${hour.format(time)}`;
/** "Saturday, 9 January, 17:00" */
export const dateOf = (time: number) => `${weekday.format(time)}, ${day.format(time)}, ${hour.format(time)}`;
/** "4 January" */
export const dayOf = (time: number) => day.format(time);

/** "4 days 3 h", and minutes only on the last day. */
export function untilWords(milliseconds: number): string {
  const days = Math.floor(milliseconds / DAY);
  if (days === 0) return timeLeft(milliseconds);
  const hours = Math.floor((milliseconds % DAY) / (DAY / 24));
  return `${days} ${days === 1 ? "day" : "days"}${hours > 0 ? ` ${hours} h` : ""}`;
}

/** An admin can take away the name of a team. */
export const nameOf = ({ name, by }: Pick<Finalist, "name" | "by">) => name || `Team of ${by}`;

/** "14:20", of what a team needs on average, with all that is added. */
export const resultOf = (seconds: number) => clock(seconds);

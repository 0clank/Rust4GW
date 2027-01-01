// The simulation of a contest stays the same until it is over, while the website goes on. When something new comes into the party file, a
// simulation from before refuses it: crates/gw-simulate/src/team.rs. Then it is played without that, as on the first day.

import { whyOf } from "../site/words";

/** So many new things can have come in since. */
const MOST = 8;

function without(value: unknown, field: string): unknown {
  if (Array.isArray(value)) return value.map((it) => without(it, field));
  if (typeof value !== "object" || value === null) return value;
  return Object.fromEntries(Object.entries(value).flatMap(([name, it]) => (name === field ? [] : [[name, without(it, field)]])));
}

/** The browser and the server both come to the same party, because the same simulation refuses the same. */
export async function asItKnows<T>(party: object, play: (party: object) => Promise<T>): Promise<T> {
  let known = party;
  for (let tries = 0; ; tries++) {
    try {
      return await play(known);
    } catch (error) {
      const field = /unknown field `(\w+)`/.exec(whyOf(error))?.[1];
      const next = field === undefined ? known : (without(known, field) as object);
      // It can also be about something else, such as the file of a bot
      if (tries === MOST || JSON.stringify(next) === JSON.stringify(known)) throw error;
      known = next;
    }
  }
}

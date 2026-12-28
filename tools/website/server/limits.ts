// How often somebody may ask for something. It is only in memory, and forgotten after the time is over.

const MINUTE = 60_000;

export class Limit {
  readonly #most: number;
  readonly #time: number;
  readonly #asked = new Map<string, { count: number; until: number }>();

  /** `most` in so many minutes. */
  constructor(most: number, minutes: number) {
    this.#most = most;
    this.#time = minutes * MINUTE;
  }

  /** Counts, and says whether it is still allowed. `who` is a user or an address. */
  allows(who: string, count = 1, now = Date.now()): boolean {
    const known = this.#asked.get(who);
    if (known && known.until > now) {
      known.count += count;
      return known.count <= this.#most;
    }
    // Whoever has not come back for a while does not have to be remembered
    for (const [other, { until }] of this.#asked) if (until <= now) this.#asked.delete(other);
    this.#asked.set(who, { count, until: now + this.#time });
    return count <= this.#most;
  }
}

// The time of a replay. Only the parts of the page that show it are drawn again while it moves.

import { useSyncExternalStore } from "preact/compat";

/** How much faster than the game the replay of a whole map goes. */
const FASTER = 40;

export class Clock {
  plays = false;
  private frame = 0;
  private readonly ears = new Set<() => void>();

  /** Milliseconds. It begins at the end, so that everything can be seen. */
  constructor(
    readonly end: number,
    public now = end,
    private readonly faster = FASTER,
  ) {}

  /** Somebody has chosen this time. */
  set(now: number) {
    this.stop();
    this.move(now);
  }

  toggle() {
    if (this.plays) return this.stop();
    if (this.now >= this.end) this.now = 0;
    this.plays = true;
    let last = performance.now();
    const step = (time: number) => {
      const more = (time - last) * this.faster;
      last = time;
      this.frame = requestAnimationFrame(step);
      if (this.now + more >= this.end) this.stop();
      this.move(this.now + more);
    };
    this.frame = requestAnimationFrame(step);
    this.tell();
  }

  stop() {
    cancelAnimationFrame(this.frame);
    this.plays = false;
    this.tell();
  }

  readonly hear = (ear: () => void) => {
    this.ears.add(ear);
    return () => void this.ears.delete(ear);
  };

  private move(now: number) {
    this.now = Math.min(this.end, Math.max(0, now));
    this.tell();
  }

  private tell() {
    for (const ear of this.ears) ear();
  }
}

export const useNow = (clock: Clock) => useSyncExternalStore(clock.hear, () => clock.now);
export const usePlays = (clock: Clock) => useSyncExternalStore(clock.hear, () => clock.plays);

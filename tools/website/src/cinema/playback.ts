// The time of a film. It goes on by itself, faster where nothing happens and slower when a boss falls.

import { useSyncExternalStore } from "react";

export const SPEEDS = [0.25, 0.5, 1, 2, 4, 8] as const;

/** Milliseconds. If the page was away for longer, the film did not go on. */
const LONGEST_STEP = 100;

export class Playback {
  now = 0;
  plays = false;
  speed = 1;
  /** Faster on the way from one fight to the next. */
  isHurrying = true;
  /** How fast it goes right now. */
  pace = 1;
  private readonly ears = new Set<() => void>();
  private changes = 0;

  /** `paceAt` says how much faster or slower than usual a time is. */
  constructor(
    readonly end: number,
    private readonly paceAt: (now: number, isHurrying: boolean) => number,
  ) {}

  /** For each picture. Says whether the time has changed. */
  step(milliseconds: number): boolean {
    if (!this.plays) return false;
    const wanted = this.paceAt(this.now, this.isHurrying);
    // It does not begin to hurry at once, but stops at once
    this.pace = wanted < this.pace ? wanted : this.pace + (wanted - this.pace) * Math.min(1, milliseconds / 400);
    this.now = Math.min(this.end, this.now + Math.min(LONGEST_STEP, milliseconds) * this.speed * this.pace);
    if (this.now >= this.end) this.change({ plays: false });
    return true;
  }

  toggle() {
    if (!this.plays && this.now >= this.end) this.now = 0;
    this.change({ plays: !this.plays });
  }

  go(now: number) {
    [this.now, this.pace] = [Math.min(this.end, Math.max(0, now)), 1];
    this.change({});
  }

  change(some: Partial<Pick<Playback, "plays" | "speed" | "isHurrying">>) {
    Object.assign(this, some);
    this.changes += 1;
    for (const ear of this.ears) ear();
  }

  readonly hear = (ear: () => void) => {
    this.ears.add(ear);
    return () => void this.ears.delete(ear);
  };
  readonly version = () => this.changes;
}

/** Draws the part of the page again when somebody pressed something, but not for each picture. */
export const usePlayback = (it: Playback) => useSyncExternalStore(it.hear, it.version, it.version);

// Leads the camera of the 3D view of a map along a flight, until the visitor takes it.

import { useSyncExternalStore } from "react";
import type { Aim } from "../cinema/director";
import { Playback } from "../cinema/playback";
import type { Opened } from "../deep/use";
import type { Flight } from "./flight";

/** Milliseconds between two looks of the page at the time. The camera moves in each picture. */
const EACH = 100;

export class Pilot {
  readonly playback: Playback;
  private isLeading = false;
  /** The visitor looks around, and the flight waits. */
  isTaken = false;
  /** Milliseconds: of the last picture, and since the page has looked. */
  private last: number | null = null;
  private since = 0;
  private readonly ears = new Set<() => void>();
  private ticks = 0;

  constructor(
    readonly flight: Flight,
    private readonly view: Pick<Opened, "lead">,
  ) {
    this.playback = new Playback(flight.end, () => 1);
    this.playback.hear(() => this.tell());
  }

  /** For each picture of the map, with its time. */
  readonly at = (time: number): Aim => {
    const { playback } = this;
    const milliseconds = time - (this.last ?? time);
    this.last = time;
    if (playback.step(milliseconds)) {
      this.since += milliseconds;
      if (this.since >= EACH) this.tell();
    } else {
      // This picture is enough as long as nothing moves
      queueMicrotask(() => !playback.plays && this.lead(false));
    }
    return this.flight.at(playback.now);
  };

  /** The visitor has moved the map. */
  readonly taken = () => {
    [this.isLeading, this.isTaken] = [false, true];
    this.playback.change({ plays: false });
  };

  toggle() {
    this.playback.toggle();
    if (this.playback.plays) this.lead(true);
  }

  go(now: number) {
    this.playback.go(now);
    this.lead(true);
  }

  /** To the next stop or the one before it, and to the start or the end if there is none. */
  step(by: 1 | -1) {
    const { now, end } = this.playback;
    this.go(this.flight.next(now, by)?.from ?? (by === 1 ? end : 0));
  }

  close() {
    if (this.playback.plays) this.playback.change({ plays: false });
    this.lead(false);
  }

  readonly hear = (ear: () => void) => {
    this.ears.add(ear);
    return () => void this.ears.delete(ear);
  };
  readonly version = () => this.ticks;

  private lead(isLeading: boolean) {
    if (this.isLeading === isLeading) return;
    [this.isLeading, this.last] = [isLeading, null];
    if (isLeading) this.isTaken = false;
    this.view.lead(isLeading ? this : null);
  }

  private tell() {
    this.since = 0;
    this.ticks += 1;
    for (const ear of this.ears) ear();
  }
}

const NOBODY = { hear: () => () => {}, version: () => 0 };

/** Draws this part of the page again some times in a second, as long as the camera flies. */
export function usePilot(pilot: Pilot | null) {
  const { hear, version } = pilot ?? NOBODY;
  useSyncExternalStore(hear, version, version);
}

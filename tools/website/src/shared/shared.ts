// Teams and ways that people show to everybody.

import type { Mode } from "../build-editor/team";

export const SHARED_KINDS = ["team", "way"] as const;
export type SharedKind = (typeof SHARED_KINDS)[number];

export const MOST_NOTE = 1_000;
export const MOST_WHY = 300;

/** A row of the list. */
export interface SharedRow {
  id: string;
  kind: SharedKind;
  name: string;
  by: string;
  isMine: boolean;
  map: number;
  mode: Mode;
  classes: string[];
  /** From 1 to 5, or `null` if nobody has rated it. */
  stars: number | null;
  ratings: number;
  copies: number;
  /** Milliseconds since 1970. */
  changedAt: number;
}

export interface SharedOne extends SharedRow {
  note: string;
  /** A `Team` or a `Way`. */
  content: unknown;
  /** What the one who asks has given. */
  own: number | null;
  isHidden: boolean;
}

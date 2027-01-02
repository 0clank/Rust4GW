// Whether a team worked for players in the game, and what they say about it.

import type { Place } from "../leaderboard/leaderboard";

export const MOST_WORDS = 500;
/** So many reports hide a comment until an admin has looked at it. */
export const REPORTS_TO_HIDE = 3;

/** A team that somebody shares, in its place, or a team of the leaderboards. That one, or a shared one for any map, is meant in all places without `at`. */
export type About = { shared: string; at?: Place | null } | { team: string; at: Place | null };

/** So many players say it worked, of all who say something. */
export interface Tally {
  worked: number;
  all: number;
}

export interface CommentRow {
  id: string;
  by: string;
  /** They have shared this team, so it is about their own. */
  isSharer: boolean;
  isMine: boolean;
  worked: boolean;
  words: string;
  /** Where they have played it. */
  at: Place;
  /** The team was another one then. It is not in the tally. */
  isEarlier: boolean;
  /** Only who wrote it still sees it. */
  isHidden: boolean;
  /** Milliseconds since 1970. */
  changedAt: number;
}
export interface Comments {
  tally: Tally;
  /** Only those with words, and the own ones. The newest first. */
  rows: CommentRow[];
}

/** A comment for the admins: reported, or hidden. */
export interface ReportedComment extends Pick<CommentRow, "id" | "by" | "worked" | "words" | "changedAt"> {
  /** The team on whose page it was written. */
  shared: { id: string; name: string } | null;
  /** An admin has hidden it. */
  isHidden: boolean;
  reports: number;
}

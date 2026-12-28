// What the pages and the server know of recordings that people send in.

const MB = 1024 * 1024;
/** What one file may have, packed, as it is sent and kept. A vanquish of an hour takes about 10 MB. */
export const MOST_PACKED = 40 * MB;
/** What one person may send in. */
export const MOST_FILES = 100;
export const MOST_OF_ONE = 500 * MB;

/** One stay in an area with foes. */
export interface Visit {
  map: number;
  isHard: boolean;
  seconds: number;
  /** How many foes came into sight, and how many of them died. */
  foes: number;
  killed: number;
  /** The game said that no foe was left. */
  isCleared: boolean;
}

export interface OwnRecording {
  id: string;
  /** The name of the file. */
  name: string;
  /** Bytes, packed. */
  size: number;
  visits: Visit[];
  /** When it was played, and when it came here. */
  playedAt: number;
  sentAt: number;
  /** What it tells is in the database of the game. */
  isUsed: boolean;
}

/** What admins see. */
export interface SentRecording extends OwnRecording {
  by: string;
}

/** Where a file can be downloaded, by whoever has sent it and by admins. */
export const fileOf = (id: string) => `/api/recordings/${id}`;
export const SEND_TO = "/api/recordings";

// What an account keeps, so that it is the same on all devices.

export const KINDS = ["team", "way", "setting"] as const;
export type Kind = (typeof KINDS)[number];

/** One thing at its newest state, as the server has it. */
export interface Thing {
  kind: Kind;
  key: string;
  /** `null` if it was deleted. */
  value: unknown;
  /** Goes up with everything that somebody changes. */
  version: number;
}

/** What a device has changed. */
export interface Put {
  kind: Kind;
  key: string;
  value: unknown;
  /** The version that this device had before, or 0. If the server has another one, somebody else was faster, and it changes nothing. */
  base: number;
}

export interface Asked {
  /** The newest version that this device knows. */
  since: number;
  put: Put[];
}

export interface Answered {
  /** Everything that is newer than `since`, together with what this device has just sent. */
  things: Thing[];
  /** This device knows more than the server, whose database was lost or comes from a backup. So it has to begin anew. */
  isBehind: boolean;
}

/** So many things may be in one request. */
export const MOST_AT_ONCE = 200;
/** So many of one kind belong to somebody. */
export const MOST_OF_KIND = 500;
/** Letters of one thing as JSON. A team with everything has about 6,000. */
export const MOST_LETTERS = 60_000;

export const idOf = ({ kind, key }: { kind: Kind; key: string }) => `${kind}/${key}`;

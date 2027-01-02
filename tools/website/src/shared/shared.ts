// What people show to everybody: teams, teams of heroes, ways, and builds for one character.

import type { Mode } from "../build-editor/team";
import type { Tally } from "../comments/comments";
import type { ToolKey } from "../site/pages";

/** What people can share. `heroes` are a team without the player. A `build` is for the player, and `hero` is one for a hero. */
export const SHARED_KINDS = ["team", "heroes", "way", "build", "hero"] as const;
/** A `way` is drawn in the route planner. A `route` is that of a bot, and only comes with the website. */
export type SharedKind = (typeof SHARED_KINDS)[number] | "route";

/** On which page each kind is, and what it is called. */
export const KINDS = {
  team: { page: "teams", one: "team" },
  heroes: { page: "hero-teams", one: "hero team" },
  way: { page: "routes", one: "farm route" },
  route: { page: "routes", one: "route" },
  build: { page: "builds", one: "build" },
  hero: { page: "hero-builds", one: "hero build" },
} as const satisfies Record<SharedKind, { page: ToolKey; one: string }>;

/** The two kinds for one character: builds.ts */
export type BuildKind = "build" | "hero";
export const isBuild = (kind: SharedKind): kind is BuildKind => kind === "build" || kind === "hero";

/** The map of what is for no map, or for any of them: builds, hero teams, and the teams that come with the website. */
export const ANY_MAP = 0;

export const MOST_NAME = 80;
export const MOST_NOTE = 1_000;
export const MOST_WHY = 300;

/** A row of the list. */
export interface SharedRow {
  id: string;
  kind: SharedKind;
  name: string;
  by: string;
  isMine: boolean;
  /** Or `ANY_MAP`. */
  map: number;
  mode: Mode;
  classes: string[];
  /** What a build for one character plays. `null` for everything else. */
  bar: { secondary: string | null; skills: number[] } | null;
  /** From 1 to 5, or `null` if nobody has rated it. */
  stars: number | null;
  ratings: number;
  copies: number;
  /** What players say who have played this team in the game. Only in the list of teams. */
  said?: Tally;
  /** Milliseconds since 1970. */
  changedAt: number;
}

export interface SharedOne extends SharedRow {
  note: string;
  /** A `Team`, a `HeroTeam`, a `Way`, a `BotRoute` or a `Build`. */
  content: unknown;
  /** What the leaderboards call the team. `null` for everything else. */
  teamId: string | null;
  /** What the one who asks has given. */
  own: number | null;
  isHidden: boolean;
}

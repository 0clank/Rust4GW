// The teams that one can make a list for.

import type { Game } from "../build-editor/numbers";
import { lastTeam, savedTeams } from "../build-editor/store";
import type { Team } from "../build-editor/team";
import type { Candidate } from "../measured/known";
import { slugOf } from "../site/data";

export interface Choice {
  /** In the address as `team`. */
  key: string;
  group: "Yours" | "Known teams";
  /** What is said about the team besides its name. */
  note: string;
  team: Team;
}

/** It is only there with the link. */
export const LINKED = "of-the-link";
const OPEN = "open";

/** The one of the link comes first, then the one that is open in the build editor, the saved ones, and those that we have measured. */
export function choicesOf(game: Game, linked: Team | null, known: readonly Candidate[]): Choice[] {
  const open = lastTeam(game.basics);
  return [
    ...(linked ? [{ key: LINKED, group: "Yours" as const, note: "from the link", team: linked }] : []),
    ...(open ? [{ key: OPEN, group: "Yours" as const, note: "open in the build editor", team: open }] : []),
    ...savedTeams(game.basics).map((team) => ({ key: `my-${slugOf(team.name)}`, group: "Yours" as const, note: "saved", team })),
    ...known.map(({ key, team }) => ({ key, group: "Known teams" as const, note: "", team })),
  ];
}

/** For whoever has no team yet. It is the best one on more maps than any other: measured/overview.json. */
const USUAL = "7-hero-heroic-mesmerway-minions-weapons-that-lend-attributes";

/** Without a key, or with that of a team that this browser does not have, it is the first one of one's own. */
export function chosenOf(choices: readonly Choice[], key: string | null): Choice | undefined {
  const named = (key: string | null) => choices.find((it) => it.key === key);
  return named(key) ?? choices.find((it) => it.group === "Yours") ?? named(USUAL) ?? choices[0];
}

// Whether a team may take part. The page asks before it plays anything, and the server asks the same again.

import type { Game } from "../build-editor/numbers";
import { warningsOf } from "../build-editor/rules";
import type { Team } from "../build-editor/team";
import type { Contest } from "./contest";

/** As it is played there. */
export const teamFor = ({ map, farm, mode }: Pick<Contest, "map" | "farm" | "mode">, team: Team): Team => ({ ...team, map, farm, mode });

/** Why this team cannot take part. `null` if it can. */
export function whyNot(game: Game, contest: Contest, team: Team): string | null {
  const own = teamFor(contest, team);
  if (own.members.every((it) => it.skills.every((id) => id === 0))) return "Nobody has a skill";
  return warningsOf(game, own).wrong[0] ?? contest.why(game, own);
}

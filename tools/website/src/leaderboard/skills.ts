// Which skills the good teams of a place have in common.

import { joined, NOTHING, type Result } from "../measured/results";
import type { Placed } from "./leaderboard";

export interface SkillRow {
  id: number;
  /** Of so many teams somebody has it. */
  teams: number;
  /** What the teams with it did, and those without it. */
  with: Result;
  without: Result;
}

/** A skill that nearly nobody has says nothing, and neither does one that all have. */
const LEAST_TEAMS = 3;

const sum = (all: readonly Placed[]) => all.reduce((sum, { result }) => joined(sum, result), NOTHING);
const rate = ({ cleared, runs }: Result) => (runs === 0 ? 0 : cleared / runs);

/** Those that make the most difference first. */
export function skillsOf(all: readonly Placed[]): SkillRow[] {
  const ids = new Set(all.flatMap((it) => it.members.flatMap((one) => one.skills)).filter((id) => id !== 0));
  return [...ids]
    .map((id): SkillRow => {
      const has = (it: Placed) => it.members.some((one) => one.skills.includes(id));
      const own = all.filter(has);
      return { id, teams: own.length, with: sum(own), without: sum(all.filter((it) => !has(it))) };
    })
    .filter((it) => it.teams >= LEAST_TEAMS && all.length - it.teams >= LEAST_TEAMS)
    .sort((a, b) => rate(b.with) - rate(b.without) - (rate(a.with) - rate(a.without)) || b.teams - a.teams || a.id - b.id);
}

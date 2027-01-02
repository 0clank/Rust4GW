// Heroes that somebody shares as a team, without a build for the player: whoever takes them plays what they like.

import type { Basics } from "../build-editor/facts";
import { newMember, readTeam, type Member, type Team } from "../build-editor/team";

export interface HeroTeam {
  name: string;
  notes: string;
  /** From one to seven. */
  heroes: Member[];
}

export const heroesOf = ({ name, notes, members }: Team): HeroTeam => ({ name, notes, heroes: members.filter((it) => it.hero !== null) });

/** What can be read of it, or `null` if there is no hero. */
export function readHeroes(basics: Basics, value: unknown): HeroTeam | null {
  const { heroes, ...others } = (value ?? {}) as Partial<Record<keyof HeroTeam, unknown>>;
  const anybody = newMember(null, "You", "warrior");
  const team = readTeam(basics, { ...others, members: [anybody, ...(Array.isArray(heroes) ? heroes : [])] });
  return team && team.members.length > 1 ? heroesOf(team) : null;
}

/** The team with these heroes instead of its own. The player, the map and everything else stay. */
export const withHeroes = (team: Team, { name, notes, heroes }: HeroTeam): Team => ({ ...team, name, notes, members: [...team.members.filter((it) => it.hero === null), ...heroes] });

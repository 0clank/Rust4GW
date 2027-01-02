// A build that somebody shares, for the player or for a hero: what one character plays and wears.

import type { Hero } from "../build-editor/facts";
import type { Game } from "../build-editor/numbers";
import { MOST_HEROES, newMember, readMember, type Member, type Team } from "../build-editor/team";
import { capital } from "../site/words";
import type { BuildKind } from "./shared";

export interface Build {
  name: string;
  /** Of whoever has made it, such as which places are free. */
  notes: string;
  /** Of a hero build too, this is nobody yet: whoever takes it says which hero. */
  member: Member;
}

/** What nobody has to know about the one it is from. Only the player changes weapons. */
const asNobody = (member: Member, kind: BuildKind): Member => ({ ...member, hero: null, name: "You", otherSets: kind === "hero" ? [] : member.otherSets });

export const buildOf = (name: string, notes: string, member: Member, kind: BuildKind): Build => ({ name, notes, member: asNobody(member, kind) });

/** What can be read of it, or `null` if it is no build. */
export function readBuild(game: Game, value: unknown, kind: BuildKind): Build | null {
  const { name, notes, member: written } = (value ?? {}) as Partial<Record<keyof Build, unknown>>;
  const member = readMember(game.basics, written);
  if (!member || !game.professions.has(member.profession)) return null;
  return buildOf(typeof name === "string" ? name : "", typeof notes === "string" ? notes.slice(0, 2_000) : "", member, kind);
}

/** The skills of it that only players can use, by name. */
export const ofPlayersOnly = (game: Game, { skills }: Pick<Member, "skills">): string[] => skills.flatMap((id) => (game.skills.get(id)?.pveOnly ? [game.skillName(id)] : []));

/** Whether this hero can play it. A hero cannot change the profession, but some have none of their own. */
export const canPlay = ({ profession }: Pick<Hero, "profession">, build: Pick<Member, "profession">) => profession === null || profession === build.profession;

/** The build on a member, who keeps the name. */
const putOn = ({ hero, name }: Member, { member }: Build): Member => ({ ...member, hero, name, otherSets: hero === null ? member.otherSets : [] });

/** Somebody who can get a build: the player, which is `null`, or a hero. */
export interface Taker {
  hero: number | null;
  name: string;
  /** Not in the team yet. */
  isNew: boolean;
}

/** Who can get it, and for whom it is made comes first. */
export function takersOf(game: Game, team: Team, { member }: Build, kind: BuildKind): Taker[] {
  const you: Taker = { hero: null, name: "You", isNew: false };
  if (ofPlayersOnly(game, member).length > 0) return [you];
  // Mercenaries can be anything, but not everybody has them
  const fitting = game.facts.heroes.filter((it) => canPlay(it, member)).sort((a, b) => Number(a.profession === null) - Number(b.profession === null));
  const inTeam = team.members.filter((it) => fitting.some((hero) => hero.id === it.hero)).map(({ hero, name }): Taker => ({ hero, name, isNew: false }));
  const others = team.members.length > MOST_HEROES ? [] : fitting.filter((it) => !inTeam.some((own) => own.hero === it.id)).map(({ id, name }): Taker => ({ hero: id, name, isNew: true }));
  return kind === "build" ? [you, ...inTeam, ...others] : [...inTeam, ...others, you];
}

/** The team in which this one has it, and where they are. `null` if that cannot be. */
export function teamWith(game: Game, team: Team, build: Build, kind: BuildKind, hero: number | null): { team: Team; at: number } | null {
  const taker = takersOf(game, team, build, kind).find((it) => it.hero === hero);
  if (!taker) return null;
  const members = taker.isNew ? [...team.members, newMember(hero, taker.name, build.member.profession)] : team.members;
  const at = members.findIndex((it) => it.hero === hero);
  return { team: { ...team, members: members.map((it, own) => (own === at ? putOn(it, build) : it)) }, at };
}

/** A name for a build that has none yet, such as "Energy Surge Mesmer". */
export function nameFor(game: Game, { skills, profession }: Pick<Member, "skills" | "profession">): string {
  const elite = skills.find((id) => game.skills.get(id)?.elite);
  return [...(elite === undefined ? [] : [game.skillName(elite)]), capital(profession)].join(" ");
}

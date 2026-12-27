// Changes one thing in a team, to try whether it gets better.

import type { Game } from "../build-editor/numbers";
import { mistakes } from "../build-editor/rules";
import type { Member, Team } from "../build-editor/team";
import type { PlayerBuild } from "../measured/known";
import { cast, canPlay } from "./fit";
import type { Have } from "./have";

export interface Change {
  team: Team;
  /** "Livia: Death Nova for Animate Bone Fiend" */
  words: string;
}

/** What changes are made of. */
export interface Pool {
  players: readonly PlayerBuild[];
  /** All builds of heroes in the known teams, with a name for each. */
  heroes: readonly { name: string; member: Member }[];
}

/** Below this, a skill of another attribute does too little to be worth its place. */
const LEAST_RANK = 9;

const pick = <T,>(all: readonly T[], random: () => number): T | undefined => all[Math.floor(random() * all.length)];
const sameBuild = (a: Member, b: Member) => a.profession === b.profession && [...a.skills].sort().join() === [...b.skills].sort().join();

/** Skills that others with one of these two classes have, and that this one is good enough for. */
function skillsFor(game: Game, team: Team, member: Member, slot: number, pool: Pool, canHave: (skill: string) => boolean): number[] {
  const { ranks } = game.numbers(team, member);
  const old = game.skills.get(member.skills[slot]!);
  const known = new Set(pool.heroes.flatMap((it) => it.member.skills));
  return [...known].filter((id) => {
    const skill = game.skills.get(id);
    if (!skill || member.skills.includes(id) || skill.pveOnly || skill.elite !== (old?.elite ?? false)) return false;
    if (skill.profession !== null && skill.profession !== member.profession && skill.profession !== member.secondary) return false;
    if (skill.elite && !canHave(skill.name)) return false;
    return skill.attribute === null || (ranks[skill.attribute]?.total ?? 0) >= LEAST_RANK;
  });
}

/** Nothing if this one did not work out. `random` gives numbers from 0 to 1. */
export function changed(
  game: Game,
  team: Team,
  pool: Pool,
  { have, mine, canHave }: { have: Have; mine: ReadonlySet<string>; canHave: (skill: string) => boolean },
  random: () => number,
): Change | null {
  const at = Math.floor(random() * team.members.length);
  const member = team.members[at]!;
  if (at === 0) {
    const other = pick(pool.players.filter((it) => canPlay(game, it.member, have, mine) && !sameBuild(it.member, member)), random);
    return other ? { team: { ...team, members: [other.member, ...team.members.slice(1)] }, words: `You with ${other.name}` } : null;
  }
  if (random() < 0.5) {
    const isAllowed = (it: Member) => it.skills.every((id) => !game.skills.get(id)?.elite || canHave(game.skillName(id)));
    const other = pick(pool.heroes.filter((it) => isAllowed(it.member) && !team.members.some((own) => sameBuild(own, it.member))), random);
    if (!other) return null;
    const heroes = cast(game, team.members.slice(1).map((it, own) => (own === at - 1 ? other.member : it)), have);
    if (!Array.isArray(heroes)) return null;
    const { name } = heroes[at - 1]!;
    return { team: { ...team, members: [team.members[0]!, ...heroes] }, words: `${name === member.name ? name : `${name} for ${member.name}`} with ${other.name}` };
  }
  const slot = Math.floor(random() * member.skills.length);
  const skill = pick(skillsFor(game, team, member, slot, pool, canHave), random);
  if (skill === undefined) return null;
  const next = { ...member, skills: member.skills.map((it, own) => (own === slot ? skill : it)) };
  if (mistakes(game, next).length > 0) return null;
  const old = member.skills[slot]!;
  return {
    team: { ...team, members: team.members.map((it, own) => (own === at ? next : it)) },
    words: `${member.name} with ${game.skillName(skill)}${old === 0 ? "" : ` for ${game.skillName(old)}`}`,
  };
}

/** The same numbers again for the same seed. */
// mulberry32, in the public domain: https://gist.github.com/tommyettinger/46a874533244883189143505d203312c
export function randomFrom(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let next = Math.imul(state ^ (state >>> 15), state | 1);
    next = (next + Math.imul(next ^ (next >>> 7), next | 61)) ^ next;
    return ((next ^ (next >>> 14)) >>> 0) / 4_294_967_296;
  };
}

/** The same for teams that play the same, whoever of a class the heroes are. */
export const signOf = ({ members }: Team) => members.map((it) => `${it.profession}:${[...it.skills].sort((a, b) => a - b).join(",")}`).join("|");

/** A short name for a long text. */
// FNV-1a: https://en.wikipedia.org/wiki/Fowler%E2%80%93Noll%E2%80%93Vo_hash_function
export function hashOf(text: string): string {
  let hash = 0x811c9dc5;
  for (let at = 0; at < text.length; at++) hash = Math.imul(hash ^ text.charCodeAt(at), 0x01000193);
  return (hash >>> 0).toString(36);
}

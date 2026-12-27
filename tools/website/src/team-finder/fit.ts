// Makes a known team of what somebody has: their class, and the heroes that they own.

import type { Hero } from "../build-editor/facts";
import type { Game } from "../build-editor/numbers";
import type { Member, Team } from "../build-editor/team";
import type { Candidate, PlayerBuild } from "../measured/known";
import { slugOf } from "../site/data";
import { count } from "../site/words";
import { waysOf, type OwnBuild } from "./build";
import { isOwned, type Have } from "./have";

export interface Fitting {
  key: string;
  /** The key of the known team that it is made of. */
  from: string;
  name: string;
  team: Team;
  /** It plays as it was measured. Which hero of a class it is makes no difference. */
  isMeasured: boolean;
}

export interface LeftOut {
  key: string;
  name: string;
  why: string;
  /** A team of the build editor. */
  isYours?: boolean;
}

export const isFitting = (it: Fitting | LeftOut): it is Fitting => "team" in it;

const elitesOf = (game: Game, member: Member) => member.skills.flatMap((id) => (game.skills.get(id)?.elite ? [game.skillName(id)] : []));

/** `mine` are the slugs of the elite skills that somebody has. */
const missing = (game: Game, member: Member, have: Have, mine: ReadonlySet<string>) =>
  have.onlyMine ? elitesOf(game, member).filter((it) => !mine.has(slugOf(it))) : [];

/** Whether one can play this oneself. */
export const canPlay = (game: Game, member: Member, have: Have, mine: ReadonlySet<string>) =>
  (have.classes.length === 0 || have.classes.includes(member.profession)) &&
  (have.pve || !member.skills.some((id) => game.skills.get(id)?.pveOnly)) &&
  missing(game, member, have, mine).length === 0;

/** Each build for a hero with one that is there: the same one, another one of its class, or a mercenary. */
export function cast(game: Game, builds: readonly Member[], have: Have): Member[] | { class: string; count: number } {
  const owned = game.facts.heroes.filter((it) => it.profession === null || isOwned(have, it.name));
  const mercenaries = owned.filter((it) => it.profession === null).slice(0, have.mercenaries);
  const free = new Set<Hero>([...owned.filter((it) => it.profession !== null), ...mercenaries]);
  const chosen = new Map<Member, Hero>();
  const take = (builds: readonly Member[], fits: (hero: Hero, build: Member) => boolean) => {
    for (const build of builds) {
      const hero = chosen.has(build) ? undefined : [...free].find((it) => fits(it, build));
      if (!hero) continue;
      chosen.set(build, hero);
      free.delete(hero);
    }
  };
  take(builds, (hero, build) => hero.id === build.hero && hero.profession === build.profession);
  take(builds, (hero, build) => hero.profession === build.profession);
  take(builds, (hero) => hero.profession === null);
  const without = builds.find((it) => !chosen.has(it));
  if (without) return { class: without.profession, count: builds.filter((it) => it.profession === without.profession).length };
  return builds.map((it) => ({ ...it, hero: chosen.get(it)!.id, name: chosen.get(it)!.name }));
}

/** `players` are the ways to play each class, the best one first. With a build of one's own, one plays that in every team. */
export function fit(
  game: Game,
  { key, team }: Candidate,
  have: Have,
  mine: ReadonlySet<string>,
  players: readonly PlayerBuild[],
  build: OwnBuild | null = null,
): Fitting | LeftOut {
  const { name } = team;
  const [player, ...heroes] = team.members;
  const isRight = build ? waysOf(build.member) === waysOf(player!) : canPlay(game, player!, have, mine);
  const other = isRight ? null : (build ?? players.find((it) => canPlay(game, it.member, have, mine)));
  if (other === undefined) return { key, name, why: "no build for you" };
  const elites = [...new Set(heroes.flatMap((it) => missing(game, it, have, mine)))];
  if (elites.length > 0) return { key, name, why: `needs ${elites.slice(0, 2).join(" and ")}${elites.length > 2 ? ` and ${count(elites.length - 2, "more elite")}` : ""}` };
  const found = cast(game, heroes, have);
  if (!Array.isArray(found)) return { key, name, why: `needs ${count(found.count, found.class)}` };
  const members = [other?.member ?? player!, ...found];
  if (!other) return { key, from: key, name, team: { ...team, members }, isMeasured: true };
  const full = `${name}, with ${other.name}`;
  // With one's own build it is in all teams, so the list does not say it each time
  return { key: `${key}+${other.key}`, from: key, name: build ? name : full, team: { ...team, name: full, members }, isMeasured: false };
}

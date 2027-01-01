// Odd rules for a team, such as "at most 3 heroes" or "no Monk". The page shows what is wrong, and the server takes nothing that breaks one.

import type { Game } from "../build-editor/numbers";
import type { Member, Team } from "../build-editor/team";
import { capital } from "../site/words";

export type Rule =
  /** At most so many, 0 for whoever has to go alone. */
  | { is: "heroes"; most: number }
  /** Nobody has this profession, not even as the second one. */
  | { is: "without"; profession: string }
  /** Everybody has this profession as the first one. */
  | { is: "only"; profession: string }
  /** No two have the same first profession. */
  | { is: "all_different" }
  | { is: "no_elites" }
  /** At most so many skills on each bar. */
  | { is: "skills"; most: number }
  /** No skill is on two bars. */
  | { is: "each_skill_once" }
  /** Also no summoning stones. */
  | { is: "no_consumables" };

const heroes = (most: number) => (most === 1 ? "1 hero" : `${most} heroes`);

/** In a few words, as a page shows it. */
export function wordsOf(rule: Rule): string {
  switch (rule.is) {
    case "heroes":
      return rule.most === 0 ? "No heroes, only you" : `At most ${heroes(rule.most)}`;
    case "without":
      return `No ${capital(rule.profession)}, not even as the second profession`;
    case "only":
      return `Everybody is a ${capital(rule.profession)}`;
    case "all_different":
      return "No profession twice";
    case "no_elites":
      return "No elite skills";
    case "skills":
      return `At most ${rule.most} skills on each bar`;
    case "each_skill_once":
      return "No skill twice in the whole team";
    case "no_consumables":
      return "No consumables and no summoning stones";
  }
}

const listOf = (all: string[]) => (all.length < 2 ? all.join("") : `${all.slice(0, -1).join(", ")} and ${all.at(-1)}`);

const are = ({ hero, name }: Member) => (hero === null ? "You are" : `${name} is`);
const have = ({ hero, name }: Member) => (hero === null ? "You have" : `${name} has`);

function wrongWithOne(game: Game, { members, consumables, stones }: Team, rule: Rule): string[] {
  const own = members.slice(1);
  switch (rule.is) {
    case "heroes":
      if (own.length <= rule.most) return [];
      return [rule.most === 0 ? `You have to go alone, and ${heroes(own.length)} ${own.length === 1 ? "is" : "are"} in the team` : `${heroes(own.length)} in the team, and only ${rule.most} may come along`];
    case "without":
      return members.filter((it) => it.profession === rule.profession || it.secondary === rule.profession).map((it) => `${are(it)} a ${capital(rule.profession)}`);
    case "only":
      return members.filter((it) => it.profession !== rule.profession).map((it) => `${are(it)} not a ${capital(rule.profession)}`);
    case "all_different":
      return [...Map.groupBy(members, (it) => it.profession)]
        .filter(([, all]) => all.length > 1)
        .map(([profession, all]) => `${listOf(all.map((it) => it.name))} have the same profession, ${capital(profession)}`);
    case "no_elites":
      return members.flatMap((it) => it.skills.filter((id) => game.skills.get(id)?.elite).map((id) => `${have(it)} the elite skill ${game.skillName(id)}`));
    case "skills":
      return members.flatMap((it) => {
        const count = it.skills.filter((id) => id !== 0).length;
        return count > rule.most ? [`${have(it)} ${count} skills, and ${rule.most} are allowed`] : [];
      });
    case "each_skill_once": {
      const users = Map.groupBy(
        members.flatMap((it) => [...new Set(it.skills)].filter((id) => id !== 0).map((id) => ({ id, name: it.name }))),
        (it) => it.id,
      );
      return [...users].filter(([, all]) => all.length > 1).map(([id, all]) => `${listOf(all.map((it) => it.name))} have the same skill, ${game.skillName(id)}`);
    }
    case "no_consumables":
      return consumables.length + stones.length > 0 ? ["The team uses consumables or summoning stones"] : [];
  }
}

/** What breaks the rules, for whoever has put the team together. Empty if all is fine. */
export const wrongWith = (game: Game, team: Team, rules: readonly Rule[]): string[] => rules.flatMap((rule) => wrongWithOne(game, team, rule));

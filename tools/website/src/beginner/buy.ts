// What of a team somebody has to buy, and what it costs.

import { slugOf } from "../site/data";
import type { Sources } from "../shopping-list/sources";
import { BRINGS, PLAYERS, TEAMS, type TeamKey } from "./teams";

/** Everybody can go to these two cities early, and their trainers have all that is missing. */
export const TRAINERS = ["Tohn", "Michiko"] as const;
/** Everybody gets it in the first area. */
const FROM_THE_BEGINNING = "Resurrection Signet";

/** The skills to buy, each once: all of the own bar, and those of the heroes that none of them brings. Elites are not for sale. */
export function skillsToBuy(team: TeamKey, profession: string, isElite: (skill: string) => boolean): string[] {
  const heroes = TEAMS[team];
  const brought = new Set(heroes.flatMap((it) => BRINGS[it.hero!] ?? []));
  const all = [...PLAYERS[profession]!.skills, ...heroes.flatMap((it) => it.skills).filter((it) => !brought.has(it))];
  return [...new Set(all)].filter((it) => it !== FROM_THE_BEGINNING && !isElite(it));
}

/** Which of the two teaches what. The one who has more of it comes first, and only gets what is missing then. */
export function lessonsOf(sources: Sources, skills: readonly string[]): { trainer: string; skills: string[] }[] {
  const teaches = (trainer: string, skill: string) => (sources.taught[slugOf(skill)] ?? []).some((at) => sources.sellers[at]!.name === trainer);
  const countOf = (trainer: string) => skills.filter((it) => teaches(trainer, it)).length;
  let left = [...skills];
  return [...TRAINERS]
    .sort((a, b) => countOf(b) - countOf(a))
    .map((trainer) => {
      const own = left.filter((it) => teaches(trainer, it));
      left = left.filter((it) => !own.includes(it));
      return { trainer, skills: own };
    })
    .filter((it) => it.skills.length > 0);
}

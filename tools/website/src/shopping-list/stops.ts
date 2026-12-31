// Where to go for what a team needs, to as few places as possible.

import { stopsOf } from "../database/tour";
import type { Capture, FromQuest, Seller, Sources, Town } from "./sources";
import type { WantedSkill } from "./wanted";

/** A skill that only quests give. */
export interface Rewarded {
  wanted: WantedSkill;
  quests: FromQuest[];
}
const rewarded = ({ quests }: Sources, skills: readonly WantedSkill[]): Rewarded[] => skills.map((wanted) => ({ wanted, quests: quests[wanted.slug] ?? [] }));

export interface Hunt {
  map: Capture["map"];
  elites: { wanted: WantedSkill; boss: Capture; others: Capture[] }[];
}

export interface Hunts {
  maps: Hunt[];
  /** Those that no boss has, such as Ursan Blessing. */
  quests: Rewarded[];
}

/** The maps with the bosses, those with the most elites first. */
export function huntsFor(sources: Sources, elites: readonly WantedSkill[]): Hunts {
  const of = ({ slug }: WantedSkill) => sources.captures[slug] ?? [];
  const maps = stopsOf(elites, (it) => of(it).map(({ map, effort }) => ({ map: map.id, cost: effort }))).map(({ map, wants }) => {
    const hunts = wants.map((wanted) => {
      // The surest one comes first
      const boss = of(wanted).find((it) => it.map.id === map)!;
      return { wanted, boss, others: of(wanted).filter((it) => it !== boss) };
    });
    return { map: hunts[0]!.boss.map, elites: hunts };
  });
  return { maps, quests: rewarded(sources, elites.filter((it) => of(it).length === 0)) };
}

export interface Lesson {
  town: Town;
  sellers: { seller: Seller; skills: { wanted: WantedSkill; others: { seller: Seller; town: Town }[] }[] }[];
}

/** Hero skill trainers only teach heroes, except for the skills that are only for PvE: https://wiki.guildwars.com/wiki/Hero_skill_trainer */
const canTeach = ({ forHeroes }: Seller, { skill }: WantedSkill, isForPlayer: boolean) => !forHeroes || !isForPlayer || skill.pveOnly;

export interface Lessons {
  towns: Lesson[];
  /** Those that nobody teaches. */
  quests: Rewarded[];
}

/** The towns with the trainers, those with the most skills first. */
export function lessonsFor(sources: Sources, skills: readonly WantedSkill[], isPlayer: (member: number) => boolean): Lessons {
  const teachers = new Map(skills.map((it) => [it, (sources.taught[it.slug] ?? []).filter((at) => canTeach(sources.sellers[at]!, it, it.by.some(isPlayer)))]));
  const townsOf = (seller: number) => sources.sellers[seller]!.towns;
  const costOf = (town: number) => sources.towns[town]!.effort;
  const towns = stopsOf(skills, (it) => teachers.get(it)!.flatMap(townsOf).map((town) => ({ map: town, cost: costOf(town) }))).map(({ map: at, wants }): Lesson => {
    const here = stopsOf(wants, (it) => teachers.get(it)!.filter((seller) => townsOf(seller).includes(at)).map((seller) => ({ map: seller, cost: 0 })));
    return {
      town: sources.towns[at]!,
      sellers: here.map(({ map: seller, wants }) => ({
        seller: sources.sellers[seller]!,
        skills: wants.map((wanted) => ({
          wanted,
          others: teachers
            .get(wanted)!
            .flatMap((other) => (other === seller ? [] : townsOf(other).slice(0, 1).map((town) => ({ seller: sources.sellers[other]!, town: sources.towns[town]! }))))
            .sort((a, b) => a.town.effort - b.town.effort || a.town.name.localeCompare(b.town.name)),
        })),
      })),
    };
  });
  return { towns, quests: rewarded(sources, skills.filter((it) => teachers.get(it)!.length === 0)) };
}

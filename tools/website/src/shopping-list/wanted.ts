// What a team needs before it can play: its elites, its other skills, and the runes and insignias in its armor.

import type { Skill } from "../build-editor/facts";
import type { Game } from "../build-editor/numbers";
import { PIECES, type Member, type Team } from "../build-editor/team";
import { slugOf } from "../site/data";
import { CLASSES } from "../site/words";

export interface WantedSkill {
  /** Is ticked under this name on all pages: site/owned.ts. */
  slug: string;
  skill: Skill;
  /** Who has it on the bar, by their place in the team. */
  by: number[];
}

export interface WantedUpgrade {
  mod: string;
  name: string;
  profession: string | null;
  /** Who wears it, and one entry in `runes` of site/owned.ts for each piece of armor. */
  by: { member: number; slugs: string[] }[];
}

export interface Wanted {
  elites: WantedSkill[];
  skills: WantedSkill[];
  upgrades: WantedUpgrade[];
}

/** "Rune of Superior Vigor" and "Survivor Insignia", as the game calls them. */
const nameOf = (kind: string, name: string) => (kind === "insignias" ? `${name} Insignia` : `Rune of ${name}`);

/** Whose armor it is. A hero has one, but the player and a mercenary have another one in each class. */
function wearerOf(game: Game, { hero, name, profession }: Member): string {
  const isAlwaysTheSame = game.facts.heroes.some((it) => it.id === hero && it.profession !== null);
  return hero === null ? `you-${profession}` : slugOf(isAlwaysTheSame ? name : `${name} ${profession}`);
}

export function wantedOf(game: Game, { members }: Team): Wanted {
  const skills = new Map<number, WantedSkill>();
  const upgrades = new Map<string, WantedUpgrade & { kind: string }>();
  const times = new Map<string, number>();
  members.forEach((member, at) => {
    for (const id of new Set(member.skills)) {
      const skill = game.skills.get(id);
      if (!skill) continue;
      const wanted = skills.get(id) ?? { slug: slugOf(skill.name), skill, by: [] };
      wanted.by.push(at);
      skills.set(id, wanted);
    }
    // Which piece has which rune is not asked: it does the same in all of them
    for (const piece of PIECES) {
      for (const mod of [member.armor[piece].insignia, member.armor[piece].rune]) {
        const upgrade = game.facts.upgrades.find((it) => it.mod === mod);
        if (!upgrade) continue;
        const { kind, profession } = upgrade;
        const name = nameOf(kind, upgrade.name);
        const wanted = upgrades.get(upgrade.mod) ?? { mod: upgrade.mod, name, kind, profession, by: [] };
        const slug = `${wearerOf(game, member)}.${slugOf(name)}`;
        const time = (times.get(slug) ?? 0) + 1;
        times.set(slug, time);
        const own = time === 1 ? slug : `${slug}.${time}`;
        const wearer = wanted.by.find((it) => it.member === at);
        if (wearer) wearer.slugs.push(own);
        else wanted.by.push({ member: at, slugs: [own] });
        upgrades.set(upgrade.mod, wanted);
      }
    }
  });
  const byName = [...skills.values()].sort((a, b) => a.skill.name.localeCompare(b.skill.name));
  const classAt = (it: string | null) => (it === null ? -1 : CLASSES.indexOf(it));
  return {
    elites: byName.filter((it) => it.skill.elite),
    skills: byName.filter((it) => !it.skill.elite),
    upgrades: [...upgrades.values()]
      .sort((a, b) => classAt(a.profession) - classAt(b.profession) || a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name))
      .map(({ kind: _, ...it }) => it),
  };
}

export const slugsOf = ({ by }: Pick<WantedUpgrade, "by">) => by.flatMap((it) => it.slugs);

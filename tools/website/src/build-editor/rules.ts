// What the game does not allow on a skill bar or on a character. The page says it, and lets the user go on all the same.

import type { Skill } from "./facts";
import { placeOf } from "./places";
import { readTemplate, writeTemplate } from "./template";
import { type Game, type Numbers } from "./numbers";
import { capital } from "../site/words";
import { noArmor, PIECES, withSet, type Held, type Member, type OtherSet, type Team, type Use } from "./team";

const MOST_PVE_ONLY = 3;

/** Another second profession. The points in attributes that are gone with the old one are free again. */
export function withSecondary(game: Game, member: Member, secondary: string | null): Member {
  const changed = { ...member, secondary: secondary === member.profession ? null : secondary };
  const own = new Set(game.attributesOf(changed));
  const points = Object.fromEntries(Object.entries(member.points).filter(([name]) => own.has(name)));
  return { ...changed, points };
}

/** Another profession. Runes and insignias that are only for the old one are taken off, and so is its headgear. */
export function withProfession(game: Game, member: Member, profession: string): Member {
  const stays = (mod: string | null) => {
    const of = mod ? game.upgrades.get(mod)?.profession : null;
    return of && of !== profession ? null : mod;
  };
  const armor = noArmor();
  for (const piece of PIECES) {
    const { insignia, rune } = member.armor[piece];
    armor[piece] = { insignia: stays(insignia), rune: stays(rune) };
  }
  const changed = { ...member, profession, armor };
  const has = game.profession(profession).attributes.some((it) => it.name === member.headgear);
  return withSecondary(game, { ...changed, headgear: has ? member.headgear : null }, member.secondary);
}

/** Puts a skill on the bar. One that is there already changes places, and one of a third profession brings that as the second one. */
export function putSkill(game: Game, member: Member, slot: number, skill: Skill): Member {
  const skills = [...member.skills];
  const before = skills.indexOf(skill.id);
  if (before >= 0) skills[before] = skills[slot]!;
  skills[slot] = skill.id;
  const { profession } = skill;
  const isKnown = !profession || profession === member.profession || profession === member.secondary;
  return isKnown ? { ...member, skills } : withSecondary(game, { ...member, skills }, profession);
}

/** What the set is for. Each use and each skill has one set, so all others lose it. */
export function withUses(member: Member, at: number, { uses, skills }: { uses: Use[]; skills: number[] }): Member {
  const change = (set: OtherSet, own: number): OtherSet =>
    own === at - 1
      ? { ...set, uses, skills }
      : { ...set, uses: set.uses.filter((it) => !uses.includes(it)), skills: set.skills.filter((it) => !skills.includes(it)) };
  return { ...member, otherSets: member.otherSets.map(change) };
}

/** Puts a template on a member, or throws why it does not fit. Armor and weapons stay, as in the game. */
export function withTemplate(game: Game, member: Member, code: string): Member {
  const { primary, secondary, attributes, skills } = readTemplate(code);
  const nameOf = (id: number) => game.facts.professions.find((it) => it.id === id)?.name;
  const profession = nameOf(primary);
  if (!profession) throw new Error("The template code has a profession that does not exist");
  const fixed = game.facts.heroes.find((it) => it.id === member.hero)?.profession;
  if (fixed && fixed !== profession) {
    throw new Error(`This is a template for the ${capital(profession)}, and ${member.name} is a ${capital(fixed)}`);
  }
  const names = new Map([...game.attributeIds].map(([name, id]) => [id, name]));
  const points = attributes.flatMap(([id, rank]) => {
    const name = names.get(id);
    return name && rank > 0 ? [[name, Math.min(rank, game.basics.costs.length - 1)] as const] : [];
  });
  const changed = withProfession(game, member, profession);
  return withSecondary(
    game,
    { ...changed, skills, points: Object.fromEntries(points) },
    nameOf(secondary) ?? null,
  );
}

export function templateOf(game: Game, member: Member): string {
  return writeTemplate({
    primary: game.profession(member.profession).id,
    secondary: member.secondary ? game.profession(member.secondary).id : 0,
    attributes: Object.entries(member.points).flatMap(([name, rank]) => {
      const id = game.attributeIds.get(name);
      return id === undefined ? [] : [[id, rank] as [number, number]];
    }),
    skills: member.skills,
  });
}

/** Why the game would not take this member as it is. */
export function mistakes(game: Game, member: Member): string[] {
  const found: string[] = [];
  const bar = member.skills.filter((id) => id !== 0);
  const known = bar.flatMap((id) => game.skills.get(id) ?? []);
  for (const id of bar.filter((id) => !game.skills.has(id))) {
    found.push(`${game.skillName(id)} is no skill that one can put on a bar outside of PvP.`);
  }
  for (const id of new Set(bar.filter((id, at) => bar.indexOf(id) !== at))) {
    found.push(`${game.skillName(id)} is there twice.`);
  }
  const elites = known.filter((it) => it.elite);
  if (elites.length > 1) found.push(`Only one elite skill is allowed, and there are ${elites.length}.`);
  const pveOnly = known.filter((it) => it.pveOnly);
  // https://wiki.guildwars.com/wiki/Hero: only the player can use them
  if (member.hero !== null && pveOnly.length > 0) {
    found.push(`Heroes cannot use PvE-only skills: ${pveOnly.map((it) => it.name).join(", ")}.`);
  } else if (pveOnly.length > MOST_PVE_ONLY) {
    found.push(`Only ${MOST_PVE_ONLY} PvE-only skills are allowed, and there are ${pveOnly.length}.`);
  }
  for (const skill of known) {
    const { profession } = skill;
    if (profession && profession !== member.profession && profession !== member.secondary) {
      found.push(`${skill.name} is a skill of the ${capital(profession)}.`);
    }
  }
  const points = game.pointsUsed(member);
  const all = game.basics.attributePoints;
  if (points > all) found.push(`${points} attribute points are used, and there are only ${all}.`);
  for (const piece of PIECES) {
    const { insignia, rune } = member.armor[piece];
    for (const mod of [insignia, rune]) {
      const upgrade = mod ? game.upgrades.get(mod) : undefined;
      if (upgrade?.profession && upgrade.profession !== member.profession) {
        found.push(`${upgrade.name} on the ${piece} is only for the ${capital(upgrade.profession)}.`);
      }
    }
  }
  for (let at = 0; at <= member.otherSets.length; at++) {
    const { main, off } = withSet(member, at);
    if (off && main && (game.weapons.get(main.weapon)?.hands ?? 1) > 1) {
      const where = member.otherSets.length > 0 ? ` in weapon set ${at + 1}` : "";
      found.push(`Nothing fits beside a ${main.weapon}${where}, which needs both hands.`);
    }
  }
  return found;
}

/** How a thing in somebody's hands is worth less, because a rank is missing. It is allowed: https://wiki.guildwars.com/wiki/Requirement */
export function weakness(game: Game, held: Held, ranks: Numbers["ranks"]): string | null {
  const full = game.weapons.get(held.weapon);
  if (!full || game.canUse(held, ranks)) return null;
  const now = game.worth(full, held, ranks);
  const range = (damage: number[]) => damage.map(Math.round).join(" to ");
  const changes = [
    full.damage && now.damage && `does ${range(now.damage)} damage instead of ${range(full.damage)}`,
    now.armor !== full.armor && `gives ${now.armor} armor instead of ${full.armor}`,
    now.energy !== full.energy && `gives ${now.energy} energy instead of ${full.energy}`,
  ];
  const has = ranks[held.attribute!]?.total ?? 0;
  return `The ${held.weapon} ${changes.filter(Boolean).join(" and ")}. It needs ${held.needs} ${held.attribute}, and the rank is ${has}.`;
}

export interface Warnings {
  /** What the game would not allow. */
  wrong: string[];
  /** What is weaker than it could be. */
  less: string[];
}

export function warningsOf(game: Game, team: Team): Warnings {
  const map = placeOf(game, team);
  const tooMany =
    map?.party && team.members.length > map.party ? [`Only ${map.party} can go into ${map.name}, and this team has ${team.members.length}`] : [];
  const wrong = team.members.flatMap((it) => mistakes(game, it).map((text) => `${it.name}: ${text}`));
  const less = team.members.flatMap((it) => {
    const { ranks } = game.numbers(team, it);
    return [it.main, it.off].flatMap((held) => (held && weakness(game, held, ranks)) ?? []).map((text) => `${it.name}: ${text}`);
  });
  return { wrong: [...tooMany, ...wrong], less };
}

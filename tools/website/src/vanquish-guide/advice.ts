// Says in words what makes a group of foes dangerous, and what helps against it. All of it follows from what the skills do by the wiki.

import type { Danger } from "../measured/measured";
import type { SkillOf } from "../site/data";
import { several } from "../database/words";

/** Seconds that are enough to interrupt a skill. */
const SLOW = 1;
/** So much of the harm comes from plain attacks that the skills matter less. */
const MOSTLY = 0.45;

const FAR: Record<string, string> = { adjacent: "close by", nearby: "nearby", "in the area": "in the area", earshot: "in earshot", "spirit range": "far around" };
const FIGHTERS = ["warrior", "ranger", "assassin", "paragon", "dervish"];

export interface Kinds {
  profession: string | null;
  skills: string[];
}

export interface Advice {
  does: string;
  helps: string;
}

/** "Shen, the Magistrate", or "4 Jade Brotherhood Knights" for a group without a boss, and "with 2 Naga Archers". */
export function namesOf({ boss, foes }: Pick<Danger, "boss" | "foes">): { name: string; others: string } {
  const [first, ...rest] = boss ? [...foes].sort((a, b) => Number(b[0] === boss) - Number(a[0] === boss)) : foes;
  if (!first) return { name: "A group", others: "" };
  const shown = ([name, count]: [string, number]) => (count === 1 ? name : several(count, name));
  return { name: boss ?? shown(first), others: rest.length > 0 ? `with ${rest.map(shown).join(", ")}` : "" };
}

const capital = (words: string) => words.charAt(0).toUpperCase() + words.slice(1);

/** `skills` are those of all foes, by name, and `kinds` who has which of them. */
export function adviceOf(danger: Danger, skills: ReadonlyMap<string, SkillOf>, kinds: ReadonlyMap<string, Kinds>): Advice {
  const attacks = danger.skills.find(([name]) => name === "")?.[1] ?? 0;
  const known = danger.skills.flatMap(([name, share]) => {
    const skill = skills.get(name);
    return skill ? [{ skill, share }] : [];
  });
  const [main, second] = known;
  const fighter = danger.by.map(([name]) => name).find((it) => FIGHTERS.includes(kinds.get(it)?.profession ?? ""));
  const one = (name: string) => (name === danger.boss ? name : `the ${name}`);

  const says = ({ skill, share }: (typeof known)[number]): string => {
    const reach = skill.area && FAR[skill.area];
    if (skill.does?.includes("knock_down")) return reach ? `${skill.name} knocks down everybody ${reach}` : `${skill.name} knocks its target down`;
    if (reach) return `${skill.name} hits everybody ${reach}`;
    if (skill.does?.[0]) return `${skill.name} causes ${skill.does[0]}`;
    return `${skill.name} does ${Math.round(share * 100)}% of the harm`;
  };
  const against = ({ skill }: (typeof known)[number]): string[] => {
    const owner = [...danger.by.map(([name]) => name), ...danger.foes.map(([name]) => name)].find((it) => kinds.get(it)?.skills.includes(skill.name));
    const found: string[] = [];
    if ((skill.cast ?? 0) >= SLOW) found.push(`interrupt ${skill.name}, it takes ${skill.cast} s`);
    else if (/enchantment/.test(skill.type)) found.push(`take the enchantment ${skill.name} away`);
    else if (/hex/.test(skill.type)) found.push(`remove the hex ${skill.name}`);
    else if (/attack/.test(skill.type) && owner) found.push(`block or blind ${one(owner)}`);
    else if (owner) found.push(`kill ${one(owner)} first`);
    if (skill.area) found.push("stand apart");
    else if (skill.does?.includes("knock_down")) found.push(`bring "Don't Trip!"`);
    return found;
  };

  const isPlain = attacks >= MOSTLY || !main;
  const does = isPlain ? [`Plain attacks do ${Math.round(attacks * 100)}% of the harm`, ...(main ? [says(main)] : [])] : [says(main), ...(second && second.share >= main.share / 2 ? [says(second)] : [])];
  const helps = isPlain ? [...(fighter ? [`block or blind ${one(fighter)}`] : []), ...(main ? against(main) : [])] : [...against(main), ...(second ? against(second) : [])];
  return {
    does: `${does.join(". ")}.`,
    helps: helps.length > 0 ? `${capital([...new Set(helps)].slice(0, 2).join(", and "))}.` : "",
  };
}

// Builds and teams to choose from. Those in presets.json are from the PvX wiki: only skills, attributes and gear, and each names its page.

import type { UpgradeKind } from "./facts";
import type { Game } from "./numbers";
import { newMember, newTeam, PIECES, type Held, type Member, type Team } from "./team";

/** What somebody holds, by the names of the game. */
export interface Hands {
  weapon: string;
  attribute: string;
  prefix?: string;
  suffix?: string;
  inscription?: string;
}

/** A member by the names of the game. */
export interface Wanted {
  /** The player without one. */
  hero?: string;
  profession: string;
  secondary?: string;
  skills: string[];
  points: Record<string, number>;
  headgear?: string;
  insignia?: string;
  /** From the head down to the feet. */
  runes?: string[];
  main?: Hands;
  off?: Hands;
}

/** For one character, the player or a hero. */
export interface BuildPreset {
  name: string;
  /** Its page in the PvX wiki. */
  page: string;
  build: Wanted;
}

export interface TeamPreset {
  name: string;
  page: string;
  /** The player first. */
  members: Wanted[];
}

export interface Presets {
  builds: BuildPreset[];
  teams: TeamPreset[];
}

/** Only loaded when somebody looks for a preset. */
export const loadPresets = async () => (await import("./presets.json")).default as Presets;

const PVX = "https://gwpvx.fandom.com/wiki/";
export const addressOf = (page: string) => PVX + encodeURIComponent(page.replaceAll(" ", "_")).replaceAll("%2F", "/").replaceAll("%3A", ":");

/** Throws if there is no such thing in the game. */
export function memberFrom(game: Game, wanted: Wanted): Member {
  const mod = (kind: UpgradeKind, name: string | undefined, fits?: string) => {
    if (!name) return null;
    const isIt = game.facts.upgrades.find((it) => it.kind === kind && it.name === name && (!fits || it.fits.includes(fits)));
    if (!isIt) throw new Error(`There is no upgrade ${name}`);
    return isIt.mod;
  };
  const skill = (name: string) => {
    const known = game.facts.skills.find((it) => it.name === name);
    if (!known) throw new Error(`There is no skill ${name}`);
    return known.id;
  };
  const held = (hands: Hands | undefined): Held | null => {
    if (!hands) return null;
    const weapon = game.weapons.get(hands.weapon);
    if (!weapon) throw new Error(`There is no weapon ${hands.weapon}`);
    return {
      weapon: weapon.name,
      attribute: hands.attribute,
      needs: 9,
      prefix: mod("prefixes", hands.prefix, weapon.kind),
      suffix: mod("suffixes", hands.suffix, weapon.kind),
      inscription: mod("inscriptions", hands.inscription),
      inherent: null,
      customised: true,
    };
  };
  const hero = wanted.hero ? game.facts.heroes.find((it) => it.name === wanted.hero) : null;
  if (hero === undefined) throw new Error(`There is no hero ${wanted.hero}`);
  const made = newMember(hero?.id ?? null, hero?.name ?? "You", wanted.profession);
  PIECES.forEach((piece, at) => {
    made.armor[piece] = { insignia: mod("insignias", wanted.insignia), rune: mod("runes", wanted.runes?.[at]) };
  });
  return {
    ...made,
    secondary: wanted.secondary ?? null,
    skills: made.skills.map((_, at) => (wanted.skills[at] ? skill(wanted.skills[at]) : 0)),
    points: wanted.points,
    headgear: wanted.headgear ?? null,
    main: held(wanted.main),
    off: held(wanted.off),
  };
}

/** The build on a member that is there already, who keeps the name. */
export function withBuild(game: Game, member: Member, build: Wanted): Member {
  const { hero, name } = member;
  return { ...memberFrom(game, build), hero, name };
}

/** The team plays where the one before it did. */
export function teamFrom(game: Game, preset: TeamPreset, before: Team): Team {
  const { map, titles } = before;
  const members = preset.members.map((it) => memberFrom(game, it));
  return { ...newTeam(), name: preset.name, members, map, titles };
}

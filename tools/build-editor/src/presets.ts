// Builds and teams to choose from. Those in presets.json are from the PvX wiki: only skills, attributes and gear, and each names its page.

import type { UpgradeKind } from "./facts";
import type { Game } from "./numbers";
import { newMember, newTeam, PIECES, USUAL_PET, withSet, type Held, type Member, type Pet, type Team, type Use } from "./team";

/** What somebody holds, by the names of the game. */
export interface Hands {
  weapon: string;
  attribute: string;
  prefix?: string;
  suffix?: string;
  inscription?: string;
}

/** A weapon set besides the first one, and what the player takes it for. */
export interface OtherHands {
  main: Hands;
  off?: Hands;
  uses: Use[];
  /** Skills of the bar that it is for as well. */
  skills?: string[];
}

/** A member by the names of the game. */
export interface Wanted {
  /** The player without one. */
  hero?: string;
  profession: string;
  secondary?: string;
  /** An empty name for a place that is free. */
  skills: string[];
  /** Those of the skills that the page only suggests. */
  chosen?: string[];
  points: Record<string, number>;
  headgear?: string;
  insignia?: string;
  /** Another insignia for the feet. */
  feet?: string;
  /** From the head down to the feet. */
  runes?: string[];
  main?: Hands;
  off?: Hands;
  /** Only the player changes between them. */
  others?: OtherHands[];
  pet?: Pet;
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
  /** What is different from the other teams of the same page. */
  variant?: string;
  page: string;
  /** Without one any character can play with these heroes. */
  player?: Wanted;
  heroes: Wanted[];
}

export interface Presets {
  builds: BuildPreset[];
  teams: TeamPreset[];
}

/** Only loaded when somebody looks for a preset. */
export const loadPresets = async () => (await import("./presets.json")).default as unknown as Presets;

/** The page of a team is named like it, and some builds are only on such a page. */
export const teamOfPage = (page: string) => /^Build:Team - (.*)/.exec(page)?.[1];

/** What was put into the places that the page leaves to the reader, and how many are free still. */
export function freePlaces({ chosen = [], skills }: Wanted): string | null {
  const free = skills.filter((it) => !it).length;
  const all = [
    ...(chosen.length > 0 ? [`the page leaves the choice, and this is only its first suggestion: ${chosen.join(", ")}`] : []),
    ...(free > 0 ? [free === 1 ? "one place is free" : `${free} places are free`] : []),
  ];
  return all.length > 0 ? all.join("; ") : null;
}

const PVX = "https://gwpvx.fandom.com/wiki/";
export const addressOf = (page: string) => PVX + encodeURIComponent(page.replaceAll(" ", "_")).replaceAll("%2F", "/").replaceAll("%3A", ":");

/** Shields and focus items that need 8 are as good as those that need 9, and weapons are not: the table weapon_drop. */
const LEAST_RANK = 8;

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
    const insignia = (piece === "feet" && wanted.feet) || wanted.insignia;
    made.armor[piece] = { insignia: mod("insignias", insignia), rune: mod("runes", wanted.runes?.[at]) };
  });
  const member: Member = {
    ...made,
    secondary: wanted.secondary ?? null,
    skills: made.skills.map((_, at) => (wanted.skills[at] ? skill(wanted.skills[at]) : 0)),
    points: wanted.points,
    headgear: wanted.headgear ?? null,
    main: held(wanted.main),
    off: held(wanted.off),
    otherSets: (hero ? [] : (wanted.others ?? [])).map((it) => ({
      main: held(it.main),
      off: held(it.off),
      uses: it.uses,
      skills: (it.skills ?? []).map(skill),
    })),
    pet: wanted.pet ?? USUAL_PET,
  };
  for (let at = 0; at <= member.otherSets.length; at++) {
    const own = withSet(member, at);
    const { ranks } = game.numbers(newTeam(game.basics), own);
    if (own.off?.attribute && ranks[own.off.attribute]?.total === LEAST_RANK) own.off.needs = LEAST_RANK;
  }
  return member;
}

/** The build on a member that is there already, who keeps the name. */
export function withBuild(game: Game, member: Member, build: Wanted): Member {
  const { hero, name } = member;
  const made = memberFrom(game, build);
  return { ...made, hero, name, otherSets: hero === null ? made.otherSets : [] };
}

/** The team plays where the one before it did. Without a build for the player that one stays. */
export function teamFrom(game: Game, preset: TeamPreset, before: Team): Team {
  const { map, mode } = before;
  const taken = new Set(preset.heroes.flatMap((it) => it.hero ?? []));
  const heroes = preset.heroes.map((it) => {
    if (it.hero) return memberFrom(game, it);
    // Whoever has nobody of the profession left needs a mercenary
    const free = game.facts.heroes.filter((hero) => !taken.has(hero.name));
    const hero = free.find((own) => own.profession === it.profession) ?? free.find((own) => own.profession === null);
    if (!hero) throw new Error(`There is no hero left for the ${it.profession}`);
    taken.add(hero.name);
    return memberFrom(game, { ...it, hero: hero.name });
  });
  const name = preset.variant ? `${preset.name}, ${preset.variant}` : preset.name;
  const notes = [
    `From the PvX wiki: ${addressOf(preset.page)}`,
    ...[preset.player, ...preset.heroes].flatMap((it, at) => {
      const free = it && freePlaces(it);
      return free ? [`${it === preset.player ? "You" : `Hero ${at}`}: ${free}.`] : [];
    }),
  ].join("\n");
  const first = preset.player ? memberFrom(game, preset.player) : (before.members[0] ?? newTeam(game.basics).members[0]!);
  const members = [first, ...heroes];
  return { ...newTeam(game.basics), name, notes, members, map, mode };
}

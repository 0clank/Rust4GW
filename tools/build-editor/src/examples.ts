// Teams to begin with. Some of them fail on their map, to see in the statistics why.

import type { UpgradeKind } from "./facts";
import type { Game } from "./numbers";
import { newMember, newTeam, PIECES, type Held, type Member, type Team } from "./team";

export interface Example {
  team: Team;
  /** Whether it is there to show how a team fails. */
  fails: boolean;
}

interface Hands {
  weapon: string;
  attribute: string;
  prefix?: string;
  suffix?: string;
  inscription?: string;
}

interface Wanted {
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

const JAYA_BLUFFS = 196;
const DRAZACH_THICKET = 195;

const HEALTHY = ["Superior Vigor", "Vitae", "Vitae", "Attunement"];

/** Builds the examples by the names that the game uses. Throws if there is no such thing, which a test finds out. */
export function examples(game: Game): Example[] {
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
  const member = (wanted: Wanted): Member => {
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
  };
  const team = (name: string, notes: string, map: number, members: Wanted[], items: string[] = []): Team => ({
    ...newTeam(),
    name,
    notes,
    map,
    members: members.map(member),
    consumables: items.map((item) => {
      const known = game.facts.consumables.find((it) => it.item === item);
      if (!known) throw new Error(`There is no ${item}`);
      return known.effect;
    }),
  });

  const staff = (attribute: string): Hands => ({
    weapon: "staff",
    attribute,
    prefix: "Insightful",
    suffix: "of Fortitude",
    inscription: "Hale and Hearty",
  });

  const spirits: Wanted = {
    profession: "ritualist",
    secondary: "paragon",
    skills: [
      "Signet of Spirits",
      "Summon Spirits (Luxon)",
      "Bloodsong",
      "Vampirism",
      "Painful Bond",
      "Spirit Siphon",
      "Channeled Strike",
      "Flesh of My Flesh",
    ],
    points: { "Channeling Magic": 12, "Spawning Power": 12, "Restoration Magic": 3 },
    headgear: "Channeling Magic",
    insignia: "Shaman's",
    runes: ["Superior Channeling Magic", "Superior Vigor", "Minor Spawning Power", "Vitae", "Attunement"],
    main: staff("Channeling Magic"),
  };
  const surge = (hero: string, elite: string, last: string, secondary: string): Wanted => ({
    hero,
    profession: "mesmer",
    secondary,
    skills: [
      elite,
      "Cry of Frustration",
      "Mistrust",
      "Unnatural Signet",
      "Shatter Hex",
      "Power Drain",
      "Power Spike",
      last,
    ],
    points: { "Domination Magic": 12, "Fast Casting": 10, "Inspiration Magic": 8 },
    insignia: "Radiant",
    runes: ["Superior Domination Magic", "Superior Vigor", "Minor Fast Casting", "Minor Inspiration Magic", "Attunement"],
    main: staff("Domination Magic"),
  });
  const protector: Wanted = {
    hero: "Xandra",
    profession: "ritualist",
    secondary: "mesmer",
    skills: [
      "Soul Twisting",
      "Shelter",
      "Union",
      "Displacement",
      "Armor of Unfeeling",
      "Power Drain",
      "Leech Signet",
      "Flesh of My Flesh",
    ],
    points: { Communing: 12, "Spawning Power": 11, "Inspiration Magic": 6 },
    insignia: "Shaman's",
    runes: ["Major Communing", "Superior Vigor", "Minor Spawning Power", "Vitae", "Attunement"],
    main: staff("Communing"),
  };
  const healer: Wanted = {
    hero: "ZeiRi",
    profession: "ritualist",
    secondary: "monk",
    skills: [
      "Signet of Spirits",
      "Bloodsong",
      "Weapon of Shadow",
      "Spirit Transfer",
      "Mend Body and Soul",
      "Spirit Light",
      "Spirit Siphon",
      "Death Pact Signet",
    ],
    points: { "Restoration Magic": 12, "Channeling Magic": 10, "Spawning Power": 8 },
    insignia: "Shaman's",
    runes: ["Minor Restoration Magic", "Superior Vigor", "Minor Channeling Magic", "Minor Spawning Power", "Attunement"],
    main: staff("Restoration Magic"),
  };
  const minions: Wanted = {
    hero: "Master of Whispers",
    profession: "necromancer",
    secondary: "ritualist",
    skills: [
      "Animate Bone Fiend",
      "Animate Shambling Horror",
      "Death Nova",
      "Putrid Bile",
      "Masochism",
      "Signet of Lost Souls",
      "Blood of the Master",
      "Flesh of My Flesh",
    ],
    points: { "Death Magic": 12, "Soul Reaping": 12, "Restoration Magic": 3 },
    insignia: "Minion Master's",
    runes: ["Superior Death Magic", "Superior Vigor", "Minor Soul Reaping", "Vitae", "Attunement"],
    main: staff("Death Magic"),
  };
  const blood: Wanted = {
    hero: "Livia",
    profession: "necromancer",
    secondary: "ritualist",
    skills: [
      "Blood is Power",
      "Blood Bond",
      "Spirit Transfer",
      "Signet of Lost Souls",
      "Mend Body and Soul",
      "Spirit Light",
      "Protective Was Kaolai",
      "Recuperation",
    ],
    points: { "Restoration Magic": 12, "Blood Magic": 9, "Soul Reaping": 9 },
    insignia: "Survivor",
    runes: ["Minor Blood Magic", "Superior Vigor", "Minor Soul Reaping", "Vitae", "Vitae"],
    main: staff("Restoration Magic"),
  };
  const spiritTeam = [
    spirits,
    surge("Gwen", "Energy Surge", "Empathy", "ritualist"),
    surge("Norgu", "Energy Surge", "Resurrection Chant", "monk"),
    surge("Ghost of Althea", "Panic", "Shatter Enchantment", "ritualist"),
    protector,
    healer,
    minions,
    blood,
  ];
  const everything = ["Armor of Salvation", "Grail of Might", "Essence of Celerity", "Golden Egg", "Birthday Cupcake"];

  const dragon: Wanted = {
    profession: "warrior",
    secondary: "paragon",
    skills: [
      "Dragon Slash",
      "Sun and Moon Slash",
      '"Save Yourselves!" (Luxon)',
      '"For Great Justice!"',
      "Flail",
      "Lion's Comfort",
      "Brawling Headbutt",
      "Resurrection Signet",
    ],
    points: { Swordsmanship: 12, Strength: 12, Tactics: 3 },
    headgear: "Swordsmanship",
    insignia: "Survivor",
    runes: ["Superior Swordsmanship", "Superior Vigor", "Minor Strength", "Major Absorption", "Vitae"],
    main: { weapon: "sword", attribute: "Swordsmanship", prefix: "Furious", suffix: "of Fortitude", inscription: "Strength and Honor" },
    off: { weapon: "shield", attribute: "Strength", suffix: "of Fortitude", inscription: "Luck of the Draw" },
  };
  const discord = (hero: string, more: string[], points: Record<string, number>): Wanted => ({
    hero,
    profession: "necromancer",
    secondary: "ritualist",
    skills: ["Discord", "Rising Bile", "Signet of Lost Souls", ...more],
    points,
    insignia: "Survivor",
    runes: ["Minor Death Magic", ...HEALTHY],
    main: staff("Death Magic"),
  });
  const discordTeam = [
    dragon,
    discord(
      "Olias",
      ["Animate Bone Minions", "Death Nova", "Putrid Bile", "Blood of the Master", "Flesh of My Flesh"],
      { "Death Magic": 12, "Soul Reaping": 12, "Restoration Magic": 3 },
    ),
    discord(
      "Livia",
      ["Protective Was Kaolai", "Mend Body and Soul", "Spirit Light", "Life", "Death Pact Signet"],
      { "Death Magic": 11, "Restoration Magic": 11, "Soul Reaping": 8 },
    ),
    discord(
      "Master of Whispers",
      ["Enfeebling Blood", "Bitter Chill", "Putrid Bile", "Masochism", "Flesh of My Flesh"],
      { "Death Magic": 12, "Soul Reaping": 9, Curses: 9 },
    ),
    protector,
    healer,
    surge("Gwen", "Energy Surge", "Empathy", "ritualist"),
    surge("Norgu", "Energy Surge", "Resurrection Chant", "monk"),
  ];

  const flames = (hero: string | undefined): Wanted => ({
    ...(hero ? { hero } : { headgear: "Fire Magic" }),
    profession: "elementalist",
    secondary: "monk",
    skills: ["Searing Flames", "Fireball", "Meteor Shower", "Rodgort's Invocation", "Breath of Fire"],
    points: { "Fire Magic": 12, "Energy Storage": 0, "Healing Prayers": 3 },
    insignia: "Survivor",
    runes: ["Superior Fire Magic", ...HEALTHY],
    main: staff("Fire Magic"),
  });
  const blades = (hero: string | undefined): Wanted => ({
    ...(hero ? { hero } : { headgear: "Swordsmanship" }),
    profession: "warrior",
    skills: ["Hundred Blades", "Sun and Moon Slash", "Healing Signet"],
    points: { Swordsmanship: 12, Strength: 9, Tactics: 9 },
    insignia: "Survivor",
    runes: ["Superior Swordsmanship", ...HEALTHY],
    main: { weapon: "sword", attribute: "Swordsmanship", prefix: "Vampiric", suffix: "of Fortitude", inscription: "Strength and Honor" },
    off: { weapon: "shield", attribute: "Tactics", suffix: "of Fortitude" },
  });

  const works = (made: Team): Example => ({ team: made, fails: false });
  const fails = (made: Team): Example => ({ team: made, fails: true });
  return [
    works(
      team(
        "Spirits and mesmers",
        "Spirits take the hits and mesmers stop spells and take energy. This is close to the party in the recordings.",
        JAYA_BLUFFS,
        spiritTeam,
        everything,
      ),
    ),
    works(
      team(
        "Discord and a warrior",
        "Three necromancers with Discord follow the target of a warrior, who keeps the others alive with a shout.",
        JAYA_BLUFFS,
        discordTeam,
        everything,
      ),
    ),
    fails(
      team(
        "Mesmers without runes and food",
        "The same skills as Spirits and mesmers, but nobody has spent a point, wears a rune or holds a weapon. Compare the two.",
        JAYA_BLUFFS,
        spiritTeam.map(({ hero, profession, secondary, skills }) => ({
          ...(hero ? { hero } : {}),
          profession,
          ...(secondary ? { secondary } : {}),
          skills,
          points: {},
        })),
      ),
    ),
    fails(
      team(
        "Only fire",
        "Four elementalists with expensive spells, nothing that brings energy back, and nobody who heals.",
        DRAZACH_THICKET,
        [flames(undefined), flames("Acolyte Sousuke"), flames("Zhed Shadowhoof"), flames("Vekk")],
      ),
    ),
    fails(
      team(
        "Warriors without a healer",
        "Strong armor and strong swords, but one signet each is all that brings health back.",
        DRAZACH_THICKET,
        [blades(undefined), blades("Koss"), blades("Goren"), blades("Jora")],
      ),
    ),
    fails(team("Alone with a sword", "A good warrior, with nobody behind.", JAYA_BLUFFS, [dragon], ["Birthday Cupcake"])),
  ];
}

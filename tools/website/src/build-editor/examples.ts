// The team that the build editor begins with.

import type { Game } from "./numbers";
import { memberFrom, type Hands, type Wanted } from "./presets";
import { newTeam, type Team } from "./team";

const JAYA_BLUFFS = 196;

/** Spirits take the hits, and mesmers stop spells. This is close to the party in the recordings. Throws if there is no such thing in the game, which a test finds out. */
export function firstTeam(game: Game): Team {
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
  const members = [
    spirits,
    surge("Gwen", "Energy Surge", "Empathy", "ritualist"),
    surge("Norgu", "Energy Surge", "Resurrection Chant", "monk"),
    surge("Ghost of Althea", "Panic", "Shatter Enchantment", "ritualist"),
    protector,
    healer,
    minions,
    blood,
  ];
  const consumables = ["Armor of Salvation", "Grail of Might", "Essence of Celerity", "Golden Egg", "Birthday Cupcake"].map((item) => {
    const known = game.facts.consumables.find((it) => it.item === item);
    if (!known) throw new Error(`There is no ${item}`);
    return known.effect;
  });
  return {
    ...newTeam(game.basics),
    name: "Spirit Spammer",
    notes: "Spirits take the hits and mesmers stop spells and take energy. This is close to the party in the recordings.",
    map: JAYA_BLUFFS,
    mode: "hard",
    members: members.map((it) => memberFrom(game, it)),
    consumables,
  };
}

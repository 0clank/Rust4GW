// Teams for somebody who has just begun, and a build for each class to play with them. No weapon has an upgrade, and only the last team has runes
// and elite skills. How they do is in results.json, which scripts/beginner/play.ts writes.

import type { Wanted } from "../build-editor/presets";

type Build = Omit<Wanted, "hero">;
const RESURRECTION = "Resurrection Signet";
const staff = (attribute: string): Pick<Wanted, "headgear" | "main"> => ({ headgear: attribute, main: { weapon: "staff", attribute } });

const HEAL: Build = {
  profession: "monk",
  skills: ["Orison of Healing", "Words of Comfort", "Heal Party", "Healing Breeze", "Signet of Rejuvenation", "Remove Hex", "Signet of Devotion", "Resurrect"],
  points: { "Healing Prayers": 12, "Divine Favor": 12 },
  ...staff("Healing Prayers"),
};
const PROTECT: Build = {
  profession: "monk",
  skills: ["Aegis", "Protective Spirit", "Shield of Absorption", "Reversal of Fortune", "Mend Ailment", "Spirit Bond", "Signet of Devotion", "Resurrect"],
  points: { "Protection Prayers": 12, "Divine Favor": 12 },
  ...staff("Protection Prayers"),
};
const FIRE: Build = {
  profession: "elementalist",
  skills: ["Fireball", "Liquid Flame", "Meteor", "Immolate", "Glyph of Lesser Energy", "Fire Attunement", "Aura of Restoration", RESURRECTION],
  points: { "Fire Magic": 12, "Energy Storage": 12 },
  ...staff("Fire Magic"),
};
const MINIONS: Build = {
  profession: "necromancer",
  skills: ["Animate Bone Fiend", "Animate Shambling Horror", "Animate Bone Minions", "Death Nova", "Deathly Swarm", "Blood of the Master", "Signet of Lost Souls", RESURRECTION],
  points: { "Death Magic": 12, "Soul Reaping": 12 },
  ...staff("Death Magic"),
};
const SCYTHE: Build = {
  profession: "dervish",
  skills: ["Mystic Sweep", "Victorious Sweep", "Chilling Victory", "Heart of Holy Flame", "Faithful Intervention", "Imbue Health", "Zealous Renewal", RESURRECTION],
  points: { "Scythe Mastery": 12, Mysticism: 12 },
  headgear: "Scythe Mastery",
  main: { weapon: "scythe", attribute: "Scythe Mastery" },
};
const SWORD: Build = {
  profession: "warrior",
  skills: ["Sever Artery", "Gash", "Sun and Moon Slash", "Final Thrust", '"For Great Justice!"', '"Watch Yourself!"', "Healing Signet", RESURRECTION],
  points: { Swordsmanship: 12, Tactics: 9, Strength: 9 },
  headgear: "Swordsmanship",
  main: { weapon: "sword", attribute: "Swordsmanship" },
  off: { weapon: "shield", attribute: "Tactics" },
};
const HEAL_WITH_ELITE: Build = { ...HEAL, skills: ["Word of Healing", ...HEAL.skills.filter((it) => it !== "Healing Breeze")] };
const INTERRUPT: Build = {
  profession: "mesmer",
  skills: ["Energy Surge", "Energy Burn", "Mistrust", "Cry of Frustration", "Overload", "Unnatural Signet", "Power Drain", RESURRECTION],
  points: { "Domination Magic": 12, "Inspiration Magic": 8, "Fast Casting": 10 },
  ...staff("Domination Magic"),
};

/** What each class can play itself: all of it is from a trainer in Kamadan or in Kaineng Center, because what a hero brings is only for heroes. */
export const PLAYERS: Record<string, Build> = {
  warrior: SWORD,
  ranger: {
    profession: "ranger",
    skills: ["Dual Shot", "Savage Shot", "Distracting Shot", "Sundering Attack", "Read the Wind", "Favorable Winds", "Troll Unguent", RESURRECTION],
    points: { Marksmanship: 12, Expertise: 10, "Wilderness Survival": 8 },
    headgear: "Marksmanship",
    main: { weapon: "recurve bow", attribute: "Marksmanship" },
  },
  monk: HEAL,
  necromancer: {
    profession: "necromancer",
    skills: ["Barbs", "Mark of Pain", "Enfeebling Blood", "Reckless Haste", "Faintheartedness", "Weaken Armor", "Signet of Lost Souls", RESURRECTION],
    points: { Curses: 12, "Soul Reaping": 12 },
    ...staff("Curses"),
  },
  mesmer: { ...INTERRUPT, skills: ["Energy Burn", "Power Spike", ...INTERRUPT.skills.slice(2)] },
  elementalist: { ...FIRE, skills: ["Fireball", "Teinai's Heat", ...FIRE.skills.slice(2)] },
  assassin: {
    profession: "assassin",
    skills: ["Jagged Strike", "Fox Fangs", "Death Blossom", "Golden Fox Strike", "Critical Eye", "Shadow Refuge", "Signet of Malice", RESURRECTION],
    points: { "Dagger Mastery": 12, "Critical Strikes": 10, "Shadow Arts": 8 },
    headgear: "Dagger Mastery",
    main: { weapon: "daggers", attribute: "Dagger Mastery" },
  },
  ritualist: {
    profession: "ritualist",
    skills: ["Bloodsong", "Anguish", "Pain", "Shadowsong", "Painful Bond", "Armor of Unfeeling", "Spirit Siphon", RESURRECTION],
    points: { "Channeling Magic": 12, Communing: 10, "Spawning Power": 8 },
    ...staff("Channeling Magic"),
  },
  paragon: {
    profession: "paragon",
    skills: ["Barbed Spear", "Spear of Lightning", "Merciless Spear", "Anthem of Flame", '"They\'re on Fire!"', "Signet of Aggression", "Remedy Signet", RESURRECTION],
    points: { "Spear Mastery": 12, Leadership: 12 },
    headgear: "Spear Mastery",
    main: { weapon: "spear", attribute: "Spear Mastery" },
    off: { weapon: "shield", attribute: "Leadership" },
  },
  dervish: {
    ...SCYTHE,
    skills: ["Chilling Victory", "Twin Moon Sweep", "Pious Assault", "Heart of Holy Flame", "Imbue Health", "Zealous Renewal", "Mystic Vigor", RESURRECTION],
  },
};

/** What a hero knows from the beginning. Such a skill can be on the bar of every hero then: the "Hero default skills" on the page of each one in the wiki. */
export const BRINGS: Record<string, string[]> = {
  Koss: ["Power Attack", "Sever Artery", '"Watch Yourself!"', "Healing Signet", "Final Thrust"],
  Dunkoro: ["Healing Breeze", "Healing Touch", "Orison of Healing", "Remove Hex", "Resurrect", "Words of Comfort"],
  Tahlkora: ["Mend Ailment", "Protective Spirit", "Remove Hex", "Resurrect", "Reversal of Fortune", "Shield of Absorption"],
  Melonni: ["Heart of Holy Flame", "Imbue Health", "Mystic Sweep", "Vital Boon"],
  "Acolyte Sousuke": ["Ward Against Melee", "Liquid Flame", "Inferno", "Flare", "Aura of Restoration", "Glyph of Lesser Energy"],
  MOX: ["Mystic Sweep", "Victorious Sweep", "Chilling Victory", "Heart of Holy Flame", "Faithful Intervention"],
  Olias: ["Shadow Strike", "Vampiric Gaze", "Death Nova", "Strip Enchantment", "Animate Bone Minions"],
  "Zhed Shadowhoof": ["Blurred Vision", "Freezing Gust", "Aura of Restoration", "Ward Against Melee", "Ward Against Foes"],
  Norgu: ["Clumsiness", "Conjure Phantasm", "Ether Feast", "Mantra of Persistence", "Mistrust"],
};

/** Without elites. Every hero is in Nightfall, and most of them come within its first hours, also to characters of the other campaigns. */
export const FIRST: Wanted[] = [
  { hero: "Dunkoro", ...HEAL },
  { hero: "Tahlkora", ...PROTECT },
  { hero: "Acolyte Sousuke", ...FIRE },
  { hero: "Olias", ...MINIONS },
  { hero: "MOX", ...SCYTHE },
  { hero: "Melonni", ...SCYTHE },
  { hero: "Zhed Shadowhoof", ...FIRE },
];
/** Zhed comes late in the story. Until then somebody else has his place. */
export const EARLY: Wanted[] = FIRST.map((it) => (it.hero === "Zhed Shadowhoof" ? { hero: "Koss", ...SWORD } : it));
/** For everybody who has points in this attribute. All of it together is cheaper than one Rune of Superior Vigor. */
export const withCheapRunes = <T extends Build>(build: T): T => ({ ...build, insignia: "Survivor", runes: [`Minor ${build.headgear}`, "Vitae", "Vitae", "Vitae", "Attunement"] });
/** The next step, with two elites and cheap runes. */
export const NEXT: Wanted[] = FIRST.map((it) =>
  withCheapRunes(it.hero === "Dunkoro" ? { hero: "Dunkoro", ...HEAL_WITH_ELITE } : it.hero === "Melonni" ? { hero: "Norgu", ...INTERRUPT } : it),
);

export const TEAMS = { early: EARLY, first: FIRST, next: NEXT };
export type TeamKey = keyof typeof TEAMS;

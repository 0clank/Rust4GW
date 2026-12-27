// The weapon sets besides the first one, and the pets, decided by reading the pages. They say in their own words when a player changes to
// which set, and the simulation knows five such uses. What it cannot do is left out: a second weapon for the same moment, such as a
// zealous one beside a staff for more energy, and bows for luring.

import type { Hands, OtherHands, Wanted } from "../../src/build-editor/presets";
import type { Use } from "../../src/build-editor/team";
import { focusOf, staffOf, wandOf } from "./gear";

/** What is known already of the character that the sets are for. */
export interface Owner {
  main: Hands;
  off: Hands | undefined;
  /** The attribute for shields that it has the most points in. */
  shield: string;
  has: (skill: string) => boolean;
  /** Its skills of an attribute. */
  skillsOf: (attribute: string) => string[];
}

export interface Sets {
  /** Instead of the first set that the page names, if another one is for all that has no set of its own. */
  first?: { main: Hands; off?: Hands };
  others: OtherHands[];
}

type Pair = Pick<OtherHands, "main" | "off">;

const forUse = (pair: Pair, ...uses: Use[]): OtherHands => ({ ...pair, uses });
const forSkills = (pair: Pair, ...skills: string[]): OtherHands => ({ ...pair, uses: [], skills });

/** 20% to halve the casting time and 20% to halve the recharge on both: https://wiki.guildwars.com/wiki/Caster_weapon */
const fast = (attribute: string): Pair => ({ main: wandOf(attribute), off: focusOf(attribute) });
/** The page of the Spiteful Spirit names it in full, and the wiki has the same: https://wiki.guildwars.com/wiki/Caster_weapon */
const energy = (attribute: string): OtherHands =>
  forUse({ main: wandOf(attribute, "of Memory", "Seize the Day"), off: focusOf(attribute, "of Aptitude", "Live for Today") }, "low_energy");
const enchanting = (attribute: string): OtherHands => forUse({ main: staffOf(attribute, "of Enchanting") }, "enchantments");
const swift = (attribute: string): Pair => ({
  main: { weapon: "staff", attribute, prefix: "Swift", suffix: "of Enchanting", inscription: "Don't Think Twice" },
});
/** Where a page only wants "any staff", this is what others name for the same moment. */
const richStaff = (suffix = "of Defense"): Pair => ({
  main: { weapon: "staff", attribute: "Divine Favor", prefix: "Insightful", suffix, inscription: "Hale and Hearty" },
});

/** Pages that only say "shield set" get what most of those name that say more. */
const shieldSet = ({ shield }: Owner, more: Partial<Hands> = {}, inscription?: string): Pair => ({
  main: { weapon: "spear", attribute: "Spear Mastery", suffix: "of Defense", ...more },
  off: { weapon: "shield", attribute: shield, suffix: "of Fortitude", ...(inscription && { inscription }) },
});
const forDanger = (own: Owner, more: Partial<Hands> = {}) => forUse(shieldSet(own, more), "danger");
const MEMORY: Partial<Hands> = { inscription: "Let the Memory Live Again" };
/** For adrenaline while no foe is in reach, and for defence. */
const furious = (own: Owner, more: Partial<Hands> = {}) =>
  forUse(shieldSet(own, { prefix: "Furious", ...more }, "I Can See Clearly Now"), "danger", "out_of_reach");
/** The anniversary spear "Arbalest" */
const ARBALEST: Partial<Hands> = { attribute: "Strength" };

const casting = (attribute: string, more: Partial<Hands> = {}) => (own: Owner): Sets => ({ others: [energy(attribute), forDanger(own, more)] });
/** The 40/40 set is for all spells, and the staff of Enchanting, of this attribute, for enchantments. */
const both = (attribute: string, ofStaff = attribute, more: Partial<Hands> = {}) => (own: Owner): Sets => ({
  first: fast(attribute),
  others: [enchanting(ofStaff), energy(attribute), forDanger(own, more)],
});
/** The staff for energy skills when there is too little for them, and a furious spear beside a shield. */
const fighting = (suffix = "of Defense", spear: Partial<Hands> = {}) => (own: Owner): Sets => ({
  others: [forUse(richStaff(suffix), "low_energy"), furious(own, spear)],
});
const staffOnly = (): Sets => ({ others: [forUse(richStaff(), "low_energy")] });
const shieldOnly = (own: Owner): Sets => ({ others: [forDanger(own)] });

/** By the title behind "Build:". */
export const SETS: Record<string, (own: Owner) => Sets> = {
  "A/D Shadow Theft Scythe": (own) => ({
    others: [
      forUse(
        { main: { weapon: "shortbow", attribute: "Critical Strikes", prefix: "Vampiric", suffix: "of Fortitude", inscription: "Strength and Honor" } },
        "out_of_reach",
      ),
      forDanger(own),
    ],
  }),
  "A/D Wounding Strike": shieldOnly,
  "A/Me Shadow Theft Deadly Arts Caster": (own) => ({
    others: [forUse(swift(own.main.attribute), "enchantments"), energy(own.main.attribute), forDanger(own, MEMORY)],
  }),
  "A/Rt Shadow Theft Healer": (own) => ({
    others: [
      forSkills(fast("Channeling Magic"), "Splinter Weapon"),
      energy("Restoration Magic"),
      { ...forDanger(own, { inscription: "Don't Think Twice" }), skills: ["Shadow Theft"] },
    ],
  }),
  "A/W Critical Strikes Axe": ({ main, off }) => ({ others: [forUse({ main: { ...main, suffix: "of the Necromancer" }, off }, "low_energy")] }),
  "Any/W Self-KD": (own) => ({
    others: [
      forUse(richStaff(), "low_energy"),
      forUse(shieldSet(own, { prefix: "Furious", suffix: "of Fortitude" }, "I Can See Clearly Now"), "out_of_reach"),
    ],
  }),
  "D/any General Teardown Scythe": (own) => ({ others: [forUse(swift("Mysticism"), "enchantments", "low_energy"), furious(own)] }),
  "D/any Pious Renewal": shieldOnly,
  "D/any PvE Avatar of Balthazar": fighting(),
  "D/any Vow of Strength": (own) => ({
    others: [{ ...forUse(swift("Mysticism"), "low_energy"), skills: ["Ebon Battle Standard of Honor"] }, forDanger(own)],
  }),
  "D/Mo Vow of Revolution Prot": (own) => ({ others: [enchantingEnergy("Protection Prayers"), forDanger(own)] }),
  "D/N Soul Taker Scythe": (own) => ({ others: [forUse(richStaff("of Enchanting"), "enchantments", "low_energy"), furious(own)] }),
  "D/Rt Vow of Revolution Healer": casting("Restoration Magic"),
  "D/W Pious Renewal Non-Scythe": (own) => ({ others: [forUse(swift("Mysticism"), "enchantments", "low_energy"), furious(own)] }),
  "D/W Wounding Strike": (own) => ({ others: [furious(own)] }),
  "E/A Dagger Spammer": (own) => {
    const all: [string, Pair][] = [
      ["Star Burst", fast("Fire Magic")],
      ["Double Dragon", { main: staffOf("Fire Magic", "of Enchanting") }],
      ["Shockwave", fast("Earth Magic")],
      ["Gust", { main: staffOf("Air Magic", "of Enchanting") }],
      ["Ride the Lightning", fast("Air Magic")],
      ["Mirror of Ice", fast("Water Magic")],
    ];
    const [, pair] = all.find(([elite]) => own.has(elite))!;
    return { others: [forUse(pair, "spells"), forDanger(own, { suffix: "of Fortitude" })] };
  },
  "E/A Shockwave Spike": (own) => ({
    others: [forUse({ main: wandOf("Earth Magic"), off: shieldSet(own).off! }, "danger")],
  }),
  "E/any EA Air Magic": shieldOnly,
  "E/any Elemental Attunement Fire Magic": () => ({ others: [forUse(swift("Fire Magic"), "enchantments")] }),
  "E/any PvE Glyph of Energy Earth Magic": (own) => ({ others: [enchanting("Earth Magic"), forDanger(own)] }),
  "E/any PvE Invoke Lightning": both("Air Magic"),
  "E/any PvE Star Burst": both("Fire Magic", "Fire Magic", { inscription: "Don't Think Twice" }),
  "E/any Searing Flames": (own) => ({
    first: { main: { ...staffOf("Fire Magic", ""), suffix: "of the Necromancer" } },
    others: [enchanting("Fire Magic"), energy("Fire Magic"), forDanger(own)],
  }),
  "E/Mo Ether Renewal Bonder": () => ({ others: [energy("Energy Storage")] }),
  "E/R Double Dragon Beastmaster": ({ main, off }) => ({ others: [forUse({ main: { ...main, suffix: "of the Necromancer" }, off }, "low_energy")] }),
  "Me/A Assassin's Promise": () => ({ others: [energy("Domination Magic")] }),
  "Me/any PvE Energy Surge": () => ({ others: [energy("Inspiration Magic")] }),
  "Me/any Signet of Illusions Support": (own) => ({ others: [energy("Illusion Magic"), forDanger({ ...own, shield: "Fast Casting" })] }),
  "Me/D Illusionary Weaponry": (own) => ({
    others: [
      forUse(shieldSet(own, { suffix: "of the Necromancer" }), "out_of_reach"),
      forUse({ main: { weapon: "sword", attribute: "Swordsmanship", suffix: "of Enchanting" }, off: shieldSet(own).off! }, "enchantments"),
    ],
  }),
  "Me/E Enchanter's Conundrum": () => ({ others: [energy("Domination Magic")] }),
  "Me/E Ineptitude": casting("Illusion Magic"),
  "Me/E PvE Panic": () => ({ others: [energy("Domination Magic")] }),
  "Me/N Lyssa's Aura Orders": (own) => ({ others: [forDanger(own, { suffix: "of Fortitude" })] }),
  "Me/R Simple Energy Surge": casting("Domination Magic"),
  "Mo/any PvE Aura of Faith Prot": (own) => ({ others: [enchantingEnergy("Protection Prayers"), forDanger(own, { prefix: "Heavy", ...MEMORY })] }),
  "Mo/any PvE Healing Burst": both("Healing Prayers", "Protection Prayers", { prefix: "Heavy", ...MEMORY }),
  // "Standard monk weapon sets": https://wiki.guildwars.com/wiki/Weapon_swap
  "Mo/any Unyielding Aura Healer": ({ main, ...own }) => casting(main.attribute)({ main, ...own }),
  "Mo/E Healer's Boon": casting("Healing Prayers"),
  "N/any Contagion": casting("Death Magic", MEMORY),
  "N/any Dark Aura Support": both("Death Magic"),
  "N/any Icy Veins": (own) => ({ others: [enchanting("Death Magic"), forDanger(own)] }),
  "N/any Minion Bomber": casting("Death Magic", MEMORY),
  "N/any Order of Undeath": (own) => ({
    first: { main: { ...staffOf("Death Magic", ""), suffix: "of the Ritualist" } },
    others: [enchanting("Soul Reaping"), energy("Death Magic"), forDanger(own, MEMORY)],
  }),
  "N/D Soul Taker Scythe": (own) => ({
    first: { main: { weapon: "scythe", attribute: "Soul Reaping", prefix: "Vampiric", suffix: "of Enchanting", inscription: "Guided by Fate" } },
    others: [enchanting("Soul Reaping"), forDanger(own)],
  }),
  "N/D Supported Soul Taker": (own) => ({
    others: [forUse({ main: staffOf("Soul Reaping", "of Enchanting") }, "enchantments", "out_of_reach"), forDanger(own)],
  }),
  "N/Me Fevered Dreams": casting("Illusion Magic"),
  "N/Me Spiteful Spirit": casting("Curses"),
  "N/Mo Soul Reaping Prot": (own) => ({ others: [enchantingEnergy("Protection Prayers"), forDanger(own)] }),
  "N/Rt Soul Reaping Healer": both("Restoration Magic", "Soul Reaping"),
  "N/W Soul Taker Axe": () => ({ others: [forUse({ main: staffOf("Soul Reaping", "of Enchanting") }, "enchantments", "out_of_reach")] }),
  "P/A Heroic Refrain Daggers": fighting(),
  "P/any Cruel Spear": staffOnly,
  "P/any Heroic Refrain Spear": staffOnly,
  "P/W Focused Anger Spear": staffOnly,
  "P/W Hundred Blades": ({ off }) => ({
    others: [
      forUse({ main: { weapon: "spear", attribute: "Spear Mastery", prefix: "Furious", suffix: "of Defense" }, off }, "out_of_reach"),
      forUse(richStaff(), "low_energy"),
    ],
  }),
  "P/W Soldier's Fury Spear": staffOnly,
  "R/A Together as One Daggers": shieldOnly,
  "R/any Expert's Dexterity Bow": (own) => ({
    others: [
      forUse(swift("Divine Favor"), "low_energy"),
      forUse({ ...shieldSet(own), main: { weapon: "sword", attribute: "Expertise", suffix: "of Defense" } }, "danger"),
    ],
  }),
  "R/W Anniversary Beastmaster": ({ main, off }) => ({ others: [forUse({ main: { ...main, prefix: "Zealous" }, off }, "low_energy")] }),
  // The vampiric bow of one variant is changed for a zealous one when energy is low.
  "R/W Flail Turret": ({ main }) => ({ others: main.prefix === "Vampiric" ? [forUse({ main: { ...main, prefix: "Zealous" } }, "low_energy")] : [] }),
  "Rt/A Assassin's Promise Spiker": casting("Channeling Magic"),
  "Rt/any Attuned Was Songkai Healer": shieldOnly,
  "Rt/any Destructive Was Glaive Bomber": casting("Channeling Magic"),
  "Rt/any Ritual Lord Bomber": (own) => ({
    others: [forSkills(fast("Channeling Magic"), "Spirit Rift"), energy("Channeling Magic"), forDanger(own)],
  }),
  "Rt/any Ritual Lord Healer": ofRestoration,
  "Rt/any Ritual Lord Prot": casting("Spawning Power", MEMORY),
  "Rt/any Spirit Channeling Healer": both("Restoration Magic", "Spawning Power", { prefix: "Heavy" }),
  "Rt/any Spirit Siphon Healer": ofRestoration,
  "Rt/any Spirit Spammer": shieldOnly,
  "Rt/any Weapons of Three Forges Healer": (own) => ({
    first: fast("Restoration Magic"),
    others: [forSkills(fast("Spawning Power"), "Weapons of Three Forges"), energy("Restoration Magic"), forDanger(own)],
  }),
  "Rt/Mo Physical Support": (own) => ({
    first: swift("Channeling Magic") as { main: Hands },
    others: [forSkills(fast("Smiting Prayers"), ...own.skillsOf("Smiting Prayers")), forDanger(own)],
  }),
  "Rt/R Anniversary Bow Spirit's Strength": () => ({ others: [forUse(richStaff("of Enchanting"), "enchantments")] }),
  "W/A Magehunter Strike Hammer": magehunter,
  "W/A Seven Weapons Stance Daggers": (own) => ({ others: [furious(own, ARBALEST)] }),
  "W/any Charging Strike Axe": (own) => {
    const spear = furious({ ...own, shield: "Strength" }, { ...ARBALEST, suffix: "of Fortitude" });
    return { first: { main: own.main, off: spear.off! }, others: [forUse(richStaff(), "low_energy"), spear] };
  },
  "W/any Cleave": ({ main, off }) => ({ others: [forUse({ main: { ...main, prefix: "Zealous", suffix: "of Defense" }, off }, "low_energy")] }),
  "W/any Dwarven Battle Stance": fighting("of Enchanting"),
  "W/any PvE Earth Shaker": fighting("of Enchanting"),
  "W/any Seven Weapons Stance": fighting("of Enchanting", ARBALEST),
  "W/any Seven Weapons Stance Axe": fighting("of Enchanting", ARBALEST),
  "W/any Seven Weapons Stance Hammer": fighting("of Enchanting", ARBALEST),
  "W/any Warrior's Endurance Axe": fighting(),
  "W/any Warrior's Endurance Hammer": fighting("of Enchanting", ARBALEST),
  "W/D Charging Strike Scythe": fighting("of Defense", { ...ARBALEST, inscription: "Strength and Honor" }),
  "W/D Magehunter Strike Scythe": magehunter,
  "W/D Seven Weapons Stance Scythe": fighting("of Enchanting", ARBALEST),
  "W/D Warrior's Endurance Scythe": fighting(),
  "W/P Seven Weapons Stance Spear": () => ({ others: [forUse(richStaff("of Enchanting"), "low_energy")] }),
  "Team - 5 Hero BiP Melee Elementalist Support": (own) => ({ others: [forUse(fast("Earth Magic"), "spells"), forDanger(own)] }),
  "Team - 7 Hero Keystone Discordway": (own) => ({
    others: own.has("Fevered Dreams")
      ? [energy("Illusion Magic"), forSkills(fast("Restoration Magic"), "Flesh of My Flesh"), forDanger(own, { prefix: "Heavy" })]
      : [],
  }),
  "Team - 7 Hero Soul Taker Mesmerway": shieldOnly,
};

/** "I have the power!" on a weapon of Enchanting beside a focus with "Live for Today", as the page of the Aura of Faith names it. */
function enchantingEnergy(attribute: string): OtherHands {
  const main: Hands = { weapon: "sword", attribute: "Swordsmanship", suffix: "of Enchanting", inscription: "I have the power!" };
  return forUse({ main, off: focusOf(attribute, "of Aptitude", "Live for Today") }, "low_energy");
}

/** The staff of Enchanting is only for those two skills. */
function ofRestoration(own: Owner): Sets {
  const { others } = casting("Restoration Magic")(own);
  const staff: Pair = { main: staffOf("Restoration Magic", "of Enchanting") };
  return { others: [forSkills(staff, "Selfless Spirit (Kurzick)", "Boon of Creation"), ...others] };
}

/** Of its three variants only the main one has the anniversary spear. */
function magehunter(own: Owner): Sets {
  const spear = own.has('"Fear Me!"') || own.has('"For Great Justice!"') ? {} : ARBALEST;
  const forDefence = shieldSet(own, { prefix: "Furious", suffix: "of Fortitude", ...spear }, "I Can See Clearly Now");
  return { others: [forUse(richStaff(), "low_energy"), forUse(forDefence, "danger")] };
}

const RACING_BEETLE = { kind: "Racing Beetle", evolution: "Dire" };

/** The pages leave the choice between a Moa Bird, which is faster on its feet, and a Racing Beetle in most cases. */
export const PETS: Record<string, NonNullable<Wanted["pet"]>> = {
  // The page wants one that moves fast, so no Racing Beetle, and one that stays alive.
  "E/R Double Dragon Beastmaster": { kind: "Wolf", evolution: "Hearty" },
  "R/A Together as One Daggers": RACING_BEETLE,
  "R/any PvE Beast Master": RACING_BEETLE,
  "R/W Anniversary Beastmaster": { kind: "Moa Bird", evolution: "Dire" },
  "R/W Barrage": { kind: "Racing Beetle", evolution: "Elder" },
  "Team - 7 Hero Petway": { kind: "Moa Bird", evolution: "Dire" },
};

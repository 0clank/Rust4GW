//! Whom summoning stones call, https://wiki.guildwars.com/wiki/Summoning_stone and the page of each ally, and the allies of a map.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use gw_core::{MapId, ModelId, Position, Profession, SkillId, range};
use gw_data::{ITEMS, SKILLS};
use gw_record::world::{self, Amount, SeenArmor, Skill};
use gw_sim::fight::{Against, Condition, DamageKind, Deed, Does, Fighter, Gives, Immune, Stay, To};
use gw_sim::{CalledAlly, MapAlly, SimSkill, Stuff, Summoned, Summons};

use super::{
    Answer, Loader, Ranks, armor_of_foe, bonuses, effects, energy_of, id_of, last_effects, patrol,
    pets, profession_of, weapons, words,
};
use Who::{Any, Each, One, Same};

/// Of an attribute at level 20 that the wiki has no number for: the middle one of the 70 that it has.
const USUAL_RANK: u32 = 14;
const HIGHEST_LEVEL: u8 = 20;
/// Of a title that makes skills stronger.
const HIGHEST_RANK: u32 = 10;
/// Its own claws or teeth, although its profession has a staff.
const CLAWS: &str = "claws";
/// It has no number in the database. https://wiki.guildwars.com/wiki/Siege_Turtle_Attack_(summon)
const SIEGE_TURTLE_ATTACK: (&str, u32) = ("Siege Turtle Attack", 2960);
/// The game has a number for it that the wiki does not know, so this one is made up.
const AVALANCHE: (&str, u32) = ("Avalanche", 1_000_000);
/// Types of creatures that cannot bleed. The Juggernaut of a stone cannot either, as its page says.
// https://wiki.guildwars.com/wiki/Fleshy_creature
const WITHOUT_FLESH: [&str; 7] = [
    "Celestial",
    "Ghost",
    "Elemental",
    "Golem",
    "Skeleton",
    "Snowman",
    "Plant",
];

/// Who goes to hurt allies to heal them, and how fast. In recordings all Kurzick ones walked at 200 and all Luxon ones at 288.
// https://wiki.guildwars.com/wiki/Kurzick_Priest and https://wiki.guildwars.com/wiki/Luxon_Priest: "They tend to follow allies if any of them
// need to be healed, especially minions". The wiki says it of nobody else
const FOLLOW_HURT: [(&str, f32); 2] = [("Kurzick Priest", 200.0), ("Luxon Priest", 288.0)];

pub struct Ally<'a> {
    /// With its set of skills if it can have several.
    name: &'a str,
    creature: &'a str,
    profession: &'a str,
    /// At level 20.
    ranks: &'a [(&'a str, u32)],
    skills: &'a [&'a str],
    health: u32,
    /// If it is not that of its profession.
    weapon: &'static str,
    is_holy: bool,
    /// Its ranks are those at its own level, and not at level 20.
    has_exact_ranks: bool,
    is_never_poisoned: bool,
    /// Skills that wait for a created creature work for it.
    is_created: bool,
}

const fn ally<'a>(
    name: &'a str,
    creature: &'a str,
    profession: &'a str,
    ranks: &'a [(&'a str, u32)],
    skills: &'a [&'a str],
) -> Ally<'a> {
    Ally {
        name,
        creature,
        profession,
        ranks,
        skills,
        health: 480,
        weapon: "",
        is_holy: false,
        has_exact_ranks: false,
        is_never_poisoned: false,
        is_created: false,
    }
}

enum Who {
    One(&'static str),
    Any(&'static [&'static str]),
    /// So many of all whose names begin like this.
    Each(usize, &'static str),
    /// So many that all have the same skills.
    Same(usize, &'static str),
}

const CELESTIALS: &[&str] = &[
    "Celestial Dog",
    "Celestial Dragon",
    "Celestial Horse",
    "Celestial Monkey",
    "Celestial Ox",
    "Celestial Pig",
    "Celestial Rabbit",
    "Celestial Rat",
    "Celestial Rooster",
    "Celestial Sheep",
    "Celestial Snake",
    "Celestial Tiger",
];
const MYSTERIOUS: &[&str] = &[
    "Black Beast of Aaaaarrrrrrggghhh",
    "Crystal Guardian",
    "Crystal Spider",
    "Devourer",
    "Fire Imp",
    "Gaki",
    "Golem",
    "Grentch",
    "Juggernaut",
    "Kveldulf",
    "Oni",
    "Ooze",
    "Raptor",
    "Restless Corpse",
    "Saltspray Dragon",
    "Siege Turtle",
    "Smoke Phantom",
    "Snowman",
    "Swarm of Bees",
    "White Rabbit",
];
/// The Ghostly Hero is only on the page of the stone, and not in the list of all stones.
const ZAISHEN: &[&str] = &[
    "Archer",
    "Avatar of Balthazar",
    "Champion of Balthazar",
    "Footman",
    "Ghostly Hero",
    "Guild Lord",
    "Priest of Balthazar",
];

/// By the name of the item, with the minutes that the allies stay.
const STONES: &[(&str, u64, &[Who])] = &[
    ("LEGIONNAIRE_SUMMONING_CRYSTAL", 30, &[One("Legionnaire")]),
    ("AMBER_SUMMON", 30, &[One("Juggernaut")]),
    ("ARTIC_SUMMON", 30, &[One("Kveldulf")]),
    ("AUTOMATON_SUMMON", 30, &[One("Golem")]),
    ("CELESTIAL_SUMMON", 30, &[Any(CELESTIALS)]),
    ("CHITINOUS_SUMMON", 30, &[One("Devourer")]),
    (
        "CRACKED_ASCALONIAN_WAR_HORN",
        60,
        &[One("Ghost of Bock"), One("Vell")],
    ),
    ("DEMONIC_SUMMON", 30, &[One("Oni")]),
    ("FOSSILIZED__SUMMON", 30, &[One("Raptor")]),
    ("FROSTY_SUMMON", 30, &[One("Snowman")]),
    ("GELATINOUS_SUMMON", 30, &[One("Ooze")]),
    ("GHASTLY_SUMMON", 30, &[One("Dream Rider")]),
    ("IGNEOUS_SUMMONING_STONE", 60, &[One("Fire Imp")]),
    (
        "IMPERIAL_GUARD_SUMMON",
        30,
        &[One("Canthan Captain"), Same(2, "Canthan Guard")],
    ),
    ("JADEITE_SUMMON", 30, &[One("Siege Turtle")]),
    ("MERCHANT_SUMMON", 30, &[One("Merchant")]),
    ("MISCHIEVOUS_SUMMON", 30, &[One("Grentch")]),
    ("MYSTERIOUS_SUMMON", 30, &[Any(MYSTERIOUS)]),
    ("MYSTICAL_SUMMON", 30, &[One("Gaki")]),
    ("SHINING_BLADE_SUMMON", 30, &[Each(3, "Shining Blade")]),
    ("TENGU_SUMMON", 30, &[Each(3, "Angchu")]),
    ("ZAISHEN_SUMMON", 30, &[Any(ZAISHEN)]),
];

#[rustfmt::skip]
const ALLIES: &[Ally] = &[
    ally("Archer", "Human", "ranger", &[("Expertise", 17), ("Wilderness Survival", 12)],
        &["Antidote Signet", "Distracting Shot", "Dust Trap", "Lightning Reflexes", "Pin Down", "Savage Shot",
         "Whirling Defense"]),
    Ally { is_holy: true, ..ally("Avatar of Balthazar", "Human", "dervish", &[("Mysticism", 13), ("Scythe Mastery", 13), ("Wind Prayers", 10)],
        &["Avatar of Balthazar", "Balthazar's Rage", "Banishing Strike", "Pious Assault", "Pious Restoration",
         "Test of Faith", "Watchful Intervention", "Zealous Sweep"]) },
    ally("Black Beast of Aaaaarrrrrrggghhh", "", "dervish", &[],
        &["Chilling Victory", "Faithful Intervention", "Mystic Healing", "Mystic Regeneration", "Mystic Sweep", "Enraged",
         "Fingers of Chaos"]),
    ally("Bock", "Human", "warrior", &[],
        &["Healing Signet", "Galrath Slash", "Sever Artery", "Shield Stance"]),
    ally("Celestial Dog", "Celestial", "warrior", &[("Tactics", 15)],
        &["Defy Pain", "Disciplined Stance", "Enraging Charge", "Healing Signet", "Power Attack", "Protector's Defense",
         "Protector's Strike", "Thrill of Victory"]),
    ally("Celestial Dragon", "Celestial", "elementalist", &[("Air Magic", 15), ("Energy Storage", 15)],
        &["Air Attunement", "Aura of Restoration", "Chain Lightning", "Enervating Charge", "Glyph of Restoration",
         "Invoke Lightning", "Teinai's Wind", "Whirlwind"]),
    ally("Celestial Horse", "Celestial", "monk", &[("Divine Favor", 15), ("Healing Prayers", 14)],
        &["Blessed Signet", "Divine Intervention", "Divine Spirit", "Gift of Health", "Pacifism", "Peace and Harmony",
         "Signet of Devotion", "Watchful Spirit"]),
    ally("Celestial Monkey", "Celestial", "paragon", &[("Leadership", 15), ("Motivation", 9)],
        &["Disrupting Throw", "Focused Anger", "Leader's Comfort", "Mighty Throw", "Remedy Signet", "Signet of Synergy",
         "Unblockable Throw", "Wild Throw"]),
    Ally { weapon: "daggers", ..ally("Celestial Ox", "Celestial", "warrior", &[("Dagger Mastery", 13)],
        &["Bull's Charge", "Bull's Strike", "Endure Pain", "Horns of the Ox", "Jungle Strike", "Leaping Mantis Sting",
         "Shadow Refuge", "Trampling Ox"]) },
    Ally { health: 600, weapon: CLAWS, ..ally("Celestial Pig", "Celestial", "necromancer", &[("Blood Magic", 15), ("Death Magic", 14), ("Soul Reaping", 8)],
        &["Consume Corpse", "Foul Feast", "Ravenous Gaze", "Soul Feast", "Unholy Feast", "Vampiric Bite", "Wallow's Bite",
         "Well of Blood"]) },
    ally("Celestial Rabbit", "Celestial", "assassin", &[("Critical Strikes", 16), ("Deadly Arts", 10), ("Shadow Arts", 15)],
        &["Death's Charge", "Heart of Shadow", "Jagged Strike", "Seeping Wound", "Shadow Fang", "Shadow Refuge",
         "Vampiric Assault", "Wild Strike"]),
    Ally { health: 600, weapon: CLAWS, ..ally("Celestial Rat", "Celestial", "necromancer", &[("Blood Magic", 9), ("Death Magic", 15)],
        &["Consume Corpse", "Life Siphon", "Plague Sending", "Plague Touch", "Poisoned Heart", "Rotting Flesh",
         "Signet of Agony", "Tainted Flesh"]) },
    Ally { health: 600, ..ally("Celestial Rooster", "Celestial", "mesmer", &[("Illusion Magic", 15), ("Inspiration Magic", 14)],
        &["Conjure Nightmare", "Conjure Phantasm", "Distortion", "Ether Feast", "Illusionary Weaponry",
         "Illusion of Weakness", "Inspired Hex", "Leech Signet"]) },
    ally("Celestial Sheep", "Celestial", "dervish", &[("Mysticism", 14), ("Scythe Mastery", 9), ("Wind Prayers", 15)],
        &["Aura Slicer", "Faithful Intervention", "Mystic Healing", "Mystic Twister", "Mystic Vigor", "Onslaught",
         "Victorious Sweep", "Watchful Intervention"]),
    ally("Celestial Snake", "Celestial", "assassin", &[("Beast Mastery", 0), ("Critical Strikes", 15)],
        &["Serpent's Quickness", "Viper's Nest", "Critical Defenses", "Jagged Strike", "Shadow Refuge", "Temple Strike",
         "Twisting Fangs", "Viper's Defense"]),
    ally("Celestial Tiger", "Celestial", "warrior", &[("Beast Mastery", 14), ("Strength", 16)],
        &["Charging Strike", "Endure Pain", "Power Attack", "Tiger Stance", "Antidote Signet", "Revive Animal",
         "Tiger's Fury", "Troll Unguent"]),
    ally("Champion of Balthazar", "Ghost", "warrior", &[("Tactics", 13)],
        &["Coward!", "Fear Me!", "Barbarous Slice", "Final Thrust", "Gash", "Healing Signet", "Thrill of Victory"]),
    ally("Crystal Guardian", "Elemental", "elementalist", &[("Earth Magic", 16), ("Energy Storage", 10)],
        &["Aftershock", "Aura of Restoration", "Crystal Wave", "Glyph of Restoration", "Shock", "Stoneflesh Aura",
         "Ward Against Melee"]),
    ally("Crystal Guardian: more energy", "Elemental", "elementalist", &[("Earth Magic", 14), ("Energy Storage", 16)],
        &["Aftershock", "Aura of Restoration", "Crystal Wave", "Glyph of Restoration", "Shock", "Stoneflesh Aura",
         "Ward Against Melee"]),
    ally("Crystal Spider", "Elemental", "mesmer", &[("Domination Magic", 16), ("Illusion Magic", 10)],
        &["Chaos Storm", "Distortion", "Energy Burn", "Ether Feast", "Illusion of Weakness", "Power Spike",
         "Shatter Enchantment", "Shatter Hex"]),
    ally("Devourer", "Devourer", "ranger", &[],
        &["Forked Arrow", "Hunter's Shot", "Lightning Reflexes", "Poison Tip Signet", "Troll Unguent", "Volley"]),
    Ally { is_never_poisoned: true, ..ally("Fire Imp", "Imp", "elementalist", &[("Fire Magic", 14), ("Energy Storage", 9)],
        &["Fireball", "Flare", "Glyph of Restoration"]) },
    ally("Footman", "Human", "warrior", &[("Swordsmanship", 13), ("Tactics", 13)],
        &["I Meant to Do That!", "I Will Survive!", "Final Thrust", "Gash", "Healing Signet", "Pure Strike",
         "Sever Artery"]),
    ally("Gaki", "Gaki", "ritualist", &[("Restoration Magic", 11)],
        &["Ghostmirror Light", "Mend Body and Soul", "Recuperation", "Vengeful Weapon", "Weapon of Shadow"]),
    Ally { weapon: "axe", ..ally("Ghostly Hero", "Ghost", "warrior", &[("Marksmanship", 13)],
        &["Cyclone Axe", "Decapitate", "Disrupting Chop", "Healing Signet", "Swift Chop", "Distracting Shot",
         "Power Shot", "Throw Dirt"]) },
    ally("Golem", "Golem", "dervish", &[("Scythe Mastery", 14)],
        &["Chilling Victory", "Conviction", "Reap Impurities", "Victorious Sweep"]),
    ally("Grentch", "Demon", "necromancer", &[],
        &["Mmmm. Snowcone!", "Hidden Rock", "Ice Fort", "Snowball", "Yellow Snow"]),
    Ally { weapon: "longbow", ..ally("Guild Lord", "Human", "warrior", &[("Marksmanship", 13), ("Tactics", 15)],
        &["Cleave", "Healing Signet", "Protector's Defense", "Warrior's Cunning", "Power Shot", "Screaming Shot",
         "Volley"]) },
    ally("Juggernaut", "Plant", "warrior", &[("Tactics", 13)],
        &["Healing Signet", "Aura of the Juggernaut", "Juggernaut Toss", "Stun Immunity"]),
    ally("Kveldulf", "Beast", "warrior", &[],
        &["Endure Pain", "Enraging Charge", "Hamstring", "Lion's Comfort", "Power Attack", "Savage Slash"]),
    ally("Merchant", "Human", "warrior", &[("Tactics", 17)],
        &["I Will Survive!", "Distracting Blow", "Healing Signet", "Power Attack", "Rush", "Signet of Strength"]),
    ally("Oni", "Demon", "assassin", &[],
        &["Dark Prison", "Death's Charge", "Fox Fangs", "Horns of the Ox", "Jagged Strike", "Shadow Refuge",
         "Demonic Agility"]),
    ally("Ooze", "Jelly", "elementalist", &[("Air Magic", 7), ("Earth Magic", 14), ("Energy Storage", 12)],
        &["Aftershock", "Earth Attunement", "Earthquake", "Glyph of Restoration", "Ward Against Foes", "Whirlwind"]),
    ally("Priest of Balthazar", "Human", "monk", &[("Divine Favor", 16), ("Smiting Prayers", 17)],
        &["Balthazar's Aura", "Balthazar's Spirit", "Divine Intervention", "Reversal of Damage", "Signet of Devotion",
         "Smite Condition", "Smite Hex", "Smiter's Boon"]),
    ally("Raptor", "Dinosaur", "assassin", &[("Critical Strikes", 10), ("Dagger Mastery", 13), ("Shadow Arts", 7)],
        &["Critical Defenses", "Death Blossom", "Disrupting Stab", "Shadow Refuge", "Way of Perfection", "Wild Strike"]),
    ally("Restless Corpse", "Skeleton", "warrior", &[],
        &["Enraging Charge", "Final Thrust", "Gash", "Healing Signet", "Seeking Blade", "Sever Artery", "Shield Bash"]),
    ally("Saltspray Dragon", "Dragon", "elementalist", &[("Air Magic", 13), ("Energy Storage", 12), ("Fire Magic", 14)],
        &["Aura of Restoration", "Breath of Fire", "Fireball", "Glyph of Restoration", "Inferno", "Lightning Touch",
         "Ride the Lightning", "Teinai's Wind"]),
    ally("Siege Turtle", "Turtle", "ranger", &[("Marksmanship", 16), ("Wilderness Survival", 14)],
        &["Antidote Signet", "Arcing Shot", "Healing Spring", "Siege Turtle Attack", "Turtle Shell"]),
    ally("Smoke Phantom", "Phantom", "elementalist", &[("Energy Storage", 10)],
        &["Air Attunement", "Aura of Restoration", "Blinding Flash", "Conjure Lightning", "Enervating Charge",
         "Glyph of Restoration", "Invoke Lightning", "Shell Shock"]),
    ally("Snowman", "Snowman", "monk", &[],
        &["Mmmm. Snowcone!", "Avalanche", "Hidden Rock", "Ice Fort", "Snowball"]),
    Ally { weapon: CLAWS, ..ally("Swarm of Bees", "Insect", "ranger", &[],
        &["Antidote Signet", "Lightning Reflexes", "Poison Tip Signet", "Troll Unguent", "Whirling Defense"]) },
    ally("Vell", "Human", "ranger", &[],
        &["Healing Signet", "Dual Shot", "Kindle Arrows"]),
    ally("White Rabbit", "Beast", "assassin", &[("Critical Strikes", 16), ("Deadly Arts", 10), ("Shadow Arts", 15)],
        &["Death's Charge", "Heart of Shadow", "Jagged Strike", "Seeping Wound", "Shadow Fang", "Shadow Refuge",
         "Vampiric Assault", "Wild Strike"]),
    ally("Dream Rider", "Ghost", "mesmer", &[("Inspiration Magic", 15), ("Domination Magic", 14)],
        &["Chaos Storm", "Cry of Frustration", "Empathy", "Energy Surge", "Ether Feast", "Power Drain", "Power Spike",
         "Shatter Enchantment"]),
    Ally { health: 600, ..ally("Legionnaire", "Charr", "warrior", &[("Swordsmanship", 15), ("Strength", 13), ("Tactics", 7)],
        &["Hundred Blades", "Coward!", "Gash", "Lion's Comfort", "Sever Artery", "Sun and Moon Slash",
         "Thrill of Victory", "Tiger Stance"]) },
    ally("Ghost of Bock", "Ghost", "warrior", &[],
        &["Healing Signet", "Galrath Slash", "Sever Artery", "Shield Stance"]),
    ally("Angchu Assassin: Palm Strike", "Tengu", "assassin", &[],
        &["Augury of Death", "Black Spider Strike", "Blades of Steel", "Critical Strike", "Jungle Strike",
         "Leaping Mantis Sting", "Palm Strike", "Twisting Fangs"]),
    ally("Angchu Assassin: Way of the Assassin", "Tengu", "assassin", &[],
        &["Critical Defenses", "Critical Eye", "Critical Strike", "Golden Lotus Strike", "Repeating Strike",
         "Way of Perfection", "Way of the Assassin", "Wild Strike"]),
    ally("Angchu Elementalist: Lightning", "Tengu", "elementalist", &[],
        &["Air Attunement", "Aura of Restoration", "Blinding Flash", "Chain Lightning", "Lightning Orb", "Shock Arrow",
         "Teinai's Wind"]),
    ally("Angchu Elementalist: Sandstorm", "Tengu", "elementalist", &[],
        &["Aura of Restoration", "Earth Attunement", "Ebon Hawk", "Glowstone", "Sandstorm", "Stoning",
         "Mystic Regeneration", "Pious Concentration"]),
    ally("Angchu Mesmer: Fevered Dreams", "Tengu", "mesmer", &[],
        &["Accumulated Pain", "Fevered Dreams", "Fragility", "Shrinking Armor", "Wandering Eye", "Barbed Signet",
         "Blood of the Aggressor", "Oppressive Gaze"]),
    ally("Angchu Mesmer: Panic", "Tengu", "mesmer", &[],
        &["Cry of Frustration", "Mistrust", "Panic", "Power Drain", "Shame", "Unnatural Signet", "Waste Not, Want Not",
         "Wastrel's Worry"]),
    ally("Angchu Monk: Life Sheath", "Tengu", "monk", &[],
        &["Aegis", "Cure Hex", "Guardian", "Life Sheath", "Patient Spirit", "Shielding Hands", "Signet of Rejuvenation",
         "Spirit Bond"]),
    ally("Angchu Monk: Peace and Harmony", "Tengu", "monk", &[],
        &["Heal Party", "Healing Ribbon", "Patient Spirit", "Peace and Harmony", "Signet of Rejuvenation",
         "Watch Yourself!", "Balanced Stance", "Bonetti's Defense"]),
    ally("Angchu Necromancer: Aura of the Lich", "Tengu", "necromancer", &[("Death Magic", 15)],
        &["Aura of the Lich", "Death Nova", "Masochism", "Rising Bile", "Signet of Lost Souls", "Soul Barbs",
         "Taste of Death", "Verata's Gaze"]),
    ally("Angchu Necromancer: Spiteful Spirit", "Tengu", "necromancer", &[],
        &["Deathly Chill", "Deathly Swarm", "Desecrate Enchantments", "Enfeebling Blood", "Insidious Parasite",
         "Price of Failure", "Reckless Haste", "Spiteful Spirit"]),
    ally("Angchu Ranger: Broad Head Arrow", "Tengu", "ranger", &[],
        &["Broad Head Arrow", "Favorable Winds", "Keen Arrow", "Lightning Reflexes", "Read the Wind",
         "Sloth Hunter's Shot", "Troll Unguent", "Zojun's Shot"]),
    ally("Angchu Ranger: Glass Arrows", "Tengu", "ranger", &[],
        &["Body Shot", "Determined Shot", "Distracting Shot", "Dual Shot", "Glass Arrows", "Lightning Reflexes",
         "Troll Unguent", "Shell Shock"]),
    ally("Angchu Ritualist: Defiant Was Xinrae", "Tengu", "ritualist", &[],
        &["Bloodsong", "Defiant Was Xinrae", "Destruction", "Essence Strike", "Ghostmirror Light", "Mend Body and Soul",
         "Rejuvenation", "Spirit Rift"]),
    ally("Angchu Ritualist: Preservation", "Tengu", "ritualist", &[("Restoration Magic", 15)],
        &["Boon of Creation", "Ghostmirror Light", "Life", "Mend Body and Soul", "Preservation", "Protective Was Kaolai",
         "Spirit to Flesh", "Weapon of Warding"]),
    ally("Angchu Warrior: Hundred Blades", "Tengu", "warrior", &[],
        &["I Will Avenge You!", "Barbarous Slice", "Bull's Strike", "Gash", "Hundred Blades", "Lion's Comfort",
         "Signet of Strength", "Sun and Moon Slash"]),
    ally("Angchu Warrior: Primal Rage", "Tengu", "warrior", &[],
        &["Gash", "Lion's Comfort", "Primal Rage", "Sever Artery", "Standing Slash", "Sun and Moon Slash",
         "Lightning Touch"]),
    ally("Shining Blade Warrior", "Human", "warrior", &[("Tactics", 15)],
        &["Healing Signet", "Power Attack", "Shield Stance", "Soldier's Strike"]),
    ally("Shining Blade Ranger", "Human", "ranger", &[("Marksmanship", 15), ("Wilderness Survival", 15)],
        &["Arcing Shot", "Called Shot", "Power Shot", "Troll Unguent"]),
    ally("Shining Blade Elementalist", "Human", "elementalist", &[("Energy Storage", 15), ("Fire Magic", 15)],
        &["Aura of Restoration", "Conjure Flame", "Fireball", "Immolate"]),
    Ally { is_created: true, ..ally("Canthan Captain", "Human", "warrior", &[],
        &["Barbarous Slice", "Endure Pain", "Gash", "Lion's Comfort", "Quivering Blade", "Go for the Eyes!",
         "Never Give Up!", "Never Surrender!"]) },
    Ally { weapon: "axe", is_created: true, ..ally("Canthan Guard: Triple Chop", "Human", "warrior", &[],
        &["I Will Avenge You!", "Bull's Strike", "Cyclone Axe", "Dismember", "Endure Pain", "Lion's Comfort",
         "Triple Chop", "Lightning Touch"]) },
    Ally { is_created: true, ..ally("Canthan Guard: Crippling Slash", "Human", "warrior", &[],
        &["To the Limit!", "Watch Yourself!", "Crippling Slash", "Endure Pain", "Gash", "Lion's Comfort", "Dark Prison",
         "Dancing Daggers"]) },
    Ally { is_created: true, ..ally("Canthan Guard: Barrage", "Human", "ranger", &[],
        &["Barrage", "Distracting Shot", "Dryder's Defenses", "Healing Spring", "Lightning Reflexes", "Poison Tip Signet",
         "Troll Unguent", "Splinter Weapon"]) },
];

impl Ally<'_> {
    /// Without the name of its set of skills.
    fn kind(&self) -> &str {
        self.name.split(':').next().unwrap_or(self.name)
    }

    fn is_fleshy(&self) -> bool {
        !WITHOUT_FLESH.contains(&self.creature)
    }
}

/// https://wiki.guildwars.com/wiki/Ascalonian_War_Horn: 5 levels lower than the player, from 5 to 15.
fn level_of(stone: &str, player: u8) -> u8 {
    match stone {
        "LEGIONNAIRE_SUMMONING_CRYSTAL" => HIGHEST_LEVEL,
        "CRACKED_ASCALONIAN_WAR_HORN" => player.saturating_sub(5).clamp(5, 15),
        _ => player,
    }
}

const ASSASSIN: &str = "Ebon Vanguard Assassin";

/// By skill, https://wiki.guildwars.com/wiki/Ebon_Vanguard_Assassin and the pages of the others. Those that Asura summon have these ranks
/// at level 20, and leave no corpse that can be used.
const OF_SKILLS: [(&str, Ally); 5] = [
    (
        "Ebon Vanguard Assassin Support",
        ally(
            ASSASSIN,
            "Human",
            "assassin",
            &[
                ("Dagger Mastery", 15),
                ("Critical Strikes", 14),
                ("Deadly Arts", 9),
            ],
            &["Iron Palm", "Fox Fangs", "Nine Tail Strike"],
        ),
    ),
    (
        "Summon Ice Imp",
        ally(
            "Ice Imp",
            "Imp",
            "elementalist",
            &[("Water Magic", 15)],
            &["Ice Spikes"],
        ),
    ),
    (
        "Summon Mursaat",
        ally(
            "Mursaat",
            "Mursaat",
            "elementalist",
            &[("Air Magic", 15)],
            &["Enervating Charge"],
        ),
    ),
    (
        "Summon Naga Shaman",
        ally(
            "Naga Shaman",
            "Naga",
            "elementalist",
            &[("Earth Magic", 15)],
            &["Stoning"],
        ),
    ),
    (
        "Summon Ruby Djinn",
        ally(
            "Ruby Djinn",
            "Elemental",
            "elementalist",
            &[("Fire Magic", 15)],
            &["Immolate"],
        ),
    ),
];

/// Whom this skill of a player calls.
pub fn ally_of_skill(name: &str) -> Option<&'static Ally<'static>> {
    let mut all = OF_SKILLS.iter();
    all.find(|(skill, _)| *skill == name).map(|(_, ally)| ally)
}

/// The skill also calls the ally of its level at these ranks.
pub fn calls(
    mut made: SimSkill,
    skill: &Skill,
    allies: &BTreeMap<u32, Arc<Summoned>>,
    rank: Ranks,
) -> SimSkill {
    if allies.is_empty() {
        return made;
    }
    let rank = skill.attribute.as_deref().map_or(0, rank);
    let of = |amount: &Option<Amount>| skill.at_rank(amount.as_ref()?, rank);
    for effect in skill.does.iter().filter(|it| it.what == "summon") {
        let level = of(&effect.level).map(|it| it as u32);
        let lasts = of(&effect.lasts).map(|it| Duration::from_secs(it as u64));
        let (Some(ally), Some(lasts)) = (level.and_then(|it| allies.get(&it)), lasts) else {
            continue;
        };
        let called = CalledAlly::new(ally.clone(), lasts);
        made = made.also(match skill.name.as_str() {
            // The database has first how long it stays against Charr, and then for how long against all others
            "Ebon Vanguard Assassin Support" => {
                let against = match effect.only_if {
                    None => Against::Creature("Charr"),
                    Some(_) => Against::NoCreature("Charr"),
                };
                Deed::new(Does::CallAlly(called), To::Target).against([against])
            }
            _ => Deed::new(Does::CallAlly(called.only_one()), To::Own),
        });
    }
    made
}

impl Loader<'_> {
    /// Whom the skill calls, at each level that they can have.
    pub fn allies_of(&mut self, skill: &Skill) -> Answer<BTreeMap<u32, Arc<Summoned>>> {
        let mut allies = BTreeMap::new();
        let Some(ally) = ally_of_skill(&skill.name) else {
            return Ok(allies);
        };
        let effects = skill.does.iter().filter(|it| it.what == "summon");
        let levels = effects.filter_map(|it| it.level.as_ref());
        let levels = levels.flat_map(|level| (0..=HIGHEST_RANK).map(move |rank| (level, rank)));
        let levels = levels.filter_map(|(level, rank)| skill.at_rank(level, rank));
        for level in levels.map(|it| it as u8).collect::<BTreeSet<_>>() {
            let mut called = self.ally(ally, level)?;
            if ally.name != ASSASSIN {
                called = called.without_corpse();
            }
            allies.insert(level.into(), Arc::new(called));
        }
        Ok(allies)
    }

    /// So many summoning stones, by the name of the item in the lists of this program.
    pub fn stones(&mut self, stone: &str, count: u32, player: u8) -> Answer<Stuff> {
        let _open = world::keep_open(self.home)?;
        let wanted = stone.replace(' ', "_").to_uppercase();
        let known = STONES.iter().find(|(name, ..)| *name == wanted);
        let model: Option<ModelId> = ITEMS.id(&wanted);
        let ((name, minutes, who), model) = known.zip(model).ok_or_else(|| {
            let names: Vec<_> = STONES.iter().map(|(name, ..)| *name).collect();
            format!(
                "{stone} is no summoning stone. There are {}",
                names.join(", ")
            )
        })?;
        let sickness = SKILLS
            .id("SUMMONING_SICKNESS")
            .ok_or("Summoning Sickness has no number")?;
        // https://wiki.guildwars.com/wiki/Summoning_Sickness
        let sickness = (sickness, Duration::from_secs(10 * 60));
        let level = level_of(name, player);
        let mut summons = Summons::new(Duration::from_secs(minutes * 60), sickness);
        for who in *who {
            let mut all = |is_it: &dyn Fn(&Ally) -> bool| -> Answer<Vec<Summoned>> {
                let those = ALLIES.iter().filter(|it| is_it(it));
                those.map(|it| self.ally(it, level)).collect()
            };
            summons = match who {
                One(name) => summons.one_of(all(&|it| it.kind() == *name)?),
                Any(names) => summons.one_of(all(&|it| names.contains(&it.kind()))?),
                Each(count, start) => {
                    summons.each_one_of(*count, all(&|it| it.name.starts_with(start))?)
                }
                Same(count, start) => {
                    summons.same_of(*count, all(&|it| it.name.starts_with(start))?)
                }
            };
        }
        let stuff = Stuff::new(model).stack(count);
        Ok(match *name {
            "IGNEOUS_SUMMONING_STONE" => stuff.summons(summons.only_below(HIGHEST_LEVEL)).lasting(),
            "LEGIONNAIRE_SUMMONING_CRYSTAL" => stuff.summons(summons).lasting(),
            _ => stuff.summons(summons),
        })
    }

    /// Those of a map who can fight: https://wiki.guildwars.com/wiki/Ally, and those who heal the party. Peasants, merchants and other
    /// people who only heal themselves are left out, except where foes attacked them in a recording. None of them fought. With their names.
    pub(super) fn allies(&mut self, map: MapId) -> Answer<Vec<(String, MapAlly)>> {
        let mut all = Vec::new();
        for known in world::allies(self.home, map.0, self.is_hard)? {
            if let Some(ally) = self.known_ally(&known, false)? {
                all.push((known.name, ally));
            }
        }
        Ok(all)
    }

    /// `None` if it only stands there. A henchman attacks even if all its skills are for healing.
    pub(super) fn known_ally(
        &mut self,
        known: &world::Ally,
        is_henchman: bool,
    ) -> Answer<Option<MapAlly>> {
        let mut skills = Vec::new();
        for name in &known.skills {
            match self.of_ally(name) {
                Ok(_) => skills.push(name.as_str()),
                Err(why) => {
                    self.missing.entry(name.clone()).or_default().insert(why);
                }
            }
        }
        let ranks: Vec<_> = known.ranks.iter().map(|(a, b)| (a.as_str(), *b)).collect();
        let ally = Ally {
            ranks: &ranks,
            skills: &skills,
            has_exact_ranks: true,
            ..ally(
                &known.name,
                "",
                known.profession.as_deref().unwrap_or(""),
                &[],
                &[],
            )
        };
        let is = self.ally(&ally, known.level)?.model(ModelId(known.model));
        let fights = is_henchman
            || known.profession.as_deref() == Some("warrior")
            || is.has_skill_for_foes()
            || is.has_pet();
        let follows = FOLLOW_HURT.iter().find(|(name, _)| *name == known.name);
        if !fights && !known.is_prey && follows.is_none() {
            return Ok(None);
        }
        // One with a patrol was at the first point of it when it was first seen walking
        let (x, y) = known.way.first().copied().unwrap_or((known.x, known.y));
        let at = Position::new(x as f32, y as f32);
        let mut on_map = MapAlly::new(is, at).plane(known.plane);
        if let Some(speed) = known.patrol_speed.filter(|_| !known.goes_along) {
            on_map = on_map.patrols(speed as f32, patrol(&known.way, at));
        }
        if !fights {
            on_map = on_map.does_not_fight();
        }
        if let Some((_, speed)) = follows {
            on_map = on_map.follows_hurt(*speed);
        }
        if known.goes_along {
            on_map = on_map.goes_along();
        }
        if known.must_live {
            on_map = on_map.must_live();
        }
        Ok(Some(on_map))
    }

    fn ally(&mut self, ally: &Ally, level: u8) -> Answer<Summoned> {
        let profession: Option<Profession> = profession_of(ally.profession);
        let ranks: BTreeMap<&str, u32> = ally.ranks.iter().copied().collect();
        let primary = profession.map(bonuses::primary_of);
        // Those of others are 0, which the wiki does not say
        let rank = |name: &str| {
            let full = match name {
                effects::HALF_THE_LEVEL => return u32::from(level) / 2,
                name if ally.has_exact_ranks && ranks.contains_key(name) => {
                    return ranks.get(name).copied().unwrap_or_default();
                }
                name if primary != Some(name) && bonuses::is_primary(name) => 0,
                _ => ranks.get(name).copied().unwrap_or(USUAL_RANK),
            };
            full * u32::from(level) / u32::from(HIGHEST_LEVEL)
        };
        let weapon = match ally.weapon {
            "" | CLAWS => weapons::of_foe(&[], None, profession, &[], (level, 0), &self.weapons),
            name => weapons::by_name(name, &self.weapons),
        };
        let weapon = weapon.ok_or_else(|| format!("{} has no weapon", ally.name))?;
        let reach = match ally.weapon {
            CLAWS => range::exact::TOUCH,
            _ => weapon.reach,
        };
        let energy = energy_of(profession);
        let stored = self.basics.energy_of_energy_storage * rank(bonuses::ENERGY_STORAGE);
        let mut fighter = Fighter::new(level.into())
            .energy(energy.0 + stored)
            .energy_pips(energy.1)
            .name(ally.kind());
        if !ally.creature.is_empty() {
            fighter = fighter.creature(ally.creature);
        }
        for attribute in words::ATTRIBUTES {
            fighter = fighter.rank(attribute, rank(attribute));
        }
        fighter = weapon.of_fighter(fighter, rank);
        fighter = bonuses::of_fighter(fighter, rank);
        fighter = armor_of_foe(
            fighter,
            (level, false),
            profession,
            None,
            SeenArmor::default(),
            0,
        );
        if ally.is_holy {
            fighter = fighter.weapon_damage_kind(DamageKind::Holy);
        }
        if ally.is_never_poisoned {
            let immune = Gives::Immune(Immune::Condition(Condition::Poison));
            let stay = Stay::new(super::single_skills::FOR_GOOD).gives(immune);
            fighter = fighter.always(SkillId(0), stay);
        }
        let mut bar = Vec::new();
        let mut known = Vec::new();
        for name in ally.skills {
            let (id, skill) = self.of_ally(name)?;
            if *name == "Turtle Shell" {
                fighter = fighter.shell(level.into());
            } else {
                bar.push(id);
            }
            known.push(skill.clone());
            self.skills.insert(id, Arc::new(skill));
        }
        let names: BTreeSet<_> = ally.skills.iter().map(|it| it.to_lowercase()).collect();
        fighter = self.always(fighter, &known, &names, rank)?;
        if self.has_pet(&bar) {
            let beast_mastery = rank(pets::BEAST_MASTERY);
            let pet = pets::pet(&self.pets, None, level.into(), beast_mastery)?;
            fighter = fighter.pet(pet);
        }
        // 20 points for each level: https://wiki.guildwars.com/wiki/Health
        let health = ally.health - 20 * u32::from(HIGHEST_LEVEL - level.min(HIGHEST_LEVEL));
        let mut summoned = Summoned::new(fighter, health, reach);
        if let Some(profession) = profession {
            summoned = summoned.profession(profession);
        }
        if !ally.is_fleshy() {
            summoned = summoned.not_fleshy();
        }
        if ally.is_created {
            summoned = summoned.counts_as_created();
        }
        for id in bar {
            let is_always = |it: &Arc<Skill>| last_effects::ALWAYS.contains(&it.name.as_str());
            if self.skills.get(&id).is_some_and(is_always) {
                continue;
            }
            if let Some(skill) = self.skill(id, reach, &Arc::default(), &rank) {
                summoned = summoned.skill(skill);
            }
        }
        Ok(summoned)
    }

    fn of_ally(&self, name: &str) -> Answer<(u32, Skill)> {
        let known = world::skills_by_name(self.home, name)?;
        for (own, id) in [SIEGE_TURTLE_ATTACK, AVALANCHE] {
            if own == name {
                let of_summon = known.iter().position(|it| it.source.ends_with("(summon)"));
                let skill = known.into_iter().nth(of_summon.unwrap_or(0));
                return Ok((
                    id,
                    skill.ok_or_else(|| format!("the database does not have {name}"))?,
                ));
            }
        }
        let mut known = known.into_iter().filter_map(|it| Some((id_of(&it)?, it)));
        known
            .next()
            .ok_or_else(|| format!("the database does not know what {name} does"))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::path::Path;

    use super::*;

    /// https://wiki.guildwars.com/wiki/Ebon_Vanguard_Assassin_Support: 24 to 30 seconds against Charr and 12 to 15 against others, at
    /// the levels 14 to 20
    #[test]
    fn the_assassin_stays_twice_as_long_against_charr() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        loader.learn(&[2235]).unwrap();
        for (rank, level, times) in [(0, 14, [24, 12]), (10, 20, [30, 15])] {
            let skill = loader.skill(2235, 1_000.0, &Arc::default(), &|_| rank);
            let shown = format!("{:?}", skill.unwrap());
            for time in times {
                assert!(shown.contains(&format!("lasts: {time}s")), "{shown}");
            }
            assert!(shown.contains(&format!("level: {level}")), "{shown}");
        }
        assert!(loader.missing.is_empty(), "{:?}", loader.missing);
    }

    #[test]
    fn all_skills_of_the_allies_of_recorded_maps_can_be_simulated() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        // Zen Daijun, Panjiang Peninsula, Haiju Lagoon and Sunqua Vale
        for map in [213, 235, 237, 238] {
            let known = world::allies(&home, map, true).unwrap();
            let allies = loader.allies(MapId(map)).unwrap();
            // Peasants have only Healing Signet, and do not fight
            let peasants = known.iter().filter(|it| it.name == "Canthan Peasant");
            assert!(!allies.is_empty());
            assert!(allies.len() <= known.len() - peasants.count());
        }
        // In Wajjun Bazaar foes killed them
        let known = world::allies(&home, 239, true).unwrap();
        let peasants = known.iter().filter(|it| it.name == "Canthan Peasant");
        let peasants = peasants.count();
        assert!(peasants > 50 && loader.allies(MapId(239)).unwrap().len() >= peasants);
        assert!(loader.missing.is_empty(), "{:?}", loader.missing);
    }

    /// https://wiki.guildwars.com/wiki/Drazach_Thicket has three shrines with one, and https://wiki.guildwars.com/wiki/Maishang_Hills others.
    #[test]
    fn the_priests_of_shrines_are_there_and_go_to_hurt_allies() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        let mut follow = |map, speed: &str| {
            let allies = loader.allies(MapId(map)).unwrap();
            let shown = allies.iter().map(|it| format!("{it:?}"));
            shown
                .filter(|it| it.contains(&format!("follows_hurt: Some({speed})")))
                .count()
        };
        assert_eq!(follow(195, "200.0"), 3);
        assert_eq!((follow(199, "200.0"), follow(199, "288.0")), (2, 1));
        assert!(loader.missing.is_empty(), "{:?}", loader.missing);
    }

    /// All of them, so that no skill or ally is spelled wrong.
    #[test]
    fn every_summoning_stone_of_the_bots_calls_somebody() {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut loader = Loader::new(&home).unwrap();
        for model in gw_data::item_kinds::SUMMONING_STONES.models() {
            let stone = ITEMS.names(model).next().unwrap();
            // It makes a snowman and no ally: https://wiki.guildwars.com/wiki/Snowman_Summoner
            if stone != "SNOWMAN_SUMMONER" {
                loader.stones(stone, 1, 20).unwrap();
            }
        }
        assert_eq!(loader.missing, BTreeMap::new());
        let named = STONES.iter().flat_map(|(_, _, who)| *who);
        for who in named {
            let names = match who {
                One(name) | Each(_, name) | Same(_, name) => std::slice::from_ref(name),
                Any(names) => names,
            };
            for name in names {
                assert!(ALLIES.iter().any(|it| it.name.starts_with(name)), "{name}");
            }
        }
    }

    #[test]
    fn the_guards_of_a_war_horn_are_5_levels_lower_but_never_above_15() {
        let levels = [3, 12, 20].map(|player| level_of("CRACKED_ASCALONIAN_WAR_HORN", player));
        assert_eq!(levels, [5, 7, 15]);
        assert_eq!(level_of("AMBER_SUMMON", 12), 12);
        assert_eq!(level_of("LEGIONNAIRE_SUMMONING_CRYSTAL", 12), 20);
    }
}

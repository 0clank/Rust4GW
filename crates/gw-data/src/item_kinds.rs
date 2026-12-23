//! Kinds of items that the original treats alike, by the names of [`ITEMS`].
//!
//! Some items share an ID, so a model can be of several kinds: a caller asks for them in the order of the original.
// GWA2_ID_Items.au3: the arrays named above each list

pub mod worth;

use gw_core::ModelId;

use crate::ITEMS;

/// Items that belong together.
pub struct Kind(&'static [&'static str]);

impl Kind {
    pub fn holds(&self, model: ModelId) -> bool {
        ITEMS.names(model).any(|name| self.0.contains(&name))
    }

    /// In the order of the original.
    pub fn models(&self) -> impl Iterator<Item = ModelId> {
        self.0.iter().filter_map(|name| ITEMS.id(name))
    }
}

/// Items that belong together, each with the name that the settings of the original have for it.
pub struct NamedKind(&'static [(&'static str, &'static str)]);

impl NamedKind {
    /// `None` if it is of another kind.
    pub fn name(&self, model: ModelId) -> Option<&'static str> {
        // With several entries for one ID, the original keeps the last one
        let mut entries = self.0.iter().rev();
        entries
            .find(|(name, _)| ITEMS.id(name) == Some(model))
            .map(|(_, shown)| *shown)
    }

    pub fn holds(&self, model: ModelId) -> bool {
        self.name(model).is_some()
    }
}

// KEYS_ARRAY
pub static KEYS: Kind = Kind(&[
    "ASCALONIAN_KEY",
    "STEEL_KEY",
    "KRYTAN_KEY",
    "MAGUUMA_KEY",
    "ELONIAN_KEY",
    "SHIVERPEAK_KEY",
    "DARKSTONE_KEY",
    "MINERS_KEY",
    "SHING_JEA_KEY",
    "CANTHAN_KEY",
    "KURZICK_KEY",
    "STONEROOT_KEY",
    "LUXON_KEY",
    "DEEP_JADE_KEY",
    "FORBIDDEN_KEY",
    "ISTANI_KEY",
    "KOURNAN_KEY",
    "VABBIAN_KEY",
    "ANCIENT_ELONIAN_KEY",
    "MARGONITE_KEY",
    "DEMONIC_KEY",
    "PHANTOM_KEY",
    "OBSIDIAN_KEY",
    "BOGROOTS_BOSS_KEY",
    "ZAISHEN_KEY",
]);

// BLUE_SCROLLS_ARRAY
pub static BLUE_SCROLLS: Kind = Kind(&[
    "ADVENTURERS_INSIGHT_SCROLL",
    "RAMPAGERS_INSIGHT_SCROLL",
    "HUNTERS_INSIGHT_SCROLL",
]);

// ALCOHOLS_ARRAY
pub static ALCOHOLS: Kind = Kind(&[
    "HUNTERS_ALE",
    "FLASK_OF_FIREWATER",
    "DWARVEN_ALE",
    "WITCHS_BREW",
    "SPIKED_EGGNOG",
    "VIAL_OF_ABSINTHE",
    "EGGNOG",
    "BOTTLE_OF_RICE_WINE",
    "ZEHTUKAS_JUG",
    "BOTTLE_OF_JUNIBERRY_GIN",
    "BOTTLE_OF_VABBIAN_WINE",
    "SHAMROCK_ALE",
    "AGED_DWARVEN_ALE",
    "HARD_APPLE_CIDER",
    "BOTTLE_OF_GROG",
    "AGED_HUNTERS_ALE",
    "KEG_OF_AGED_HUNTERS_ALE",
    "KRYTAN_BRANDY",
    "BATTLE_ISLE_ICED_TEA",
]);

// PARTY_TONICS_ARRAY
pub static PARTY_TONICS: Kind = Kind(&[
    "SINISTER_AUTOMATONIC_TONIC",
    "TRANSMOGRIFIER_TONIC",
    "YULETIDE_TONIC",
    "BEETLE_JUICE_TONIC",
    "ABYSSAL_TONIC",
    "CEREBRAL_TONIC",
    "MACABRE_TONIC",
    "TRAPDOOR_TONIC",
    "SEARING_TONIC",
    "AUTOMATONIC_TONIC",
    "SKELETONIC_TONIC",
    "BOREAL_TONIC",
    "GELATINOUS_TONIC",
    "PHANTASMAL_TONIC",
    "ABOMINABLE_TONIC",
    "FROSTY_TONIC",
    "MISCHIEVIOUS_TONIC",
    "MYSTERIOUS_TONIC",
    "COTTONTAIL_TONIC",
    "ZAISHEN_TONIC",
    "UNSEEN_TONIC",
    "SPOOKY_TONIC",
    "MINUTELY_MAD_KING_TONIC",
]);

/// Toys for parties.
// ALL_FESTIVE_ARRAY
pub static FESTIVE: Kind = Kind(&[
    "GHOST_IN_THE_BOX",
    "SQUASH_SERUM",
    "SNOWMAN_SUMMONER",
    "BOTTLE_ROCKET",
    "CHAMPAGNE_POPPER",
    "SPARKLER",
    "PARTY_BEACON",
    "CRATE_OF_FIREWORKS",
    "DISCO_BALL",
]);

// TOWN_SWEETS_ARRAY
pub static TOWN_SWEETS: Kind = Kind(&[
    "CREME_BRULEE",
    "RED_BEAN_CAKE",
    "MANDRAGOR_ROOT_CAKE",
    "FRUITCAKE",
    "SUGARY_BLUE_DRINK",
    "CHOCOLATE_BUNNY",
    "MINITREATS_OF_PURITY",
    "JAR_OF_HONEY",
    "KRYTAN_LOKUM",
    "DELICIOUS_CAKE",
]);

/// Food that makes stronger.
// SWEET_PCONS_ARRAY
pub static SWEETS: Kind = Kind(&[
    "DRAKE_KABOB",
    "BOWL_OF_SKALEFIN_SOUP",
    "PAHNAI_SALAD",
    "BIRTHDAY_CUPCAKE",
    "GOLDEN_EGG",
    "CANDY_APPLE",
    "CANDY_CORN",
    "SLICE_OF_PUMPKIN_PIE",
    "LUNAR_FORTUNE_HORSE",
    "BLUE_ROCK_CANDY",
    "GREEN_ROCK_CANDY",
    "RED_ROCK_CANDY",
    "WAR_SUPPLIES",
]);

/// For the whole party, in the order in which they are used.
// TEAM_DP_REMOVAL
pub static TEAM_MORALE: Kind = Kind(&[
    "FOUR_LEAF_CLOVER",
    "OATH_OF_PURITY",
    "ELIXIR_OF_VALOR",
    "RAINBOW_CC",
    "HONEYCOMB",
]);

/// For the player alone, in the order in which they are used.
// SOLO_DP_REMOVAL
pub static OWN_MORALE: Kind = Kind(&[
    "PEPPERMINT_CC",
    "REFINED_JELLY",
    "WINTERGREEN_CC",
    "SHINING_BLADE_RATION",
    "PUMPKIN_COOKIE",
]);

// CONSETS_ARRAY
pub static CONSETS: Kind = Kind(&[
    "ESSENCE_OF_CELERITY",
    "ARMOR_OF_SALVATION",
    "GRAIL_OF_MIGHT",
]);

/// In the order in which they are used.
// SUMMONING_STONES_ARRAY
pub static SUMMONING_STONES: Kind = Kind(&[
    "CRACKED_ASCALONIAN_WAR_HORN",
    "IGNEOUS_SUMMONING_STONE",
    "LEGIONNAIRE_SUMMONING_CRYSTAL",
    "GHASTLY_SUMMON",
    "MYSTICAL_SUMMON",
    "TENGU_SUMMON",
    "IMPERIAL_GUARD_SUMMON",
    "AUTOMATON_SUMMON",
    "CHITINOUS_SUMMON",
    "AMBER_SUMMON",
    "ARTIC_SUMMON",
    "DEMONIC_SUMMON",
    "GELATINOUS_SUMMON",
    "FOSSILIZED__SUMMON",
    "JADEITE_SUMMON",
    "MISCHIEVOUS_SUMMON",
    "FROSTY_SUMMON",
    "SNOWMAN_SUMMONER",
    "ZAISHEN_SUMMON",
    "CELESTIAL_SUMMON",
    "SHINING_BLADE_SUMMON",
    "MYSTERIOUS_SUMMON",
    "MERCHANT_SUMMON",
]);

// MAP_PIECES_ARRAY
pub static MAP_PIECES: Kind = Kind(&[
    "MAP_PIECE_TL",
    "MAP_PIECE_TR",
    "MAP_PIECE_BL",
    "MAP_PIECE_BR",
]);

// REWARD_TROPHIES_ARRAY
pub static REWARD_TROPHIES: Kind = Kind(&[
    "COPPER_ZAISHEN_COIN",
    "GOLD_ZAISHEN_COIN",
    "SILVER_ZAISHEN_COIN",
    "MONASTERY_CREDIT",
    "IMPERIAL_COMMENDATION",
    "LUXON_TOTEM",
    "EQUIPMENT_REQUISITION",
    "BATTLE_COMMENDATION",
    "KOURNAN_COIN",
    "TRADE_CONTRACT",
    "ANCIENT_ARTIFACT",
    "INSCRIBED_SECRET",
    "BUROL_IRONFISTS_COMMENDATION",
    "BISON_CHAMPIONSHIP_TOKEN",
    "MONUMENTAL_TAPESTRY",
    "ROYAL_GIFT",
    "WAR_SUPPLIES",
    "CONFESSORS_ORDERS",
    "PAPER_WRAPPED_PARCEL",
    "SACK_OF_RANDOM_JUNK",
    "MINISTERIAL_COMMENDATION",
    "IMPERIAL_GUARD_REQUISITION_ORDER",
    "IMPERIAL_GUARD_LOCKBOX",
    "GLOB_OF_FROZEN_ECTOPLASM",
    "RED_GIFT_BAG",
    "FESTIVAL_PRIZE",
    "ARMBRACE_OF_TRUTH",
    "MARGONITE_GEMSTONE",
    "STYGIAN_GEMSTONE",
    "TITAN_GEMSTONE",
    "TORMENT_GEMSTONE",
    "COFFER_OF_WHISPERS",
    "GIFT_OF_THE_TRAVELLER",
    "GIFT_OF_THE_HUNTSMAN",
    "CHAMPIONS_ZAISHEN_STRONGBOX",
    "HEROS_ZAISHEN_STRONGBOX",
    "GLADIATORS_ZAISHEN_STRONGBOX",
    "STRATEGISTS_ZAISHEN_STRONGBOX",
    "ZHOS_JOURNAL",
]);

// TROPHIES_ARRAY
pub static TROPHIES: Kind = Kind(&[
    "SPIDER_WEB_PRESEARING",
    "MAGUUMA_SPIDER_WEB",
    "CHARR_HIDE",
    "SPIDER_LEG",
    "CHARR_CARVING",
    "ICY_LODESTONE",
    "DULL_CARAPACE",
    "GARGOYLE_SKULL",
    "WORN_BELT",
    "UNNATURAL_SEED",
    "SKELETAL_LIMB",
    "ENCHANTED_LODESTONE",
    "GRAWL_NECKLACE",
    "BAKED_HUSK",
    "SPIKED_CREST",
    "HARDENED_HUMP",
    "MERGOYLE_SKULL",
    "GLOWING_HEART",
    "FOREST_MINOTAUR_HORN",
    "SHADOWY_REMNANT",
    "ABNORMAL_SEED",
    "BOG_SKALE_FIN",
    "FEATHERED_CAROMI_SCALP",
    "SHRIVELED_EYE",
    "DUNE_BURROWER_JAW",
    "LOSARU_MANE",
    "BLEACHED_CARAPACE",
    "TOPAZ_CREST",
    "ENCRUSTED_LODESTONE",
    "MASSIVE_JAWBONE",
    "IRIDESCENT_GRIFFON_WING",
    "DESSICATED_HYDRA_CLAW",
    "MINOTAUR_HORN",
    "JADE_MANDIBLE",
    "FORGOTTEN_SEAL",
    "WHITE_MANTLE_EMBLEM",
    "WHITE_MANTLE_BADGE",
    "MURSAAT_TOKEN",
    "EBON_SPIDER_LEG",
    "ANCIENT_EYE",
    "BEHEMOTH_JAW",
    "MAGUUMA_MANE",
    "THORNY_CARAPACE",
    "TANGLED_SEED",
    "MOSSY_MANDIBLE",
    "JUNGLE_SKALE_FIN",
    "JUNGLE_TROLL_TUSK",
    "OBSIDIAN_BURROWER_JAW",
    "DEMONIC_FANG",
    "PHANTOM_RESIDUE",
    "GRUESOME_STERNUM",
    "DEMONIC_REMAINS",
    "STORMY_EYE",
    "SCAR_BEHEMOTH_JAW",
    "FETID_CARAPACE",
    "SINGED_GARGOYLE_SKULL",
    "GHOSTLY_REMAINS",
    "GRUESOME_RIBCAGE",
    "RAWHIDE_BELT",
    "LEATHERY_CLAW",
    "SCORCHED_SEED",
    "SCORCHED_LODESTONE",
    "ORNATE_GRAWL_NECKLACE",
    "SHIVERPEAK_MANE",
    "FROSTFIRE_FANG",
    "ICY_HUMP",
    "HUGE_JAWBONE",
    "FROSTED_GRIFFON_WING",
    "FRIGID_HEART",
    "CURVED_MINTAUR_HORN",
    "AZURE_REMAINS",
    "ALPINE_SEED",
    "FEATHERED_AVICARA_SCALP",
    "INTRICATE_GRAWL_NECKLACE",
    "MOUNTAIN_TROLL_TUSK",
    "STONE_SUMMIT_BADGE",
    "MOLTEN_CLAW",
    "DECAYED_ORR_EMBLEM",
    "IGNEOUS_SPIDER_LEG",
    "MOLTEN_EYE",
    "FIERY_CREST",
    "IGNEOUS_HUMP",
    "UNCTUOUS_REMAINS",
    "MAHGO_CLAW",
    "MOLTEN_HEART",
    "CORROSIVE_SPIDER_LEG",
    "UMBRAL_EYE",
    "SHADOWY_CREST",
    "DARK_REMAINS",
    "GLOOM_SEED",
    "UMBRAL_SKELETAL_LIMB",
    "SHADOWY_HUSK",
    "ENSLAVEMENT_STONE",
    "KURZICK_BAUBLE",
    "PLAGUE_IDOL",
    "COPPER_CRIMSON_SKULL_COIN",
    "GOLD_CRIMSON_SKULL_COIN",
    "JADE_BRACELET",
    "LUXON_PENDANT",
    "BONE_CHARM",
    "TRUFFLE",
    "SKULL_JUJU",
    "MANTIS_PINCER",
    "STONE_HORN",
    "KEEN_ONI_CLAW",
    "DREDGE_INCISOR",
    "DRAGON_ROOT",
    "STONE_CARVING",
    "WARDEN_HORN",
    "PULSATING_GROWTH",
    "FORGOTTEN_TRINKET_BOX",
    "AUGMENTED_FLESH",
    "PUTRID_CYST",
    "MANTID_PINCER",
    "ONI_CLAW",
    "ONI_TALON",
    "NAGA_HIDE",
    "NAGA_PELT",
    "FEATHERED_CREST",
    "FEATHERED_SCALP",
    "KAPPA_HATCHLING_SHELL",
    "STOLEN_SUPPLIES",
    "BLACK_PEARL",
    "ROT_WALLOW_TUSK",
    "KRAKEN_EYE",
    "AZURE_CREST",
    "KIRIN_HORN",
    "KEEN_ONI_TALON",
    "NAGA_SKIN",
    "GUARDIAN_MOSS",
    "ARCHAIC_KAPPA_SHELL",
    "STOLEN_PROVISIONS",
    "SOUL_STONE",
    "VERMIN_HIDE",
    "VENERABLE_MANTID_PINCER",
    "CELESTIAL_ESSENCE",
    "ANCIENT_KAPPA_SHELL",
    "MOON_SHELL",
    "DECAYING_MASS",
    "PUNGENT_MASS",
    "STOLEN_GOODS",
    "STOLEN_SHIPMENT",
    "COPPER_SHILLING",
    "GOLD_DOUBLOON",
    "SILVER_BULLION_COIN",
    "DEMONIC_RELIC",
    "MARGONITE_MASK",
    "KOURNAN_PENDANT",
    "MUMMY_WRAPPING",
    "SANDBLASTED_LODESTONE",
    "INSCRIBED_SHARD",
    "DUSTY_INSECT_CARAPACE",
    "GIANT_TUSK",
    "RINKHAL_TALON",
    "FLEDGLING_SKREE_WING",
    "INSECT_APPENDAGE",
    "JUVENILE_TERMITE_LEG",
    "SENTIENT_ROOT",
    "SENTIENT_SEED",
    "SKALE_TOOTH",
    "SKALE_CLAW",
    "SKELETON_BONE",
    "COBALT_TALON",
    "SKREE_WING",
    "INSECT_CARAPACE",
    "SENTIENT_LODESTONE",
    "IMMOLATED_DJINN_ESSENCE",
    "ROARING_ETHER_CLAW",
    "SPIDER_WEB",
    "ANCIENT_LODESTONE",
    "LUMINOUS_STONE",
    "ROARING_ETHER_HEART",
    "PILLAGED_GOODS",
    "MALODOROUS_MASS",
    "MANDRAGOR_HUSK",
    "MANDRAGOR_CARAPACE",
    "MANDRAGOR_SWAMPROOT",
    "BEHEMOTH_HIDE",
    "GEODE",
    "HUNTING_MINOTAUR_HORN",
    "MANDRAGOR_ROOT",
    "ETHEREAL_GARMENT",
    "RED_IRIS_FLOWER",
    "IBOGA_PETAL",
    "SKALE_FIN",
    "CHUNK_OF_DRAKE_FLESH",
    "DIAMOND_DJINN_ESSENCE",
    "RUBY_DJINN_ESSENCE",
    "SAPPHIRE_DJINN_ESSENCE",
    "WATER_DJINN_ESSENCE",
    "DARK_CLAW",
    "BRANCH_OF_JUNI_BERRIES",
    "SENTIENT_SPORE",
    "HEKET_TONGUE",
    "DIESSA_CHALICE",
    "GOLDEN_RIN_RELIC",
    "DESTROYER_CORE",
    "INCUBUS_WING",
    "SAURIAN_BONE",
    "AMPHIBIAN_TONGUE",
    "WEAVER_LEG",
    "PATCH_OF_SIMIAN_FUR",
    "QUETZAL_CREST",
    "SKELK_CLAW",
    "SENTIENT_VINE",
    "FRIGID_MANDRAGOR_HUSK",
    "MODNIIR_MANE",
    "STONE_SUMMIT_EMBLEM",
    "JOTUN_PELT",
    "BERSERKER_HORN",
    "GLACIAL_STONE",
    "FROZEN_WURM_HUSK",
    "MOUNTAIN_ROOT",
    "PILE_OF_ELEMENTAL_DUST",
    "FIBROUS_MANDRAGOR_ROOT",
    "SUPERB_CHARR_CARVING",
    "STONE_GRAWL_NECKLACE",
    "MANTID_UNGULA",
    "SKALE_FANG",
    "STONE_CLAW",
    "SKELK_FANG",
    "FUNGAL_ROOT",
    "FLESH_REAVER_MORSEL",
    "GOLEM_RUNESTONE",
    "BEETLE_EGG",
    "BLOB_OF_OOZE",
    "CHROMATIC_SCALE",
    "DRYDER_WEB",
    "VAETTIR_ESSENCE",
    "KRAIT_SKIN",
    "UNDEAD_BONE",
]);

/// Weapons and shields that are worth having for their looks.
// RARE_WEAPONS_TO_PICK
pub static RARE_WEAPONS: Kind = Kind(&[
    "CRYSTALLINE_SWORD",
    "ONI_BLADE",
    "CHAOS_AXE",
    "PAPER_FAN",
    "PAPER_FAN_2",
    "PAPER_FAN_3",
    "PAPER_FAN_4",
    "PAPER_FAN_5",
    "PAPER_LANTERN",
    "JUG",
    "JUG_2",
    "JUG_3",
    "PLAGUEBORN_FOCUS",
    "PLAGUEBORN_FOCUS_2",
    "PRONGED_FAN",
    "STRAW_EFFIGY",
    "BO_STAFF",
    "ETERNAL_SHIELD_STRENGTH",
    "ETERNAL_SHIELD_TACTICS",
    "ETERNAL_SHIELD_MOTIVATION",
    "ETERNAL_SHIELD_COMMAND",
    "EMBLAZONED_DEFENDER_STRENGTH",
    "EMBLAZONED_DEFENDER_TACTICS",
    "EXALTED_AEGIS_TACTICS",
    "EXALTED_AEGIS",
    "AMBER_AEGIS_STRENGTH",
    "AMBER_AEGIS_TACTICS",
    "BLADED_SHIELD",
    "BLADED_SHIELD_2",
    "ECHOVALD_SHIELD_STRENGTH",
    "ECHOVALD_SHIELD_TACTICS",
    "GOTHIC_DEFENDER",
    "GOTHIC_DEFENDER_2",
    "GUARDIAN_OF_THE_HUNT",
    "GUARDIAN_OF_THE_HUNT_2",
    "KAPPA_SHIELD",
    "KAPPA_SHIELD_2",
    "ORNATE_SHIELD",
    "PLAGUEBORN_SHIELD_STRENGTH",
    "PLAGUEBORN_SHIELD_TACTICS",
    "OUTCAST_SHIELD",
    "OUTCAST_SHIELD_2",
    "SEA_PURSE_SHIELD",
    "MAGMA_SHIELD",
    "STONE_SUMMIT_SHIELD",
    "SUMMIT_WARLORD_SHIELD",
    "ZODIAC_SHIELD",
]);

// GOLD_SCROLLS_ARRAY, GOLD_SCROLLS_NAMES_ARRAY
pub static GOLD_SCROLLS: NamedKind = NamedKind(&[
    ("URGOZ_SCROLL", "Passage Scroll to Urgozs Warren"),
    ("UW_SCROLL", "Passage Scroll to the Underworld"),
    ("HEROS_INSIGHT_SCROLL", "Scroll of Heros Insight"),
    ("BERSERKERS_INSIGHT_SCROLL", "Scroll of Berserkers Insight"),
    ("SLAYERS_INSIGHT_SCROLL", "Scroll of Slayers Insight"),
    ("SCROLL_OF_THE_LIGHTBRINGER", "Scroll of the Lightbringer"),
    ("DEEP_SCROLL", "Passage Scroll to the Deep"),
    ("FOW_SCROLL", "Passage Scroll to the Fissure of Woe"),
]);

// BASIC_MATERIALS_ARRAY, BASIC_MATERIALS_NAMES_ARRAY
pub static BASIC_MATERIALS: NamedKind = NamedKind(&[
    ("BONE", "Bone"),
    ("IRON_INGOT", "Iron Ingot"),
    ("TANNED_HIDE_SQUARE", "Tanned Hide Square"),
    ("SCALE", "Scale"),
    ("CHITIN_FRAGMENT", "Chitin Fragment"),
    ("BOLT_OF_CLOTH", "Bolt of Cloth"),
    ("WOOD_PLANK", "Wood Plank"),
    ("GRANITE_SLAB", "Granite Slab"),
    ("PILE_OF_GLITTERING_DUST", "Pile of Glittering Dust"),
    ("PLANT_FIBER", "Plant Fiber"),
    ("FEATHER", "Feather"),
]);

// RARE_MATERIALS_ARRAY, RARE_MATERIALS_NAMES_ARRAY
pub static RARE_MATERIALS: NamedKind = NamedKind(&[
    ("FUR_SQUARE", "Fur Square"),
    ("BOLT_OF_LINEN", "Bolt of Linen"),
    ("BOLT_OF_DAMASK", "Bolt of Damask"),
    ("BOLT_OF_SILK", "Bolt of Silk"),
    ("GLOB_OF_ECTOPLASM", "Glob of Ectoplasm"),
    ("STEEL_INGOT", "Steel Ingot"),
    ("DELDRIMOR_STEEL_INGOT", "Deldrimor Steel Ingot"),
    ("MONSTROUS_CLAW", "Monstrous Claw"),
    ("MONSTROUS_EYE", "Monstrous Eye"),
    ("MONSTROUS_FANG", "Monstrous Fang"),
    ("RUBY", "Ruby"),
    ("SAPPHIRE", "Sapphire"),
    ("DIAMOND", "Diamond"),
    ("ONYX_GEMSTONE", "Onyx Gemstone"),
    ("LUMP_OF_CHARCOAL", "Lump of Charcoal"),
    ("OBSIDIAN_SHARD", "Obsidian Shard"),
    ("TEMPERED_GLASS_VIAL", "Tempered Glass Vial"),
    ("LEATHER_SQUARE", "Leather Square"),
    ("ELONIAN_LEATHER_SQUARE", "Elonian Leather Square"),
    ("VIAL_OF_INK", "Vial of Ink"),
    ("ROLL_OF_PARCHMENT", "Roll of Parchment"),
    ("ROLL_OF_VELLUM", "Roll of Vellum"),
    ("SPIRITWOOD_PLANK", "Spiritwood Plank"),
    ("AMBER_CHUNK", "Amber Chunk"),
    ("JADEITE_SHARD", "Jadeite Shard"),
]);

// SPECIAL_DROPS, SPECIAL_DROPS_NAMES
pub static FESTIVAL_DROPS: NamedKind = NamedKind(&[
    ("CC_SHARD", "Candy Cane Shard"),
    ("VICTORY_TOKEN", "Victory Token"),
    ("WINTERSDAY_GIFT", "Wintersday Gift"),
    ("WAYFARER_MARK", "Wayfarer Mark"),
    ("LUNAR_TOKEN", "Lunar Token"),
    ("LUNAR_TOKENS", "Lunar Tokens"),
    ("TOT", "Trick-or-Treat Bag"),
]);

// FARMED_TROPHIES, FARMED_TROPHIES_NAMES
pub static FARMED_TROPHIES: NamedKind = NamedKind(&[
    ("MARGONITE_GEMSTONE", "Margonite Gemstone"),
    ("STYGIAN_GEMSTONE", "Stygian Gemstone"),
    ("TITAN_GEMSTONE", "Titan Gemstone"),
    ("TORMENT_GEMSTONE", "Torment Gemstone"),
    ("DIESSA_CHALICE", "Diessa Chalice"),
    ("GOLDEN_RIN_RELIC", "Golden Rin Relic"),
    ("SUPERB_CHARR_CARVING", "Superb Charr Carving"),
    ("CHUNK_OF_DRAKE_FLESH", "Chunk of Drake Flesh"),
    ("SKALE_FIN", "Skale Fin"),
    ("IBOGA_PETAL", "Iboga Petal"),
    ("DESTROYER_CORE", "Destroyer Core"),
    ("GLACIAL_STONE", "Glacial Stone"),
    ("SAURIAN_BONE", "Saurian Bone"),
    ("JADE_BRACELET", "Jade Bracelet"),
    ("DARK_REMAINS", "Dark Remains"),
    ("DEMONIC_REMAINS", "Demonic Remains"),
    ("ANCIENT_KAPPA_SHELL", "Ancient Kappa Shell"),
]);

// ELITE_TOMES_ARRAY, ELITE_TOMES_NAMES_ARRAY
pub static ELITE_TOMES: NamedKind = NamedKind(&[
    ("ASSASSIN_ELITETOME", "Elite Assassin Tome"),
    ("MESMER_ELITETOME", "Elite Mesmer Tome"),
    ("NECROMANCER_ELITETOME", "Elite Necromancer Tome"),
    ("ELEMENTALIST_ELITETOME", "Elite Elementalist Tome"),
    ("MONK_ELITETOME", "Elite Monk Tome"),
    ("WARRIOR_ELITETOME", "Elite Warrior Tome"),
    ("RANGER_ELITETOME", "Elite Ranger Tome"),
    ("DERVISH_ELITETOME", "Elite Dervish Tome"),
    ("RITUALIST_ELITETOME", "Elite Ritualist Tome"),
    ("PARAGON_ELITETOME", "Elite Paragon Tome"),
]);

// REGULAR_TOMES_ARRAY, REGULAR_TOMES_NAMES_ARRAY
pub static TOMES: NamedKind = NamedKind(&[
    ("ASSASSIN_TOME", "Assassin Tome"),
    ("MESMER_TOME", "Mesmer Tome"),
    ("NECROMANCER_TOME", "Necromancer Tome"),
    ("ELEMENTALIST_TOME", "Elementalist Tome"),
    ("MONK_TOME", "Monk Tome"),
    ("WARRIOR_TOME", "Warrior Tome"),
    ("RANGER_TOME", "Ranger Tome"),
    ("DERVISH_TOME", "Dervish Tome"),
    ("RITUALIST_TOME", "Ritualist Tome"),
    ("PARAGON_TOME", "Paragon Tome"),
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_is_an_item() {
        let kinds = [
            &KEYS,
            &BLUE_SCROLLS,
            &ALCOHOLS,
            &PARTY_TONICS,
            &FESTIVE,
            &TOWN_SWEETS,
            &SWEETS,
            &TEAM_MORALE,
            &OWN_MORALE,
            &CONSETS,
            &SUMMONING_STONES,
            &MAP_PIECES,
            &REWARD_TROPHIES,
            &TROPHIES,
            &RARE_WEAPONS,
        ];
        let named = [
            &GOLD_SCROLLS,
            &BASIC_MATERIALS,
            &RARE_MATERIALS,
            &FESTIVAL_DROPS,
            &FARMED_TROPHIES,
            &ELITE_TOMES,
            &TOMES,
        ];
        let names = kinds.iter().flat_map(|kind| kind.0.iter().copied());
        let named = named
            .iter()
            .flat_map(|kind| kind.0.iter().map(|(name, _)| *name));
        for name in names.chain(named) {
            assert!(ITEMS.id(name).is_some(), "{name}");
        }
    }

    #[test]
    fn a_shared_id_is_of_every_kind_it_has_a_name_in() {
        // 28433 is PUMPKIN_COOKIE and LUNAR_TOKENS
        let shared = ModelId(28433);
        assert!(OWN_MORALE.holds(shared));
        assert_eq!(FESTIVAL_DROPS.name(shared), Some("Lunar Tokens"));
        assert!(!ALCOHOLS.holds(shared));
    }
}

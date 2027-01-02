//! ID tables of the game, made from the AutoIt files. `left-out.txt` lists what the AutoIt files have besides.
//!
//! Names are those of AutoIt without `$ID_`: `$ID_MOUNT_QINKAI` is `MOUNT_QINKAI`. An unknown name gives `None`.

pub mod cartography;
pub mod connections;
pub mod foes_in_fights;
mod generated;
pub mod heroes;
pub mod item_kinds;
pub mod maps;
pub mod outposts;
pub mod quests;
pub mod skills;
pub mod spirits;
mod table;
pub mod upgrades;
pub mod zaishen;

pub use generated::attributes::ATTRIBUTES;
pub use generated::chests::CHESTS;
pub use generated::dyes::DYES;
pub use generated::foes::FOES;
pub use generated::item_types::ITEM_TYPES;
pub use generated::items::ITEMS;
pub use generated::mods::MODS;
pub use generated::rarities::RARITIES;
pub use generated::skills::SKILLS;
pub use generated::titles::TITLES;
pub use heroes::Hero;
pub use table::Table;
pub use zaishen::{ZaishenKind, ZaishenQuest};

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident($inner:ty);)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub $inner);
    )*};
}

ids! {
    /// A quest in the log.
    QuestId(u32);
    /// A title track.
    TitleId(u32);
    /// An attribute, such as Fast Casting.
    AttributeId(u32);
    /// What sort of item it is, such as an axe or a key.
    ItemType(u32);
    /// The number of the colour in which the game shows an item name.
    Rarity(u32);
    /// The colour of a dye. The item itself is `DYES` in [`ITEMS`].
    DyeColor(u32);
    /// An object that can be used, such as a chest.
    GadgetId(u32);
    /// Digits that an item has among its modifiers if it has this upgrade.
    ModStruct(&'static str);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::{HeroId, ModelId, Profession, SkillId};

    // Values from the AutoIt files
    #[test]
    fn finds_ids_by_name() {
        assert_eq!(ITEMS.id("LOCKPICK"), Some(ModelId(22751)));
        assert_eq!(ITEMS.id("WARRIOR_RUNES_MAJOR_TACTICS"), Some(ModelId(5558)));
        assert_eq!(ITEMS.id("BIRTHDAY_CUPCAKE"), Some(ModelId(22269)));
        assert_eq!(FOES.id("KEEPER_OF_SOULS"), Some(ModelId(2373)));
        assert_eq!(SKILLS.id("HEROIC_REFRAIN"), Some(SkillId(3431)));
        assert_eq!(SKILLS.id("BLEEDING"), Some(SkillId(478)));
        assert_eq!(TITLES.id("NORN_TITLE"), Some(TitleId(41)));
        assert_eq!(quests::QUESTS.id("QUEST_BANDIT_TROUBLE"), Some(QuestId(2)));
        assert_eq!(
            MODS.id("STRUCT_INSCRIPTION_BRAWN_OVER_BRAIN"),
            Some(ModStruct("0500B820"))
        );
    }

    #[test]
    fn an_unknown_name_is_none() {
        assert_eq!(ITEMS.id("lockpick"), None);
        assert_eq!(ITEMS.id("LOCKPICK "), None);
        // 999999 in AutoIt, which is no item
        assert_eq!(ITEMS.id("ANNIVERSARY_AXE_ENGRAVE"), None);
    }

    #[test]
    fn dye_colours_are_not_items() {
        assert_eq!(DYES.id("BLACK_DYE"), Some(DyeColor(10)));
        assert_eq!(ITEMS.id("BLACK_DYE"), None);
        assert_eq!(ITEMS.id("DYES"), Some(ModelId(146)));
    }

    #[test]
    fn gives_every_name_of_an_id() {
        let names: Vec<_> = ITEMS.names(ModelId(28433)).collect();
        assert_eq!(names, ["PUMPKIN_COOKIE", "LUNAR_TOKENS"]);
        assert_eq!(ITEMS.names(ModelId(0)).count(), 0);
    }

    #[test]
    fn finds_every_entry_by_name_and_by_id() {
        for (name, id) in SKILLS.iter() {
            assert_eq!(SKILLS.id(name), Some(id));
            assert!(SKILLS.names(id).any(|other| other == name), "{name}");
        }
    }

    #[test]
    fn finds_heroes_by_both_names() {
        let morgahn = heroes::by_name("General Morgahn").unwrap();
        assert_eq!(morgahn.id, HeroId(11));
        assert_eq!(morgahn.profession, Some(Profession::Paragon));
        assert_eq!(heroes::by_name("GENERAL_MORGAHN"), Some(morgahn));
        assert_eq!(heroes::by_id(HeroId(11)), Some(morgahn));
        assert_eq!(heroes::by_id(HeroId(28)).unwrap().profession, None);
        assert_eq!(heroes::by_name("Nobody"), None);
    }

    #[test]
    fn quests_have_display_names() {
        let name = |quest| quests::display_name(quests::QUESTS.id(quest).unwrap());
        assert_eq!(
            name("QUEST_THE_ASCALON_SETTLEMENT"),
            Some("The Ascalon Settlement")
        );
        // Missing in $QUEST_IDS
        assert_eq!(name("QUEST_COUNTING_THE_FALLEN_2"), None);
    }
}

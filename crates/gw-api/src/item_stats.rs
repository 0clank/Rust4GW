//! What the modifiers of a weapon or shield say about it.

use gw_core::{AttributeId, Item};
use gw_data::ITEM_TYPES;

/// Numbers by requirement, from 0 to 13.
type ByRequirement = [u32; 14];

/// A type of weapon: the name that the settings of the original have for it, and the best damage, energy or armour it can
/// have, highest and lowest.
struct Weapon {
    kind: &'static str,
    name: &'static str,
    highest: ByRequirement,
    lowest: ByRequirement,
}

// GWA2_ID_Items.au3: WEAPON_TYPES_ARRAY, WEAPON_NAMES_ARRAY, WEAPONS_MAX_DAMAGE_PER_LEVEL, WEAPONS_MIN_DAMAGE_PER_LEVEL
#[rustfmt::skip]
static WEAPONS: [Weapon; 11] = [
    Weapon { kind: "TYPE_AXE", name: "Axe",
        highest: [12, 12, 14, 17, 19, 22, 24, 25, 27, 28, 28, 28, 28, 28],
        lowest: [6, 6, 6, 6, 7, 6, 6, 6, 6, 6, 6, 6, 6, 6] },
    Weapon { kind: "TYPE_BOW", name: "Bow",
        highest: [13, 14, 16, 18, 20, 22, 24, 25, 27, 28, 28, 28, 28, 28],
        lowest: [9, 9, 10, 11, 12, 13, 14, 14, 14, 15, 15, 15, 15, 15] },
    Weapon { kind: "TYPE_OFFHAND", name: "Focus",
        highest: [6, 6, 7, 8, 9, 10, 11, 11, 12, 12, 12, 12, 12, 12],
        lowest: [6, 6, 7, 8, 9, 10, 11, 11, 12, 12, 12, 12, 12, 12] },
    Weapon { kind: "TYPE_HAMMER", name: "Hammer",
        highest: [15, 16, 19, 22, 24, 28, 30, 32, 34, 35, 35, 35, 35, 35],
        lowest: [11, 11, 12, 14, 15, 16, 17, 18, 18, 19, 19, 19, 19, 19] },
    Weapon { kind: "TYPE_WAND", name: "Wand",
        highest: [11, 11, 13, 14, 16, 18, 19, 20, 21, 22, 22, 22, 22, 22],
        lowest: [7, 7, 8, 9, 10, 10, 11, 11, 11, 11, 11, 11, 11, 11] },
    Weapon { kind: "TYPE_SHIELD", name: "Shield",
        highest: [8, 9, 10, 11, 12, 13, 14, 15, 16, 16, 16, 16, 16, 16],
        lowest: [8, 9, 10, 11, 12, 13, 14, 15, 16, 16, 16, 16, 16, 16] },
    Weapon { kind: "TYPE_STAFF", name: "Staff",
        highest: [11, 11, 13, 14, 16, 18, 19, 20, 21, 22, 22, 22, 22, 22],
        lowest: [7, 7, 8, 9, 9, 10, 11, 11, 11, 11, 11, 11, 11, 11] },
    Weapon { kind: "TYPE_SWORD", name: "Sword",
        highest: [10, 11, 13, 14, 16, 18, 19, 20, 22, 22, 22, 22, 22, 22],
        lowest: [8, 8, 9, 11, 12, 13, 14, 14, 15, 15, 15, 15, 15, 15] },
    Weapon { kind: "TYPE_DAGGER", name: "Dagger",
        highest: [8, 8, 9, 11, 12, 13, 14, 15, 16, 17, 17, 17, 17, 17],
        lowest: [4, 4, 5, 5, 6, 6, 7, 7, 7, 7, 7, 7, 7, 7] },
    Weapon { kind: "TYPE_SCYTHE", name: "Scythe",
        highest: [17, 18, 21, 24, 28, 32, 35, 37, 40, 41, 41, 41, 41, 41],
        lowest: [8, 8, 9, 10, 10, 10, 10, 9, 9, 9, 9, 9, 9, 9] },
    Weapon { kind: "TYPE_SPEAR", name: "Spear",
        highest: [12, 13, 15, 17, 19, 21, 23, 25, 26, 27, 27, 27, 27, 27],
        lowest: [8, 8, 10, 11, 12, 12, 13, 13, 14, 14, 14, 14, 14, 14] },
];

// GWA2_ID_Items.au3: STAFF_MAX_ENERGY_PER_LEVEL, STAFF_MAX_HSR_PER_LEVEL
const STAFF_ENERGY: ByRequirement = [6, 7, 7, 8, 8, 9, 10, 10, 10, 10, 10, 10, 10, 10];
const STAFF_RECHARGE: ByRequirement = [14, 14, 15, 15, 17, 17, 18, 19, 20, 20, 20, 20, 20, 20];

fn weapon(item: &Item) -> Option<&'static Weapon> {
    WEAPONS.iter().find(|weapon| {
        ITEM_TYPES
            .id(weapon.kind)
            .is_some_and(|kind| kind.0 == item.kind)
    })
}

/// Such as `Axe` or `Focus`. `None` if it is no weapon, focus or shield.
// Utils-Storage.au3: IsWeapon
pub fn weapon_name(item: &Item) -> Option<&'static str> {
    weapon(item).map(|weapon| weapon.name)
}

/// Rank of an attribute that it needs, 0 for none.
// GWA2.au3: GetItemReq, GetModByIdentifier. The last modifier is left out, as there
pub fn requirement(item: &Item) -> u32 {
    let (mods, _) = item.mods.as_chunks::<4>();
    let mods = &mods[..mods.len().saturating_sub(1)];
    let found = mods
        .iter()
        .find(|[_, _, high, low]| (*high, *low) == (0x98, 0x27));
    found.map_or(0, |[rank, ..]| u32::from(*rank))
}

/// The attribute that an item is good for: that whose spells a staff casts faster, that a weapon needs or that a headpiece raises.
///
/// The one of the spells comes first: every staff of a Monk needs divine favor.
// GWA2.au3: GetItemAttribute. Utils-Items_Modstructs.au3: STRUCT_INHERENT_HCT_IDENTIFIER. That of a headpiece is as in the
// recorded wares of Moon Ahn, in `npc_ware` of world/world.db
pub fn attribute(item: &Item) -> Option<AttributeId> {
    let (mods, _) = item.mods.as_chunks::<4>();
    let find = |kind: [u8; 2]| mods.iter().find(|one| one[2..] == kind);
    let faster_spells = find([0x18, 0x22]).map(|one| one[0]);
    let needed_or_raised = || find([0x98, 0x27]).or_else(|| find([0xF8, 0x21]));
    let found = faster_spells.or_else(|| needed_or_raised().map(|one| one[1]));
    found.map(|attribute| AttributeId(u32::from(attribute)))
}

/// The armor of something to put on, without what runes and insignias add. 0 for all else.
// As in the recorded wares of Moon Ahn, in `npc_ware` of world/world.db: 25 for a ranger, which is what the wiki says
pub fn armor(item: &Item) -> u32 {
    let (mods, _) = item.mods.as_chunks::<4>();
    let found = mods
        .iter()
        .find(|[_, _, high, low]| (*high, *low) == (0xC8, 0xA3));
    found.map_or(0, |[_, armor, ..]| u32::from(*armor))
}

/// The byte this many digits before the first place where these digits are, or 0 if they are nowhere.
///
/// Like the original, it does not care where a modifier begins, or even a byte.
// Utils-Storage.au3: GetItemMaxDmg, GetItemMinDmg, GetStaffEnergy, GetStaffHSR
fn before(item: &Item, digits: &str, back: usize) -> u32 {
    let text: String = item.mods.iter().map(|byte| format!("{byte:02X}")).collect();
    let place = text.find(digits).and_then(|place| place.checked_sub(back));
    let byte = place.and_then(|place| text.get(place..place + 2));
    byte.and_then(|byte| u32::from_str_radix(byte, 16).ok())
        .unwrap_or(0)
}

/// The highest damage of a weapon, the energy of a focus or the armour of a shield.
// Utils-Storage.au3: GetItemMaxDmg
pub fn highest_damage(item: &Item) -> u32 {
    before(item, damage_digits(item), 2)
}

fn lowest_damage(item: &Item) -> u32 {
    let digits = damage_digits(item);
    // Only weapons have two numbers
    before(item, digits, if digits == "A8A7" { 4 } else { 2 })
}

fn damage_digits(item: &Item) -> &'static str {
    match weapon_name(item) {
        Some("Focus") => "C867",
        Some("Shield") => "B8A7",
        _ => "A8A7",
    }
}

/// Whether it is as good as it can be with its requirement.
// Utils-Storage.au3: IsMaxStatsForReq
pub fn is_perfect_for_requirement(item: &Item) -> bool {
    let Some(weapon) = weapon(item) else {
        return false;
    };
    let rank = requirement(item) as usize;
    let is = |table: &ByRequirement, number| table.get(rank) == Some(&number);
    is(&weapon.highest, highest_damage(item))
        && is(&weapon.lowest, lowest_damage(item))
        && (weapon.name != "Staff"
            || is(&STAFF_ENERGY, before(item, "C862", 2))
                && is(&STAFF_RECHARGE, before(item, "A823", 2)))
}

/// Whether it is perfect with a requirement below 9, and no lower one would do for the same damage.
// Utils-Storage.au3: IsLowReqMaxStats, IsMinReqForDamage
pub fn is_perfect_with_low_requirement(item: &Item) -> bool {
    let Some(weapon) = weapon(item) else {
        return false;
    };
    let rank = requirement(item) as usize;
    let damage = highest_damage(item);
    let lowest_rank = weapon.highest.iter().position(|highest| *highest == damage);
    rank < 9 && is_perfect_for_requirement(item) && lowest_rank == Some(rank)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_core::{ItemId, ModelId};

    fn item(kind: u32, mods: &[u8]) -> Item {
        let mut item = Item::new(ItemId(1), ModelId(1));
        item.kind = kind;
        item.mods = mods.to_vec();
        item
    }

    // GWA2_ID_Items.au3: region Item Type IDs
    const OFFHAND: u32 = 12;
    const SHIELD: u32 = 24;
    const STAFF: u32 = 26;
    const SWORD: u32 = 27;

    /// A modifier behind all others, which is never looked at for the requirement.
    const LAST: [u8; 4] = [0, 0, 0, 0];

    // The mods are those of recorded wares in Shing Jea Monastery
    #[test]
    fn what_crafted_armor_and_weapons_are_good_for() {
        // A mask for 24, wilderness survival
        let mask = item(
            16,
            &[
                0x01, 0x18, 0xF8, 0x21, 0x00, 0x19, 0xC8, 0xA3, 0x00, 0x00, 0x30, 0x80,
            ],
        );
        assert_eq!(
            (armor(&mask), attribute(&mask)),
            (25, Some(AttributeId(24)))
        );
        // A staff for 5, death magic
        let staff = item(
            STAFF,
            &[
                0x01, 0x05, 0x98, 0x27, 0x05, 0x08, 0xA8, 0xA7, 0, 0, 0, 0xC0,
            ],
        );
        assert_eq!(
            (armor(&staff), attribute(&staff)),
            (0, Some(AttributeId(5)))
        );
        assert_eq!(attribute(&item(7, &[0x00, 0x19, 0xC8, 0xA3])), None);
        // A healing staff, for 13. It needs 16, divine favor, as all staves of a monk
        let healing = [
            [0x01, 0x10, 0x98, 0x27],
            [0x00, 0x05, 0xB8, 0x24],
            [0x04, 0x00, 0x98, 0x26],
            [0x0D, 0x0A, 0x18, 0x22],
            [0x05, 0x08, 0xA8, 0xA7],
            [0x00, 0x00, 0x00, 0xC0],
        ];
        let healing = item(STAFF, healing.as_flattened());
        assert_eq!(attribute(&healing), Some(AttributeId(13)));
    }

    fn sword(low: u8, high: u8, rank: u8) -> Item {
        let mods = [[rank, 20, 0x98, 0x27], [low, high, 0xA8, 0xA7], LAST];
        item(SWORD, mods.as_flattened())
    }

    #[test]
    fn the_requirement_is_found_unless_it_is_the_last_modifier() {
        assert_eq!(requirement(&sword(15, 22, 9)), 9);
        assert_eq!(requirement(&item(SWORD, &[9, 20, 0x98, 0x27])), 0);
        assert_eq!(requirement(&item(SWORD, &[])), 0);
        // These digits in the middle of two modifiers are none
        let across = [[1, 2, 3, 9], [20, 0x98, 0x27, 4], LAST];
        assert_eq!(requirement(&item(SWORD, across.as_flattened())), 0);
    }

    #[test]
    fn perfect_swords() {
        // 15 to 22 is the best from 8 on, and a sword that needs 7 has 14 to 20
        for (low, high, rank, is_perfect, is_low) in [
            (15, 22, 9, true, false),
            (15, 22, 8, true, true),
            (14, 20, 7, true, true),
            (14, 20, 8, false, false),
            (14, 22, 8, false, false),
            (15, 22, 14, false, false),
        ] {
            let sword = sword(low, high, rank);
            assert_eq!(
                is_perfect_for_requirement(&sword),
                is_perfect,
                "{low}-{high} {rank}"
            );
            assert_eq!(
                is_perfect_with_low_requirement(&sword),
                is_low,
                "{low}-{high} {rank}"
            );
        }
    }

    #[test]
    fn a_focus_and_a_shield_have_one_number() {
        let with = |kind, value, digits: [u8; 2], rank| {
            let mods = [
                [rank, 0, 0x98, 0x27],
                [0, value, digits[0], digits[1]],
                LAST,
            ];
            item(kind, mods.as_flattened())
        };
        assert!(is_perfect_with_low_requirement(&with(
            OFFHAND,
            12,
            [0xC8, 0x67],
            8
        )));
        assert!(is_perfect_with_low_requirement(&with(
            SHIELD,
            16,
            [0xB8, 0xA7],
            8
        )));
        assert!(!is_perfect_for_requirement(&with(
            SHIELD,
            15,
            [0xB8, 0xA7],
            8
        )));
        // The number of the other one means nothing
        assert!(!is_perfect_for_requirement(&with(
            SHIELD,
            16,
            [0xC8, 0x67],
            8
        )));
    }

    #[test]
    fn a_staff_needs_its_energy_and_recharge_too() {
        let staff = |energy, recharge| {
            let mods = [
                [9, 0, 0x98, 0x27],
                [11, 22, 0xA8, 0xA7],
                [0, energy, 0xC8, 0x62],
                [0, recharge, 0xA8, 0x23],
                LAST,
            ];
            item(STAFF, mods.as_flattened())
        };
        assert!(is_perfect_for_requirement(&staff(10, 20)));
        assert!(!is_perfect_for_requirement(&staff(9, 20)));
        assert!(!is_perfect_for_requirement(&staff(10, 19)));
        // A requirement of 9 is not low
        assert!(!is_perfect_with_low_requirement(&staff(10, 20)));
    }

    #[test]
    fn other_items_are_no_weapons() {
        assert_eq!(weapon_name(&item(9, &[])), None);
        assert!(!is_perfect_for_requirement(&item(9, &[])));
        assert_eq!(weapon_name(&item(OFFHAND, &[])), Some("Focus"));
    }
}

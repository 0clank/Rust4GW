// From the ID files of BotsHub. The program that made this is gone, so change it by hand.

use crate::{Rarity, Table};

#[rustfmt::skip]
pub static RARITIES: Table<Rarity> = Table {
    by_name: &[
        ("RARITY_BLUE", Rarity(2623)),
        ("RARITY_GOLD", Rarity(2624)),
        ("RARITY_GRAY", Rarity(2622)),
        ("RARITY_GREEN", Rarity(2627)),
        ("RARITY_PURPLE", Rarity(2626)),
        ("RARITY_RED", Rarity(33026)),
        ("RARITY_WHITE", Rarity(2621)),
    ],
    by_id: &[
        (Rarity(2621), "RARITY_WHITE"),
        (Rarity(2622), "RARITY_GRAY"),
        (Rarity(2623), "RARITY_BLUE"),
        (Rarity(2624), "RARITY_GOLD"),
        (Rarity(2626), "RARITY_PURPLE"),
        (Rarity(2627), "RARITY_GREEN"),
        (Rarity(33026), "RARITY_RED"),
    ],
};

// From the ID files of BotsHub. The program that made this is gone, so change it by hand.

use crate::{DyeColor, Table};

#[rustfmt::skip]
pub static DYES: Table<DyeColor> = Table {
    by_name: &[
        ("BLACK_DYE", DyeColor(10)),
        ("BLUE_DYE", DyeColor(2)),
        ("BROWN_DYE", DyeColor(7)),
        ("GRAY_DYE", DyeColor(11)),
        ("GREEN_DYE", DyeColor(3)),
        ("ORANGE_DYE", DyeColor(8)),
        ("PINK_DYE", DyeColor(13)),
        ("PURPLE_DYE", DyeColor(4)),
        ("RED_DYE", DyeColor(5)),
        ("SILVER_DYE", DyeColor(9)),
        ("WHITE_DYE", DyeColor(12)),
        ("YELLOW_DYE", DyeColor(6)),
    ],
    by_id: &[
        (DyeColor(2), "BLUE_DYE"),
        (DyeColor(3), "GREEN_DYE"),
        (DyeColor(4), "PURPLE_DYE"),
        (DyeColor(5), "RED_DYE"),
        (DyeColor(6), "YELLOW_DYE"),
        (DyeColor(7), "BROWN_DYE"),
        (DyeColor(8), "ORANGE_DYE"),
        (DyeColor(9), "SILVER_DYE"),
        (DyeColor(10), "BLACK_DYE"),
        (DyeColor(11), "GRAY_DYE"),
        (DyeColor(12), "WHITE_DYE"),
        (DyeColor(13), "PINK_DYE"),
    ],
};

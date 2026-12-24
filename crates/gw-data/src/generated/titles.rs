// From the ID files of BotsHub. The program that made this is gone, so change it by hand.

use crate::{Table, TitleId};

#[rustfmt::skip]
pub static TITLES: Table<TitleId> = Table {
    by_name: &[
        ("ASURA_TITLE", TitleId(38)),
        ("DWARF_TITLE", TitleId(39)),
        ("EBON_VANGUARD_TITLE", TitleId(40)),
        ("LIGHTBRINGER_TITLE", TitleId(20)),
        ("NORN_TITLE", TitleId(41)),
        ("SUNSPEAR_TITLE", TitleId(17)),
    ],
    by_id: &[
        (TitleId(17), "SUNSPEAR_TITLE"),
        (TitleId(20), "LIGHTBRINGER_TITLE"),
        (TitleId(38), "ASURA_TITLE"),
        (TitleId(39), "DWARF_TITLE"),
        (TitleId(40), "EBON_VANGUARD_TITLE"),
        (TitleId(41), "NORN_TITLE"),
    ],
};

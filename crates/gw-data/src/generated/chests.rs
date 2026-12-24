// From the ID files of BotsHub. The program that made this is gone, so change it by hand.

use crate::{GadgetId, Table};

#[rustfmt::skip]
pub static CHESTS: Table<GadgetId> = Table {
    by_name: &[
        ("GADGETID_ANCIENT_ELONIAN_CHEST", GadgetId(6061)),
        ("GADGETID_BROTHERHOOD_CHEST", GadgetId(9157)),
        ("GADGETID_CHEST_OF_WOE", GadgetId(9286)),
        ("GADGETID_FOW_QUEST_CHEST", GadgetId(2)),
        ("GADGETID_HM_CHEST", GadgetId(8141)),
        ("GADGETID_ISTANI_CHEST", GadgetId(6062)),
        ("GADGETID_KOURNAN_CHEST", GadgetId(6064)),
        ("GADGETID_LUXON_CHEST", GadgetId(4580)),
        ("GADGETID_NM_CHEST", GadgetId(4582)),
        ("GADGETID_OBSIDIAN_CHEST", GadgetId(74)),
        ("GADGETID_PHANTOM_CHEST", GadgetId(68)),
        ("GADGETID_SHING_JEA_CHEST", GadgetId(4579)),
        ("GADGETID_VABBI_CHEST", GadgetId(6063)),
    ],
    by_id: &[
        (GadgetId(2), "GADGETID_FOW_QUEST_CHEST"),
        (GadgetId(68), "GADGETID_PHANTOM_CHEST"),
        (GadgetId(74), "GADGETID_OBSIDIAN_CHEST"),
        (GadgetId(4579), "GADGETID_SHING_JEA_CHEST"),
        (GadgetId(4580), "GADGETID_LUXON_CHEST"),
        (GadgetId(4582), "GADGETID_NM_CHEST"),
        (GadgetId(6061), "GADGETID_ANCIENT_ELONIAN_CHEST"),
        (GadgetId(6062), "GADGETID_ISTANI_CHEST"),
        (GadgetId(6063), "GADGETID_VABBI_CHEST"),
        (GadgetId(6064), "GADGETID_KOURNAN_CHEST"),
        (GadgetId(8141), "GADGETID_HM_CHEST"),
        (GadgetId(9157), "GADGETID_BROTHERHOOD_CHEST"),
        (GadgetId(9286), "GADGETID_CHEST_OF_WOE"),
    ],
};

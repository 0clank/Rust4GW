//! What is known about the armor of foes besides the numbers of the wiki in [`super::KnownKind`].

use std::path::Path;

use super::Answer;
use super::db::{self, Said};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeenArmor {
    /// The level in normal mode that the armor of the wiki is for. `None` if it is the first one of the foe.
    pub level: Option<u8>,
    /// Against lightning in hard mode, as recorded.
    pub lightning: Option<i32>,
}

/// `foe` is the number in the database, and `model` that of the game.
pub fn armor(home: &Path, foe: Option<i64>, model: u32) -> Answer<SeenArmor> {
    let db = db::read(home)?;
    let level = "SELECT level FROM foe_armor_level WHERE foe = ?";
    let lightning = "SELECT armor FROM seen_armor WHERE model = ?";
    Ok(SeenArmor {
        level: db::one(&db, level, [foe]).said()?,
        lightning: db::one(&db, lightning, [model]).said()?,
    })
}

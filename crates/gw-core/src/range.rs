//! Distances that matter in the game.
// Utils.au3: the RANGE constants at the top

pub const ADJACENT: f32 = 156.0;
pub const NEARBY: f32 = 240.0;
pub const AREA: f32 = 312.0;
pub const EARSHOT: f32 = 1000.0;
pub const SPELLCAST: f32 = 1085.0;
/// How far spells really reach, and the attacks of spirits. In eight recorded vanquishes, 46% of the spells of the player on foes
/// began further away than [`SPELLCAST`], and next to none beyond 1250. The number of the original stays for what was ported.
pub const SPELL_REACH: f32 = 1240.0;
pub const LONGBOW: f32 = 1250.0;
pub const SPIRIT: f32 = 2500.0;
pub const COMPASS: f32 = 5000.0;

/// Foes notice the player this close: earshot and their own size. Bosses notice from further away.
pub const MOB_AGGRO: f32 = EARSHOT + 10.0;
/// Close enough to surprise foes.
pub const PLAYER_AGGRO: f32 = SPELLCAST + 100.0;
/// Used to clear an area.
pub const WIDE_PLAYER_AGGRO: f32 = EARSHOT * 1.5;

/// Range by its name in the bot files.
pub fn by_name(name: &str) -> Option<f32> {
    Some(match name {
        "adjacent" => ADJACENT,
        "nearby" => NEARBY,
        "area" => AREA,
        "earshot" => EARSHOT,
        "spellcast" => SPELLCAST,
        "longbow" => LONGBOW,
        "spirit" => SPIRIT,
        "compass" => COMPASS,
        _ => return None,
    })
}

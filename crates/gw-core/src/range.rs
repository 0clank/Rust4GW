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

/// The distances of the game itself, for the simulation. The ones above are those of the original, and the bot goes by them.
// https://wiki.guildwars.com/wiki/Range and https://wiki.guildwars.com/wiki/Area_of_effect
pub mod exact {
    /// Of melee attacks and touch skills.
    pub const TOUCH: f32 = 144.0;
    /// Around whoever uses a skill. For what is around a target the wiki has no number, only that it is a little more than
    /// [`TOUCH`], so this is used there too.
    pub const ADJACENT: f32 = 166.0;
    pub const NEARBY: f32 = 252.0;
    /// Some skills with "nearby" reach only this far.
    pub const NEARBY_OF_SOME: f32 = 240.0;
    pub const AREA: f32 = 322.0;
    pub const EARSHOT: f32 = 1012.0;
    /// Spells, signets, wands, staffs and shouts with a target.
    pub const SPELL: f32 = 1248.0;
    /// Shortbows and spears.
    pub const SPEAR: f32 = 1004.0;
    /// Hornbows and recurve bows.
    pub const RECURVE_BOW: f32 = 1273.0;
    /// Flatbows, longbows and the attacks of spirits.
    pub const LONGBOW: f32 = 1498.0;
    /// What spirits do to all around them. Since February 2026 some nature rituals reach 3500, and the wiki does not say which.
    pub const SPIRIT: f32 = 2512.0;
    /// How near somebody has to die for Soul Reaping.
    pub const SOUL_REAPING: f32 = 2508.0;
    /// The whole party.
    pub const PARTY: f32 = 5020.0;
}

//! The simulated game for trying scripts: that of the window, and the places where the Python bots play.

use gw_core::{HeroId, MapId, Position, Profession};
use gw_sim::{Character, Foe, Map, Scenario, SimSkill, demo};

// GWA2_ID_Maps.au3: ID_AUGURY_ROCK, ID_PROPHETS_PATH
pub const AUGURY_ROCK: MapId = MapId(38);
pub const PROPHETS_PATH: MapId = MapId(113);

/// Where the original expects the groups.
// Minotaurs.au3: FarmMinotaurs
const MINOTAURS: [(f32, f32); 12] = [
    (18870., -6.),
    (18828., 2201.),
    (17106., 1459.),
    (14424., 134.),
    (10852., 1967.),
    (10704., 6422.),
    (9081., 7155.),
    (8755., 10512.),
    (12348., 10156.),
    (7001., 8789.),
    (5155., 8838.),
    (2616., 7615.),
];

/// Starts in the outpost of Mount Qinkai with a party of six. Where one arrives and what foes can do is made up.
pub fn scenario() -> Scenario {
    let entry = Position::new(19_800., -1_500.);
    // Minotaurs.au3: GoToProphetsPath
    let augury_rock = Map::outpost(AUGURY_ROCK, Position::new(-16_500., -1_100.)).exit(
        Position::new(-20_100., -400.),
        PROPHETS_PATH,
        entry,
    );
    let mut prophets_path = Map::explorable(PROPHETS_PATH, entry).shrine(entry);
    for (x, y) in MINOTAURS {
        prophets_path = prophets_path.group(3, Foe::at(x, y));
    }
    // GWA2_ID.au3: ID_VEKK, GWA2_ID_Skills.au3: ID_ENERGY_39
    let fighter = Character::new()
        .professions(Profession::Elementalist, None)
        .skill(SimSkill::damage(39, 90));
    demo::scenario()
        .hero(HeroId(26), fighter)
        .map(augury_rock)
        .map(prophets_path)
}

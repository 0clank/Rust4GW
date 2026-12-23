//! A ready game for the window: the vanquish of Mount Qinkai, from the outpost to the last foe.

use gw_core::{Factions, HeroId, MapId, Position, Profession};

use crate::{Character, Foe, Map, Npc, Scenario, SimClients, SimSkill, ms};

// GWA2_ID_Maps.au3: ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI
pub const ASPENWOOD_GATE: MapId = MapId(389);
pub const MOUNT_QINKAI: MapId = MapId(200);

/// Points on the way through Mount Qinkai where the original expects a group.
// LuxonMountQinkai.au3: VanquishMountQinkai, without the points named "Leftovers" with "Oni 3" once, and the bosses below
const GROUPS: [(f32, f32); 29] = [
    (-11400.0, -9000.0),
    (-13500.0, -10000.0),
    (-15000.0, -8000.0),
    (-12000.0, -4500.0),
    (-12500.0, -3000.0),
    (-10500.0, -500.0),
    (-11000.0, 5000.0),
    (-10000.0, 7000.0),
    (-5000.0, 6500.0),
    (-3000.0, 8000.0),
    (-5000.0, 4000.0),
    (-6500.0, -4500.0),
    (-7000.0, -7500.0),
    (0.0, -9500.0),
    (5000.0, -7000.0),
    (6500.0, -8500.0),
    (-1500.0, -3000.0),
    (1000.0, 1000.0),
    (6500.0, 1000.0),
    (4000.0, 5500.0),
    (6500.0, 7500.0),
    (8000.0, 6000.0),
    (9500.0, 7000.0),
    (10500.0, 8000.0),
    (12000.0, 7500.0),
    (16000.0, 7000.0),
    (18000.0, 3250.0),
    (13500.0, -1500.0),
    (12500.0, -3500.0),
];
const BOSSES: [(f32, f32); 4] = [
    (-17500.0, -10500.0),
    (-14000.0, -2500.0),
    (-8500.0, 8000.0),
    (14000.0, -6000.0),
];

/// The outpost, the way out and the area with its foes and the NPC for the blessing. What foes, heroes and skills can do is
/// made up.
pub fn scenario() -> Scenario {
    let entry = Position::new(-8_000.0, -9_800.0);
    // LuxonMountQinkai.au3: GoToMountQinkai
    let gate = Map::outpost(ASPENWOOD_GATE, Position::new(-3_900.0, 11_300.0)).exit(
        Position::new(-5_493.0, 13_712.0),
        MOUNT_QINKAI,
        entry,
    );

    // LuxonMountQinkai.au3: VanquishMountQinkai
    let mut area = Map::explorable(MOUNT_QINKAI, entry)
        .npc(Npc::at(-8_394.0, -9_801.0))
        .shrine(entry);
    for (x, y) in GROUPS {
        area = area.group(3, Foe::at(x, y));
    }
    for (x, y) in BOSSES {
        area = area.group(2, Foe::at(x, y).health(600)).foe(
            Foe::at(x, y)
                .boss()
                .health(1_200)
                .damage(20)
                .notices(1_300.0),
        );
    }

    // GWA2_ID_Skills.au3: ID_ENERGY_39, ID_SPIRIT_915, ID_FLESH_OF_MY_FLESH
    let surge = SimSkill::damage(39, 90).recharge(ms(8_000));
    let light = SimSkill::heal(915, 150);
    let flesh = SimSkill::revive(791);
    let fighter = Character::new()
        .professions(Profession::Mesmer, None)
        .skill(surge.clone());
    let healer = Character::new()
        .professions(Profession::Ritualist, None)
        .skill(light)
        .skill(flesh);

    // GWA2_ID.au3: ID_GWEN, ID_NORGU, ID_XANDRA, ID_LIVIA
    Scenario::new(gate)
        .map(area)
        .player(fighter.clone())
        .hero(HeroId(24), fighter.clone())
        .hero(HeroId(1), fighter)
        .hero(HeroId(25), healer.clone())
        .hero(HeroId(21), healer)
        .factions(Factions {
            kurzick: 0,
            kurzick_max: 5_000,
            luxon: 1_000,
            luxon_max: 5_000,
        })
}

/// Two clients for the window. Their clocks follow real time.
pub fn clients() -> SimClients {
    SimClients::new()
        .with(Some("Demo Mesmer"), scenario().start_in_real_time())
        .with(Some("Demo Second"), scenario().start_in_real_time())
}

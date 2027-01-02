//! The priests of the Kurzicks and the Luxons at the shrines: who has their blessing gets faction points for foes.

use std::sync::atomic::{AtomicBool, Ordering};

use gw_core::{DialogId, Faction, SkillId};
use gw_record::world::Basics;
use gw_sim::fight::{Gives, Stay};
use gw_sim::{Npc, World};

// https://wiki.guildwars.com/wiki/Kurzick_Priest and .../Luxon_Priest
const BLESSING: u32 = 100;
const BRIBE: u32 = 50;
const POINTS_FOR_BRIBE: u32 = 10;
/// Longer than anybody stays on a map.
const LASTS: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// The side of somebody at a shrine, by the name.
pub fn side_of(name: &str) -> Option<Faction> {
    match name {
        "Kurzick Priest" => Some(Faction::Kurzick),
        "Luxon Priest" => Some(Faction::Luxon),
        _ => None,
    }
}

fn is_of(side: Faction, name: &str) -> bool {
    format!("{side:?}").eq_ignore_ascii_case(name)
}

/// What the blessings give while they are on.
pub fn blessings(basics: &Basics) -> Vec<(SkillId, Stay)> {
    let all = basics.blessings.iter().map(|it| {
        let pips = Gives::HealthPips(it.health_regeneration as f32);
        let stay = Stay::new(LASTS).gives(Gives::Health(it.health)).gives(pips);
        (SkillId(it.effect), stay)
    });
    all.collect()
}

/// A priest asks somebody who has more points of the other side for a bribe first.
// Utils.au3: TakeFactionBlessing has the answers
pub fn priest(npc: Npc, side: Faction, basics: &Basics) -> Npc {
    let blessing = basics.blessings.iter().find(|it| is_of(side, &it.side));
    let Some(blessing) = blessing.map(|it| SkillId(it.effect)) else {
        return npc;
    };
    let is_bribed = std::sync::Arc::new(AtomicBool::new(false));
    let bribed = is_bribed.clone();
    let takes_bribe = move |world: &mut World| {
        if !bribed.load(Ordering::Relaxed) && world.pays_for(BRIBE) {
            bribed.store(true, Ordering::Relaxed);
            world.gain_points(side, POINTS_FOR_BRIBE);
        }
    };
    let blesses = move |world: &mut World| {
        let all = world.factions();
        let is_friend = match side {
            Faction::Kurzick => all.kurzick >= all.luxon,
            Faction::Luxon => all.luxon >= all.kurzick,
        };
        if (is_friend || is_bribed.load(Ordering::Relaxed)) && world.pays_for(BLESSING) {
            world.give_effect(blessing, LASTS);
        }
    };
    npc.answer(DialogId(0x84), takes_bribe)
        .answer(DialogId(0x86), blesses)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gw_api::npc::take_blessing;
    use gw_core::{Control, Factions, Game, Gold, MapId, Member, Position, Session};
    use gw_record::world;
    use gw_sim::{Map, Scenario, Sim};

    use super::*;

    /// A player with this gold and these Kurzick points asks a Luxon Priest.
    fn asks(gold: u32, kurzick: u32) -> Sim {
        let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let basics = world::basics(&home).unwrap();
        let at = Position::new(600.0, 0.0);
        let luxon = priest(Npc::at(at.x, at.y), Faction::Luxon, &basics);
        let field = Map::explorable(MapId(2), Position::new(0.0, 0.0)).npc(luxon);
        let sim = blessings(&basics)
            .into_iter()
            .fold(Scenario::new(field), |scenario, (effect, stay)| {
                scenario.food_gives(effect, stay)
            });
        let sim = sim
            .gold(Gold {
                carried: gold,
                stored: 0,
            })
            .factions(Factions {
                kurzick,
                luxon_max: 10_000,
                kurzick_max: 10_000,
                ..Factions::default()
            })
            .start();
        {
            let session = Session::new(&sim, Control::new(), 1, |_| {});
            take_blessing(&session, at, Faction::Luxon).unwrap();
        }
        sim
    }

    fn left(sim: &Sim) -> (u32, bool) {
        let effects = sim.effects(Member::Player).unwrap();
        let is_blessed = effects.iter().any(|it| it.skill == SkillId(1946));
        (sim.world(|world| world.gold().carried), is_blessed)
    }

    /// https://wiki.guildwars.com/wiki/Luxon_Priest: 100 gold, and 50 before for somebody who has more points of the Kurzicks
    #[test]
    fn a_priest_sells_the_blessing_and_wants_a_bribe_from_the_other_side() {
        assert_eq!(left(&asks(120, 0)), (20, true));
        assert_eq!(left(&asks(90, 0)), (90, false));
        assert_eq!(left(&asks(160, 500)), (10, true));
        // The bribe is gone then
        assert_eq!(left(&asks(120, 500)), (70, false));
    }
}

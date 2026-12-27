//! Foes that a recording only showed running or fighting. Nobody knows where they stand in peace, but a map without them has too few.

use std::collections::BTreeMap;

use gw_core::math;
use gw_record::world::{Group, MapSeen, Running, Spawn};

use super::camps::Camp;

/// Those of a group stand this close together, as where recordings are read.
const NEIGHBOURS: f32 = 600.0;

/// The groups of a map in one mode, with those foes in them. Each is put where it was first seen, a guess: into the group next to
/// it that it does not fight, or into a new one with others like it.
pub fn groups(seen: &MapSeen, camps: &BTreeMap<u32, Camp>, is_hard: bool) -> Vec<Group> {
    let mut groups: Vec<_> = seen
        .groups
        .iter()
        .filter(|group| group.hard == is_hard)
        .cloned()
        .collect();
    let fight = |one: u32, other: u32| match (camps.get(&one), camps.get(&other)) {
        (Some(one), Some(other)) => one.fights.contains(&other.number),
        _ => false,
    };
    for foe in of_only_visit(seen, is_hard) {
        let away = |it: &Spawn| math::hypot((it.x - foe.x) as f32, (it.y - foe.y) as f32);
        let near = groups.iter_mut().filter_map(|group| {
            let away = group.foes.iter().map(away).min_by(f32::total_cmp)?;
            let fits = !group.foes.iter().any(|it| fight(it.model, foe.model));
            (fits && away <= NEIGHBOURS).then_some((away, group))
        });
        let place = Spawn {
            model: foe.model,
            name: None,
            level: foe.level,
            x: foe.x,
            y: foe.y,
            plane: foe.plane,
            looks: 0,
            walking: false,
            appeared: false,
            player: None,
            wave: 0,
        };
        match near.min_by(|one, other| one.0.total_cmp(&other.0)) {
            Some((_, group)) => group.foes.push(place),
            None => {
                let last = groups.iter().map(|group| group.number).max();
                groups.push(Group {
                    number: last.unwrap_or_default() + 1,
                    hard: is_hard,
                    x: foe.x as f32,
                    y: foe.y as f32,
                    varies: 0.0,
                    seen: 1,
                    of: 1,
                    sizes: BTreeMap::new(),
                    kinds: BTreeMap::new(),
                    way: Vec::new(),
                    speeds: BTreeMap::new(),
                    watched: 0,
                    foes: vec![place],
                });
            }
        }
    }
    groups
}

/// Those of a map that was visited once in this mode. With several visits, the others have shown where these foes stand.
pub fn of_only_visit(seen: &MapSeen, is_hard: bool) -> Vec<&Running> {
    let mut visits = seen.visits.iter().filter(|visit| visit.hard == is_hard);
    match (visits.next(), visits.next()) {
        (Some(only), None) => {
            let running = seen.running.iter();
            running.filter(|foe| foe.visit == only.id).collect()
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gw_record::world::Visit;

    fn foe(model: u32, x: i32) -> Running {
        Running {
            visit: "a".into(),
            model,
            level: 24,
            x,
            y: 0,
            plane: 0,
        }
    }

    /// As on Jaya Bluffs: yetis came with their boss, and next to them were the Sensali that they fight.
    #[test]
    fn a_running_foe_joins_the_next_group_that_it_does_not_fight() {
        let camp = |number, fights| Camp {
            number,
            fights: vec![fights],
        };
        let camps = BTreeMap::from([(1, camp(2, 3)), (2, camp(3, 2))]);
        let visit = |id: &str| Visit {
            id: id.into(),
            hard: true,
        };
        let mut seen = MapSeen {
            visits: vec![visit("a")],
            running: vec![foe(1, 0), foe(2, 100), foe(1, 500), foe(1, 1_500)],
            ..MapSeen::default()
        };
        let made = groups(&seen, &camps, true);
        let places = |it: &Group| it.foes.iter().map(|it| (it.model, it.x)).collect();
        let places: Vec<Vec<_>> = made.iter().map(places).collect();
        assert_eq!(
            places,
            [vec![(1, 0), (1, 500)], vec![(2, 100)], vec![(1, 1_500)]]
        );
        assert!(made.iter().map(|it| it.number).eq([1, 2, 3]));
        seen.visits.push(visit("b"));
        assert_eq!(groups(&seen, &camps, true), []);
    }
}

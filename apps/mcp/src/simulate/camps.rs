//! Which foes of a map fight each other.

use gw_record::world::{KnownKind, Rivals};

/// Those without rivals.
const NO_RIVALS: u32 = 1;
/// The simulation can tell so many apart. No map comes near it.
const MOST: usize = 30;

/// The camp of a foe, and those that it fights.
#[derive(Clone, Debug, PartialEq)]
pub struct Camp {
    pub number: u32,
    pub fights: Vec<u32>,
}

/// One for each of these foes, in the same order.
pub fn camps(foes: &[(String, Option<KnownKind>)], rivals: &[Rivals]) -> Vec<Camp> {
    // Foes that the same rows are about are of one camp
    let about = |(name, foe): &(String, Option<KnownKind>)| -> Vec<(bool, bool)> {
        let of_pair = |pair: &Rivals| {
            let one = pair.one.fits(name, foe.as_ref());
            let other = pair.other.as_ref();
            let other = other.map_or(!one, |it| it.fits(name, foe.as_ref()));
            (one, other)
        };
        rivals.iter().map(of_pair).collect()
    };
    let rows: Vec<_> = foes.iter().map(about).collect();
    let mut kinds: Vec<&Vec<(bool, bool)>> = Vec::new();
    for row in &rows {
        if !kinds.contains(&row) && kinds.len() < MOST {
            kinds.push(row);
        }
    }
    let fight = |a: &[(bool, bool)], b: &[(bool, bool)]| {
        let mut pairs = a.iter().zip(b);
        a != b && pairs.any(|(a, b)| a.0 && b.1 || a.1 && b.0)
    };
    let number = |place: usize| place as u32 + NO_RIVALS + 1;
    let camp = |row: &Vec<(bool, bool)>| {
        let own = kinds.iter().position(|it| *it == row);
        let others = kinds.iter().enumerate();
        let fights = others.filter(|(_, other)| fight(row, other));
        let fights: Vec<_> = fights.map(|(place, _)| number(place)).collect();
        match own.filter(|_| !fights.is_empty()) {
            Some(place) => Camp {
                number: number(place),
                fights,
            },
            None => Camp {
                number: NO_RIVALS,
                fights: Vec::new(),
            },
        }
    };
    rows.iter().map(camp).collect()
}

#[cfg(test)]
mod tests {
    use gw_record::world::Whom;

    use super::*;

    fn foe(name: &str, creature: &str) -> (String, Option<KnownKind>) {
        let known = KnownKind {
            creature: Some(creature.into()),
            ..KnownKind::default()
        };
        (name.into(), Some(known))
    }

    fn pair(one: &str, other: Option<&str>) -> Rivals {
        Rivals {
            one: Whom::Kind(one.into()),
            other: other.map(|it| Whom::Kind(it.into())),
        }
    }

    fn fight(camps: &[Camp], one: usize, other: usize) -> bool {
        camps[one].fights.contains(&camps[other].number)
    }

    #[test]
    fn foes_fight_those_that_a_row_names_and_nobody_else() {
        let foes = [
            foe("Kappa", "Kappa"),
            foe("Mantid Drone", "Insect"),
            foe("Sensali Claw", "Tengu"),
            foe("Longhair Yeti", "Ogre"),
        ];
        let rows = [pair("kappa", Some("Mantid")), pair("Ogre", Some("Tengu"))];
        let camps = camps(&foes, &rows);
        for (one, other) in [(0, 1), (1, 0), (2, 3), (3, 2)] {
            assert!(fight(&camps, one, other), "{one} {other}");
        }
        for (one, other) in [(0, 2), (0, 3), (1, 2), (0, 0)] {
            assert!(!fight(&camps, one, other), "{one} {other}");
        }
    }

    /// Silent Surf: the Afflicted and the Outcasts fight each other and all others.
    #[test]
    fn some_foes_fight_all_others_of_a_map() {
        let foes = [
            foe("Afflicted Warrior", "Shiro'ken"),
            foe("Afflicted Monk", "Shiro'ken"),
            foe("Outcast Assassin", "Human"),
            foe("Naga Warrior", "Naga"),
            foe("Oni", "Oni"),
        ];
        let camps = camps(&foes, &[pair("Afflicted", None), pair("Outcast", None)]);
        assert!(fight(&camps, 0, 2) && fight(&camps, 0, 3) && fight(&camps, 4, 2));
        assert!(!fight(&camps, 0, 1) && !fight(&camps, 3, 4));
    }

    /// Rhea's Crater, where the Outcasts killed four of their own bosses in the simulation.
    #[test]
    fn a_boss_is_of_the_army_that_it_belongs_to() {
        let of = |name: &str, army: &str| {
            let mut foe = foe(name, "Human");
            foe.1.as_mut().unwrap().armies = vec![army.into()];
            foe
        };
        let foes = [
            foe("Outcast Assassin", "Human"),
            of("Lorelle Jade Cutter", "Outcasts"),
            foe("Oni", "Oni"),
            of("Mantid Nymph", "Charr Homelands wildlife"),
            foe("Charr Hunter", "Charr"),
        ];
        let rows = [pair("Outcast", None), pair("Charr", Some("Insect"))];
        let camps = camps(&foes, &rows);
        assert!(!fight(&camps, 0, 1) && fight(&camps, 1, 2) && fight(&camps, 2, 1));
        // The land of the Charr is not theirs
        assert_eq!(camps[3], camps[2]);
    }

    /// Sunqua Vale: https://wiki.guildwars.com/wiki/Sunqua_Vale#Notes
    #[test]
    fn a_whole_name_is_no_other_foe() {
        let foes = [
            "Mantid Monitor",
            "Mantid Monitor Hatchling",
            "Mantid Drone Hatchling",
            "Mantid Drone",
        ];
        let foes = foes.map(|name| foe(name, "Insect"));
        let row = |name: &str| Rivals {
            one: Whom::Name(name.into()),
            other: Some(Whom::Name("Mantid Monitor".into())),
        };
        let rows = [
            row("Mantid Drone Hatchling"),
            row("Mantid Monitor Hatchling"),
        ];
        let camps = camps(&foes, &rows);
        assert!(fight(&camps, 0, 1) && fight(&camps, 0, 2) && fight(&camps, 1, 0));
        assert!(!fight(&camps, 1, 2) && !fight(&camps, 3, 0) && !fight(&camps, 3, 1));
    }
}

//! The farms that were unfinished or not proven in the original, each on a made-up piece of its area. As in [`super::farms`],
//! they cannot show that the build survives, or that real foes behave like this.

use super::farms::{Area, bot, is_dead, play_farm, upkept, used};
use super::own_farms_2::ends_well;
use super::*;

/// When a skill was used.
fn uses(sim: &Sim, id: u32) -> Vec<std::time::Duration> {
    let used = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::SkillUsed { skill, .. } if skill.0 == id => Some(entry.at),
        _ => None,
    });
    used.collect()
}

// Feathers with an assassin. The maps, skills and models are from GWA2_ID_Maps.au3, GWA2_ID_Skills.au3 and FeathersSin.au3

const SEITUNG_HARBOR: MapId = MapId(250);
const ONSLAUGHT: u32 = 1754;
const SHROUD_OF_DISTRESS: u32 = 1031;
const WAY_OF_PERFECTION: u32 = 1028;
const EREMITES_ATTACK: u32 = 1485;
const CHILLING_VICTORY: u32 = 1539;

/// Groups near three of the places. How long skills last is made up.
fn sensali_with(count: u32, player: Character) -> Scenario {
    let area = Area {
        outpost: (SEITUNG_HARBOR, at(17_300., 16_500.)),
        out: at(16_800., 17_550.),
        area: (MapId(196), at(10_300., -13_000.)),
        back: at(10_970., -13_360.),
    };
    let sensali = |x, y, model| {
        let sensali = Foe::at(x, y).model(ModelId(model)).damage(2);
        sensali.drops(Stuff::gold(10))
    };
    let attack = |id| {
        let attack = SimSkill::damage(id, 100);
        attack.around(range::AREA).range(range::ADJACENT)
    };
    area.scenario(|map| match count {
        0 => map,
        count => map
            .group(count, sensali(-472., -4_342., 3995))
            .group(count, sensali(-5_042., -6_638., 3997))
            .group(count, sensali(-12_500., 4_000., 3999)),
    })
    .player(player.professions(Profession::Assassin, Some(Profession::Dervish)))
    .knows(attack(EREMITES_ATTACK))
    .knows(attack(CHILLING_VICTORY).adrenaline(100))
    .knows(upkept(ONSLAUGHT, 12, 10))
    .knows(upkept(SHROUD_OF_DISTRESS, 60, 45))
    .knows(upkept(WAY_OF_PERFECTION, 60, 30))
}

fn assassin(energy: u32) -> Character {
    Character::new().health(3_000).energy(energy).damage(60)
}

fn sensali() -> Scenario {
    sensali_with(3, assassin(200))
}

#[test]
fn both_feathers_with_an_assassin_kill_every_group() {
    for name in ["feathers_sin", "feathers_sin_fast"] {
        let sim = play_farm(name, sensali());
        assert_eq!(map_of(&sim), SEITUNG_HARBOR);
        let state = sim.world(|world| (world.gold().carried, world.weapon_set()));
        assert_eq!((is_dead(&sim), state), (9, (90, WeaponSet::new(4))));

        // Onslaught to run faster, and the defense only from the first fight on
        let used = used(&sim);
        assert_eq!(used[..2], [ONSLAUGHT; 2]);
        let first_defense = uses(&sim, SHROUD_OF_DISTRESS)[0];
        assert!(first_defense < uses(&sim, EREMITES_ATTACK)[0]);
        assert!(!uses(&sim, CHILLING_VICTORY).is_empty());
        // Then without a gap, also on the way
        for pair in uses(&sim, WAY_OF_PERFECTION).windows(2) {
            let pause = pair[1] - pair[0];
            assert!(
                pause < ms(60_000) && pause > ms(54_000),
                "{name}: {pause:?}"
            );
        }
    }
}

/// The first fight takes all energy, and it only comes back slowly.
fn long_fights() -> Scenario {
    sensali_with(3, assassin(60).damage(10))
}

#[test]
fn feathers_sin_rests_until_it_has_energy_or_sensali_come_and_the_fast_one_does_not() {
    // Both do the same up to the first rest
    let fast = play_farm("feathers_sin_fast", long_fights()).commands();
    let slow = play_farm("feathers_sin", long_fights()).commands();
    let pairs = fast.iter().zip(&slow);
    let (fast, slow) = pairs
        .into_iter()
        .find(|(fast, slow)| slow.0 - fast.0 > ms(100))
        .unwrap();
    let (began, rest) = (fast.0, slow.0 - fast.0);
    assert!(rest > ms(3_000) && rest < ms(31_000), "{rest:?}");

    let comes = |world: &mut World| {
        let me = world.player().unwrap().position;
        world.add_foe(Foe::at(me.x + 1_100., me.y).model(ModelId(3995)));
    };
    let moment = began + ms(1_000);
    let sim = play_farm("feathers_sin", long_fights().at(moment, comes));
    let commands = sim.commands();
    let next = commands.iter().find(|(at, _)| *at > moment).unwrap().0;
    assert!(next < moment + ms(1_000), "{next:?} after {moment:?}");
    assert_eq!(is_dead(&sim), 10);
}

#[test]
fn feathers_with_an_assassin_fail_without_sensali_or_when_they_do_not_die() {
    let tireless = assassin(200).health(90_000).damage(0);
    for (count, player, why) in [
        (0, assassin(200), "there are no sensali"),
        (3, tireless, "the time is over"),
    ] {
        let mut scenario = sensali_with(count, player);
        if count > 0 {
            // So nothing hurts them
            scenario = scenario.at(ms(0), |world| {
                world.lose_next_of(u32::MAX, |command| {
                    matches!(command, Command::UseSkill { .. })
                });
            });
        }
        let sim = scenario.start();
        let run = play_on(&bot("feathers_sin"), &sim);
        assert!(run.error().contains(why), "{}", run.error());
        assert_eq!(map_of(&sim), SEITUNG_HARBOR);
    }
}

#[test]
fn feathers_with_an_assassin_end_well_when_they_are_interrupted() {
    let parts = [0.15, 0.3, 0.6, 0.9];
    ends_well("feathers_sin", SEITUNG_HARBOR, sensali, &parts);
    ends_well("feathers_sin_fast", SEITUNG_HARBOR, sensali, &[0.3, 0.6]);
}

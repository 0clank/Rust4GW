//! Lightbringer & Sunspear of bots/titles and Zodiac of bots/farms, as in `farms`.

use super::farms::*;
use super::*;

// Lightbringer & Sunspear. The maps and skills are from GWA2_ID_Maps.au3 and GWA2_ID_Skills.au3

const REMAINS_OF_SAHLAHJA: MapId = MapId(545);
const SULFUROUS_WASTES: MapId = MapId(444);
const LIGHTBRINGER: &str = "titles/lightbringer_sunspear";
const STRIKE: u32 = 1439;
const SMASH: u32 = 1440;
const SIEGE: u32 = 1441;
const TUNNEL: u32 = 1442;
const BITE: u32 = 1862;
const WAIL: u32 = 1865;
/// Tome and light, whose model is made up.
const BUNDLE: ModelId = ModelId(9_001);

/// What the skills do here is made up.
fn wurm() -> [SimSkill; 7] {
    [
        SimSkill::damage(STRIKE, 60)
            .activation(ms(0))
            .recharge(ms(0)),
        SimSkill::damage(SMASH, 100)
            .adrenaline(130)
            .around(range::NEARBY),
        SimSkill::damage(BITE, 100),
        SimSkill::damage(SIEGE, 100)
            .range(range::LONGBOW)
            .recharge(ms(20_000)),
        at_once(TUNNEL).recharge(ms(15_000)),
        at_once(1438),
        SimSkill::revive(WAIL).recharge(ms(3_000)),
    ]
}

/// One group at most of the points, and at the last one the bosses.
const PLACES: [(f32, f32); 12] = [
    (-800., 12_000.),
    (-3_000., 10_900.),
    (-5_500., 11_250.),
    (-13_250., 6_750.),
    (-22_000., 9_000.),
    (-22_000., -1_200.),
    (-21_500., -6_000.),
    (-19_500., -9_500.),
    (-23_000., -10_600.),
    (-22_800., -13_500.),
    (-19_500., -13_100.),
    (-18_000., -13_100.),
];

fn wastes(heroes: u32, can_enter: bool) -> Scenario {
    let area = Area {
        outpost: (REMAINS_OF_SAHLAHJA, at(1_500., -3_500.)),
        out: at(2_200., -4_900.),
        area: (SULFUROUS_WASTES, at(-700., 15_500.)),
        back: at(-700., 17_500.),
    };
    let bundle = || Stuff::new(BUNDLE).bundle();
    let edge = |y| Edge {
        y,
        left: -30_000.,
        right: 5_000.,
    };
    // The wurm is found by the way to it
    let everywhere = Trapezoid {
        plane: 0,
        top: edge(20_000.),
        bottom: edge(-20_000.),
    };
    let scenario = area.scenario(|map| {
        let map = map
            .ground(Ground::drawn(&[""]).trapezoid(everywhere))
            .npc(Npc::at(-660., 16_000.))
            .npc(Npc::at(-20_600., 7_270.))
            .object(at(-615., 13_450.), move |world| {
                if can_enter {
                    world.change_skills(&wurm());
                }
            })
            .item(at(-21_300., -14_050.), bundle())
            .item(at(-18_180., -13_500.), bundle());
        PLACES.iter().fold(map, |map, (x, y)| {
            // Long enough for some adrenaline
            let foe = Foe::at(*x, *y).health(1_500).damage(5);
            map.group(3, foe.drops(Stuff::gold(10)))
        })
    });
    let scenario = scenario.player(Character::new().health(2_000));
    (1..=heroes).fold(scenario, |scenario, id| {
        let hero = wurm()
            .into_iter()
            .fold(Character::new().health(2_000), Character::skill);
        scenario.hero(HeroId(id), hero)
    })
}

fn sent(sim: &Sim, wanted: impl Fn(&Command) -> bool) -> usize {
    let commands = sim.commands();
    commands.iter().filter(|(_, sent)| wanted(sent)).count()
}

#[test]
fn the_wastes_are_cleared_on_wurms() {
    let sim = play_farm(LIGHTBRINGER, wastes(7, true));
    assert_eq!(map_of(&sim), REMAINS_OF_SAHLAHJA);
    let gold = sim.world(|world| world.gold().carried);
    assert_eq!((is_dead(&sim), gold), (36, 360));
    let used = used(&sim);
    for skill in [STRIKE, SMASH, BITE, SIEGE, TUNNEL] {
        assert!(used.contains(&skill), "{skill}");
    }
    let dialogs = sim
        .commands()
        .into_iter()
        .filter_map(|(_, sent)| match sent {
            Command::Dialog(dialog) => Some(dialog.0),
            _ => None,
        });
    assert_eq!(dialogs.collect::<Vec<_>>(), [0x83, 0x85, 0x85]);
    // Once for the tome and once for the bosses
    assert!(sent(&sim, |sent| *sent == Command::DropBundle) >= 2);
    let tunnel =
        |sent: &Command| matches!(sent, Command::UseHeroSkill { slot, .. } if slot.number() == 5);
    assert!(sent(&sim, tunnel) >= 7);
}

#[test]
fn the_wastes_need_a_wurm() {
    let sim = wastes(7, false).start();
    let run = play_on(&bot(LIGHTBRINGER), &sim);
    assert!(run.error().contains("the skills of the wurm"), "{run:?}");
    assert_eq!(is_dead(&sim), 0);
    assert_eq!(map_of(&sim), REMAINS_OF_SAHLAHJA);
}

#[test]
fn the_wastes_are_given_up_with_one_hero_left() {
    let sim = wastes(1, true).start();
    let run = play_on(&bot(LIGHTBRINGER), &sim);
    assert!(run.error().contains("nearly the whole party"), "{run:?}");
}

#[test]
fn heroes_revive_the_player_in_the_wastes() {
    for moment in [60, 150, 300] {
        let scenario = wastes(7, true).at(ms(moment * 1_000), |world| world.kill_player());
        let sim = play_farm(LIGHTBRINGER, scenario);
        let revived = |entry: &Entry| matches!(entry.what, Happened::Revived(_));
        assert!(sim.log().iter().any(revived), "{moment}");
        assert_eq!(is_dead(&sim), 36 + 1, "{moment}");
    }
}

#[test]
fn the_wastes_end_well_when_it_is_interrupted() {
    let length = now(&play_farm(LIGHTBRINGER, wastes(7, true)));
    for part in 1..10 {
        let moment = length * part / 10;
        let control = Control::new();
        let button = control.clone();
        let sim = wastes(7, true).at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(LIGHTBRINGER), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        assert!(now(&sim) - moment < ms(1_000), "stop at {moment:?}");

        let sim = wastes(7, true)
            .at(moment, |world| world.kill_party())
            .start();
        let run = play_on(&bot(LIGHTBRINGER), &sim);
        let error = run.error();
        let expected = error.contains("died") || error.contains("whole party");
        assert!(expected, "{moment:?}: {error}");
        assert!(now(&sim) - moment < ms(60_000), "wipe at {moment:?}");
        assert_eq!(map_of(&sim), REMAINS_OF_SAHLAHJA);
    }
}

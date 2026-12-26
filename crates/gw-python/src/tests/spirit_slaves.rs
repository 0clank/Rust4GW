//! Spirit Slaves of bots/farms, as in `farms`. The slaves come in waves here, and die some time after they have found the player.

use std::time::Duration;

use super::farms::*;
use super::*;

pub const BONE_PALACE: MapId = MapId(438);
const JOKOS_DOMAIN: MapId = MapId(437);
pub const RAVINES: MapId = MapId(441);
const SLAVES: &str = "spirit_slaves";
const CHANNELING: u32 = 38;
const VENGEFUL_WAS_KHANHEI: u32 = 790;
const GREAT_DWARF_ARMOR: u32 = 2220;
/// A skill of the wurm. The ID is made up, the slot is that of the original.
const WURM_FASTER: u32 = 1_500;

const BOTTOM: Position = Position::new(-8_500., -6_400.);
const TOP: Position = Position::new(-8_900., -4_600.);

fn slave(at: Position, number: u32) -> Foe {
    // Close together, as the bot waits for
    let place = at.towards(number as f32, 60.);
    Foe::at(place.x, place.y)
        .damage(1)
        .notices(1_300.)
        .drops(Stuff::gold(1))
}

/// Where the player waits for the next slaves, and what comes when it is there again. The first ones are there from the beginning,
/// and before the fourth group it does not come back.
const SPOT: Position = Position::new(-7_465., -7_900.);
const NEXT: [&[Position]; 4] = [&[], &[BOTTOM, TOP], &[BOTTOM, TOP], &[TOP]];

/// One slave near the player dies each second, if they `die`. `came` counts the visits to the spot.
fn go_on(world: &mut World, mut came: usize, was_there: bool, die: bool) {
    let me = world.player();
    let is_there = me
        .as_ref()
        .is_some_and(|me| me.position.distance_to(SPOT) < 100.);
    if let Some(me) = me {
        let foes = world.foes();
        let living = |foe: &&Agent| !foe.has_no_health() && foe.distance_to(&me) < 1_000.;
        if me.position.y > 0. {
            // Not in the ravines
            came = 0;
        } else if let Some(foe) = foes.iter().find(living).filter(|_| die) {
            world.kill(foe.id);
        }
        if is_there && !was_there && came < NEXT.len() {
            for place in NEXT[came] {
                (0..8).for_each(|number| world.add_foe(slave(*place, number)));
            }
            came += 1;
        }
    }
    world.after(ms(1_000), move |world| go_on(world, came, is_there, die));
}

pub fn ravines(fill: impl Fn(Map) -> Map) -> Scenario {
    ravines_where(fill, true)
}

/// Whether the slaves `die` by themselves, or somebody has to kill them.
pub fn ravines_where(fill: impl Fn(Map) -> Map, die: bool) -> Scenario {
    let palace = Map::outpost(BONE_PALACE, at(-14_300., 7_000.));
    let palace = palace.exit(at(-14_800., 3_400.), JOKOS_DOMAIN, at(-14_000., 2_600.));
    let faster = upkept(WURM_FASTER, 5, 10);
    let edge = |y| Edge {
        y,
        left: -20_000.,
        right: 5_000.,
    };
    let everywhere = Trapezoid {
        plane: 0,
        top: edge(25_000.),
        bottom: edge(0.),
    };
    let domain = Map::explorable(JOKOS_DOMAIN, at(-14_000., 2_600.))
        .ground(Ground::drawn(&[""]).trapezoid(everywhere))
        .object(at(-10_950., 4_300.), move |world| {
            let nothing = SimSkill::new(0, Effect::Nothing);
            let mut bar = vec![nothing; 4];
            bar.push(faster.clone());
            world.change_skills(&bar);
        })
        .foe(Foe::at(-8_400., 11_500.).damage(1))
        .exit(at(-4_500., 21_000.), RAVINES, at(-10_300., -11_000.));
    let area = Map::explorable(RAVINES, at(-10_300., -11_000.)).exit(
        at(-10_650., -11_300.),
        JOKOS_DOMAIN,
        at(-4_500., 19_900.),
    );
    let player = Character::new()
        .professions(Profession::Ritualist, Some(Profession::Mesmer))
        .health(2_000)
        .energy(100);
    Scenario::new(palace)
        .map(domain)
        .map(fill(area))
        .player(player)
        .knows(upkept(CHANNELING, 45, 20))
        .knows(upkept(GREAT_DWARF_ARMOR, 40, 30))
        .knows(upkept(VENGEFUL_WAS_KHANHEI, 9, 8))
        .at(ms(1_000), move |world| go_on(world, 0, false, die))
}

pub fn slaves(map: Map) -> Map {
    (0..8).fold(map, |map, number| map.foe(slave(BOTTOM, number)))
}

pub fn slaves_with_shrine() -> Scenario {
    ravines(|map| slaves(map).shrine(at(-9_700., -10_900.)))
}

#[test]
fn slaves_are_killed_in_four_rounds() {
    let sim = play_farm(SLAVES, ravines(slaves));
    assert_eq!(map_of(&sim), BONE_PALACE);
    assert_eq!(arrivals(&sim, RAVINES), 4);
    // 8 in the first wave of a round, and then 16, 16 and 8
    assert_eq!(is_dead(&sim), 4 * 48);
    assert_eq!(sim.world(|world| world.gold().carried), 4 * 48);
    assert!(!when_used(&sim, WURM_FASTER).is_empty());
    let weapons = when_used(&sim, VENGEFUL_WAS_KHANHEI);
    assert!(weapons.len() >= 20);
    // Never earlier than after 9 seconds
    assert!(weapons.windows(2).all(|pair| pair[1] - pair[0] > ms(9_000)));
}

#[test]
fn slaves_fail_with_the_reason_if_none_come() {
    let sim = ravines(|map| map).start();
    let run = play_on(&bot(SLAVES), &sim);
    assert!(run.error().contains("Destroy the Ungrateful Slaves"));
    assert_eq!(map_of(&sim), BONE_PALACE);
}

#[test]
fn slaves_need_the_wurm() {
    fn take_it(world: &mut World) {
        (0..60).for_each(|id| world.take_away(AgentId(id)));
        world.after(ms(500), take_it);
    }
    let sim = ravines(slaves).at(ms(0), take_it).start();
    let run = play_on(&bot(SLAVES), &sim);
    assert!(
        run.error().contains("the object to use is not there"),
        "{run:?}"
    );
}

#[test]
fn slaves_go_on_after_a_revival() {
    // In the second round, which goes from 403 s to 674 s, between the first and the second wave
    let round = ms(450_000);
    let sim = play_farm(
        SLAVES,
        slaves_with_shrine().at(round, |world| world.kill_player()),
    );
    // The player and 4 rounds, one of which was not finished
    let dead = is_dead(&sim);
    assert!((3 * 48 + 1..4 * 48).contains(&dead), "{dead}");
    assert_eq!(arrivals(&sim, RAVINES), 4);
}

#[test]
fn slaves_end_well_when_it_is_interrupted() {
    interrupt_slaves(SLAVES, |scenario| scenario);
}

/// Presses stop and kills the player at many moments, once each.
pub fn interrupt_slaves(name: &str, change: impl Fn(Scenario) -> Scenario) {
    let length = now(&play_farm(name, change(slaves_with_shrine())));
    let mut deaths = 0;
    for part in 1..12 {
        let moment = length * part / 12;
        let control = Control::new();
        let button = control.clone();
        let sim = change(slaves_with_shrine())
            .at(moment, move |_| button.stop())
            .start();
        let run = play_with(&bot(name), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        assert!(now(&sim) - moment < ms(1_000), "stop at {moment:?}");

        // Without a shrine nobody is revived
        let sim = change(ravines(slaves))
            .at(moment, |world| world.kill_player())
            .start();
        let run = play_on(&bot(name), &sim);
        if let Err(error) = &run.result {
            deaths += 1;
            assert!(error.to_string().contains("the player died"), "{error}");
            let late: Duration = now(&sim) - moment;
            assert!(late < ms(120_000), "{late:?} after dying at {moment:?}");
        }
        assert_eq!(map_of(&sim), BONE_PALACE);
    }
    assert!(deaths >= 5, "{deaths} deaths ended a run");
}

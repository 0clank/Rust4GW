//! Follower and LDOA, as in `farms`. LDOA is the title for a character that gets to level 20 before the Searing.

use super::farms::bot;
use super::*;

// Follower

const FOLLOWER: &str = "utilities/follower";
const CHEST: u32 = 4582;

/// The leader walks east past a group of foes and a chest, and stays at 4000.
fn journey(more: impl FnOnce(Map) -> Map) -> Map {
    let way = [at(100., 0.), at(1_500., 0.), at(4_000., 0.)];
    let foe = Foe::at(4_500., 0.)
        .health(100)
        .damage(1)
        .drops(Stuff::gold(10));
    more(field().companion(way).group(3, foe))
}

/// Begins in the outpost. The leader takes the party out after 10 s.
fn party(map: Map) -> Scenario {
    let fighter = Character::new()
        .health(3_000)
        .skill(SimSkill::damage(39, 100));
    scenario(map)
        .player(fighter)
        .carries(Stuff::lockpicks(5))
        .at(ms(10_000), |world| world.change_map(FIELD))
}

fn count(sim: &Sim, which: impl Fn(&Command) -> bool) -> usize {
    let commands = sim.commands();
    commands.iter().filter(|(_, one)| which(one)).count()
}

fn follows(command: &Command) -> bool {
    matches!(command, Command::FollowPlayer(_))
}

/// Plays until stop is pressed at this time. The follower has no other end.
fn play_until(name: &str, time: u64, scenario: Scenario) -> Sim {
    let control = Control::new();
    let button = control.clone();
    let sim = scenario.at(ms(time), move |_| button.stop()).start();
    let run = play_with(&bot(name), &sim, control);
    let said = run.messages(Level::Error);
    assert_eq!(run.result, Err(Error::Stopped), "{said:?}");
    assert!(now(&sim) < ms(time + 1_000), "{:?}", now(&sim));
    sim
}

#[test]
fn the_follower_goes_where_the_leader_goes_and_fights_and_loots_there() {
    let map = journey(|map| map.chest(at(4_000., 600.), CHEST, [Stuff::gold(100)]));
    let sim = play_until(FOLLOWER, 90_000, party(map));
    assert!(sim.world(|world| world.foes().iter().all(|foe| foe.is_dead())));
    assert_eq!(sim.world(|world| world.gold().carried), 130);
    let me = sim.world(|world| world.player()).unwrap().position;
    assert!(me.distance_to(at(4_000., 0.)) < 300., "{me:?}");
    // Once in the area, and not in the outpost
    assert_eq!(count(&sim, |one| *one == Command::Resign), 1);
    assert!(count(&sim, follows) > 20);
    // Targets are the business of the leader
    assert_eq!(count(&sim, |one| matches!(one, Command::CallTarget(_))), 0);
}

#[test]
fn the_follower_leaves_a_fight_when_the_leader_goes_on() {
    // Nobody gets this one down
    let map = field()
        .companion([at(100., 0.)])
        .foe(Foe::at(700., 0.).health(1_000_000).damage(1));
    let scenario = party(map).at(ms(30_000), |world| {
        let leader = world.companions()[0].id;
        world.send_companion(leader, Some(at(0., 6_000.)));
    });
    let sim = play_until(FOLLOWER, 70_000, scenario);
    let me = sim.world(|world| world.player()).unwrap().position;
    assert!(me.y > 5_500., "{me:?}");
}

#[test]
fn the_follower_goes_on_after_dying_and_on_the_next_map() {
    let back = party(journey(|map| map))
        .at(ms(20_000), |world| world.kill_player())
        .at(ms(40_000), |world| world.change_map(GATE))
        .at(ms(60_000), |world| world.change_map(FIELD));
    let sim = play_until(FOLLOWER, 120_000, back);
    assert_eq!(count(&sim, |one| *one == Command::Resign), 2);
    assert!(sim.world(|world| world.foes().iter().all(|foe| foe.is_dead())));
}

#[test]
fn the_follower_gives_up_when_there_is_nobody() {
    let sim = scenario(field()).start();
    let run = play_on(&bot(FOLLOWER), &sim);
    assert!(run.error().contains("nobody to follow for 30 minutes"));
    assert!(now(&sim) < ms(31 * 60_000));

    // Alone in the area: it must not resign, which would end it for the player
    let sim = Scenario::new(field()).start();
    let run = play_on(&bot(FOLLOWER), &sim);
    assert!(run.error().contains("nobody to follow for 10 minutes"));
    assert_eq!(sim.commands(), []);

    // The leader has left the game
    let gone = Scenario::new(field().companion([at(100., 0.)])).at(ms(20_000), |world| {
        let leader = world.companions()[0].id;
        world.send_companion(leader, None);
    });
    let sim = gone.start();
    let run = play_on(&bot(FOLLOWER), &sim);
    let error = run.error();
    assert!(error.contains("the leader to come back"), "{error}");
    assert!(now(&sim) < ms(11 * 60_000));
    // It stays where it is, also at the end
    assert_eq!(map_of(&sim), FIELD);
}

#[test]
fn the_follower_stops_at_any_moment() {
    for time in [2_000, 10_500, 12_000, 16_000, 25_000, 32_000, 45_000] {
        play_until(FOLLOWER, time, party(journey(|map| map)));
    }
}

// LDOA. The maps are from GWA2_ID_Maps.au3, the quests from GWA2_ID_Quests.au3, the items from GWA2_ID_Items.au3

const LDOA: &str = "titles/ldoa";
const ASCALON: MapId = MapId(148);
const LAKESIDE: MapId = MapId(146);
const ASHFORD: MapId = MapId(164);
const FOIBLES: MapId = MapId(165);
const FOLLY: MapId = MapId(161);
const CHARR_AT_THE_GATE: QuestId = QuestId(46);
const HAMNET: QuestId = QuestId(1185);
const MESMERS_BURDEN: QuestId = QuestId(71);
const SCEPTER: ModelId = ModelId(6508);
const SHIELD: ModelId = ModelId(6514);
const STONE: ModelId = ModelId(30847);

/// An NPC with these answers: each takes a quest or, as `false`, finishes it.
fn giver(x: f32, y: f32, answers: &[(u32, u32, bool)]) -> Npc {
    let answers = answers.iter().copied();
    answers.fold(Npc::at(x, y), |npc, (dialog, quest, takes)| {
        npc.answer(DialogId(dialog), move |world| match takes {
            true => world.take_quest(QuestId(quest)),
            false => world.end_quest(QuestId(quest)),
        })
    })
}

/// The towns and areas before the Searing, for a mesmer of this level. Hamnet's quest is offered if `has_hamnet`.
fn presearing(level: u8, has_hamnet: bool) -> Scenario {
    let foe = |x, y| Foe::at(x, y).health(60).damage(1);
    // Accepting is 0x8QQQ01 and finishing 0x8QQQ07, for the quests 217, 81, 71, 46 and 1185
    let tydus = giver(11_683., 3_447., &[(0x80_D901, 217, true)]);
    let trainer = giver(
        6_187.,
        4_085.,
        &[
            (0x80_D907, 217, false),
            (0x80_5101, 81, true),
            (0x80_5107, 81, false),
        ],
    );
    let mut hamnet = Vec::new();
    if has_hamnet {
        hamnet.push((0x84_A101, 1185, true));
    }
    let ascalon = Map::outpost(ASCALON, at(9_500., 5_000.))
        .exit(at(7_000., 5_000.), LAKESIDE, at(6_700., 4_800.))
        .exit(at(7_175., 5_229.), LAKESIDE, at(6_700., 4_800.))
        .npc(tydus)
        .npc(giver(5_668., 10_667., &[(0x80_2E01, 46, true)]))
        .npc(giver(10_564., 7_832., &hamnet));
    let mut lakeside = Map::explorable(LAKESIDE, at(6_700., 4_800.))
        .exit(at(-11_444., -6_237.), ASHFORD, at(-11_800., -6_238.))
        .exit(at(-14_000., -19_900.), FOLLY, at(9_000., 18_000.))
        .npc(trainer)
        .npc(giver(2_885., 7_638., &[(0x80_4701, 71, true)]))
        .foe(foe(4_207., -3_300.))
        .group(3, foe(-3_753., 11_500.));
    for y in [-5_500., -4_200., -2_900., -1_300., -300.] {
        lakeside = lakeside.foe(foe(-9_500., y));
    }
    let ashford = Map::outpost(ASHFORD, at(-11_800., -6_238.)).exit(
        at(-11_037., -6_240.),
        LAKESIDE,
        at(-10_900., -6_200.),
    );
    let folly = Map::explorable(FOLLY, at(9_000., 18_000.))
        .exit(at(320., 7_950.), FOIBLES, at(356., 8_200.))
        .group(3, foe(2_900., 3_800.));
    let foibles =
        Map::outpost(FOIBLES, at(356., 8_200.)).exit(at(500., 7_300.), FOLLY, at(700., 7_000.));
    let player = Character::new()
        .professions(Profession::Mesmer, None)
        .level(level)
        .health(500)
        .skill(SimSkill::damage(39, 60).energy(0));
    Scenario::new(ascalon)
        .map(lakeside)
        .map(ashford)
        .map(folly)
        .map(foibles)
        .player(player)
}

fn stone() -> Stuff {
    let sickness = gw_data::SKILLS.id("SUMMONING_SICKNESS").unwrap();
    Stuff::new(STONE).lasting().effect(sickness, ms(600_000))
}

fn new_character() -> Scenario {
    let scepter = Stuff::new(SCEPTER).kind(22);
    presearing(1, true).bonus([scepter, Stuff::new(SHIELD).kind(24), stone()])
}

fn arrivals(sim: &Sim, map: MapId) -> usize {
    let log = sim.log();
    let there = log
        .iter()
        .filter(|entry| entry.what == Happened::Arrived(map));
    there.count()
}

fn answered(sim: &Sim) -> Vec<u32> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Answered { dialog, .. } => Some(dialog.0),
        _ => None,
    })
    .collect()
}

/// Travelling there does not work, as for a character that has never been there.
fn never_been_to(scenario: Scenario, towns: &'static [MapId]) -> Scenario {
    scenario.at(ms(0), move |world| {
        world.lose_next_of(
            u32::MAX,
            move |command| matches!(command, Command::Travel { map, .. } if towns.contains(map)),
        );
    })
}

#[test]
fn ldoa_at_level_1_does_the_first_quests_and_kills_worms() {
    let sim = never_been_to(new_character(), &[ASHFORD]).start();
    let allowed = Allowed {
        summoning_stone: true,
        ..Allowed::default()
    };
    let run = play_allowing(&bot(LDOA), allowed, &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    // Only that the travel was tried twice
    assert_eq!(run.messages(Level::Warning).len(), 1, "{:?}", run.said);
    // Selecting the last one comes before taking it
    let expected = [
        0x80_D901, 0x80_D907, 0x80_5101, 0x80_5107, 0x80_4703, 0x80_4701,
    ];
    assert_eq!(answered(&sim), expected);
    let quests = sim.world(|world| world.quests());
    assert_eq!(quests, [MESMERS_BURDEN]);
    for item in [SCEPTER, SHIELD] {
        let equipped = sim.equipped_item(item).unwrap().unwrap().equipped;
        assert_eq!(equipped & 1, 1);
    }
    assert!(count(&sim, |one| matches!(one, Command::UseItem(_))) >= 3);
    // The one for the trainer, and all worms
    assert_eq!(super::farms::is_dead(&sim), 6);
    assert_eq!(map_of(&sim), ASCALON);

    // The next run goes straight to the worms, and ends with the new level
    sim.world(|world| {
        level_up_when(world, |world| world.foes().iter().any(|foe| foe.is_dead()));
    });
    let run = play_on(&bot(LDOA), &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!(answered(&sim), expected);
    assert_eq!(count(&sim, |one| *one == Command::BonusItems), 1);
    // Not all five. The second one is so close to the first that both are in one fight
    assert_eq!(super::farms::is_dead(&sim) - 6, 2);
}

/// To level 2, once this has happened.
fn level_up_when(world: &mut World, happened: fn(&World) -> bool) {
    if happened(world) {
        return world.set_level(2);
    }
    world.after(ms(100), move |world| level_up_when(world, happened));
}

#[test]
fn ldoa_goes_on_with_the_charr_if_the_first_quests_bring_level_2() {
    let sim = new_character()
        .at(ms(0), |world| {
            level_up_when(world, |world| world.quests().contains(&MESMERS_BURDEN));
        })
        .start();
    let run = play_on(&bot(LDOA), &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(answered(&sim).last(), Some(&0x80_2E01));
    assert_eq!(super::farms::is_dead(&sim), 4);
}

#[test]
fn ldoa_goes_on_without_bonus_items_and_first_quests() {
    // Nobody has anything to offer any more
    let sim = presearing(1, true).start();
    sim.world(|world| {
        world.lose_next_of(u32::MAX, |command| matches!(command, Command::Dialog(_)));
    });
    let run = play_on(&bot(LDOA), &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    let warnings = run.messages(Level::Warning).join(" ");
    assert!(warnings.contains("no bonus weapons"), "{warnings}");
    assert!(warnings.contains("no Igneous Summoning Stone"));
    assert_eq!(super::farms::is_dead(&sim), 6);
}

#[test]
fn ldoa_repeats_charr_at_the_gate_until_level_10() {
    let sim = presearing(2, true).start();
    let run = play_on(&bot(LDOA), &sim);
    assert_eq!(run.result, Ok(()));
    assert_eq!(answered(&sim), [0x80_2E01]);
    assert_eq!(super::farms::is_dead(&sim), 3);
    assert_eq!(map_of(&sim), ASCALON);

    // Done: it is taken again. Not done: it stays
    sim.world(|world| world.finish_quest(CHARR_AT_THE_GATE));
    assert_eq!(play_on(&bot(LDOA), &sim).result, Ok(()));
    assert_eq!(play_on(&bot(LDOA), &sim).result, Ok(()));
    assert_eq!(answered(&sim), [0x80_2E01, 0x80_2E01]);
    let abandoned = Command::AbandonQuest(CHARR_AT_THE_GATE);
    assert_eq!(count(&sim, |one| *one == abandoned), 1);
}

#[test]
fn ldoa_rescues_hamnet_ten_times_in_a_run() {
    let sim = never_been_to(presearing(10, true), &[ASHFORD, FOIBLES]).start();
    let run = play_on(&bot(LDOA), &sim);
    assert_eq!(run.result, Ok(()), "{:?}", run.said);
    assert_eq!(run.steps().len(), 10);
    assert_eq!(sim.world(|world| world.quests()), [HAMNET]);
    // Once on foot, by way of Ashford Abbey
    assert_eq!((arrivals(&sim, ASHFORD), arrivals(&sim, FOLLY)), (1, 11));
    assert_eq!(super::farms::is_dead(&sim), 30);
    assert_eq!(count(&sim, |one| matches!(one, Command::CallTarget(_))), 0);
}

#[test]
fn ldoa_ends_at_level_20_and_is_not_repeated() {
    let sim = presearing(19, true)
        .at(ms(90_000), |world| world.set_level(20))
        .start();
    let run = play_on(&bot(LDOA), &sim);
    assert_eq!(run.result, Ok(()));
    assert!(run.steps().len() < 5, "{:?}", run.steps());

    let run = play_on(&bot(LDOA), &sim);
    assert!(matches!(&run.result, Err(Error::Refused(why)) if why.contains("level 20")));
}

#[test]
fn ldoa_is_not_repeated_on_a_day_without_hamnet() {
    let sim = presearing(12, false).start();
    let run = play_on(&bot(LDOA), &sim);
    assert!(matches!(&run.result, Err(Error::Refused(why)) if why.contains("some days")));
    assert_eq!(arrivals(&sim, LAKESIDE) + arrivals(&sim, FOLLY), 0);
}

#[test]
fn ldoa_fails_for_a_character_that_is_not_before_the_searing() {
    // GWA2_ID_Maps.au3: ID_KAINENG_CENTER. The travel is refused by the game
    let town = Map::outpost(MapId(194), at(0., 0.));
    let sim = Scenario::new(town).start();
    let run = play_on(&bot(LDOA), &sim);
    let error = run.error();
    assert!(error.contains("may not have unlocked"), "{error}");
    assert_eq!(map_of(&sim), MapId(194));
}

#[test]
fn ldoa_flees_with_low_health() {
    // In the middle of a fight, and on the way
    for (level, town, foe) in [
        (2, ASCALON, (-3_640., 10_930.)),
        (2, ASCALON, (3_180., 6_468.)),
        (10, FOIBLES, (2_200., 6_000.)),
    ] {
        let sim = presearing(level, true)
            .at(ms(0), move |world| ambush(world, at(foe.0, foe.1)))
            .start();
        let run = play_on(&bot(LDOA), &sim);
        let error = run.error();
        assert!(
            error.contains("the health was below a third"),
            "{error} {level} {foe:?}"
        );
        assert_eq!(map_of(&sim), town);
        let me = sim.world(|world| world.player()).unwrap();
        assert!(!me.is_dead());
    }
}

/// Foes that hurt a lot, once the player is close to this point.
fn ambush(world: &mut World, near: Position) {
    let is_close = world
        .player()
        .is_some_and(|me| !me.is_dead() && me.position.distance_to(near) < 300.);
    if is_close {
        let me = world.player().unwrap().position;
        world.add_foe(Foe::at(me.x + 50., me.y).health(100_000).damage(120));
        return;
    }
    world.after(ms(100), move |world| ambush(world, near));
}

#[test]
fn ldoa_ends_well_when_it_is_interrupted() {
    let cases: [(MapId, fn() -> Scenario); 3] = [
        (ASCALON, new_character),
        (ASCALON, || presearing(5, true)),
        (FOIBLES, || presearing(15, true)),
    ];
    for (town, scenario) in cases {
        let sim = super::farms::play_farm(LDOA, scenario());
        let length = now(&sim).min(ms(200_000));
        let mut deaths = 0;
        for part in 1..8 {
            let moment = length * part / 8;
            play_until(LDOA, moment.as_millis() as u64, scenario());

            let sim = scenario().at(moment, World::kill_player).start();
            if let Err(error) = play_on(&bot(LDOA), &sim).result {
                deaths += 1;
                let text = error.to_string();
                let expected = text.contains("the player died") || text.contains("did not get");
                assert!(expected, "{moment:?}: {text}");
                let late = now(&sim) - moment;
                assert!(late < ms(60_000), "{late:?} after dying at {moment:?}");
            }
            let map = map_of(&sim);
            assert!([town, ASCALON, ASHFORD].contains(&map), "{map:?}");
        }
        assert!(deaths >= 2, "{deaths} deaths ended a run");
    }
}

//! The single steps that scripts of farms are made of.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::cell::Cell;
use std::time::Duration;

use common::*;
use gw_core::*;
use gw_engine::farm::*;
use gw_engine::{Exceptions, LootRules, Looter, MoveOptions};
use gw_sim::*;

const OUTPOST: MapId = MapId(4);

fn slot(number: u8) -> SkillSlot {
    SkillSlot::new(number).unwrap()
}

fn first() -> HeroIndex {
    HeroIndex::new(1).unwrap()
}

/// One foe that never notices anyone, also not somebody who stands on it.
fn quiet_foe(x: f32) -> Foe {
    Foe::at(x, 0.0).health(9_000).notices(-1.0)
}

fn play_with(skill: SimSkill, map: Map) -> Sim {
    let player = Character::new().health(9_000).skill(skill);
    scenario(map).player(player).start()
}

fn id_of_foe(sim: &Sim) -> AgentId {
    sim.world(|world| world.foes())[0].id
}

fn is_skill(command: &Command) -> bool {
    matches!(command, Command::UseSkill { .. })
}

fn is_move(command: &Command) -> bool {
    matches!(command, Command::Move(_))
}

// Skills

#[test]
fn a_skill_is_done_when_it_recharges() {
    let sim = play_with(SimSkill::damage(39, 1), field().foe(quiet_foe(900.0)));
    let (session, foe) = (session(&sim), id_of_foe(&sim));
    assert_eq!(use_skill(&session, slot(1), Some(foe), None), Ok(true));
    // It takes a second, and the way of the command
    assert!(session.now() >= ms(1_000) && session.now() < ms(1_300));
    // Not recharged, and empty
    assert_eq!(use_skill(&session, slot(1), Some(foe), None), Ok(false));
    assert_eq!(use_skill(&session, slot(2), Some(foe), None), Ok(false));
    assert_eq!(count(&sim, is_skill), 1);
}

#[test]
fn an_adrenaline_skill_without_recharge_is_seen_to_be_used() {
    let whirlwind = SimSkill::damage(107, 1)
        .activation(ms(0))
        .weapon(128)
        .recharge(ms(0))
        .energy(0)
        .adrenaline(130);
    let sim = play_with(whirlwind, field().foe(Foe::at(100.0, 0.0).health(9_000)));
    let (session, foe) = (session(&sim), id_of_foe(&sim));
    // Without adrenaline nothing happens, although it counts as recharged
    assert_eq!(use_skill(&session, slot(1), Some(foe), None), Ok(false));
    let adrenaline = || session.skillbar(Member::Player).unwrap().slots[0].adrenaline;
    let full = || Ok(adrenaline() == 130);
    let limit = Duration::from_secs(20);
    session
        .wait_until("adrenaline", limit, ms(50), full)
        .unwrap();

    let start = session.now();
    assert_eq!(use_skill(&session, slot(1), Some(foe), None), Ok(true));
    // One attack, not the whole time limit
    assert!(session.now() - start < ms(1_500));
}

#[test]
fn a_forced_skill_is_used_although_commands_are_lost() {
    let sim = play_with(SimSkill::damage(39, 1), field().foe(quiet_foe(900.0)));
    sim.world(|world| world.lose_next_of(2, is_skill));
    let (session, foe) = (session(&sim), id_of_foe(&sim));
    let force = || force_skill(&session, slot(1), Some(foe), ms(20_000));
    assert_eq!(force(), Ok(true));
    assert_eq!(count(&sim, is_skill), 3);
    // It has only just been used
    assert_eq!(force(), Ok(false));
}

#[test]
fn a_forced_skill_ends_with_the_limit_the_player_and_the_foe() {
    let start = || play_with(SimSkill::damage(39, 1), field().foe(quiet_foe(900.0)));
    let force = |sim: &Sim| {
        let foe = id_of_foe(sim);
        sim.world(|world| world.lose_next_of(u32::MAX, is_skill));
        force_skill(&session(sim), slot(1), Some(foe), ms(20_000))
    };
    let sim = start();
    assert!(matches!(force(&sim), Err(Error::CommandLost(_))));
    assert!(sim.now() < ms(23_000));

    let sim = start();
    sim.world(|world| world.after(ms(5_000), |world| world.kill_player()));
    assert_eq!(force(&sim), Err(Error::Failed("the player died".into())));
    assert!(sim.now() < ms(8_000));

    let sim = start();
    let foe = id_of_foe(&sim);
    sim.world(|world| world.after(ms(5_000), move |world| world.kill(foe)));
    assert_eq!(force(&sim), Ok(false));
    assert!(sim.now() < ms(8_000));
}

#[test]
fn a_skill_is_used_as_soon_as_it_is_recharged() {
    let skill = SimSkill::new(39, gw_sim::Effect::Nothing).recharge(ms(8_000));
    let sim = play_with(skill, field());
    let session = session(&sim);
    let renew = |limit| use_when_recharged(&session, slot(1), None, ms(limit));
    assert_eq!(renew(20_000), Ok(true));
    let first = session.now();
    assert_eq!(renew(20_000), Ok(true));
    // 8 s of recharge and 1 s of casting
    let later = session.now() - first;
    assert!(later >= ms(8_900) && later < ms(9_300), "{later:?}");

    assert!(matches!(renew(3_000), Err(Error::Timeout { .. })));
    sim.world(|world| world.kill_player());
    session.sleep(ms(500)).unwrap();
    assert_eq!(renew(20_000), Err(Error::Failed("the player died".into())));
}

#[test]
fn a_second_skill_comes_while_the_first_one_is_cast() {
    let player = Character::new()
        .skill(SimSkill::new(826, gw_sim::Effect::Nothing).recharge(ms(30_000)))
        .skill(SimSkill::new(572, gw_sim::Effect::Nothing).activation(ms(0)));
    let sim = scenario(field()).player(player).start();
    let session = session(&sim);
    let use_both = || use_skill_with(&session, slot(1), None, slot(2), ms(750));
    assert_eq!(use_both(), Ok(true));
    let times: Vec<_> = sim.commands().iter().map(|(at, _)| *at).collect();
    assert_eq!(times.len(), 2);
    let later = times[1] - times[0];
    assert!(later >= ms(750) && later < ms(850), "{later:?}");
    // The first one is not recharged, so nothing is used
    assert_eq!(use_both(), Ok(false));
    assert_eq!(count(&sim, is_skill), 2);
}

#[test]
fn a_skill_is_only_started_if_it_is_ready_and_there_is_energy_for_it() {
    let player = Character::new()
        .energy(12)
        .skill(SimSkill::new(1, gw_sim::Effect::Nothing).energy(10))
        .skill(SimSkill::new(2, gw_sim::Effect::Nothing).energy(15));
    let sim = scenario(field()).player(player).start();
    let session = session(&sim);
    let begin = session.now();
    assert_eq!(start_skill(&session, slot(1), None), Ok(true));
    // It does not wait for the cast of one second
    assert!(session.now() - begin < ms(100));
    // Too little energy, and empty
    assert_eq!(start_skill(&session, slot(2), None), Ok(false));
    assert_eq!(start_skill(&session, slot(3), None), Ok(false));
    session.sleep(ms(2_000)).unwrap();
    // Not recharged
    assert_eq!(start_skill(&session, slot(1), None), Ok(false));
    session.sleep(ms(10_000)).unwrap();
    sim.world(|world| world.kill_player());
    session.sleep(ms(500)).unwrap();
    assert_eq!(start_skill(&session, slot(1), None), Ok(false));
    assert_eq!(count(&sim, is_skill), 1);
}

#[test]
fn a_hero_uses_a_skill_once_or_says_that_it_did_not() {
    // GWA2_ID_Skills.au3: any will do
    let shout = SimSkill::new(1, gw_sim::Effect::Nothing).activation(ms(0));
    let sim = scenario(field())
        .hero(HeroId(6), Character::new().skill(shout))
        .start();
    let session = session(&sim);
    let me = session.player_id().unwrap();
    let shout = |hero, place| use_hero_skill(&session, hero, slot(place), Some(me));
    assert_eq!(shout(first(), 1), Ok(true));
    // Not recharged, empty, no such hero
    assert_eq!(shout(first(), 1), Ok(false));
    assert_eq!(shout(first(), 2), Ok(false));
    assert_eq!(shout(HeroIndex::new(2).unwrap(), 1), Ok(false));
    let is_hero_skill = |command: &Command| matches!(command, Command::UseHeroSkill { .. });
    assert_eq!(count(&sim, is_hero_skill), 1);

    session.sleep(ms(10_000)).unwrap();
    sim.world(|world| world.lose_next(1));
    assert_eq!(shout(first(), 1), Ok(false));
    let hero = sim.world(|world| world.heroes())[0].id;
    sim.world(|world| world.kill(hero));
    session.sleep(ms(1_000)).unwrap();
    assert_eq!(shout(first(), 1), Ok(false));
    assert_eq!(count(&sim, is_hero_skill), 2);
}

// Foes

#[test]
fn only_living_foes_in_range_count_the_nearest_first() {
    let map = field()
        .foe(quiet_foe(900.0))
        .foe(quiet_foe(300.0))
        .foe(quiet_foe(1_500.0))
        .foe(quiet_foe(200.0))
        .npc(Npc::at(100.0, 0.0));
    let sim = scenario(map).start();
    let session = session(&sim);
    let dead = sim.world(|world| world.foes())[3].id;
    sim.world(|world| world.kill(dead));
    let places = |range, around| -> Vec<f32> {
        let foes = foes(&session, range, around).unwrap();
        foes.iter().map(|foe| foe.position.x).collect()
    };
    assert_eq!(places(Some(1_000.0), None), [300.0, 900.0]);
    assert_eq!(
        places(None, Some(at(1_400.0, 0.0))),
        [1_500.0, 900.0, 300.0]
    );
}

#[test]
fn the_middle_is_that_of_the_group_nearest_to_the_point() {
    let map = field()
        .foe(quiet_foe(1_000.0))
        .foe(quiet_foe(1_300.0))
        // Too far from the first one
        .foe(quiet_foe(1_400.0));
    let sim = scenario(map).start();
    let middle = |x| middle_of_foes(&session(&sim), at(x, 0.0), range::AREA);
    assert_eq!(middle(900.0), Ok(Some(at(1_150.0, 0.0))));

    // The original gives 0, 0 here
    let sim = scenario(field()).start();
    assert_eq!(
        middle_of_foes(&session(&sim), at(0.0, 0.0), 312.0),
        Ok(None)
    );
}

// Running

#[test]
fn something_else_is_done_while_running_and_its_error_ends_it() {
    let sim = scenario(field()).start();
    let session = session(&sim);
    let steps = Cell::new(0);
    let mut count_steps = || {
        steps.set(steps.get() + 1);
        Ok(())
    };
    let options = MoveOptions::default();
    assert_eq!(
        run_to(&session, at(600.0, 0.0), &options, &mut count_steps),
        Ok(true)
    );
    // 500 at 290 per second, with a step every 150 ms
    assert!((8..=14).contains(&steps.get()), "{}", steps.get());

    let mut fail = || Err(Error::Failed("no".into()));
    let result = run_to(&session, at(9_000.0, 0.0), &options, &mut fail);
    assert_eq!(result, Err(Error::Failed("no".into())));
}

#[test]
fn a_blocked_way_is_no_error_but_dying_is() {
    let walled = field().obstacle(at(3_000.0, 0.0), 1_500.0);
    let sim = scenario(walled).start();
    let options = MoveOptions::default();
    let to = at(3_000.0, 0.0);
    assert_eq!(
        run_to(&session(&sim), to, &options, &mut || Ok(())),
        Ok(false)
    );
    assert!(sim.now() < ms(60_000));

    let sim = scenario(field())
        .at(ms(3_000), |world| world.kill_player())
        .start();
    let result = run_to(&session(&sim), to, &options, &mut || Ok(()));
    assert!(matches!(result, Err(Error::Failed(_))), "{result:?}");
    assert!(sim.now() < ms(3_500));
}

#[test]
fn stops_at_a_distance() {
    let sim = scenario(field().foe(quiet_foe(3_000.0))).start();
    let foe = sim.world(|world| world.foes())[0].clone();
    assert_eq!(approach(&session(&sim), &foe, 1_185.0), Ok(true));
    let distance = player(&sim).distance_to(&foe);
    assert!((1_185.0..=1_290.0).contains(&distance), "{distance}");
}

#[test]
fn runs_at_a_foe_until_it_has_noticed_the_player() {
    let sim = scenario(field().foe(Foe::at(4_000.0, 0.0).damage(0))).start();
    let foe = id_of_foe(&sim);
    assert_eq!(aggro(&session(&sim), foe, ms(20_000)), Ok(true));
    let x = player(&sim).position.x;
    assert!((2_900.0..3_300.0).contains(&x), "{x}");

    // One that does not care, and one that is dead
    let sim = scenario(field().foe(quiet_foe(1_000.0))).start();
    let foe = id_of_foe(&sim);
    assert_eq!(aggro(&session(&sim), foe, ms(20_000)), Ok(false));
    assert!(sim.now() < ms(21_000));
    sim.world(|world| world.kill(foe));
    assert_eq!(aggro(&session(&sim), foe, ms(20_000)), Ok(false));
    assert!(sim.now() < ms(21_500));
}

/// In the game, two mantids had come before their turn, and the player waited among them until it died.
#[test]
fn a_foe_that_already_fights_the_player_is_not_waited_for() {
    let sim = scenario(field().foe(Foe::at(300.0, 0.0).damage(0))).start();
    let (session, foe) = (session(&sim), id_of_foe(&sim));
    // It comes, and then stands still
    session.sleep(ms(5_000)).unwrap();
    assert!(session.agent(foe).unwrap().unwrap().is_fighting());
    let before = sim.now();
    assert_eq!(aggro(&session, foe, ms(20_000)), Ok(true));
    assert!(sim.now() - before < ms(100));
}

/// An outpost with its exit at 5000, and an area that is left at -300.
fn outpost(entry: Position) -> Sim {
    let outpost = Map::outpost(OUTPOST, entry).exit(at(5_000.0, 0.0), FIELD, at(0.0, 0.0));
    let area = field().exit(at(-300.0, 0.0), OUTPOST, at(4_700.0, 0.0));
    Scenario::new(outpost)
        .map(area)
        .at(ms(900_000), |world| world.close_client())
        .start()
}

#[test]
fn the_outpost_is_left_twice_if_the_exit_is_far_away() {
    let way = [at(4_600.0, 0.0), at(5_000.0, 0.0)];
    let back = [at(-150.0, 0.0), at(-300.0, 0.0)];
    let leave = |entry: f32, back: &[Position]| {
        let sim = outpost(at(entry, 0.0));
        let out = WayOut {
            way: &way,
            map: FIELD,
            back,
        };
        leave_outpost(&session(&sim), &out).unwrap();
        assert_eq!(sim.map().unwrap().id, FIELD);
        let log = sim.log().into_iter();
        log.filter(|entry| matches!(entry.what, Happened::Left(OUTPOST)))
            .count()
    };
    assert_eq!(leave(0.0, &back), 2);
    assert_eq!(leave(4_700.0, &back), 1);
    assert_eq!(leave(0.0, &[]), 1);
}

#[test]
fn the_way_out_goes_around_a_wall() {
    // The exit is behind it, and the way of the original leads straight there. The game client finds no way around by itself
    let ground = Ground::drawn(&["###########", "###.#######", "###.#######"]).hides_ways();
    let entry = at(100.0, 100.0);
    let exit = at(2_100.0, 100.0);
    let outpost = Map::outpost(OUTPOST, entry)
        .exit(exit, FIELD, at(0.0, 0.0))
        .ground(ground);
    let sim = Scenario::new(outpost).map(field()).start();
    let way = [at(1_700.0, 100.0), exit];
    let out = WayOut {
        way: &way,
        map: FIELD,
        back: &[],
    };
    let play = Play::new();
    leave_outpost(&play.session(&sim), &out).unwrap();
    assert_eq!(sim.map().unwrap().id, FIELD);
    assert!(play.has_message("Looking for a way around"));
}

#[test]
fn an_area_with_the_id_of_the_outpost_is_reached_too() {
    // GemstoneTorment.au3: GoToRavenHeartGloom. The first way ends before the exit, and the second one already in it
    for way in [
        [at(4_600.0, 0.0), at(5_000.0, 0.0)],
        [at(5_000.0, 0.0), at(5_100.0, 0.0)],
    ] {
        let arrival = at(16_000.0, 1_000.0);
        let outpost = Map::outpost(OUTPOST, at(0.0, 0.0)).exit(at(5_000.0, 0.0), OUTPOST, arrival);
        let sim = Scenario::new(outpost)
            .map(Map::explorable(OUTPOST, arrival))
            .start();
        let out = WayOut {
            way: &way,
            map: OUTPOST,
            back: &[],
        };
        leave_outpost(&session(&sim), &out).unwrap();
        let map = sim.map().unwrap();
        assert!(map.loaded && map.instance == Instance::Explorable);
        // It stays there when it is asked for again
        let sent = sim.commands().len();
        leave_outpost(&session(&sim), &out).unwrap();
        assert_eq!(sim.commands().len(), sent);
    }
}

fn mission(answers: impl Fn(&mut World) + Send + Sync + 'static) -> Sim {
    let guard = Npc::at(1_000.0, 0.0).answer(DialogId(0x84), answers);
    // The mission has the map ID of the outpost
    Scenario::new(Map::outpost(OUTPOST, at(0.0, 0.0)).npc(guard))
        .map(Map::explorable(OUTPOST, at(5_000.0, 0.0)))
        .start()
}

#[test]
fn a_mission_is_entered_by_talking_even_if_an_answer_is_lost() {
    let sim = mission(World::begin_mission);
    sim.world(|world| world.lose_next_of(1, |command| matches!(command, Command::Dialog(_))));
    let session = session(&sim);
    let enter = || enter_mission(&session, at(1_000.0, 0.0), &[DialogId(0x84).into()]);
    enter().unwrap();
    assert_eq!(session.map().unwrap().instance, Instance::Explorable);
    assert_eq!(session.player().unwrap().position, at(5_000.0, 0.0));
    // Already there
    let before = sim.commands().len();
    enter().unwrap();
    assert_eq!(sim.commands().len(), before);
}

#[test]
fn a_mission_that_does_not_begin_is_an_error() {
    let sim = mission(|_| {});
    let result = enter_mission(&session(&sim), at(1_000.0, 0.0), &[DialogId(0x84).into()]);
    assert_eq!(
        result,
        Err(Error::Failed("the mission did not begin".into()))
    );
    assert!(sim.now() < ms(120_000));
}

// Items and chests

const IRIS: ModelId = ModelId(2994);

#[test]
fn one_item_is_found_and_picked_up_whatever_the_loot_settings_say() {
    let map = field()
        .item(at(300.0, 0.0), Stuff::new(ModelId(7)))
        .item(at(2_000.0, 0.0), Stuff::new(IRIS))
        .item(at(900.0, 0.0), Stuff::new(IRIS))
        .item_of(AgentId(99), at(100.0, 0.0), Stuff::new(IRIS));
    let sim = scenario(map).start();
    let session = session(&sim);
    let found = items_on_ground(&session, Some(IRIS)).unwrap();
    let places: Vec<_> = found.iter().map(|item| item.position.x).collect();
    // Not that of somebody else
    assert_eq!(places, [900.0, 2_000.0]);
    assert_eq!(items_on_ground(&session, None).unwrap().len(), 3);

    let is_pick_up = |command: &Command| matches!(command, Command::PickUp(_));
    sim.world(move |world| world.lose_next_of(1, is_pick_up));
    assert_eq!(pick_up(&session, found[0].id, ms(20_000)), Ok(true));
    assert_eq!(sim.world(|world| world.carried(IRIS)), 1);

    sim.world(move |world| world.lose_next_of(u32::MAX, is_pick_up));
    let start = session.now();
    assert_eq!(pick_up(&session, found[1].id, ms(20_000)), Ok(false));
    assert!(session.now() - start < ms(21_000));
}

/// Wants gold and all that stacks.
fn looter() -> Looter {
    Looter::new(LootRules::new([("Gold".to_owned(), true)]))
}

#[test]
fn a_bot_can_stay_alive_while_it_picks_up_items() {
    let map = field()
        .item(at(1_500.0, 0.0), Stuff::gold(20))
        .item(at(-500.0, 0.0), Stuff::gold(20));
    // Using the skill stops the player on its way
    let skill = SimSkill::new(1, gw_sim::Effect::Nothing).recharge(ms(4_000));
    let sim = play_with(skill, map);
    let session = session(&sim);
    let mut stay_alive = || use_skill(&session, slot(1), None, None).map(|_| ());
    pick_up_items(&mut looter(), &session, range::COMPASS, &mut stay_alive).unwrap();
    assert_eq!(sim.world(|world| world.gold().carried), 40);
    assert!(count(&sim, is_skill) >= 3);
    // 3500 at 290 per second, 1.75 s for each skill and 0.7 s for each item, but no 3 s of standing still after it
    assert!(session.now() < ms(21_400), "{:?}", session.now());

    let sim = play_with(
        SimSkill::damage(39, 1),
        field().item(at(900.0, 0.0), Stuff::gold(20)),
    );
    let mut fail = || Err(Error::Failed("no".into()));
    let result = pick_up_items(&mut looter(), &common::session(&sim), 5_000.0, &mut fail);
    assert_eq!(result, Err(Error::Failed("no".into())));
}

#[test]
fn a_bot_can_leave_a_rarity_and_want_an_item_whatever_the_settings_say() {
    // GWA2_ID_Items.au3: RARITY_GREEN
    const GREEN: u32 = 2627;
    let map = || {
        field()
            .item(
                at(300.0, 0.0),
                Stuff::new(ModelId(7)).kind(9).stack(1).rarity(GREEN),
            )
            .item(at(400.0, 0.0), Stuff::new(ModelId(8)).kind(9).stack(1))
            .item(at(500.0, 0.0), Stuff::new(IRIS))
    };
    let carried = |exceptions| {
        let sim = scenario(map()).start();
        let mut looter = looter();
        looter.exceptions = exceptions;
        pick_up_items(&mut looter, &session(&sim), 5_000.0, &mut || Ok(())).unwrap();
        [ModelId(7), ModelId(8), IRIS].map(|model| sim.world(|world| world.carried(model)))
    };
    assert_eq!(carried(Exceptions::default()), [1, 1, 0]);
    let exceptions = Exceptions {
        leave: vec![gw_data::Rarity(GREEN)],
        also: vec![IRIS],
    };
    assert_eq!(carried(exceptions), [0, 1, 1]);
}

#[test]
fn a_dungeon_key_is_picked_up_and_a_lockpick_is_none() {
    // GWA2_ID_Items.au3: ID_TYPE_KEY. The model is made up
    let key = Stuff::new(ModelId(7)).kind(18);
    let lockpicks = || scenario(field().item(at(300.0, 0.0), Stuff::new(IRIS)));
    let sim = lockpicks()
        .carries(Stuff::lockpicks(5).kind(18))
        .at(ms(30_000), move |world| {
            world.drop_stuff(at(900.0, 0.0), key, None)
        })
        .start();
    let session = session(&sim);
    assert_eq!(pick_up_dungeon_keys(&session), Ok(false));
    session.sleep(ms(30_000)).unwrap();
    assert_eq!(pick_up_dungeon_keys(&session), Ok(true));
    let carried = |model| sim.world(|world| world.carried(model));
    assert_eq!((carried(ModelId(7)), carried(IRIS)), (1, 0));
}

/// Two chests, and an item in each.
fn chests() -> Sim {
    // GWA2_ID.au3: any chest will do
    let (_, gadget) = gw_data::CHESTS.iter().next().unwrap();
    let inside = || [Stuff::new(IRIS)];
    let map = field().chest(at(700.0, 0.0), gadget.0, inside()).chest(
        at(2_000.0, 0.0),
        gadget.0,
        inside(),
    );
    scenario(map).carries(Stuff::lockpicks(5)).start()
}

#[test]
fn chests_in_range_are_opened_while_something_else_is_done() {
    let sim = chests();
    let session = session(&sim);
    let mut looter = Looter::new(LootRules::default());
    let steps = Cell::new(0);
    let mut count_steps = || {
        steps.set(steps.get() + 1);
        Ok(())
    };
    let opened = open_chests(&mut looter, &session, range::EARSHOT, &mut count_steps);
    assert_eq!(opened, Ok(1));
    assert!(steps.get() > 5);
    // The first one is done with
    let opened = open_chests(&mut looter, &session, range::COMPASS, &mut count_steps);
    assert_eq!(opened, Ok(1));
    assert_eq!(sim.world(|world| world.items_on_ground()).len(), 2);
}

#[test]
fn a_chest_that_cannot_be_reached_is_tried_again_later_but_not_for_ever() {
    let (_, gadget) = gw_data::CHESTS.iter().next().unwrap();
    // Far away, and behind something
    let map = || {
        field()
            .chest(at(4_000.0, 0.0), gadget.0, [Stuff::new(IRIS)])
            .obstacle(at(2_000.0, 0.0), 1_000.0)
    };
    let open = |sim: &Sim, looter: &mut Looter| {
        let opened = open_chests(looter, &session(sim), range::COMPASS, &mut || Ok(()));
        opened.unwrap()
    };
    let new = || {
        let sim = scenario(map()).carries(Stuff::lockpicks(5)).start();
        (sim, Looter::new(LootRules::default()))
    };
    let (sim, mut looter) = new();
    assert_eq!(open(&sim, &mut looter), 0);
    sim.world(|world| world.put_player(at(3_200.0, 0.0)));
    assert_eq!(open(&sim, &mut looter), 1);

    let (sim, mut looter) = new();
    let walks = [0; 4].map(|_| {
        let before = count(&sim, is_move);
        open(&sim, &mut looter);
        count(&sim, is_move) - before
    });
    assert!(walks[..3].iter().all(|moves| *moves > 0), "{walks:?}");
    assert_eq!(walks[3], 0);
}

#[test]
fn an_error_on_the_way_to_a_chest_ends_it() {
    let sim = chests();
    let mut looter = Looter::new(LootRules::default());
    let mut fail = || Err(Error::Failed("no".into()));
    let opened = open_chests(&mut looter, &session(&sim), 1_000.0, &mut fail);
    assert_eq!(opened, Err(Error::Failed("no".into())));
    assert_eq!(count(&sim, |command| *command == Command::OpenChest), 0);
    assert!(count(&sim, is_move) <= 1);
}

#[test]
fn another_map_ends_every_step() {
    let sim = scenario(field().foe(quiet_foe(900.0)))
        .at(ms(2_000), |world| world.change_map(ELSEWHERE))
        .start();
    let options = MoveOptions::default();
    let result = run_to(&session(&sim), at(9_000.0, 0.0), &options, &mut || Ok(()));
    assert_eq!(result, Err(Error::NotLoaded));
}

// Through a crowd

fn through(limit: u64, free_with: Option<SkillSlot>) -> ThroughOptions {
    ThroughOptions {
        timeout: ms(limit),
        free_with,
        charge_with: None,
        spread: 50.0,
    }
}

#[test]
fn a_crowd_is_left_with_a_skill_and_the_way_ends_near_the_point() {
    // Heart of Shadow
    let skill = || SimSkill::new(1032, gw_sim::Effect::Nothing).activation(ms(250));
    let sim = scenario(field())
        .player(Character::new().skill(skill()))
        .start();
    let session = session(&sim);
    let to = at(1_500.0, 0.0);
    let mut nothing = || Ok(());
    let run = |limit, work: &mut dyn FnMut() -> Result<()>| {
        let options = through(limit, Some(slot(1)));
        run_through(&session, to, &options, &Unstuck::default(), work)
    };
    assert_eq!(run(100_000, &mut nothing), Ok(true));
    let far = |sim: &Sim| {
        sim.world(|world| world.player())
            .unwrap()
            .position
            .distance_to(to)
    };
    assert!(
        far(&sim) <= range::NEARBY && far(&sim) > 150.0,
        "{}",
        far(&sim)
    );
    assert_eq!(count(&sim, is_skill), 0);

    let mut fail = || Err(Error::Failed("no".into()));
    sim.world(|world| world.put_player(at(0.0, 0.0)));
    assert_eq!(run(100_000, &mut fail), Err(Error::Failed("no".into())));
}

#[test]
fn a_player_who_cannot_get_through_uses_the_skill_and_gives_up_in_time() {
    let skill = SimSkill::new(1032, gw_sim::Effect::Nothing).activation(ms(250));
    // There is something in every direction
    let start = || {
        let around = (0..8).map(|part| at(0.0, 0.0).towards(part as f32 * 0.785, 500.0));
        scenario(around.fold(field(), |map, center| map.obstacle(center, 490.0)))
            .player(Character::new().skill(skill.clone()))
            .start()
    };
    let through = |sim: &Sim, free_with| {
        let options = through(40_000, free_with);
        let unstuck = Unstuck::default();
        run_through(
            &session(sim),
            at(3_000.0, 0.0),
            &options,
            &unstuck,
            &mut || Ok(()),
        )
    };
    let sim = start();
    assert_eq!(through(&sim, Some(slot(1))), Ok(false));
    assert!(sim.now() >= ms(40_000) && sim.now() < ms(43_000));
    assert!(count(&sim, is_skill) >= 1);

    let sim = start();
    assert_eq!(through(&sim, None), Ok(false));
    assert_eq!(count(&sim, is_skill), 0);

    let sim = start();
    sim.world(|world| world.after(ms(10_000), |world| world.kill_player()));
    let result = through(&sim, Some(slot(1)));
    assert!(matches!(result, Err(Error::Failed(_))), "{result:?}");
    assert!(sim.now() < ms(12_500));
}

#[test]
fn a_player_in_a_crowd_jumps_to_the_foe_furthest_away() {
    // Utils.au3: MoveAvoidingBodyBlock with skillSlotDeathsCharge. One foe is too far away
    let charge = SimSkill::damage(952, 1).activation(ms(250)).jumps();
    let around = (0..8).map(|part| at(0.0, 0.0).towards(part as f32 * 0.785, 500.0));
    let map = around.fold(field(), |map, center| map.obstacle(center, 490.0));
    let foes = [300.0, 1_050.0, 1_400.0];
    let map = foes.into_iter().fold(map, |map, x| map.foe(quiet_foe(x)));
    let sim = scenario(map).player(Character::new().skill(charge)).start();
    let options = ThroughOptions {
        charge_with: Some(slot(1)),
        ..through(60_000, None)
    };
    let to = at(3_000.0, 0.0);
    let unstuck = Unstuck::default();
    let result = run_through(&session(&sim), to, &options, &unstuck, &mut || Ok(()));
    assert_eq!(result, Ok(true));
    let targets = sim
        .commands()
        .into_iter()
        .filter_map(|(_, sent)| match sent {
            Command::UseSkill { target, .. } => target,
            _ => None,
        });
    let second = sim.world(|world| world.foes()[1].id);
    assert_eq!(targets.collect::<Vec<_>>(), [second]);
}

/// When `/stuck` was sent.
fn stuck_at(sim: &Sim) -> Vec<Duration> {
    let commands = sim.commands().into_iter();
    let stuck = commands.filter(|(_, command)| *command == Command::Stuck);
    stuck.map(|(at, _)| at).collect()
}

/// Asks to get unstuck about four times a second for this long.
fn ask_for(sim: &Sim, unstuck: &Unstuck, time: u64) {
    let session = session(sim);
    let end = session.now() + ms(time);
    while session.now() < end {
        unstuck.unstick(&session).unwrap();
        session.sleep(ms(250)).unwrap();
    }
}

#[test]
fn stuck_is_sent_every_10_seconds_at_most_however_often_it_is_asked_for() {
    let sim = scenario(field()).start();
    let unstuck = Unstuck::default();
    ask_for(&sim, &unstuck, 10_000);
    assert_eq!(stuck_at(&sim), []);
    ask_for(&sim, &unstuck, 25_000);
    let times = stuck_at(&sim);
    assert_eq!(times.len(), 3, "{times:?}");
    for pair in times.windows(2) {
        assert!(pair[1] - pair[0] > ms(10_000), "{times:?}");
    }
}

#[test]
fn stuck_is_not_sent_while_moving_near_a_foe_or_dead() {
    let unstuck = Unstuck::default();
    let sim = scenario(field()).start();
    session(&sim).send(Command::Move(at(9_000.0, 0.0))).unwrap();
    session(&sim).sleep(ms(500)).unwrap();
    ask_for(&sim, &unstuck, 12_000);
    assert_eq!(stuck_at(&sim), []);

    let near = scenario(field().foe(quiet_foe(200.0))).start();
    ask_for(&near, &Unstuck::default(), 12_000);
    assert_eq!(stuck_at(&near), []);
    let far = scenario(field().foe(quiet_foe(300.0))).start();
    ask_for(&far, &Unstuck::default(), 12_000);
    assert_eq!(stuck_at(&far).len(), 1);

    let dead = scenario(field())
        .at(ms(0), |world| world.kill_player())
        .start();
    ask_for(&dead, &Unstuck::default(), 12_000);
    assert_eq!(stuck_at(&dead), []);
}

#[test]
fn a_player_who_cannot_get_through_sends_stuck_now_and_then() {
    // There is something in every direction, and no foe
    let start = || {
        let around = (0..8).map(|part| at(0.0, 0.0).towards(part as f32 * 0.785, 500.0));
        scenario(around.fold(field(), |map, center| map.obstacle(center, 490.0))).start()
    };
    let sim = start();
    let options = through(60_000, None);
    let unstuck = Unstuck::default();
    let to = at(3_000.0, 0.0);
    let result = run_through(&session(&sim), to, &options, &unstuck, &mut || Ok(()));
    assert_eq!(result, Ok(false));
    let times = stuck_at(&sim);
    assert!((3..=5).contains(&times.len()), "{times:?}");
}

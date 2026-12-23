//! The actions that only single campaign steps have: bear form, powder kegs, and foes that weapons do not hurt.

mod common;

use std::sync::Arc;

use common::*;
use gw_core::*;
use gw_engine::*;
use gw_sim::*;

// GWA2_ID_Skills.au3: ID_URSAN_BLESSING, ID_URSAN_STRIKE, ID_URSAN_RAGE, ID_URSAN_ROAR, ID_URSAN_FORCE
const BLESSING: u32 = 2374;
const FORCE: u32 = 2378;
const BEAR: [u32; 4] = [2375, 2376, 2377, FORCE];

const KEEPER: ModelId = ModelId(6230);
const GOLEM: ModelId = ModelId(6878);
const BOSS: ModelId = ModelId(6965);
const BOMB: ModelId = ModelId(22782);
// GWA2_ID.au3: CHESTS_ARRAY
const CHARGER: u32 = 8141;

/// The player starts on the left at (500, 500). The wall is at x = 2000.
const CLOSED: &str = "##########.###################";
const OPEN: &str = "##############################";

fn ground(line: &str) -> Ground {
    Ground::drawn(&[line; 9])
}

fn room(line: &str) -> Map {
    Map::explorable(FIELD, at(500.0, 500.0)).ground(ground(line))
}

fn fighter() -> Character {
    Character::new().skill(SimSkill::damage(100, 150))
}

/// Looks at the game again and again, until the rule has done its work.
fn until_done(world: &mut World, rule: Arc<dyn Fn(&mut World) -> bool + Send + Sync>) {
    world.after(ms(100), move |world| {
        if !rule(world) {
            until_done(world, rule);
        }
    });
}

fn with_rule(sim: &Sim, rule: impl Fn(&mut World) -> bool + Send + Sync + 'static) {
    sim.world(|world| until_done(world, Arc::new(rule)));
}

fn uses_of(world: &World, id: u32) -> usize {
    let log = world.log().iter();
    log.filter(|entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == id))
        .count()
}

fn drops(sim: &Sim) -> usize {
    count(sim, |command| *command == Command::DropBundle)
}

// Skills offered by an NPC

#[test]
fn the_user_is_asked_to_equip_a_skill_and_has_five_minutes() {
    let skills = [SkillId(1), SkillId(BLESSING)];
    for (equipped_at, expected) in [(0, true), (60_000, true), (310_000, false)] {
        let sim = scenario(room(OPEN)).start();
        let equip =
            |world: &mut World| world.change_skills(&[SimSkill::new(BLESSING, Effect::Nothing)]);
        sim.world(|world| match equipped_at {
            0 => equip(world),
            time => world.after(ms(time), equip),
        });
        let play = Play::new();
        let session = play.session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        let result = walker.wait_for_skill(&session, &skills);
        assert_eq!(result.is_ok(), expected, "{equipped_at}");
        assert_eq!(play.has_message("Please help"), equipped_at > 0);
    }
}

// Barricades

#[test]
fn a_bear_breaks_the_barricade_on_its_way() {
    let bless = SimSkill::new(BLESSING, Effect::Nothing);
    let sim = scenario(room(CLOSED))
        .player(fighter().skill(bless))
        .start();
    with_rule(&sim, |world| {
        let is_bear = uses_of(world, BLESSING) > 0;
        if is_bear && uses_of(world, FORCE) == 0 {
            let skills = BEAR.map(|id| SimSkill::new(id, Effect::Nothing));
            world.change_skills(&skills);
        }
        let is_broken = uses_of(world, FORCE) >= 2;
        if is_broken {
            world.change_ground(ground(OPEN));
        }
        is_broken
    });
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.break_through(&session, at(2_600.0, 500.0), ms(300_000));
    assert_eq!(ended, Ok(Ended::Done));
    assert!(player(&sim).position.distance_to(at(2_600.0, 500.0)) < 250.0);
}

#[test]
fn nobody_gets_through_a_barricade_without_the_bear() {
    let sim = scenario(room(CLOSED)).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let result = walker.break_through(&session, at(2_600.0, 500.0), ms(60_000));
    assert!(matches!(result, Err(Error::Timeout { .. })), "{result:?}");
    // No other skill is wasted on it
    assert_eq!(used_slots(&sim), [0; 0]);
}

#[test]
fn a_bear_that_leaves_the_map_is_done() {
    let sim = scenario(room(CLOSED)).player(fighter()).start();
    sim.world(|world| world.after(ms(10_000), |world| world.change_map(ELSEWHERE)));
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let ended = walker.break_through(&session, at(2_600.0, 500.0), ms(60_000));
    assert_eq!(ended, Ok(Ended::MapChanged));
}

// Walls

const WALL: Position = Position::new(1_800.0, 500.0);
const PAST: Position = Position::new(2_600.0, 500.0);

/// The keeper of the kegs stands at the beginning.
fn with_keeper(map: Map) -> Map {
    let keg = Stuff::new(ModelId(77)).bundle();
    map.npc(Npc::at(700.0, 700.0).model(KEEPER).gives(keg))
}

#[test]
fn a_keg_opens_the_wall() {
    // One may not be enough
    for needed in [1, 2] {
        let sim = scenario(with_keeper(room(CLOSED)))
            .player(fighter())
            .start();
        with_rule(&sim, move |world| {
            let is_open = world.items_on_ground().len() >= needed
                && world
                    .player()
                    .is_some_and(|me| me.position.distance_to(WALL) < 300.0);
            if is_open {
                world.change_ground(ground(OPEN));
            }
            is_open
        });
        let session = session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        assert_eq!(walker.blast(&session, KEEPER, WALL, PAST), Ok(Ended::Done));
        assert!(player(&sim).position.distance_to(PAST) < 300.0);
        assert_eq!(drops(&sim), needed);
    }
}

#[test]
fn an_open_wall_needs_no_keg() {
    let sim = scenario(with_keeper(room(OPEN))).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    assert_eq!(walker.blast(&session, KEEPER, WALL, PAST), Ok(Ended::Done));
    assert_eq!(count(&sim, |c| matches!(c, Command::TalkTo(_))), 0);
}

#[test]
fn a_wall_is_given_up_after_four_tries() {
    for (map, kegs) in [(with_keeper(room(CLOSED)), 4), (room(CLOSED), 0)] {
        let sim = scenario(map).player(fighter()).start();
        let session = session(&sim);
        let mut walker = Walker::start(&session).unwrap();
        let result = walker.blast(&session, KEEPER, WALL, PAST);
        assert!(matches!(result, Err(Error::Failed(_))), "{result:?}");
        assert_eq!(drops(&sim), kegs);
    }
}

#[test]
fn stop_ends_the_work_on_a_wall_at_once() {
    let play = Play::new();
    let button = play.control.clone();
    let sim = scenario(with_keeper(room(CLOSED)))
        .player(fighter())
        .at(ms(20_000), move |_| button.stop())
        .start();
    let session = play.session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let result = walker.blast(&session, KEEPER, WALL, PAST);
    assert_eq!(result, Err(Error::Stopped));
    assert!(sim.world(|world| world.now()) < ms(20_500));
}

// Foes that weapons do not hurt

const BOMB_PLAN: GolemBomb = GolemBomb {
    golem: GOLEM,
    item: BOMB,
    charger: Position::new(700.0, 1_500.0),
    limit: ms(300_000),
};

fn golem_room() -> Map {
    let golem = Foe::at(3_500.0, 700.0).model(GOLEM);
    room(OPEN)
        .foe(golem.health(1_000_000).damage(0).notices(0.0))
        .chest(BOMB_PLAN.charger, CHARGER, [])
        .item(at(1_200.0, 500.0), Stuff::new(BOMB).bundle())
}

#[test]
fn a_golem_is_bombed_with_a_charged_item_until_it_is_dead() {
    let sim = scenario(golem_room()).player(fighter()).start();
    with_rule(&sim, |world| {
        let log = world.log().iter();
        let drops = log.filter(|entry| {
            matches!(&entry.what, Happened::Received { command, .. } if *command == Command::DropBundle)
        });
        let is_hit = drops.count() >= 2;
        if let Some(golem) = world.foes().first().filter(|_| is_hit) {
            world.kill(golem.id);
        }
        is_hit
    });
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    assert_eq!(walker.bomb_golem(&session, &BOMB_PLAN), Ok(Ended::Done));
    assert!(player(&sim).position.distance_to(at(3_500.0, 700.0)) < 500.0);
    // Charged each time before it is dropped, and never wasted on fights
    let order: Vec<_> = sim
        .commands()
        .into_iter()
        .map(|(_, command)| command)
        .collect();
    let mut is_charged = false;
    let mut drops = 0;
    for command in order {
        match command {
            Command::GoToObject(_) => is_charged = true,
            Command::DropBundle => {
                assert!(is_charged);
                is_charged = false;
                drops += 1;
            }
            _ => {}
        }
    }
    assert_eq!(drops, 2);
    assert_eq!(used_slots(&sim), [0; 0]);
}

#[test]
fn a_golem_that_does_not_die_ends_with_the_time() {
    let sim = scenario(golem_room()).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    let result = walker.bomb_golem(&session, &BOMB_PLAN);
    assert!(matches!(result, Err(Error::Timeout { .. })), "{result:?}");
}

const KEG_PLAN: KegBoss = KegBoss {
    boss: BOSS,
    keeper: KEEPER,
    kegs: 3,
    at: Position::new(4_000.0, 500.0),
    limit: ms(600_000),
};

fn boss() -> Foe {
    Foe::at(4_000.0, 700.0).model(BOSS).damage(1).notices(0.0)
}

#[test]
fn three_kegs_come_before_the_fight_with_the_boss() {
    let sim = scenario(with_keeper(room(OPEN)).foe(boss()))
        .player(fighter())
        .start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    assert_eq!(walker.kill_with_kegs(&session, &KEG_PLAN), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert_eq!(drops(&sim), 3);
    let commands = sim.commands();
    let first = |which: &dyn Fn(&Command) -> bool| {
        commands
            .iter()
            .position(|(_, command)| which(command))
            .unwrap()
    };
    let last_drop = commands
        .iter()
        .rposition(|(_, c)| *c == Command::DropBundle);
    let fight = first(&|command| matches!(command, Command::UseSkill { .. } | Command::Attack(_)));
    assert!(last_drop.unwrap() < fight);
}

#[test]
fn a_boss_that_survives_the_fight_gets_more_kegs() {
    let tough = boss().health(1_000_000);
    let sim = scenario(with_keeper(room(OPEN)).foe(tough))
        .player(fighter())
        .start();
    with_rule(&sim, |world| {
        let is_late = world.now() > ms(240_000);
        if let Some(boss) = world.foes().first().filter(|_| is_late) {
            world.kill(boss.id);
        }
        is_late
    });
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    assert_eq!(walker.kill_with_kegs(&session, &KEG_PLAN), Ok(Ended::Done));
    assert!(drops(&sim) > 3);
}

#[test]
fn without_kegs_the_boss_is_fought_all_the_same() {
    let sim = scenario(room(OPEN).foe(boss())).player(fighter()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    assert_eq!(walker.kill_with_kegs(&session, &KEG_PLAN), Ok(Ended::Done));
    assert_eq!(drops(&sim), 0);
}

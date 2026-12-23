//! The missions that were unfinished, outdated or variants in the original, each on a made-up piece of its map. As in
//! [`super::farms`], they cannot show that the build survives, or that real foes behave like this.

use super::farms::{CHEST, answered, arrivals, at_once, bot, is_dead, play_farm, when_used};
use super::froggy::{answers, ground, visits};
use super::own_farms_2::ends_well;
use super::*;

/// The error of a run that ends in this outpost.
fn error_in(name: &str, start: MapId, scenario: Scenario) -> (String, Sim) {
    let sim = scenario.start();
    let run = play_on(&bot(name), &sim);
    let error = run.error();
    assert_eq!(map_of(&sim), start, "{error}");
    (error, sim)
}

// Kilroy. The maps, skills and quest are from GWA2_ID_Maps.au3, GWA2_ID_Skills.au3 and GWA2_ID_Quests.au3

const KILROY: &str = "missions/kilroy";
const GUNNARS_HOLD: MapId = MapId(644);
const BOREAL_STATION: MapId = MapId(675);
const LAIR: MapId = MapId(704);
const PUNCH_OUT: QuestId = QuestId(856);
const TAKE: u32 = 0x835801;
const START: u32 = 0x835803;
const REWARD: u32 = 0x835807;
const ENTER: u32 = 0x85;
const BLOCK: u32 = 2334;
const JAB: u32 = 2335;
const STRAIGHT_RIGHT: u32 = 2337;
const HOOK: u32 = 2338;
const UPPERCUT: u32 = 2340;
const HEADBUTT: u32 = 2342;
const STAND_UP: u32 = 2343;

/// The skills that the quest gives, without the one that is not there in normal mode. What they do here is made up.
fn brawling() -> Vec<SimSkill> {
    let punch = |id| {
        let punch = SimSkill::damage(id, 60).range(range::ADJACENT).energy(0);
        punch.weapon(8).activation(ms(0)).aftercast(ms(0))
    };
    let after = |id, seconds: u64| punch(id).recharge(ms(seconds * 1_000));
    let full = |id, needs| punch(id).adrenaline(needs).recharge(ms(0));
    vec![
        at_once(BLOCK).energy(0).recharge(ms(4_000)),
        after(JAB, 2),
        after(STRAIGHT_RIGHT, 6),
        full(HOOK, 100),
        full(UPPERCUT, 250),
        full(HEADBUTT, 175),
        SimSkill::new(0, Effect::Nothing),
        at_once(STAND_UP).energy(0).recharge(ms(500)),
    ]
}

/// Kilroy walks behind the player here.
fn follow_player(world: &mut World) {
    if let Some(me) = world.player().filter(|_| arrived(world) == Some(LAIR)) {
        world.put(AgentId(me.id.0 + 1), at(me.position.x, me.position.y + 50.));
        world.after(ms(500), follow_player);
    }
}

fn arrived(world: &World) -> Option<MapId> {
    let mut log = world.log().iter().rev();
    log.find_map(|entry| match entry.what {
        Happened::Arrived(map) => Some(map),
        _ => None,
    })
}

fn punch_out_with(foes: &[Foe]) -> Scenario {
    let kilroy = Npc::at(17_280., -4_850.)
        .answer(DialogId(START), |_| {})
        .answer(DialogId(TAKE), |world| world.take_quest(PUNCH_OUT))
        .answer(DialogId(REWARD), |world| world.end_quest(PUNCH_OUT))
        .answer(DialogId(ENTER), |world| {
            world.change_map(LAIR);
            world.after(ms(6_000), |world| {
                world.change_skills(&brawling());
                follow_player(world);
            });
        });
    let lair = Map::explorable(LAIR, at(-16_800., -13_500.))
        .npc(Npc::at(-16_730., -13_230.))
        .ground(ground(true));
    let lair = foes.iter().fold(lair, |map, foe| map.foe(foe.clone()));
    Scenario::new(Map::outpost(GUNNARS_HOLD, at(17_000., -4_500.)).npc(kilroy))
        .map(Map::outpost(BOREAL_STATION, at(0., 0.)))
        .map(
            lair.end_chest(at(13_270., -15_950.), [Stuff::gold(500)])
                .chest(at(-9_500., -16_600.), CHEST, [Stuff::gold(70)]),
        )
        .carries(Stuff::lockpicks(1))
        .player(
            Character::new()
                .professions(Profession::Assassin, None)
                .health(3_000)
                .energy(40),
        )
}

fn brawler(x: f32, y: f32) -> Foe {
    Foe::at(x, y).damage(2).drops(Stuff::gold(10))
}

fn punch_out() -> Scenario {
    punch_out_with(&[
        brawler(-14_800., -15_700.),
        brawler(-11_300., -16_400.),
        brawler(-11_300., -16_200.),
        brawler(-3_900., -16_200.),
        // Beside the corridor, and left alone
        brawler(3_650., -17_800.).notices(0.),
        brawler(13_000., -15_600.).health(500),
        brawler(13_000., -15_800.).health(1_500).boss(),
    ])
}

/// Knocks the player out. It gets up after using the skill for that this often.
fn knock_out(world: &mut World, tries: usize) {
    let is_it = |entry: &&Entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == STAND_UP);
    let used = world.log().iter().filter(is_it).count();
    if used >= tries {
        world.set_energy(1_000.);
    } else {
        world.set_energy(0.);
        world.after(ms(10), move |world| knock_out(world, tries));
    }
}

#[test]
fn kilroy_fights_the_groups_and_the_boss_and_opens_the_chests() {
    let sim = play_farm(KILROY, punch_out());
    assert_eq!(map_of(&sim), GUNNARS_HOLD);
    assert_eq!(answers(&sim), [START, TAKE, ENTER]);
    let state = sim.world(|world| (world.gold().carried, world.weapon_set()));
    // One of seven stays where it is
    assert_eq!((is_dead(&sim), state), (6, (630, WeaponSet::new(4))));
    for skill in [BLOCK, JAB, STRAIGHT_RIGHT, HOOK, HEADBUTT] {
        assert!(!when_used(&sim, skill).is_empty(), "{skill}");
    }
    assert_eq!(when_used(&sim, STAND_UP).len(), 0);
}

#[test]
fn kilroy_takes_the_last_reward_first_and_goes_away_for_a_new_quest() {
    let done = punch_out().at(ms(0), |world| {
        world.take_quest(PUNCH_OUT);
        world.finish_quest(PUNCH_OUT);
    });
    let sim = play_farm(KILROY, done);
    assert_eq!(answers(&sim), [REWARD, START, TAKE, ENTER]);
    let maps = [
        GUNNARS_HOLD,
        BOREAL_STATION,
        GUNNARS_HOLD,
        LAIR,
        GUNNARS_HOLD,
    ];
    assert_eq!(visits(&sim), maps);
}

#[test]
fn kilroy_gets_up_again_until_it_is_too_late() {
    // In the first fight, and in the corridor
    for moment in [35_000, 125_000] {
        let scenario = punch_out().at(ms(moment), |world| knock_out(world, 4));
        let sim = play_farm(KILROY, scenario);
        assert_eq!(when_used(&sim, STAND_UP).len(), 4);
        assert_eq!(is_dead(&sim), 6);
    }

    let for_ever = punch_out().at(ms(35_000), |world| knock_out(world, 1_000));
    let (error, sim) = error_in(KILROY, GUNNARS_HOLD, for_ever);
    assert!(error.contains("did not get up in time"), "{error}");
    assert!(now(&sim) < ms(65_000));

    let too_often = punch_out().at(ms(35_000), |world| {
        let me = world.player().unwrap().id;
        world.change(me, |me| me.max_energy = 121);
        knock_out(world, 1_000);
    });
    let (error, sim) = error_in(KILROY, GUNNARS_HOLD, too_often);
    assert!(error.contains("knocked out too often"), "{error}");
    assert_eq!(when_used(&sim, STAND_UP).len(), 0);
}

#[test]
fn kilroy_says_why_it_does_not_begin_or_end() {
    let (error, _) = error_in(KILROY, GUNNARS_HOLD, punch_out_with(&[]));
    assert!(error.contains("did not get to the boss"), "{error}");

    let warrior = Character::new().professions(Profession::Warrior, None);
    let sim = punch_out().player(warrior).start();
    let run = play_on(&bot(KILROY), &sim);
    assert!(matches!(run.result, Err(Error::Refused(_))), "{run:?}");
    assert_eq!(answered(&sim, START), 0);

    let nobody = Npc::at(17_280., -4_850.);
    let town = Map::outpost(GUNNARS_HOLD, at(17_000., -4_500.)).npc(nobody);
    let assassin = Character::new().professions(Profession::Assassin, None);
    let no_quest = Scenario::new(town).player(assassin);
    let (error, sim) = error_in(KILROY, GUNNARS_HOLD, no_quest);
    assert!(error.contains("could not take the quest"), "{error}");
    assert_eq!(arrivals(&sim, LAIR), 0);
}

#[test]
fn kilroy_ends_well_when_it_is_interrupted() {
    ends_well(KILROY, GUNNARS_HOLD, punch_out, &[0.2, 0.45, 0.7, 0.9]);
}

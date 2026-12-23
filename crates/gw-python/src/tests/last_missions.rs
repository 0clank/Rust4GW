//! The missions that were unfinished, outdated or variants in the original, each on a made-up piece of its map. As in
//! [`super::farms`], they cannot show that the build survives, or that real foes behave like this.

use super::commendations::{
    HUNDRED_BLADES, KILL_SPOT, MISSION, STANDARD_OF_HONOR, WHIRLWIND, encounter, kaineng,
};
use super::farms::{
    CHEST, answered, arrivals, at_once, bot, is_dead, play_farm, upkept, when_used,
};
use super::froggy::{answers, ground, visits, when_at};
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

// Glint's Challenge. The maps are from GWA2_ID_Maps.au3, the dragon and its chest from GlintChallenge.au3 and GWA2_ID.au3

const GLINT: &str = "missions/glint_challenge";
const CHAMBER: MapId = MapId(652);
const CHALLENGE: MapId = MapId(37);
const BROTHERHOOD_CHEST: u32 = 9157;
const DWARF: TitleId = TitleId(39);

/// The waves come one after the other. After the last one the chest appears, and the challenge ends two minutes later.
fn send_wave(world: &mut World, left: u32) {
    if world.foes().iter().any(|foe| !foe.is_dead()) {
        world.after(ms(1_000), move |world| send_wave(world, left));
    } else if left > 0 {
        for number in 0..4 {
            let foe = Foe::at(-3_000. + 50. * number as f32, 900.).damage(2);
            world.add_foe(foe.notices(5_000.).drops(Stuff::gold(10)));
        }
        world.after(ms(10_000), move |world| send_wave(world, left - 1));
    } else {
        world.add_chest(at(-3_184., 908.), BROTHERHOOD_CHEST, [Stuff::gold(500)]);
        world.after(ms(120_000), |world| world.change_map(CHAMBER));
    }
}

fn glint_with(begins: impl Fn(&mut World) + Send + Sync + 'static) -> Scenario {
    let guide = Npc::at(2_480., 3_586.).answer(DialogId(0x86), move |world| {
        world.change_map(CHALLENGE);
        world.after(ms(8_000), |world| send_wave(world, 3));
        begins(world);
    });
    let dragon = Npc::at(-4_100., 150.).model(ModelId(1816));
    let challenge = Map::explorable(CHALLENGE, at(-5_500., -900.))
        .npc(dragon)
        .ground(ground(true));
    let scenario = Scenario::new(Map::outpost(CHAMBER, at(300., 1_500.)).npc(guide));
    let hero = || Character::new().health(3_000);
    // GWA2_ID_Heroes.au3: Xandra, Master of Whispers, Olias, Livia, Gwen, Norgu and Razah
    let others = [4, 14, 21, 24, 1, 15].into_iter();
    others.fold(
        scenario
            .map(challenge)
            .player(Character::new().health(3_000))
            .available(HeroId(25), hero().professions(Profession::Ritualist, None)),
        |all, id| all.available(HeroId(id), hero()),
    )
}

fn glint() -> Scenario {
    glint_with(|_| {})
}

fn dragon(world: &World) -> AgentId {
    // The first one after the player and the heroes
    AgentId(world.player().unwrap().id.0 + 8)
}

#[test]
fn glint_defends_the_dragon_until_the_chest_is_there() {
    let sim = play_farm(GLINT, glint());
    assert_eq!(visits(&sim), [CHAMBER, CHALLENGE, CHAMBER]);
    let state = sim.world(|world| (world.gold().carried, world.title()));
    assert_eq!((is_dead(&sim), state), (12, (620, Some(DWARF))));
    let commands = sim.commands();
    let flags = commands.iter().filter_map(|(_, command)| match command {
        Command::FlagHero { hero, at: Some(at) } => Some((hero.number(), (at.x, at.y))),
        _ => None,
    });
    let places = [
        (-4_300., 125.),
        (-4_278., 346.),
        (-3_925., -200.),
        (-4_120., 75.),
        (-3_960., 216.),
        (-4_065., 310.),
        (-3_912., -14.),
    ];
    assert!(flags.eq((1..).zip(places)));
}

#[test]
fn glint_looks_for_a_foe_that_does_not_come() {
    // Close enough to be seen, and too far away for a fight
    let stays = glint_with(|world| {
        world.after(ms(9_000), |world| {
            world.add_foe(Foe::at(-3_300., 2_000.).notices(0.));
        });
    });
    let sim = play_farm(GLINT, stays);
    assert_eq!(is_dead(&sim), 13);
    let went = sim.commands().into_iter().filter_map(|(when, command)| {
        let is_it = matches!(command, Command::Move(to) if to.distance_to(at(-3_650., 775.)) < 1.);
        is_it.then_some(when)
    });
    assert!(went.min().unwrap() > ms(150_000));
}

#[test]
fn glint_goes_on_if_a_hero_revives_the_player_and_ends_without_the_dragon() {
    let dies = |world: &mut World| world.after(ms(25_000), World::kill_player);
    // Flesh of My Flesh, which Xandra has
    let reviver = SimSkill::revive(791).activation(ms(3_000));
    let sim = play_farm(GLINT, glint_with(dies).knows(reviver));
    let is_revived = |entry: &Entry| matches!(entry.what, Happened::Revived(_));
    assert!(sim.log().iter().any(is_revived));

    let loses = |world: &mut World| {
        world.after(ms(25_000), |world| {
            world.kill(dragon(world));
            world.after(ms(10_000), |world| world.change_map(CHAMBER));
        });
    };
    let (error, sim) = error_in(GLINT, CHAMBER, glint_with(loses));
    assert!(error.contains("the baby dragon died"), "{error}");
    // It waits for the end instead of resigning
    let resigns = |(_, command): &(_, Command)| *command == Command::Resign;
    assert!(!sim.commands().iter().any(resigns));
}

#[test]
fn glint_does_not_begin_with_a_smaller_party_or_without_the_npc() {
    let alone = Scenario::new(Map::outpost(CHAMBER, at(300., 1_500.)));
    let run = play_on(&bot(GLINT), &alone.start());
    assert!(run.result.is_err());
    assert_eq!(run.steps(), []);

    let sim = glint_with(|_| {}).start();
    sim.world(|world| {
        world.lose_next_of(u32::MAX, |command| matches!(command, Command::Dialog(_)))
    });
    let run = play_on(&bot(GLINT), &sim);
    assert!(run.error().contains("the mission did not begin"), "{run:?}");
    assert_eq!(map_of(&sim), CHAMBER);
}

#[test]
fn glint_ends_well_when_it_is_interrupted() {
    let length = now(&play_farm(GLINT, glint()));
    for part in [0.1, 0.3, 0.6] {
        let moment = length.mul_f64(part);
        let control = Control::new();
        let button = control.clone();
        let sim = glint().at(moment, move |_| button.stop()).start();
        let run = play_with(&bot(GLINT), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        assert!(now(&sim) - moment < ms(1_000));
    }
    let wiped = glint().at(length.mul_f64(0.4), World::kill_party);
    let (error, _) = error_in(GLINT, CHAMBER, wiped);
    assert!(error.contains("the party was wiped"), "{error}");
}

// Ministerial Commendations with an assassin, in the same made-up mission as in `commendations`

const COMMENDATIONS_SIN: &str = "missions/ministerial_commendations_sin";
const GREAT_DWARF_ARMOR: u32 = 2220;
const SHADOW_REFUGE: u32 = 814;
const HEALING_SIGNET: u32 = 1;
const SOLDIERS_SPEED: u32 = 2196;

fn assassin(health: u32) -> Character {
    Character::new()
        .professions(Profession::Assassin, Some(Profession::Warrior))
        .health(health)
        .energy(100)
}

fn encounter_as_assassin() -> Scenario {
    encounter(5, 8)
        .player(assassin(2_000))
        // Zhed Shadowhoof and Ogden
        .available(
            HeroId(10),
            Character::new().professions(Profession::Elementalist, None),
        )
        .available(
            HeroId(27),
            Character::new().professions(Profession::Monk, None),
        )
        .knows(upkept(GREAT_DWARF_ARMOR, 40, 30))
        .knows(upkept(SOLDIERS_SPEED, 15, 20))
        .knows(at_once(SHADOW_REFUGE).recharge(ms(8_000)))
        .knows(SimSkill::heal(HEALING_SIGNET, 50).recharge(ms(4_000)))
}

/// The orders to heroes to use a skill: number and slot.
fn orders(sim: &Sim) -> Vec<(u8, u8)> {
    let orders = sim.commands().into_iter();
    let orders = orders.filter_map(|(_, command)| match command {
        Command::UseHeroSkill { hero, slot, .. } => Some((hero.number(), slot.number())),
        _ => None,
    });
    orders.collect()
}

#[test]
fn commendations_sin_kills_both_groups() {
    let sim = play_farm(COMMENDATIONS_SIN, encounter_as_assassin());
    assert_eq!(map_of(&sim), kaineng());
    assert_eq!((is_dead(&sim), arrivals(&sim, MISSION)), (13, 1));
    assert_eq!(sim.world(|world| world.gold().carried), 80);
    // The spirits of Xandra, and the ward of Zhed
    let expected = [(7, 1), (7, 2), (7, 3), (7, 4), (7, 5), (4, 7)];
    assert_eq!(orders(&sim), expected);
    // Armor before the foes come, and then standard and Hundred Blades before the strike
    let strike = when_used(&sim, WHIRLWIND).pop().unwrap();
    let last = |skill| {
        let mut before = when_used(&sim, skill);
        before.retain(|at| *at < strike);
        before.pop().unwrap()
    };
    let times = [GREAT_DWARF_ARMOR, STANDARD_OF_HONOR, HUNDRED_BLADES].map(last);
    assert!(times.is_sorted(), "{times:?}");
    assert!(when_used(&sim, SOLDIERS_SPEED).len() >= 2);
}

#[test]
fn commendations_sin_strikes_early_when_it_is_in_danger() {
    // Those from behind never come, so it would wait for 22 seconds
    let straggler = |world: &mut World| world.add_foe(Foe::at(1_000., -1_500.).notices(0.));
    let waits = |scenario: Scenario| {
        let comes = move |world: &mut World| when_at(world, MISSION, KILL_SPOT, straggler);
        let sim = scenario.at(ms(0), comes).start();
        let run = play_on(&bot(COMMENDATIONS_SIN), &sim);
        assert_eq!(run.result, Ok(()));
        let said = run.messages(Level::Info).join("\n");
        (said, sim)
    };
    let (said, _) = waits(encounter_as_assassin().player(assassin(20_000)));
    assert!(said.contains("but the time is over"), "{said}");

    let (said, sim) = waits(encounter_as_assassin().player(assassin(900)));
    assert!(said.contains("Striking at once"), "{said}");
    assert!(!when_used(&sim, SHADOW_REFUGE).is_empty());
}

#[test]
fn commendations_sin_fails_with_the_reason() {
    let nobody = encounter(0, 0).player(assassin(2_000));
    let (error, _) = error_in(COMMENDATIONS_SIN, kaineng(), nobody);
    assert!(error.contains("the first group did not come"), "{error}");

    let guard = Npc::at(2_240., -1_264.);
    let refused = Scenario::new(Map::outpost(kaineng(), at(1_000., -1_300.)).npc(guard));
    let refused = refused.player(assassin(500));
    let (error, _) = error_in(COMMENDATIONS_SIN, kaineng(), refused);
    assert!(error.contains("the mission did not begin"), "{error}");
}

#[test]
fn commendations_sin_waits_for_a_revival_only_while_somebody_can_revive() {
    // Unyielding Aura, which Ogden has
    let reviver = SimSkill::revive(268).activation(ms(3_000));
    let in_first_fight = ms(87_000);
    let revived = encounter_as_assassin().knows(reviver);
    let revived = revived.at(in_first_fight, World::kill_player);
    let sim = play_farm(COMMENDATIONS_SIN, revived);
    let is_revived = |entry: &Entry| matches!(entry.what, Happened::Revived(_));
    assert!(sim.log().iter().any(is_revived));

    let wiped = encounter_as_assassin().at(in_first_fight, World::kill_party);
    let (error, sim) = error_in(COMMENDATIONS_SIN, kaineng(), wiped);
    assert!(error.contains("the player died"), "{error}");
    assert!(now(&sim) < in_first_fight + ms(15_000));
}

#[test]
fn commendations_sin_ends_well_when_it_is_interrupted() {
    let parts = [0.3, 0.6, 0.9];
    ends_well(COMMENDATIONS_SIN, kaineng(), encounter_as_assassin, &parts);
}

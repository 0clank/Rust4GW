//! Ministerial Commendations of bots/missions, as in `farms`. The foes come at made-up times and are weak.

use super::farms::*;
use super::*;

pub const MISSION: MapId = MapId(861);
const COMMENDATIONS: &str = "missions/ministerial_commendations";
/// MinisterialCommendations.au3: ID_MIKU_AGENT
const MIKU: AgentId = AgentId(58);
pub const KILL_SPOT: Position = Position::new(-850., -3_961.);

// GWA2_ID_Skills.au3
const CONVICTION: u32 = 1540;
const VITAL_BOON: u32 = 1506;
const GRENTHS_AURA: u32 = 2013;
pub const STANDARD_OF_HONOR: u32 = 2233;
pub const HUNDRED_BLADES: u32 = 381;
pub const WHIRLWIND: u32 = 2107;
const SIGNET_OF_SPIRITS: u32 = 1239;
const SPIRIT_LIGHT: u32 = 915;

pub fn kaineng() -> MapId {
    gw_data::maps::by_name("KAINENG_CENTER", std::time::SystemTime::now()).unwrap()
}

/// How long after the arrival the first group comes: after all that the bot does before.
const FIRST_GROUP: u64 = 34_000;

/// The Ministry of Purity comes once the player waits for it.
fn send_purity(world: &mut World, count: u32) {
    let waits = |me: Agent| me.position.distance_to(KILL_SPOT) < 50.;
    if world.player().is_some_and(waits) {
        for number in 0..count {
            let foe = Foe::at(300. + 20. * number as f32, -2_000.);
            let foe = foe.damage(5).notices(5_000.).drops(Stuff::gold(10));
            world.add_foe(foe);
        }
    } else {
        world.after(ms(500), move |world| send_purity(world, count));
    }
}

fn dervish(health: u32) -> Character {
    Character::new()
        .professions(Profession::Dervish, Some(Profession::Warrior))
        .health(health)
        .energy(100)
}

/// `first` foes at the podium, `purity` at the stairs.
pub fn encounter(first: u32, purity: u32) -> Scenario {
    encounter_with(first, purity, at_once(1))
}

/// The last hero has this skill.
fn encounter_with(first: u32, purity: u32, last: SimSkill) -> Scenario {
    let guard = Npc::at(2_240., -1_264.).answer(DialogId(0x84), move |world| {
        world.change_map(MISSION);
        world.after(ms(FIRST_GROUP), move |world| {
            for number in 0..first {
                let foe = Foe::at(-6_500., -4_700. + 20. * number as f32);
                world.add_foe(foe.health(200).damage(2));
            }
            send_purity(world, purity);
        });
    });
    // Enough that one of them has the number of Miku
    let mission = (0..70).fold(Map::explorable(MISSION, at(-5_800., -5_000.)), |map, _| {
        map.npc(Npc::at(-7_500., -5_500.))
    });
    let hero = |skill: SimSkill| Character::new().skill(skill);
    let spirits = (0..4).fold(
        Character::new()
            .professions(Profession::Ritualist, None)
            .skill(SimSkill::new(SIGNET_OF_SPIRITS, Effect::Nothing).recharge(ms(20_000))),
        |hero, number| hero.skill(at_once(3_000 + number)),
    );
    let idle = |primary| hero(at_once(1)).professions(primary, None);
    let (mesmer, ritualist) = (Profession::Mesmer, Profession::Ritualist);
    Scenario::new(Map::outpost(kaineng(), at(1_000., -1_300.)).npc(guard))
        .map(mission)
        .player(dervish(2_000))
        .available(HeroId(24), idle(mesmer))
        .available(HeroId(1), idle(mesmer))
        .available(HeroId(15), idle(mesmer))
        .available(HeroId(28), idle(mesmer))
        .available(HeroId(29), spirits.skill(at_once(SPIRIT_LIGHT)))
        .available(HeroId(25), idle(ritualist))
        .available(
            HeroId(14),
            hero(last).professions(Profession::Necromancer, None),
        )
        .knows(upkept(CONVICTION, 20, 10))
        .knows(upkept(VITAL_BOON, 20, 12))
        .knows(upkept(GRENTHS_AURA, 10, 10))
        .knows(upkept(STANDARD_OF_HONOR, 14, 18))
        .knows(upkept(HUNDRED_BLADES, 5, 8))
        .knows(
            SimSkill::damage(WHIRLWIND, 1_000)
                .adrenaline(130)
                .around(range::NEARBY)
                .range(range::ADJACENT),
        )
}

fn wrong_run(scenario: Scenario) -> (String, Sim) {
    let sim = scenario.start();
    let run = play_on(&bot(COMMENDATIONS), &sim);
    let error = run.error();
    assert_eq!(map_of(&sim), kaineng(), "{error}");
    (error, sim)
}

#[test]
fn commendations_kills_both_groups() {
    let sim = play_farm(COMMENDATIONS, encounter(5, 8));
    assert_eq!(map_of(&sim), kaineng());
    assert_eq!((is_dead(&sim), arrivals(&sim, MISSION)), (13, 1));
    assert_eq!(sim.world(|world| world.gold().carried), 80);
    assert_eq!(when_used(&sim, SIGNET_OF_SPIRITS).len(), 1);
    // Standard, Hundred Blades and Grenth's Aura before the strike, in this order
    let strike = when_used(&sim, WHIRLWIND)[0];
    let last = |skill| {
        let mut before = when_used(&sim, skill);
        before.retain(|at| *at < strike);
        before.pop().unwrap()
    };
    let times = [STANDARD_OF_HONOR, HUNDRED_BLADES, GRENTHS_AURA].map(last);
    assert!(times.is_sorted(), "{times:?}");
    assert!(strike - times[0] < ms(5_000), "{times:?}, {strike:?}");
}

#[test]
fn commendations_strikes_only_when_the_last_foe_has_come() {
    // One of them stays behind, close to where all come from
    let straggler = |world: &mut World| world.add_foe(Foe::at(1_000., -1_500.).notices(0.));
    let scenario = encounter(5, 8).player(dervish(20_000));
    let sim = scenario.at(ms(60_000), straggler).start();
    let run = play_on(&bot(COMMENDATIONS), &sim);
    assert_eq!(run.result, Ok(()));
    let infos = run.messages(Level::Info);
    let given_up = "Not all of them stand together, but the time is over";
    assert!(infos.contains(&given_up), "{infos:?}");
}

#[test]
fn commendations_heals_miku() {
    let sim = play_farm(
        COMMENDATIONS,
        encounter(5, 8).at(ms(50_000), |world| world.kill(MIKU)),
    );
    let heals = |entry: &Entry| {
        matches!(entry.what, Happened::Received { command: Command::UseHeroSkill { slot, target, .. }, .. }
            if slot.number() == 6 && target == Some(MIKU))
    };
    // Her death does not end the run, as in the original
    assert!(sim.log().iter().any(heals));
}

#[test]
fn commendations_fails_with_the_reason() {
    let (error, _) = wrong_run(encounter(0, 0));
    assert!(error.contains("Ministry of Purity did not come"), "{error}");

    // The game ends the mission
    let early = encounter(5, 8).at(ms(70_000), |world| world.change_map(kaineng()));
    let (error, _) = wrong_run(early);
    assert!(error.contains("the mission is over too early"), "{error}");

    let guard = Npc::at(2_240., -1_264.);
    let refused = Scenario::new(Map::outpost(kaineng(), at(1_000., -1_300.)).npc(guard));
    let refused = refused.player(Character::new().professions(Profession::Warrior, None));
    let (error, sim) = wrong_run(refused);
    assert!(error.contains("the mission did not begin"), "{error}");
    assert_eq!(answered(&sim, 0x84), 1);
}

#[test]
fn commendations_goes_on_if_a_hero_revives_the_player() {
    let reviver = SimSkill::revive(2).activation(ms(3_000));
    let scenario = encounter_with(5, 8, reviver).at(ms(50_000), |world| world.kill_player());
    let sim = play_farm(COMMENDATIONS, scenario);
    let log = sim.log();
    assert!(
        log.iter()
            .any(|entry| matches!(entry.what, Happened::Revived(_)))
    );
}

#[test]
fn commendations_ends_well_when_it_is_interrupted() {
    ends_well_whenever(COMMENDATIONS, kaineng(), || encounter(5, 8));
}

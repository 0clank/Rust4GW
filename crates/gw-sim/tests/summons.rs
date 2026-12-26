//! Allies from summoning stones. https://wiki.guildwars.com/wiki/Summoning_stone

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const STONE: ModelId = ModelId(30961);
const SICKNESS: SkillId = SkillId(2886);
const TEN_MINUTES: Duration = Duration::from_secs(600);
const HALF_AN_HOUR: Duration = Duration::from_secs(1_800);
const ALLY_HEALTH: u32 = 480;

fn at(x: f32) -> Position {
    Position::new(x, 0.0)
}

fn fighter(damage: u32) -> Fighter {
    Fighter::new(20)
        .weapon((damage, damage), DamageKind::Physical, ms(1_750))
        .armor(60)
}

fn ally() -> Summoned {
    Summoned::new(fighter(20), ALLY_HEALTH, 1_000.0)
}

fn stone(ally: Summoned) -> Summons {
    Summons::new(HALF_AN_HOUR, (SICKNESS, TEN_MINUTES)).one_of([ally])
}

fn player() -> Character {
    let character = Character::new().health(5_000).reach(1_000.0);
    character.fighter(fighter(0))
}

fn field() -> Map {
    Map::explorable(MapId(1), at(0.0))
}

fn start(map: Map, summons: Summons) -> Sim {
    let stones = Stuff::new(STONE).stack(3).summons(summons);
    Scenario::new(map).player(player()).carries(stones).start()
}

fn session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

fn wait(sim: &Sim, time: Duration) {
    session(sim).sleep(time).unwrap();
}

fn use_stone(sim: &Sim) {
    let bag = session(sim)
        .bag(BagIndex::new(1).unwrap())
        .unwrap()
        .unwrap();
    let mut items = bag.items.iter();
    let item = items.find(|(_, item)| item.model == STONE).unwrap().1.id;
    session(sim).send(Command::UseItem(item)).unwrap();
    wait(sim, ms(500));
}

fn allies(sim: &Sim) -> Vec<Agent> {
    let those = sim.world(|world| world.fighting()).into_iter();
    let those = those.filter(|(who, ..)| *who == Who::Summoned);
    those.map(|(_, _, agent, _)| agent).collect()
}

fn refused(sim: &Sim) -> Vec<&'static str> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Refused { reason, .. } => Some(reason),
        _ => None,
    })
    .collect()
}

fn hurt(sim: &Sim, wanted: Who) -> Vec<f32> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Hurt { who, points, .. } if who == wanted && points > 0.0 => Some(points.round()),
        _ => None,
    })
    .collect()
}

#[test]
fn a_stone_calls_an_ally_and_makes_the_player_unable_to_use_another_for_10_minutes() {
    let sim = start(field(), stone(ally()));
    use_stone(&sim);
    assert_eq!(allies(&sim).len(), 1);
    assert_eq!(sim.world(|world| world.carried(STONE)), 2);
    let ally = allies(&sim)[0].id;
    sim.world(|world| world.kill(ally));
    wait(&sim, Duration::from_secs(590));
    use_stone(&sim);
    assert_eq!(refused(&sim), ["the player has Summoning Sickness"]);
    assert_eq!(sim.world(|world| world.carried(STONE)), 2);
    wait(&sim, Duration::from_secs(10));
    use_stone(&sim);
    assert_eq!(allies(&sim).len(), 1);
}

#[test]
fn the_sickness_does_not_end_with_the_death_of_the_player() {
    let sim = start(field().shrine(at(0.0)), stone(ally()));
    use_stone(&sim);
    sim.world(|world| world.kill_player());
    wait(&sim, Duration::from_secs(30));
    let effects = session(&sim).effects(Member::Player).unwrap();
    assert!(effects.iter().any(|it| it.skill == SICKNESS));
}

#[test]
fn a_second_one_waits_until_the_first_is_gone_after_half_an_hour() {
    let sim = start(field(), stone(ally()));
    use_stone(&sim);
    wait(&sim, Duration::from_secs(1_700));
    use_stone(&sim);
    assert_eq!(refused(&sim), ["there is a summoned ally already"]);
    wait(&sim, Duration::from_secs(101));
    assert!(allies(&sim).is_empty());
    use_stone(&sim);
    assert_eq!(allies(&sim).len(), 1);
}

#[test]
fn a_stone_does_nothing_in_an_outpost_or_for_a_player_of_too_high_a_level() {
    let outpost = Map::outpost(MapId(1), at(0.0));
    let in_outpost = start(outpost, stone(ally()));
    let too_high = start(field(), stone(ally()).only_below(20));
    for (sim, reason) in [
        (
            in_outpost,
            "allies can only be summoned in explorable areas",
        ),
        (too_high, "the level of the player is too high"),
    ] {
        use_stone(&sim);
        assert_eq!(refused(&sim), [reason]);
        assert_eq!(sim.world(|world| world.carried(STONE)), 3);
    }
}

/// Imperial Guard: one that always comes, and two with the same skills. https://wiki.guildwars.com/wiki/Imperial_Guard_Ally
#[test]
fn all_parts_come_and_the_same_ones_are_the_same() {
    let of = |level| Summoned::new(Fighter::new(level), ALLY_HEALTH, 100.0);
    let summons = Summons::new(HALF_AN_HOUR, (SICKNESS, TEN_MINUTES));
    let summons = summons.one_of([of(20)]).same_of(2, (1..10).map(of));
    let sim = start(field(), summons);
    use_stone(&sim);
    let levels: Vec<_> = allies(&sim).iter().map(|it| it.level).collect();
    assert_eq!((levels.len(), levels[0]), (3, 20));
    assert_eq!(levels[1], levels[2]);
}

#[test]
fn an_ally_follows_the_player_and_does_not_look_for_foes_far_away() {
    let sim = start(
        field().foe(Foe::at(6_000.0, 0.0).fighter(fighter(0))),
        stone(ally()),
    );
    use_stone(&sim);
    session(&sim).send(Command::Move(at(2_500.0))).unwrap();
    wait(&sim, Duration::from_secs(15));
    let ally = allies(&sim)[0].position;
    assert!(ally.distance_to(at(2_500.0)) < 300.0, "{ally:?}");
    assert!(hurt(&sim, Who::Foe).is_empty());
}

#[test]
fn it_fights_with_its_attacks_and_its_skills_and_foes_fight_it() {
    let bolt = SimSkill::new(900, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .recharge(ms(5_000))
        .energy(0)
        .does(
            SkillKind::Spell,
            Aim::Foe,
            [Deed::new(Does::Damage(77, None), To::Target)],
        );
    let foe = Foe::at(900.0, 0.0).health(5_000).reach(1_000.0);
    let sim = start(
        field().foe(foe.fighter(fighter(20))),
        stone(ally().skill(bolt)),
    );
    use_stone(&sim);
    wait(&sim, Duration::from_secs(40));
    let lost = hurt(&sim, Who::Foe);
    assert!(
        lost.contains(&77.0) && lost.iter().any(|it| *it != 77.0),
        "{lost:?}"
    );
    assert!(!hurt(&sim, Who::Summoned).is_empty());
}

/// "do not affect the party because summoned creatures are not part of the party"
// https://wiki.guildwars.com/wiki/Imperial_Guard_Ally
#[test]
fn it_is_an_ally_for_healing_but_not_part_of_the_party() {
    let heals = |to| {
        SimSkill::new(901, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(250))
            .energy(0)
            .does(
                SkillKind::Spell,
                Aim::Ally,
                [Deed::new(Does::Heal(100), to)],
            )
    };
    let healed = |to| {
        let stones = Stuff::new(STONE).stack(3).summons(stone(ally()));
        let healer = player().skill(heals(to));
        let sim = Scenario::new(field()).player(healer).carries(stones);
        let sim = sim.start();
        use_stone(&sim);
        let ally = allies(&sim)[0].id;
        sim.world(|world| world.set_health(ally, 0.5));
        let slot = SkillSlot::new(1).unwrap();
        let target = Some(ally);
        session(&sim)
            .send(Command::UseSkill { slot, target })
            .unwrap();
        wait(&sim, ms(1_000));
        let all = sim.world(|world| world.fighting()).into_iter();
        let mut left = all.filter(|(who, ..)| *who == Who::Summoned);
        left.next().unwrap().3 > 300.0
    };
    assert!(healed(To::Target));
    assert!(!healed(To::Party(1_200.0)));
}

const SUPPORT: SkillId = SkillId(2235);

/// Uses a skill that calls this ally on the first foe, and waits so long.
fn call(called: CalledAlly, foes: &[f32], time: Duration) -> Sim {
    let calls = SimSkill::new(SUPPORT.0, Effect::Nothing)
        .range(1_200.0)
        .activation(ms(250))
        .recharge(ms(1_000))
        .energy(0)
        .does(
            SkillKind::Spell,
            Aim::Foe,
            [Deed::new(Does::CallAlly(called), To::Target)],
        );
    let map = foes.iter().fold(field(), |map, x| {
        let foe = Foe::at(*x, 0.0).health(5_000).reach(100.0);
        map.foe(foe.fighter(fighter(0)))
    });
    let sim = Scenario::new(map).player(player().skill(calls)).start();
    use_skill(&sim);
    wait(&sim, time);
    sim
}

fn use_skill(sim: &Sim) {
    let target = sim.world(|world| world.foes())[0].id;
    let slot = SkillSlot::new(1).unwrap();
    let target = Some(target);
    session(sim)
        .send(Command::UseSkill { slot, target })
        .unwrap();
}

fn assassin() -> Summoned {
    Summoned::new(fighter(20), ALLY_HEALTH, 100.0)
}

/// "it is spawned directly next to the target". https://wiki.guildwars.com/wiki/Ebon_Vanguard_Assassin_Support
#[test]
fn an_ally_that_a_skill_calls_fights_beside_the_target_until_its_time_is_over() {
    let called = CalledAlly::new(assassin().into(), Duration::from_secs(12));
    let sim = call(called, &[1_000.0], ms(1_000));
    let all = allies(&sim);
    assert_eq!(all.len(), 1);
    let foe = sim.world(|world| world.foes())[0].position;
    assert!(all[0].position.distance_to(foe) < 150.0, "{all:?}");
    wait(&sim, Duration::from_secs(10));
    assert!(!hurt(&sim, Who::Foe).is_empty());
    let player = sim.world(|world| world.player()).unwrap().id;
    let made_by = sim.world(|world| world.made_by(all[0].id));
    assert_eq!(made_by, Some((player, SUPPORT)));
    wait(&sim, Duration::from_secs(2));
    assert!(allies(&sim).is_empty());
}

/// "You can create multiple Assassins in an area". https://wiki.guildwars.com/wiki/Ebon_Vanguard_Assassin_Support
/// "Only 1 Asura Summon can be active at a time". https://wiki.guildwars.com/wiki/Summon_Ruby_Djinn
#[test]
fn only_allies_of_which_there_can_be_one_take_the_place_of_the_last_one() {
    let called = CalledAlly::new(assassin().into(), Duration::from_secs(12));
    for (called, wanted) in [(called.clone(), 2), (called.only_one(), 1)] {
        let sim = call(called, &[1_000.0], ms(3_000));
        use_skill(&sim);
        wait(&sim, ms(1_000));
        assert_eq!(allies(&sim).len(), wanted);
    }
}

#[test]
fn an_ally_of_a_skill_does_not_keep_the_player_from_using_a_stone() {
    let called = CalledAlly::new(assassin().into(), Duration::from_secs(12));
    let calls = SimSkill::new(SUPPORT.0, Effect::Nothing)
        .activation(ms(250))
        .energy(0)
        .does(
            SkillKind::Spell,
            Aim::Own,
            [Deed::new(Does::CallAlly(called), To::Own)],
        );
    let stones = Stuff::new(STONE).stack(3).summons(stone(ally()));
    let sim = Scenario::new(field()).player(player().skill(calls));
    let sim = sim.carries(stones).start();
    let slot = SkillSlot::new(1).unwrap();
    let target = None;
    session(&sim)
        .send(Command::UseSkill { slot, target })
        .unwrap();
    wait(&sim, ms(1_000));
    assert_eq!(allies(&sim).len(), 1);
    use_stone(&sim);
    assert_eq!(allies(&sim).len(), 2);
}

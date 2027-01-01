//! What foes do besides fighting the party: whom they fight, when they begin, and what they run from.

#![allow(clippy::unwrap_used)]

use std::collections::HashMap;
use std::time::Duration;

use gw_core::{
    Agent, AgentId, Command, Game, HeroId, HeroIndex, MapId, Position, SkillId, SkillSlot,
};
use gw_sim::fight::*;
use gw_sim::{
    Character, Effect, Foe, Ground, Happened, Map, Moves, Scenario, Sim, SimSkill, Who, ms,
};

/// Does 40 to the armor of others here, every 1.75 s.
fn foe(x: f32) -> Foe {
    let fighter = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
    Foe::at(x, 0.0).health(1_000).fighter(fighter.armor(60))
}

/// The player stands at 0, and does nothing by itself.
fn begin(player: Character, foes: impl IntoIterator<Item = Foe>, is_hard: bool) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(map, Map::foe);
    let player = player.health(100_000).energy(1_000);
    let player = player.fighter(Fighter::new(20).armor(60));
    let scenario = Scenario::new(map).player(player);
    if is_hard {
        scenario.hard_mode().start()
    } else {
        scenario.start()
    }
}

fn start(player: Character, foes: impl IntoIterator<Item = Foe>) -> Sim {
    begin(player, foes, true)
}

fn wait(sim: &Sim, milliseconds: u64) {
    sim.sleep(Duration::from_millis(milliseconds));
}

fn foes(sim: &Sim) -> Vec<Agent> {
    sim.world(|world| world.foes())
}

fn health(sim: &Sim) -> Vec<f32> {
    foes(sim).iter().map(|foe| foe.health).collect()
}

fn players_health(sim: &Sim) -> f32 {
    sim.world(|world| world.player().unwrap().health)
}

/// The player uses the first skill on the first foe.
fn use_on_first(sim: &Sim) {
    let target = Some(foes(sim)[0].id);
    let slot = SkillSlot::new(1).unwrap();
    sim.send(&Command::UseSkill { slot, target }).unwrap();
}

const FAR: f32 = 3_500.0;

#[test]
fn foes_of_rival_camps_fight_each_other_far_from_the_party() {
    let sim = start(
        Character::new(),
        [foe(FAR).camp(2, [3]), foe(FAR + 900.0).camp(3, [])],
    );
    wait(&sim, 15_000);
    assert!(
        health(&sim).iter().all(|it| *it < 1.0),
        "{:?}",
        health(&sim)
    );
    assert_eq!(players_health(&sim), 1.0);
}

#[test]
fn foes_of_other_camps_leave_each_other_alone_and_fight_the_party_together() {
    let sim = start(
        Character::new(),
        [
            foe(800.0).camp(2, [4]).in_group(1),
            foe(1_600.0).camp(3, []).in_group(1),
            foe(900.0),
        ],
    );
    wait(&sim, 15_000);
    assert_eq!(health(&sim), [1.0, 1.0, 1.0]);
    let player = Position::new(0.0, 0.0);
    let near = |foe: &Agent| foe.position.distance_to(player) < 300.0;
    assert!(foes(&sim).iter().all(near));
}

/// In recordings nobody had lost health when the party came close enough to see them.
#[test]
fn rivals_wait_until_the_party_can_see_them() {
    let two = [foe(6_000.0).camp(2, [3]), foe(6_900.0).camp(3, [])];
    let sim = start(Character::new(), two);
    wait(&sim, 15_000);
    assert_eq!(health(&sim), [1.0, 1.0]);
    sim.world(|world| world.put_player(Position::new(2_500.0, 0.0)));
    wait(&sim, 15_000);
    assert!(health(&sim).iter().all(|it| *it < 1.0));
}

/// Recorded in Boreas Seabed: Outcasts in sight stood 1,600 from Naga for 40 s in peace, until the party could see those too.
#[test]
fn foes_in_sight_leave_a_rival_alone_that_the_party_cannot_see() {
    let two = [foe(4_600.0).camp(2, [3]), foe(5_300.0).camp(3, [])];
    let sim = start(Character::new(), two);
    wait(&sim, 15_000);
    assert_eq!(health(&sim), [1.0, 1.0]);
    sim.world(|world| world.put_player(Position::new(500.0, 0.0)));
    wait(&sim, 15_000);
    assert!(health(&sim).iter().all(|it| *it < 1.0));
}

/// The spirit of a foe is of the same camp.
#[test]
fn spirits_of_a_foe_attack_its_rivals() {
    let pain = Spirit::new(20, ms(60_000)).attacks(Does::Damage(100, None));
    let deed = Deed::new(Does::Summon(pain), To::Own);
    let ritual = SimSkill::new(1, Effect::Nothing)
        .activation(ms(500))
        .recharge(ms(60_000))
        .does(SkillKind::Ritual, Aim::Own, [deed]);
    let unarmed = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    let unarmed = unarmed.energy(40);
    let caller = Foe::at(FAR, 0.0).health(1_000).fighter(unarmed.clone());
    let other = Foe::at(FAR + 900.0, 0.0).health(1_000).fighter(unarmed);
    let sim = start(
        Character::new(),
        [caller.camp(2, [3]).skill(ritual), other.camp(3, [2])],
    );
    wait(&sim, 20_000);
    assert_eq!(health(&sim)[0], 1.0);
    assert!(health(&sim)[1] < 1.0);
}

/// Its own range goes for both, but the party is too far for this one.
#[test]
fn a_foe_that_fights_rivals_does_not_go_for_a_party_it_has_not_noticed() {
    let weak = foe(2_400.0).camp(3, []).health(100);
    let sim = start(Character::new(), [foe(2_000.0).camp(2, [3]), weak]);
    wait(&sim, 30_000);
    assert!(foes(&sim)[1].is_dead());
    assert_eq!(players_health(&sim), 1.0);
}

fn hex() -> SimSkill {
    let stay = Stay::new(ms(5_000)).gives(Gives::HealthPips(0.0));
    let deed = Deed::new(Does::Leaves(stay), To::Target);
    SimSkill::new(1, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(500))
        .does(SkillKind::Hex, Aim::Foe, [deed])
}

/// https://wiki.guildwars.com/wiki/Passive_foe
#[test]
fn a_passive_foe_fights_only_after_somebody_used_a_skill_on_it() {
    let sim = start(
        Character::new().skill(hex()),
        [foe(300.0).passive(), foe(400.0).passive()],
    );
    wait(&sim, 10_000);
    assert_eq!(players_health(&sim), 1.0);
    use_on_first(&sim);
    wait(&sim, 5_000);
    assert!(players_health(&sim) < 1.0);
    let awake = sim.world(|world| world.fighting());
    let awake = awake.iter().filter(|(_, is_awake, ..)| *is_awake).count();
    assert_eq!(awake, 1);
}

/// Lasts 10 s.
fn preparation(id: u32) -> SimSkill {
    let stay = Stay::new(ms(10_000)).gives(Gives::HealthPips(1.0));
    let deed = Deed::new(Does::Leaves(stay), To::Own);
    SimSkill::new(id, Effect::Nothing).activation(ms(500)).does(
        SkillKind::Preparation,
        Aim::Own,
        [deed],
    )
}

fn times_used(sim: &Sim, id: u32) -> usize {
    let log = sim.log();
    let is_it =
        |what: &Happened| matches!(what, Happened::SkillUsed { skill, .. } if skill.0 == id);
    log.iter().filter(|entry| is_it(&entry.what)).count()
}

/// Recorded rangers renewed Kindle Arrows as soon as it ended, with nobody near.
#[test]
fn foes_and_heroes_keep_up_only_some_skills_outside_of_fights() {
    let with_energy = Fighter::new(20).energy(40);
    let foe = Foe::at(FAR, 0.0).fighter(with_energy.clone());
    let foe = foe.skill(preparation(1).kept_up()).skill(preparation(2));
    let hero = Character::new().energy(40).fighter(with_energy);
    let hero = hero.skill(preparation(3).kept_up()).skill(preparation(4));
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe);
    let sim = Scenario::new(map).hero(HeroId(1), hero).start();
    wait(&sim, 35_000);
    assert!(
        (3..=4).contains(&times_used(&sim, 1)),
        "{}",
        times_used(&sim, 1)
    );
    assert!(
        (3..=4).contains(&times_used(&sim, 3)),
        "{}",
        times_used(&sim, 3)
    );
    assert_eq!((times_used(&sim, 2), times_used(&sim, 4)), (0, 0));
}

/// Foes use Life whenever it is ready, https://wiki.guildwars.com/wiki/Life. Recorded Afflicted Ritualists did so again every
/// 21 s, with the party and every fight far away.
#[test]
fn foes_renew_life_outside_of_fights_too() {
    let spirit = Deed::new(Does::Summon(Spirit::new(10, ms(20_000))), To::Own);
    let life = SimSkill::new(1, Effect::Nothing).activation(ms(500));
    let life = life.does(SkillKind::Ritual, Aim::Own, [spirit]).renewed();
    let life = life.recharge(ms(20_000));
    let foe = Foe::at(FAR, 0.0).fighter(Fighter::new(20).energy(40));
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe.skill(life));
    let sim = Scenario::new(map).start();
    wait(&sim, 70_000);
    let uses = times_used(&sim, 1);
    assert!((3..=4).contains(&uses), "{uses}");
}

/// A new spirit of a nature ritual ends the last one of the same type, whoever made it. Three foes would do so in turns without end.
/// Recorded foes began one only while none of that type was near, but some of them two or three at the same time.
#[test]
fn a_nature_ritual_of_another_foe_is_as_good_as_ones_own() {
    const LACERATE: u32 = 961;
    let spirit = Deed::new(Does::Summon(Spirit::new(10, ms(60_000))), To::Own);
    let ritual = SimSkill::new(LACERATE, Effect::Nothing).activation(ms(500));
    let ritual = ritual.does(SkillKind::Ritual, Aim::Own, [spirit]).kept_up();
    let ritual = ritual.recharge(ms(15_000));
    let foe = |y| Foe::at(FAR, y).fighter(Fighter::new(20).energy(40));
    let foes = [0.0, 100.0, 200.0].map(|y| foe(y).skill(ritual.clone()));
    let sim = begin(Character::new(), foes, false);
    wait(&sim, 5_000);
    let first = times_used(&sim, LACERATE);
    assert!((1..=3).contains(&first), "{first}");
    wait(&sim, 50_000);
    assert_eq!(times_used(&sim, LACERATE), first);
    // Again when the last one is gone
    wait(&sim, 15_000);
    assert!(times_used(&sim, LACERATE) > first);
}

/// So many times damage, a second apart, to all within 240 of where the target stood.
fn storm(times: u64) -> SimSkill {
    let around = To::FoesAround {
        range: 240.0,
        with_target: true,
        most: None,
    };
    let hit = Deed::new(Does::Damage(10, None), around);
    let hits = (1..=times).map(|second| Does::Later(ms(second * 1_000), vec![hit.clone()]));
    SimSkill::new(1, Effect::Nothing)
        .range(1_300.0)
        .activation(ms(500))
        .does(
            SkillKind::Spell,
            Aim::Foe,
            hits.map(|does| Deed::new(does, To::Target)),
        )
}

/// Hits for nothing.
fn unarmed() -> Fighter {
    Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750))
}

/// Attacks from where it stands.
fn archer(x: f32) -> Foe {
    foe(x).reach(1_200.0)
}

/// How far the foes are from where the first one stood, a while after a skill on it that ends after 500 ms.
fn after_storm(sim: &Sim, milliseconds: u64) -> Vec<f32> {
    wait(sim, 1_000);
    let middle = foes(sim)[0].position;
    use_on_first(sim);
    wait(sim, 600 + milliseconds);
    let foes = foes(sim).into_iter();
    foes.map(|foe| foe.position.distance_to(middle)).collect()
}

/// https://wiki.guildwars.com/wiki/Scatter
#[test]
fn foes_run_out_of_a_place_that_is_damaged_every_second() {
    let caster = || Character::new().skill(storm(8));
    let foes = || [archer(1_000.0), archer(1_100.0)];
    let hard = start(caster(), foes());
    assert!(after_storm(&hard, 1_800).iter().all(|far| *far <= 100.0));
    wait(&hard, 1_800);
    let far = |sim: &Sim| {
        let middle = Position::new(1_000.0, 0.0);
        let foes = sim.world(|world| world.foes()).into_iter();
        let far = foes.map(|foe| foe.position.distance_to(middle));
        far.fold(f32::MAX, f32::min)
    };
    assert!(far(&hard) > 240.0, "{}", far(&hard));
    // In normal mode they stay a second longer
    let normal = begin(caster(), foes(), false);
    assert!(after_storm(&normal, 2_800).iter().all(|far| *far <= 100.0));
    wait(&normal, 1_800);
    assert!(far(&normal) > 240.0, "{}", far(&normal));
}

#[test]
fn foes_do_not_run_from_a_single_hit() {
    let sim = start(Character::new().skill(storm(1)), [archer(1_000.0)]);
    assert!(after_storm(&sim, 4_000)[0] < 1.0);
}

/// Such as Siege Wurms, and Brooding Thorns, which only get out of area damage.
#[test]
fn foes_that_never_move_attack_only_what_is_in_reach() {
    let near = |moves| archer(1_000.0).moves(moves);
    let caster = || Character::new().skill(storm(8));
    let sim = start(
        caster(),
        [near(Moves::Never), foe(800.0).moves(Moves::Never)],
    );
    assert!(after_storm(&sim, 5_000)[0] < 1.0);
    assert!(players_health(&sim) < 1.0);
    assert_eq!(foes(&sim)[1].position, Position::new(800.0, 0.0));
    let flees = start(caster(), [near(Moves::OnlyFlees)]);
    assert!(after_storm(&flees, 5_000)[0] > 240.0);
}

/// One of 11 hits makes a hero leave, so nearly all are gone after 60.
#[test]
fn heroes_run_too_and_stay_outside() {
    let rain = |times| storm(times).recharge(ms(100_000));
    let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    let caster = archer(1_000.0).fighter(fighter.energy(60)).skill(rain(60));
    let hero = || Character::new().health(5_000).fighter(Fighter::new(20));
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(caster);
    let player = hero().health(100_000);
    let sim = Scenario::new(map)
        .player(player)
        .hero(HeroId(1), hero())
        .start();
    wait(&sim, 60_000);
    let used = sim.log().into_iter().find_map(|entry| match entry.what {
        Happened::SkillUsed { target, .. } => Some(target),
        _ => None,
    });
    assert!(used.is_some());
    let hero = sim.world(|world| world.heroes())[0].clone();
    let player = sim.world(|world| world.player().unwrap().position);
    assert!(hero.position.distance_to(player) > 200.0);
}

/// https://wiki.guildwars.com/wiki/Resurrection and https://wiki.guildwars.com/wiki/Vanquisher
#[test]
fn a_foe_revives_others_of_its_side_and_they_do_not_count_again() {
    let revive = Does::Revive {
        health: Some(25),
        energy: 0,
    };
    let deed = Deed::new(revive, To::Target);
    let chant = SimSkill::new(1, Effect::Nothing)
        .range(1_300.0)
        .activation(ms(1_000))
        .does(SkillKind::Spell, Aim::DeadAlly, [deed]);
    let monk = |x| foe(x).fighter(Fighter::new(20).energy(100));
    let sim = start(
        Character::new(),
        [foe(FAR), monk(FAR + 300.0).skill(chant), foe(FAR + 3_000.0)],
    );
    let count = || {
        let vanquish = sim.vanquish().unwrap();
        (vanquish.killed, vanquish.left)
    };
    let (first, monk, third) = (foes(&sim)[0].id, foes(&sim)[1].id, foes(&sim)[2].id);
    sim.world(|world| world.kill(first));
    wait(&sim, 500);
    assert_eq!(count(), (1, 2));
    wait(&sim, 5_000);
    let revived = |id| sim.log().iter().any(|it| it.what == Happened::Revived(id));
    assert!(revived(first));
    assert_eq!(count(), (1, 2));
    for id in [monk, first] {
        sim.world(|world| world.kill(id));
    }
    wait(&sim, 5_000);
    assert_eq!(count(), (2, 1));
    // Nobody who can is left
    sim.world(|world| world.kill(third));
    wait(&sim, 5_000);
    assert!(!revived(third));
}

/// In recordings foes raised the nearest of several dead allies in 70 of 87 cases, and hardly ever one that could have raised others.
#[test]
fn a_foe_revives_the_nearest_ally_and_not_one_that_can_revive_too() {
    let revive = Does::Revive {
        health: Some(25),
        energy: 0,
    };
    let chant = || {
        SimSkill::new(1, Effect::Nothing)
            .range(1_300.0)
            .activation(ms(1_000))
            .recharge(ms(600_000))
            .does(
                SkillKind::Spell,
                Aim::DeadAlly,
                [Deed::new(revive.clone(), To::Target)],
            )
    };
    let monk = |x| {
        let fighter = Fighter::new(20).energy(100);
        foe(x).fighter(fighter).skill(chant())
    };
    let sim = start(
        Character::new(),
        [monk(FAR), foe(FAR + 200.0), monk(FAR + 400.0)],
    );
    let (near, far) = (foes(&sim)[1].id, foes(&sim)[2].id);
    for id in [far, near] {
        sim.world(|world| world.kill(id));
    }
    wait(&sim, 5_000);
    let revived = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::Revived(id) => Some(id),
        _ => None,
    });
    assert_eq!(revived.collect::<Vec<_>>(), [near]);
}

/// Whom foes attack, by whom and when, in the order of time.
fn attacks(sim: &Sim) -> Vec<(Duration, AgentId, AgentId)> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Attacks {
            by,
            target: Some(target),
        } => Some((entry.at, by, target)),
        _ => None,
    })
    .collect()
}

/// Two heroes with this armor, who do nothing, and eight archers that reach both of them.
fn between_two_heroes(armor: [i32; 2], seed: u64) -> Sim {
    let hero = |armor| {
        let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
        Character::new()
            .health(100_000)
            .fighter(fighter.armor(armor))
    };
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = (0..8).fold(map, |map, _| map.foe(archer(1_000.0)));
    let scenario = Scenario::new(map).player(hero(60)).seed(seed);
    let scenario = scenario.hero(HeroId(1), hero(armor[0]));
    let sim = scenario.hero(HeroId(2), hero(armor[1])).start();
    wait(&sim, 60_000);
    sim
}

/// https://wiki.guildwars.com/wiki/Foe
#[test]
fn foes_choose_those_with_less_armor() {
    let sim = between_two_heroes([140, 40], 1);
    let heroes = sim.world(|world| world.heroes());
    let all = attacks(&sim);
    let on = |hero: usize| all.iter().filter(|it| it.2 == heroes[hero].id).count();
    assert!(on(1) > 5 * on(0), "{} and {}", on(1), on(0));
}

/// In 2,800 recorded choices of foes who fight hand to hand a target was worth less for each foe beside it but the first. If only the first
/// one counted, all eight would choose the same one in 11% of the fights.
#[test]
fn foes_who_fight_hand_to_hand_do_not_all_choose_the_same_one() {
    let all_on_one = |seed: &u64| {
        let hero = Character::new().health(100_000).fighter(Fighter::new(20));
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = (0..8).fold(map, |map, it| map.foe(foe(600.0 + 100.0 * it as f32)));
        let sim = Scenario::new(map).player(hero.clone()).seed(*seed);
        let sim = sim.hero(HeroId(1), hero.clone()).hero(HeroId(2), hero);
        let sim = sim.start();
        wait(&sim, 10_000);
        let all = attacks(&sim);
        let mut firsts = foes(&sim)
            .into_iter()
            .map(|foe| all.iter().find(|it| it.1 == foe.id).map(|it| it.2));
        let first = firsts.next().flatten();
        first.is_some() && firsts.all(|it| it == first)
    };
    let part = (1..=200).filter(all_on_one).count() as f32 / 200.0;
    assert!(part < 0.08, "{part}");
}

/// Recorded foes who fight hand to hand went for the nearest one of us two seconds before their first blow in 32% of 930 cases, and simulated
/// ones in 48%. So whoever was 100 in front of the others got the first blow of 93% of these foes.
#[test]
fn foes_run_past_whoever_is_a_little_in_front() {
    let on_first = |seed| {
        let hero = Character::new().health(100_000).fighter(Fighter::new(20));
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = (0..6).fold(map, |map, it| map.foe(foe(1_100.0 + 50.0 * it as f32)));
        let sim = Scenario::new(map).player(hero.clone()).seed(seed);
        let sim = sim.hero(HeroId(1), hero.clone()).hero(HeroId(2), hero);
        let sim = sim.start();
        let first = sim.world(|world| {
            let heroes = world.heroes();
            world.put(heroes[0].id, Position::new(100.0, 0.0));
            world.put(heroes[1].id, Position::new(0.0, 100.0));
            heroes[0].id
        });
        wait(&sim, 10_000);
        let all = attacks(&sim);
        let of = |foe: &Agent| all.iter().find(|it| it.1 == foe.id).map(|it| it.2);
        foes(&sim)
            .iter()
            .filter(|foe| of(foe) == Some(first))
            .count()
    };
    let part = (1..=60).map(on_first).sum::<usize>() as f32 / 360.0;
    assert!((0.5..0.8).contains(&part), "{part}");
}

/// In 4,700 recorded choices from afar those whom foes within 300 attacked counted twice as much as those whom only foes more than 700 away
/// attacked.
#[test]
fn foes_who_shoot_choose_the_target_of_others_more_often_if_these_are_near() {
    let choose_the_same = |second: Position| {
        let same = |seed| {
            let member = || Character::new().health(100_000).fighter(Fighter::new(20));
            let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
            let fighter = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
            let other = Foe::at(second.x, second.y).health(1_000).fighter(fighter);
            let map = map.foe(archer(1_000.0)).foe(other.reach(1_200.0));
            let scenario = Scenario::new(map).player(member()).seed(seed);
            let scenario = (1..=4).fold(scenario, |all, id| all.hero(HeroId(id), member()));
            let sim = scenario.start();
            // In a row, so that each of them is as far from one foe as from the other
            let heroes = sim.world(|world| world.heroes());
            for ((it, number), y) in heroes.iter().zip(1..).zip([-120.0, -60.0, 60.0, 120.0]) {
                let hero = HeroIndex::new(number).unwrap();
                let at = Some(Position::new(0.0, y));
                sim.send(&Command::FlagHero { hero, at }).unwrap();
                sim.world(|world| world.put(it.id, Position::new(0.0, y)));
            }
            wait(&sim, 60_000);
            let all = attacks(&sim);
            let both = all.windows(2).filter(|two| two[0].1 != two[1].1);
            both.map(|two| two[0].2 == two[1].2).collect::<Vec<_>>()
        };
        let all: Vec<_> = (1..=60).flat_map(same).collect();
        all.iter().filter(|it| **it).count() as f32 / all.len() as f32
    };
    let near = choose_the_same(Position::new(1_000.0, 50.0));
    let far = choose_the_same(Position::new(-1_000.0, 0.0));
    assert!(near > far + 0.05, "{near} and {far}");
}

/// In 2,141 recorded choices from afar somebody counted for more if another foe had attacked it or used a skill on it within 8 s, also if
/// that foe had turned to somebody else since then.
#[test]
fn foes_also_go_for_those_whom_others_have_left() {
    let member = || {
        let unhurt = Fighter::new(20).armor(60);
        Character::new().health(100_000).fighter(unhurt)
    };
    let hurts = Deed::new(Does::Damage(0, None), To::Target);
    let spell = SimSkill::new(1, Effect::Nothing).range(1_250.0);
    let spell = spell
        .recharge(ms(5_000))
        .does(SkillKind::Spell, Aim::Foe, [hurts]);
    let (mut on_left, mut on_others) = (0, 0);
    for seed in 1..=24 {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let one = archer(1_000.0).health(1_000_000).fighter(unarmed());
        let map = map.foe(one.clone()).foe(one.skill(spell.clone()));
        let scenario = Scenario::new(map).player(member()).seed(seed);
        let scenario = (1..=4).fold(scenario, |all, id| all.hero(HeroId(id), member()));
        let sim = scenario.start();
        wait(&sim, 200_000);
        let [one, other] = [0, 1].map(|it| foes(&sim)[it].id);
        // Whom the other one has gone for, when, and whom it goes for now. Then the last target of the first one
        let mut gone_for: Vec<(Duration, AgentId)> = Vec::new();
        let mut last = None;
        for entry in sim.log() {
            let (by, target) = match entry.what {
                Happened::Attacks {
                    by,
                    target: Some(target),
                } => (by, target),
                Happened::SkillBegun { by, target, .. } => (by, target),
                _ => continue,
            };
            if by == other {
                gone_for.push((entry.at, target));
            } else if by == one {
                let now = gone_for.last().map(|it| it.1);
                let mut before = gone_for.iter().filter(|it| it.0 + ms(4_000) > entry.at);
                let is_left = before.any(|it| Some(it.1) != now && it.1 == target);
                let has_left = gone_for
                    .iter()
                    .any(|it| it.0 + ms(4_000) > entry.at && Some(it.1) != now);
                if last.is_some_and(|it| it != target) && has_left && Some(target) != now {
                    if is_left {
                        on_left += 1;
                    } else {
                        on_others += 1;
                    }
                }
                last = Some(target);
            }
        }
    }
    // Of the four that it can turn to two or three were not left. Without this it was 5 and 16
    assert!(on_left > on_others, "{on_left} and {on_others}");
}

/// With a minion more than 600 nearer than anybody of the party 24% of the recorded foes still did not go for minions after their target
/// had died. If the way counted as much as for a foe that turns to somebody else, one in 200 would go past the player here.
#[test]
fn a_foe_goes_by_the_way_less_after_its_target_has_died() {
    let goes_past_the_player = |seed: &u64| {
        let member = |health| Character::new().health(health).fighter(Fighter::new(20));
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe(100.0));
        let scenario = Scenario::new(map).player(member(100_000)).seed(*seed);
        let scenario = scenario.hero(HeroId(1), member(10));
        let sim = scenario.hero(HeroId(2), member(100_000)).start();
        let [weak, away] = [0, 1].map(|it| sim.world(|world| world.heroes()[it].id));
        let at = Some(Position::new(100.0, 500.0));
        let hero = HeroIndex::new(2).unwrap();
        sim.send(&Command::FlagHero { hero, at }).unwrap();
        sim.world(|world| {
            world.put(weak, Position::new(150.0, 0.0));
            world.put(away, Position::new(100.0, 500.0));
        });
        wait(&sim, 20_000);
        let log = sim.log().into_iter();
        let mut died = log.filter_map(|it| (it.what == Happened::Died(weak)).then_some(it.at));
        let died = died.next()?;
        let id = foes(&sim)[0].id;
        let next = attacks(&sim)
            .into_iter()
            .find(|it| it.1 == id && it.0 >= died);
        Some(next?.2 == away)
    };
    let all: Vec<_> = (1..=200)
        .filter_map(|it| goes_past_the_player(&it))
        .collect();
    let past = all.iter().filter(|it| **it).count();
    assert!(
        all.len() >= 60 && past * 20 > all.len(),
        "{past} of {}",
        all.len()
    );
}

/// https://wiki.guildwars.com/wiki/Foe: a tank can draw their focus by body blocking them.
#[test]
fn a_foe_attacks_those_who_keep_it_from_its_target() {
    // One in four gets through between them
    let stopped = (0..40).filter(|&seed| is_kept_from_the_player(seed));
    assert!(stopped.count() > 20);
}

fn is_kept_from_the_player(seed: u64) -> bool {
    let hero = Character::new().health(100_000).fighter(Fighter::new(20));
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe(900.0));
    // It would always go for the player, who has the least health by far
    let scenario = Scenario::new(map).player(hero.clone().health(100));
    let scenario = (1..=6).fold(scenario, |all, id| all.hero(HeroId(id), hero.clone()));
    let sim = scenario.seed(seed).start();
    let heroes = sim.world(|world| {
        let heroes = world.heroes();
        for (hero, turn) in heroes.iter().zip(0u8..) {
            let angle = f32::from(turn) * std::f32::consts::FRAC_PI_3;
            let place = Position::new(100.0 * angle.cos(), 100.0 * angle.sin());
            world.put(hero.id, place);
        }
        heroes.iter().map(|it| it.id).collect::<Vec<_>>()
    });
    for (hero, at) in (1..=6).zip(sim.world(|world| world.heroes())) {
        let hero = HeroIndex::new(hero).unwrap();
        let at = Some(at.position);
        sim.send(&Command::FlagHero { hero, at }).unwrap();
    }
    wait(&sim, 8_000);
    let foe = foes(&sim)[0].id;
    let all = attacks(&sim).into_iter().filter(|it| it.1 == foe);
    let all: Vec<_> = all.collect();
    all.len() >= 2 && all.iter().all(|it| heroes.contains(&it.2))
}

/// In recorded choices of the first target from afar it was the part of the health that somebody had lost that counted, and hardly how many
/// points were left. For later ones see `foes_who_turn_in_a_fight_go_for_whoever_has_less_health`.
#[test]
fn foes_rather_shoot_at_somebody_wounded_than_at_somebody_with_fewer_points() {
    let part_on_wounded = |seed| {
        let hero = |health| {
            let fighter = Fighter::new(20).armor(60);
            Character::new().health(health).fighter(fighter)
        };
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let weak = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(2_400));
        let map = (0..6).fold(map, |map, _| map.foe(archer(1_000.0).fighter(weak.clone())));
        let scenario = Scenario::new(map).player(hero(2_000)).seed(seed);
        let sim = scenario
            .hero(HeroId(1), hero(800))
            .hero(HeroId(2), hero(400));
        let sim = sim.start();
        let heroes = sim.world(|world| world.heroes());
        for _ in 0..100 {
            // 600 points, and the other one has 400
            sim.world(|world| world.set_health(heroes[0].id, 0.6));
            wait(&sim, 200);
        }
        let mut first = HashMap::new();
        for (_, by, target) in attacks(&sim) {
            first.entry(by).or_insert(target);
        }
        let on = |hero: usize| first.values().filter(|it| **it == heroes[hero].id).count();
        (on(0), on(1))
    };
    let all = (1..=40).map(part_on_wounded);
    let (wounded, whole) = all.fold((0, 0), |sum, it| (sum.0 + it.0, sum.1 + it.1));
    assert!(wounded > 3 * whole, "{wounded} and {whole}");
}

/// In 5,752 recorded choices somebody of the party who had lost 2 to 7% of the health got twice as many as somebody unhurt. The weights for
/// what is lost and left alone would make it 1.2 times.
#[test]
fn foes_prefer_somebody_who_is_hurt_a_little() {
    let part_on_hurt = |seed| {
        let hero = || Character::new().health(480).fighter(Fighter::new(20));
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = map.foe(archer(1_000.0).fighter(unarmed()));
        let scenario = Scenario::new(map).player(hero()).seed(seed);
        let scenario = scenario.hero(HeroId(1), hero()).hero(HeroId(2), hero());
        let sim = scenario.start();
        let heroes = sim.world(|world| world.heroes());
        for _ in 0..200 {
            sim.world(|world| world.set_health(heroes[0].id, 0.95));
            wait(&sim, 200);
        }
        let all = attacks(&sim);
        let on = |hero: usize| all.iter().filter(|it| it.2 == heroes[hero].id).count();
        [on(0), on(1)]
    };
    let all = (1..=100).map(part_on_hurt);
    let [hurt, whole] = all.fold([0, 0], |sum, it| [sum[0] + it[0], sum[1] + it[1]]);
    assert!(hurt * 10 > whole * 14, "{hurt} and {whole}");
}

/// When one of the party was 160 to 300 away from recorded foes who fight hand to hand, 0.9 s after an attack, the next one was on
/// somebody else in 51% of 132 cases. The others followed.
#[test]
fn a_foe_turns_to_somebody_else_when_its_target_walks_away() {
    let turns = |seed: &u64| {
        // Both attack from where they are, as foes care less for somebody who does nothing
        let hero = Character::new().health(100_000).fighter(Fighter::new(20));
        let hero = hero.reach(1_000.0);
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe(600.0));
        let sim = Scenario::new(map).player(hero.clone()).seed(*seed);
        let sim = sim.hero(HeroId(1), hero.clone()).start();
        sim.send(&Command::Attack(foes(&sim)[0].id)).unwrap();
        let of_foe = |sim: &Sim| {
            let foe = foes(sim)[0].id;
            let all = attacks(sim).into_iter().filter(|it| it.1 == foe);
            all.map(|it| it.2).collect::<Vec<_>>()
        };
        while of_foe(&sim).is_empty() {
            wait(&sim, 50);
        }
        let first = of_foe(&sim)[0];
        let at = foes(&sim)[0].position;
        sim.world(|world| {
            let player = world.player().unwrap().id;
            let hero = world.heroes()[0].id;
            for id in [player, hero] {
                let place = if id == first {
                    Position::new(at.x, at.y + 300.0)
                } else {
                    Position::new(at.x, at.y - 100.0)
                };
                if id == player {
                    world.put_player(place);
                } else {
                    world.put(id, place);
                }
            }
        });
        let before = of_foe(&sim).len();
        for _ in 0..100 {
            wait(&sim, 50);
            if let Some(next) = of_foe(&sim).get(before) {
                return *next != first;
            }
        }
        false
    };
    let part = (1..=100).filter(turns).count() as f32 / 100.0;
    assert!((0.3..0.85).contains(&part), "{part}");
}

/// Of 99 recorded ways of foes who shoot, to somebody who stood up to 100 too far away, 82% took half a second. So they look only then
/// whether they are near enough, and stop up to that much further in.
#[test]
fn a_foe_who_shoots_walks_for_half_a_second_before_it_looks_again() {
    for (start, seed) in [(920.0, 1), (950.0, 2), (980.0, 3), (1_000.0, 4)] {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = map.foe(foe(start).reach(800.0));
        let player = Character::new().health(100_000).fighter(Fighter::new(20));
        let sim = Scenario::new(map).player(player).seed(seed).start();
        let mut fastest: f32 = 0.0;
        let mut at = start;
        while attacks(&sim).is_empty() {
            wait(&sim, 50);
            let next = foes(&sim)[0].position.x;
            fastest = fastest.max((at - next) / 0.05);
            at = next;
        }
        let pieces = (start - at) / (fastest * 0.5);
        let needed = ((start - 800.0) / (fastest * 0.5)).ceil();
        assert!((pieces - needed).abs() < 0.15, "{pieces} and not {needed}");
    }
}

/// In six recordings of the bot Mantids 95 of 110 mantids, who had come from different sides, stood exactly on the same corner, up to 90
/// further than where the player had come into their range.
#[test]
fn foes_who_come_into_range_shortly_before_a_corner_walk_on_to_it() {
    let row = format!("#{}", ".".repeat(15));
    let ground = Ground::drawn(&[&row, &row, &row, &row, &row, &"#".repeat(16)]);
    let stands_at = |start: f32| {
        // The corner is at (200, 200), and the player comes into range on the last 130 before it
        let map = Map::explorable(MapId(1), Position::new(100.0, 1_100.0)).ground(ground.clone());
        let fighter = Fighter::new(20).weapon((1, 1), DamageKind::Physical, ms(1_750));
        let foe = Foe::at(start, 100.0).health(1_000).fighter(fighter);
        let map = map.foe(foe.reach(929.0).notices(5_000.0));
        let player = Character::new().health(100_000).fighter(Fighter::new(20));
        let sim = Scenario::new(map).player(player).start();
        while attacks(&sim).is_empty() {
            wait(&sim, 50);
            assert!(sim.now() < ms(60_000));
        }
        foes(&sim)[0].position
    };
    let corner = Position::new(200.0, 200.0);
    for start in [2_000.0, 2_030.0, 2_060.0, 2_090.0, 2_120.0] {
        let place = stands_at(start);
        // Ways keep 1 away from walls
        assert!(place.distance_to(corner) < 1.5, "{place:?}");
    }
}

/// Recorded foes ended 221 attacks that had begun for one on somebody else. It is rare, so this looks at some fights.
#[test]
fn a_foe_turns_to_another_target_in_the_middle_of_an_attack() {
    let turns = (1..=5).map(|seed| {
        let sim = between_two_heroes([60, 60], seed);
        let all = attacks(&sim);
        let turns = foes(&sim).into_iter().map(|foe| {
            let own: Vec<_> = all.iter().filter(|it| it.1 == foe.id).collect();
            let turns = |two: &&[&(Duration, AgentId, AgentId)]| {
                two[0].2 != two[1].2 && two[1].0 - two[0].0 < ms(800)
            };
            own.windows(2).filter(turns).count()
        });
        turns.sum::<usize>()
    });
    assert!(turns.sum::<usize>() > 0);
}

/// In 890 recorded cases the next attack or skill came 1.0 s after the death in the middle, and 0.8 to 1.4 s in the middle half.
#[test]
fn a_foe_looks_around_for_a_second_when_its_target_has_died() {
    let waits = |foe: Foe, seed| {
        let hero = |health| Character::new().health(health).fighter(Fighter::new(20));
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe);
        let mut scenario = Scenario::new(map).player(hero(100_000)).seed(seed);
        for it in 1..=6 {
            scenario = scenario.hero(HeroId(it), hero(10));
        }
        let sim = scenario.start();
        wait(&sim, 40_000);
        let all = attacks(&sim);
        let log = sim.log().into_iter();
        let died = log.filter_map(|it| matches!(it.what, Happened::Died(_)).then_some(it.at));
        let id = foes(&sim)[0].id;
        let mut own = all.iter().filter(|it| it.1 == id).map(|it| it.0);
        let mut next = |at| own.find(|it| *it >= at);
        let waits: Vec<_> = died.filter_map(|at| Some(next(at)? - at)).collect();
        waits
    };
    // Their attacks are quick, so that what is left of the last one does not hide it
    let quick = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(600));
    for foe in [foe(100.0), archer(1_000.0)] {
        let foe = foe.fighter(quick.clone().armor(60));
        let mut all: Vec<_> = (1..=40).flat_map(|seed| waits(foe.clone(), seed)).collect();
        all.sort();
        assert!(all.len() >= 30, "{all:?}");
        let part = |part: f32| all[(all.len() as f32 * part) as usize];
        assert!((ms(800)..ms(1_500)).contains(&part(0.5)), "{all:?}");
        assert!(part(0.1) >= ms(200) && part(0.9) <= ms(2_500), "{all:?}");
    }
}

/// Recorded foes who fight hand to hand passed a target that stood still by 48, 97, 109, 147, 167, 213 and 229, by eighths of 30 who set
/// out 450 to 650 away and went on for a second, and one from 250 to 350 away went straight to it.
#[test]
fn foes_who_fight_hand_to_hand_come_to_a_far_target_from_the_side() {
    let misses = |away: f32, seed: u64| {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe(away));
        let player = Character::new().health(100_000);
        let sim = Scenario::new(map).player(player).seed(seed).start();
        let at = || foes(&sim)[0].position;
        let from = at();
        while at().distance_to(from) < 100.0 {
            wait(&sim, 50);
            assert!(sim.now() < ms(20_000), "it never sets out");
        }
        let to = at();
        while attacks(&sim).is_empty() {
            wait(&sim, 50);
            assert!(sim.now() < ms(20_000), "it never attacks");
        }
        ((to.y - from.y) / (to.x - from.x) * away).abs()
    };
    let far: Vec<_> = (1..=60).map(|seed| misses(600.0, seed)).collect();
    let by = |least: f32| far.iter().filter(|it| **it > least).count();
    // Points all around the target at 250 from it give 7, 30 and 0 of 60 beyond these
    assert!((1..15).contains(&(60 - by(50.0))), "{far:?}");
    assert!((20..40).contains(&by(177.0)) && by(275.0) == 0, "{far:?}");
    assert!((1..=10).all(|seed| misses(340.0, seed) < 5.0));
}

/// 309 recorded foes that ran up to somebody for at least 1.6 s stopped 256 times in 1,017 s, for 0.2 to 0.8 s.
#[test]
fn foes_who_fight_hand_to_hand_stop_for_a_moment_on_their_way() {
    let stops = |seed| {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe(1_000.0));
        let player = Character::new().health(100_000);
        let sim = Scenario::new(map).player(player).seed(seed).start();
        let mut steps = Vec::new();
        let mut last = foes(&sim)[0].position.x;
        while last > 300.0 && steps.len() < 200 {
            wait(&sim, 50);
            let at = foes(&sim)[0].position.x;
            steps.push(last - at);
            last = at;
        }
        assert!(last <= 300.0, "it never comes");
        let runs = steps.iter().skip_while(|step| **step < 1.0);
        runs.filter(|step| **step < 1.0).count()
    };
    // Each is on its way for about 2.4 s, so 40 stop about 24 times. Some do so twice
    let all: Vec<_> = (1..=40).map(stops).collect();
    let stopped = all.iter().filter(|it| **it > 0).count();
    assert!((10..30).contains(&stopped), "{all:?}");
    let longest = all.iter().max().unwrap();
    assert!((4..60).contains(longest), "{all:?}");
}

/// 20% of 751 recorded foes stood 0.3 s or more beside their first target before they did something, 0.75 s on average, and most others
/// began in the moment in which they came there.
#[test]
fn some_foes_who_fight_hand_to_hand_stand_beside_a_new_target_first() {
    let stands = |seed| {
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe(400.0));
        let player = Character::new().health(100_000);
        let sim = Scenario::new(map).player(player).seed(seed).start();
        let mut came = None;
        while attacks(&sim).is_empty() {
            let last = foes(&sim)[0].position.x;
            wait(&sim, 50);
            let at = foes(&sim)[0].position.x;
            assert!(sim.now() < ms(20_000), "it never attacks");
            if last - at > 1.0 {
                came = Some(sim.now());
            }
        }
        attacks(&sim)[0].0.saturating_sub(came.unwrap())
    };
    let all: Vec<_> = (1..=100).map(stands).collect();
    let long = all.iter().filter(|it| **it >= ms(300)).count();
    assert!((10..35).contains(&long), "{all:?}");
    assert!(all.iter().all(|it| *it < ms(2_000)), "{all:?}");
    let at_once = all.iter().filter(|it| **it < ms(150)).count();
    assert!(at_once > 55, "{all:?}");
}

/// 16 foes, of which the first one notices the player. Each of them stands so close to the next one that it always brings it, and the
/// last one is 3,150 away.
fn row() -> impl Iterator<Item = Foe> {
    (0..16).map(|number| foe(900.0 + 150.0 * number as f32))
}

/// Of 326 recorded foes that stood 2,500 to 4,500 from the party, and up to 2,000 from one that fought already, 42 came within 12 s.
#[test]
fn foes_come_to_a_fight_from_further_away_than_they_follow() {
    let sim = start(Character::new(), row());
    let far = foes(&sim)[15].id;
    wait(&sim, 20_000);
    assert!(attacks(&sim).iter().any(|it| it.1 == far));
}

/// It goes to where the fight was, and back to what it did before if nobody is there.
#[test]
fn a_foe_that_is_called_and_finds_nobody_gives_up() {
    let sim = start(Character::new(), row());
    wait(&sim, 200);
    sim.world(|world| world.put_player(Position::new(-1_700.0, 0.0)));
    wait(&sim, 30_000);
    let at: Vec<f32> = foes(&sim).iter().map(|foe| foe.position.x).collect();
    assert!((900.0..1_100.0).contains(&at[15]), "{at:?}");
}

/// In recordings the first one that a foe walks to and attacks is near it then, and was often not two seconds before.
#[test]
fn foes_turn_to_somebody_nearer_on_their_way() {
    let touch = Deed::new(Does::Damage(10, None), To::Target);
    let touch =
        SimSkill::new(1, Effect::Nothing)
            .range(144.0)
            .does(SkillKind::Attack, Aim::Foe, [touch]);
    // With and without a skill that it wants to use there
    for foe in [foe(1_000.0), foe(1_000.0).skill(touch)] {
        let (mut on_hero, mut all) = (0, 0);
        for seed in 0..20 {
            let hero = Character::new().health(100_000).fighter(Fighter::new(20));
            let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
            let map = (0..8).fold(map, |map, _| map.foe(foe.clone()));
            let scenario = Scenario::new(map).player(hero.clone());
            let sim = scenario.hero(HeroId(1), hero).seed(seed).start();
            let hero = sim.world(|world| {
                let hero = world.heroes()[0].id;
                world.put(hero, Position::new(-3_000.0, 0.0));
                hero
            });
            // They have seen only the player
            wait(&sim, 1_000);
            let at = foes(&sim)[0].position;
            assert!(at.x < 1_000.0, "{at:?}");
            assert!(attacks(&sim).iter().all(|it| it.1 == hero));
            sim.world(|world| world.put(hero, Position::new(at.x, 150.0)));
            wait(&sim, 1_500);
            let attacks = attacks(&sim).into_iter();
            let first: Vec<_> = attacks.filter(|it| it.1 != hero).collect();
            on_hero += first.iter().filter(|it| it.2 == hero).count();
            all += first.len();
        }
        // One foe in four, the others are still on their way. One seed alone gave none to four
        assert!(on_hero >= 40, "{on_hero} of {all}");
    }
}

/// Eight archers of this level have the player and a spirit beside it in reach. The part of their attacks that are on the spirit, and
/// of those the part after which the next one is on the player.
fn on_a_spirit(level: u32) -> (f32, f32) {
    let spirit = Deed::new(Does::Summon(Spirit::new(15, ms(600_000))), To::Own);
    let summon = SimSkill::new(1, Effect::Nothing).activation(ms(250)).does(
        SkillKind::Ritual,
        Aim::Own,
        [spirit],
    );
    let fighter = Fighter::new(level).weapon((0, 0), DamageKind::Physical, ms(1_750));
    let foes_of_it = (0..8).map(|_| archer(1_000.0).fighter(fighter.clone()));
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let player = Character::new().health(480).energy(100).skill(summon);
    let player = player.fighter(Fighter::new(20).armor(60));
    let harmless = || Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    let hero = || Character::new().fighter(harmless().armor(60));
    let sim = Scenario::new(foes_of_it.fold(map, Map::foe)).player(player);
    let sim = sim.hero(HeroId(1), hero()).hero(HeroId(2), hero()).start();
    use_on_first(&sim);
    wait(&sim, 590_000);
    let spirit = sim.world(|world| {
        let mut all = world.fighting().into_iter();
        all.find(|(who, ..)| *who == Who::Spirit).unwrap().2.id
    });
    let all = attacks(&sim);
    let (mut on_spirit, mut left, mut count) = (0, 0, 0);
    for foe in foes(&sim) {
        let own: Vec<_> = all.iter().filter(|it| it.1 == foe.id).collect();
        for two in own.windows(2) {
            count += 1;
            on_spirit += usize::from(two[0].2 == spirit);
            left += usize::from(two[0].2 == spirit && two[1].2 != spirit);
        }
    }
    (
        on_spirit as f32 / count as f32,
        left as f32 / on_spirit as f32,
    )
}

/// In recordings of ten maps foes of level 22 and 23 who fight from afar chose spirits a third as often as those of 24 to 30.
#[test]
fn foes_of_low_level_attack_spirits_less_often() {
    let (high, low) = (on_a_spirit(26).0, on_a_spirit(22).0);
    assert!(low > 0.0 && low < 0.7 * high, "{low} and {high}");
}

/// In recordings of 21 maps foes who shoot at a spirit 900 to 1,100 away went over to somebody else after 14% of 316 attacks.
#[test]
fn foes_stay_with_a_spirit_that_they_attack() {
    let left = on_a_spirit(26).1;
    assert!((0.08..0.2).contains(&left), "{left}");
}

/// So it was in 4,694 recorded choices of foes who shoot.
#[test]
fn foes_who_shoot_go_by_the_way_more_for_spirits_than_for_the_party() {
    let summon = |id| {
        let spirit = Deed::new(Does::Summon(Spirit::new(15, ms(600_000))), To::Own);
        SimSkill::new(id, Effect::Nothing).activation(ms(250)).does(
            SkillKind::Ritual,
            Aim::Own,
            [spirit],
        )
    };
    let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    let one = || {
        let character = Character::new().health(480);
        character.fighter(fighter.clone().armor(60))
    };
    let foe = archer(1_000.0).fighter(fighter.clone());
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = (0..8).fold(map, |map, _| map.foe(foe.clone()));
    let player = one().energy(100).skill(summon(1)).skill(summon(2));
    let sim = Scenario::new(map)
        .player(player)
        .hero(HeroId(1), one())
        .start();
    let use_there = |number, x| {
        sim.world(|world| world.put_player(Position::new(x, 0.0)));
        let slot = SkillSlot::new(number).unwrap();
        sim.send(&Command::UseSkill { slot, target: None }).unwrap();
        wait(&sim, 2_000);
    };
    // One spirit and one of the party 500 away from the foes, and one of each 1,000 away
    use_there(1, 500.0);
    use_there(2, 0.0);
    let there = Position::new(500.0, 0.0);
    sim.send(&Command::FlagParty(Some(there))).unwrap();
    let (player, hero) = sim.world(|world| {
        let hero = world.heroes()[0].id;
        world.put(hero, there);
        (world.player().unwrap().id, hero)
    });
    wait(&sim, 580_000);
    let all = attacks(&sim);
    let on = |id: AgentId| all.iter().filter(|it| it.2 == id).count() as f32;
    let on_made = |skill| {
        let is_it = |id| sim.world(|world| world.made_with(id)) == Some(SkillId(skill));
        all.iter().filter(|it| is_it(it.2)).count() as f32
    };
    let nearer = [on_made(1) / on_made(2), on(hero) / on(player)];
    assert!(nearer[0] > 1.3 * nearer[1], "{nearer:?}");
}

const STROLLERS: f32 = 6_000.0;

/// Three that walk 133 and run 383 in a second, 100 apart at each of these stops, for 8 s each time.
fn on_patrol(stops: &[f32]) -> Sim {
    let three = [-100.0, 0.0, 100.0].map(|beside| {
        let stops = stops.iter().map(|x| Position::new(*x, STROLLERS + beside));
        let foe = Foe::at(stops.clone().next().unwrap().x, STROLLERS + beside);
        let foe = foe.in_group(1).fighter(Fighter::new(20).speed(383.0));
        foe.patrols(133.0, stops).waits(ms(8_000))
    });
    begin(Character::new(), three, false)
}

/// For two minutes, four times a second: where each of the three is.
fn watch(sim: &Sim) -> Vec<Vec<Position>> {
    let looks = 0..480;
    let look = |_| {
        wait(sim, 250);
        foes(sim).iter().map(|foe| foe.position).collect()
    };
    looks.map(look).collect()
}

/// How often all of them came together at a stop, and how far they were from it at most in between.
fn gathers(looks: &[Vec<Position>], stop: f32) -> (usize, f32) {
    let away = |look: &Vec<Position>| {
        let place = |it: usize| Position::new(stop, STROLLERS + 100.0 * (it as f32 - 1.0));
        let away = (0..3).map(|it| look[it].distance_to(place(it)));
        away.fold(0.0, f32::max)
    };
    let (mut times, mut is_together, mut most) = (0, false, 0.0_f32);
    for away in looks.iter().map(away) {
        times += usize::from(away < 40.0 && !is_together);
        is_together = away < 40.0 || (is_together && away < 120.0);
        most = most.max(away);
    }
    (times, most)
}

/// Recorded in Wajjun Bazaar: four foes strolled about one by one, came together again after 9 s, and those far away ran.
// https://wiki.guildwars.com/wiki/Foe: "They wander back and forth, either in a small area or over a patrol range"
#[test]
fn a_group_strolls_around_its_place_and_comes_together_again_and_again() {
    let looks = watch(&on_patrol(&[0.0]));
    let (times, farthest) = gathers(&looks, 0.0);
    assert!((8..=15).contains(&times), "{times}");
    assert!((300.0..1_100.0).contains(&farthest), "{farthest}");
    let speeds = looks.windows(2).flat_map(|two| {
        let way = |it: usize| 4.0 * two[0][it].distance_to(two[1][it]);
        [way(0), way(1), way(2)]
    });
    let speeds: Vec<f32> = speeds.collect();
    let part = |low, high| {
        let some = speeds.iter().filter(|it| (low..high).contains(*it));
        some.count() as f32 / speeds.len() as f32
    };
    assert!((0.2..0.6).contains(&part(0.0, 1.0)), "{}", part(0.0, 1.0));
    assert!((0.3..0.7).contains(&part(125.0, 141.0)));
    assert!((0.005..0.1).contains(&part(350.0, 390.0)));
}

/// 1,500 to the other stop take 11.3 s, and each stay 8 s: so six times in two minutes at one of them.
#[test]
fn a_group_on_patrol_goes_on_together_and_waits_at_each_stop() {
    let looks = watch(&on_patrol(&[0.0, 1_500.0]));
    let (there, back) = (gathers(&looks, 1_500.0).0, gathers(&looks, 0.0).0);
    assert!((5..=7).contains(&(there + back)), "{there} {back}");
    assert!(there.abs_diff(back) <= 1, "{there} {back}");
}

/// Only that part of its way is known that the party has seen, so it is not there before.
#[test]
fn a_group_can_wait_with_its_patrol_until_the_party_sees_one_of_them() {
    let stops = [0.0, 1_500.0].map(|x| Position::new(x, STROLLERS));
    let two = [0.0, -500.0].map(|beside| {
        let foe = Foe::at(0.0, STROLLERS + beside).in_group(1);
        let stops = stops.map(|it| Position::new(it.x, it.y + beside));
        let foe = foe.fighter(Fighter::new(20).speed(383.0));
        foe.patrols(133.0, stops).waits(ms(8_000)).begins_in_sight()
    });
    let sim = begin(Character::new(), two, false);
    let stands = |sim: &Sim| foes(sim).iter().all(|foe| foe.position.x == 0.0);
    wait(&sim, 60_000);
    assert!(stands(&sim));
    // 4,600 from the nearer one, and 5,100 from the other
    sim.world(|world| world.put_player(Position::new(0.0, 900.0)));
    // It sets out within 8 s, and 1,500 take 11.3 s
    wait(&sim, 12_000);
    assert!(foes(&sim).iter().all(|foe| foe.position.x > 100.0));
    // It goes on where the party can't see it any more
    sim.world(|world| world.put_player(Position::new(0.0, 0.0)));
    wait(&sim, 6_000);
    assert!(foes(&sim).iter().all(|foe| foe.position.x > 900.0));
}

/// The place is a street 200 wide and 1,000 long.
#[test]
fn foes_stroll_only_where_they_can_walk() {
    let ground = Ground::drawn(&["#####"]);
    let foe = Foe::at(900.0, 100.0).passive().fighter(Fighter::new(20));
    let at = Position::new(900.0, 100.0);
    let foe = foe.patrols(133.0, [at]).waits(ms(8_000));
    let map = Map::explorable(MapId(1), Position::new(10.0, 100.0));
    let sim = Scenario::new(map.ground(ground).foe(foe)).start();
    for look in watch(&sim) {
        let at = look[0];
        assert!((0.0..=1_000.0).contains(&at.x) && (0.0..=200.0).contains(&at.y));
    }
}

/// Four casters use these on the player for 10 minutes: how often in all, and which part of it within 1.75 s after another one has begun the
/// same.
fn together(ids: [u32; 4]) -> (usize, f32) {
    let caster = |id: u32| {
        let deed = Deed::new(Does::Damage(10, Some(DamageKind::Cold)), To::Target);
        let spell = SimSkill::new(id, Effect::Nothing)
            .range(1_200.0)
            .activation(ms(1_000))
            .energy(0)
            .recharge(ms(8_000));
        let spell = spell.does(SkillKind::Spell, Aim::Foe, [deed]);
        Foe::at(1_000.0, 0.0)
            .reach(1_200.0)
            .fighter(unarmed().energy(40))
            .skill(spell)
    };
    let sim = start(Character::new().health(1_000_000), ids.map(caster));
    wait(&sim, 600_000);
    let log = sim.log().into_iter();
    let begun: Vec<_> = log
        .filter_map(|it| match it.what {
            Happened::SkillBegun { by, .. } => Some((it.at, by)),
            _ => None,
        })
        .collect();
    let follows = |&(at, by): &(Duration, AgentId)| {
        let mut others = begun.iter();
        others.any(|&(other, id)| id != by && other < at && at < other + ms(1_750))
    };
    let after = begun.iter().filter(|it| follows(it)).count();
    (begun.len(), after as f32 / begun.len() as f32)
}

/// Recorded foes began a skill 335 times on somebody on whom another one had begun the same one less than 1.75 s before, and simulated ones
/// 997 times. Different skills came together as often as chance has it.
#[test]
fn foes_seldom_use_a_skill_on_somebody_on_whom_another_one_uses_the_same() {
    let (same, together_with_same) = together([901; 4]);
    let (others, together_with_others) = together([901, 902, 903, 904]);
    assert!(together_with_others > 0.3, "{together_with_others}");
    assert!(together_with_same < 0.2, "{together_with_same}");
    assert!(4 * same > 3 * others, "{same} and {others}");
}

#[test]
fn a_harmless_foe_comes_and_attacks_but_hurts_nobody_and_dies_at_the_first_hit() {
    let hits = || Character::new().skill(SimSkill::damage(100, 5).range(5_000.0));
    let sim = start(hits(), [foe(600.0).harmless()]);
    wait(&sim, 8_000);
    assert!(
        foes(&sim)[0].position.x < 300.0,
        "{:?}",
        foes(&sim)[0].position
    );
    assert_eq!(players_health(&sim), 1.0);
    use_on_first(&sim);
    wait(&sim, 2_000);
    assert!(foes(&sim).iter().all(Agent::is_dead));
}

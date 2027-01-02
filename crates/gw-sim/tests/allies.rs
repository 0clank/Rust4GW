//! Allies of a map, who fight for the party without being in it. https://wiki.guildwars.com/wiki/Ally

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::mission::Mission;
use gw_sim::*;

const HEALTH: u32 = 480;

fn at(x: f32) -> Position {
    Position::new(x, 0.0)
}

fn fighter(damage: u32) -> Fighter {
    Fighter::new(20)
        .weapon((damage, damage), DamageKind::Physical, ms(1_750))
        .armor(60)
}

fn guard(x: f32) -> MapAlly {
    MapAlly::new(
        Summoned::new(fighter(20), HEALTH, range::exact::TOUCH),
        at(x),
    )
}

fn foe(x: f32) -> Foe {
    Foe::at(x, 0.0).fighter(fighter(0)).health(5_000)
}

fn field() -> Map {
    Map::explorable(MapId(1), at(0.0))
}

fn start(map: Map) -> Sim {
    let player = Character::new().health(5_000).fighter(fighter(0));
    Scenario::new(map).player(player).start()
}

fn session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

fn wait(sim: &Sim, seconds: u64) {
    session(sim).sleep(Duration::from_secs(seconds)).unwrap();
}

fn allies(sim: &Sim) -> Vec<Agent> {
    let those = sim.world(|world| world.fighting()).into_iter();
    let those = those.filter(|(who, ..)| *who == Who::Summoned);
    those.map(|(_, _, agent, _)| agent).collect()
}

fn walk(sim: &Sim, x: f32, seconds: u64) {
    session(sim).send(Command::Move(at(x))).unwrap();
    wait(sim, seconds);
}

fn were_hurt(sim: &Sim) -> bool {
    let mut log = sim.log().into_iter();
    log.any(|entry| matches!(entry.what, Happened::Hurt { who: Who::Foe, .. }))
}

/// https://wiki.guildwars.com/wiki/Vizunah_Square: risen Afflicted "will not attack you and will generally try to flee"
#[test]
fn a_foe_that_only_flees_neither_attacks_nor_uses_its_skills() {
    let spell = SimSkill::damage(185, 50).range(1_000.0);
    let fights = |flees_below: f32| {
        let foe = Foe::at(400.0, 0.0)
            .fighter(fighter(20))
            .skill(spell.clone());
        let sim = start(field().foe(foe.health(5_000).flees_below(flees_below)));
        wait(&sim, 20);
        let mut log = sim.log().into_iter();
        let hurt = log.any(|it| {
            matches!(
                it.what,
                Happened::Hurt {
                    who: Who::Party,
                    ..
                }
            )
        });
        let foe = sim.world(|world| world.foes()[0].position.x);
        (hurt, foe > 1_500.0)
    };
    assert_eq!(fights(0.0), (true, false));
    assert_eq!(fights(2.0), (false, true));
}

#[test]
fn a_guard_attacks_foes_that_come_near_and_goes_back_to_its_post() {
    let sim = start(field().ally(guard(1_500.0)).foe(foe(2_300.0).health(200)));
    wait(&sim, 5);
    // The foe comes to meet it
    assert!(allies(&sim)[0].position.x > 1_800.0);
    assert!(were_hurt(&sim));
    wait(&sim, 60);
    assert!(sim.world(|world| world.foes()).is_empty());
    assert!(allies(&sim)[0].position.distance_to(at(1_500.0)) <= 100.0);
}

#[test]
fn a_guard_lets_foes_far_from_its_post_alone() {
    let sim = start(field().ally(guard(1_500.0)).foe(foe(4_500.0)));
    wait(&sim, 20);
    assert!(!were_hurt(&sim));
    assert_eq!(allies(&sim)[0].position, at(1_500.0));
}

#[test]
fn a_guard_does_not_follow_the_party() {
    let sim = start(field().ally(guard(0.0)));
    walk(&sim, 3_000.0, 15);
    assert_eq!(allies(&sim)[0].position, at(0.0));
}

/// In the recording of Wajjun Bazaar gangs killed 16 peasants, who did nothing.
#[test]
fn foes_attack_people_who_do_not_fight() {
    let gang = foe(1_800.0).fighter(fighter(20));
    let sim = start(field().ally(guard(1_500.0).does_not_fight()).foe(gang));
    wait(&sim, 20);
    assert!(!were_hurt(&sim));
    assert!(allies(&sim).iter().all(|it| it.health < 1.0));
}

/// It would go on from one to the next, where nobody can see it.
#[test]
fn foes_stop_fighting_others_when_the_party_leaves() {
    let gang = foe(4_700.0).fighter(fighter(1));
    let sim = start(field().ally(guard(4_500.0).does_not_fight()).foe(gang));
    let health = || allies(&sim)[0].health;
    wait(&sim, 20);
    let before = health();
    assert!(before < 1.0);
    walk(&sim, -1_500.0, 15);
    let left = health();
    wait(&sim, 20);
    assert!(health() >= left);
}

/// In the game nothing is there that far from the player.
#[test]
fn nobody_fights_where_the_party_cannot_see_it() {
    let sim = start(field().ally(guard(8_000.0)).foe(foe(8_300.0)));
    wait(&sim, 20);
    assert!(!were_hurt(&sim));
}

#[test]
fn one_that_goes_along_keeps_some_distance_and_fights_with_the_party() {
    let map = field().ally(guard(300.0).goes_along()).foe(foe(5_000.0));
    let sim = start(map);
    walk(&sim, 800.0, 5);
    // Close enough to stay where it is
    assert_eq!(allies(&sim)[0].position, at(300.0));
    walk(&sim, 4_200.0, 25);
    assert!(were_hurt(&sim));
}

/// In the recorded Raisu Palace allies set out when the player was about 600 away, and used 1 of 222 skills from more than 800 away.
#[test]
fn one_that_goes_along_leaves_a_fight_when_the_player_goes_on() {
    let fights_on = |map: Map| {
        let gang = foe(500.0).health(100_000);
        let sim = start(map.ally(guard(300.0).goes_along()).foe(gang));
        wait(&sim, 5);
        assert!(were_hurt(&sim));
        walk(&sim, -700.0, 5);
        // Still close enough
        assert!(allies(&sim)[0].position.x > 200.0);
        walk(&sim, -4_000.0, 25);
        allies(&sim)[0].position.x
    };
    assert!(fights_on(field()) < -2_500.0);
    let closer = Mission::new().allies_follow(300.0, 150.0);
    let sim = start(field().ally(guard(0.0).goes_along()).mission(closer));
    walk(&sim, 280.0, 5);
    assert_eq!(allies(&sim)[0].position, at(0.0));
    walk(&sim, 2_000.0, 20);
    assert!((1_800.0..=1_900.0).contains(&allies(&sim)[0].position.x));
}

/// Master Togo used his weapon spells only on himself, and 31 of 34 times within 4 s of a hit.
#[test]
fn an_ally_uses_a_weapon_spell_for_itself_only_after_a_hit() {
    let uses = |x: f32| {
        let answer = Deed::new(Does::Damage(1, None), To::Target);
        let answers = Stay::new(ms(3_000)).on(When::HitByAttack, answer);
        let weapon = Deed::new(Does::Leaves(answers), To::Target);
        let weapon = SimSkill::new(1, Effect::Nothing)
            .activation(ms(1_000))
            .recharge(ms(5_000))
            .does(SkillKind::Weapon, Aim::Ally, [weapon]);
        let is = Summoned::new(fighter(1).energy(100), 100_000, range::exact::TOUCH).skill(weapon);
        let togo = MapAlly::new(is, at(x)).only_for_itself(SkillId(1));
        let gang = foe(x + 200.0).fighter(fighter(10)).health(100_000);
        let sim = start(field().ally(togo).foe(gang));
        wait(&sim, 30);
        let me = allies(&sim)[0].id;
        let on_another =
            |it: &Happened| matches!(it, Happened::SkillUsed { target, .. } if *target != me);
        assert!(!sim.log().iter().any(|entry| on_another(&entry.what)));
        heals(&sim)
    };
    // There the foe goes for the player, who is near
    assert_eq!(uses(300.0), 0);
    assert!(uses(4_500.0) > 2);
}

#[test]
fn an_ally_never_uses_a_skill_that_it_does_not_have_here() {
    let hurt = |ally: MapAlly| {
        let sim = start(field().ally(ally));
        set_health(&sim, 0.3);
        wait(&sim, 5);
        heals(&sim)
    };
    assert!(hurt(priest(300.0)) > 0);
    assert_eq!(hurt(priest(300.0).never_uses(SkillId(1))), 0);
}

#[test]
fn the_mission_fails_when_one_dies_who_has_to_live() {
    let sim = start(field().ally(guard(300.0)).ally(guard(600.0).must_live()));
    let [other, togo] = [0, 1].map(|it| allies(&sim)[it].id);
    sim.world(|world| world.kill(other));
    wait(&sim, 2);
    let is_defeated = |sim: &Sim| {
        sim.log()
            .into_iter()
            .any(|it| matches!(it.what, Happened::Defeated))
    };
    assert!(!is_defeated(&sim));
    sim.world(|world| world.kill(togo));
    wait(&sim, 2);
    assert!(is_defeated(&sim));
}

/// Only one of a stone keeps the player from using another. https://wiki.guildwars.com/wiki/Summoning_stone
#[test]
fn one_of_the_map_does_not_stand_in_the_way_of_a_stone() {
    let stone = ModelId(30961);
    let long = Duration::from_secs(1_800);
    let called = Summoned::new(fighter(20), HEALTH, 100.0);
    let summons = Summons::new(long, (SkillId(2886), long)).one_of([called]);
    let sim = Scenario::new(field().ally(guard(300.0)))
        .carries(Stuff::new(stone).summons(summons))
        .start();
    let bag = session(&sim).bag(BagIndex::new(1).unwrap()).unwrap();
    let item = bag.unwrap().items[0].1.id;
    session(&sim).send(Command::UseItem(item)).unwrap();
    wait(&sim, 1);
    assert_eq!(allies(&sim).len(), 2);
}

#[test]
fn a_guard_on_patrol_walks_back_and_forth() {
    let map = field().ally(guard(0.0).patrols(80.0, [at(1_600.0), at(0.0)]));
    let sim = start(map);
    let position = |sim: &Sim| allies(sim)[0].position.x;
    wait(&sim, 10);
    // 80 a second
    assert!((position(&sim) - 800.0).abs() < 40.0);
    wait(&sim, 15);
    assert!((position(&sim) - 1_200.0).abs() < 60.0);
}

#[test]
fn a_guard_goes_on_with_its_patrol_after_a_fight() {
    let map = field().ally(guard(0.0).patrols(80.0, [at(1_600.0), at(0.0)]));
    let sim = start(map.foe(foe(1_900.0).health(100)));
    wait(&sim, 30);
    let mut foes = sim.world(|world| world.foes()).into_iter();
    assert!(foes.all(|foe| foe.is_dead()));
    let before = allies(&sim)[0].position.x;
    wait(&sim, 5);
    let way = (allies(&sim)[0].position.x - before).abs();
    assert!((300.0..=420.0).contains(&way), "{way}");
}

/// It heals from 1,248 away, and walks 200 a second to those who are hurt further away.
fn priest(x: f32) -> MapAlly {
    let heal = SimSkill::new(1, Effect::Nothing)
        .range(range::exact::SPELL)
        .activation(ms(750))
        .recharge(ms(3_000))
        .does(
            SkillKind::Spell,
            Aim::Ally,
            [Deed::new(Does::Heal(50), To::Target)],
        );
    let healer = Summoned::new(fighter(0).energy(100), HEALTH, range::exact::TOUCH).skill(heal);
    let priest = MapAlly::new(healer, at(x)).does_not_fight();
    priest.follows_hurt(200.0)
}

fn set_health(sim: &Sim, part: f32) {
    sim.world(|world| {
        let player = world.player().unwrap().id;
        world.set_health(player, part);
    });
}

fn heals(sim: &Sim) -> usize {
    let used = |it: &Happened| {
        matches!(
            it,
            Happened::SkillUsed {
                skill: SkillId(1),
                ..
            }
        )
    };
    sim.log().iter().filter(|entry| used(&entry.what)).count()
}

/// https://wiki.guildwars.com/wiki/Kurzick_Priest: "They tend to follow allies if any of them need to be healed"
#[test]
fn a_priest_goes_to_somebody_hurt_until_its_spell_reaches() {
    let sim = start(field().ally(priest(1_480.0)));
    wait(&sim, 5);
    assert_eq!(allies(&sim)[0].position.x, 1_480.0);
    set_health(&sim, 0.3);
    wait(&sim, 1);
    let way = 1_480.0 - allies(&sim)[0].position.x;
    assert!((150.0..=200.0).contains(&way), "{way}");
    assert_eq!(heals(&sim), 0);
    wait(&sim, 5);
    assert!(heals(&sim) > 0);
    let left = allies(&sim)[0].position.x;
    assert!((1_060.0..=1_260.0).contains(&left), "{left}");
}

/// Most of the recorded ones who were slower gave up when nobody hurt was within 1,810 to 2,200. The player walks 90 a second faster, so
/// that is after about 5 s, in which the priest gets 940 far.
#[test]
fn a_priest_follows_somebody_hurt_who_walks_on_until_it_is_outrun() {
    let sim = start(field().ally(priest(1_480.0)));
    set_health(&sim, 0.3);
    walk(&sim, -5_000.0, 10);
    let left = allies(&sim)[0].position.x;
    assert!((800.0..=1_100.0).contains(&(1_480.0 - left)), "{left}");
    wait(&sim, 3);
    assert_eq!(allies(&sim)[0].position.x, left);
}

/// 45 of 46 recorded heals were on minions, who were the most hurt.
#[test]
fn a_priest_goes_to_hurt_minions_too() {
    let minion = Minion::new(fighter(0), 1_000, range::exact::TOUCH);
    let raise = Deed::new(Does::Raise(minion), To::Own);
    let raise = SimSkill::new(2, Effect::Nothing).activation(ms(500)).does(
        SkillKind::Spell,
        Aim::Own,
        [raise],
    );
    let player = Character::new()
        .health(5_000)
        .fighter(fighter(0).energy(50));
    // The minion stands 50 behind the player
    let map = field().foe(foe(300.0).notices(0.0)).ally(priest(1_400.0));
    let sim = Scenario::new(map).player(player.skill(raise)).start();
    let corpse = sim.world(|world| world.foes()[0].id);
    sim.world(|world| world.kill(corpse));
    session(&sim)
        .send(Command::UseSkill {
            slot: SkillSlot::new(1).unwrap(),
            target: None,
        })
        .unwrap();
    wait(&sim, 4);
    let agents = session(&sim).agents().unwrap();
    let minion = agents.iter().find(|it| it.allegiance == Allegiance::Minion);
    let minion = minion.unwrap().id;
    assert_eq!(heals(&sim), 0);
    sim.world(|world| world.set_health(minion, 0.5));
    wait(&sim, 8);
    let on_it =
        |it: &Happened| matches!(it, Happened::SkillUsed { target, .. } if *target == minion);
    assert!(sim.log().iter().any(|entry| on_it(&entry.what)));
}

/// A recorded one stood 3,700 from its shrine for 12 s when nobody was near it any more, and went on from there.
#[test]
fn a_priest_stays_where_it_followed_somebody() {
    let sim = start(field().ally(priest(1_480.0)));
    set_health(&sim, 0.3);
    wait(&sim, 4);
    set_health(&sim, 1.0);
    wait(&sim, 1);
    let left = allies(&sim)[0].position.x;
    assert!(left < 1_300.0);
    walk(&sim, -5_000.0, 20);
    assert_eq!(allies(&sim)[0].position.x, left);
}

#[test]
fn a_priest_leaves_somebody_hurt_alone_who_is_far_away() {
    let sim = start(field().ally(priest(1_700.0)));
    set_health(&sim, 0.3);
    wait(&sim, 5);
    assert_eq!(allies(&sim)[0].position.x, 1_700.0);
}

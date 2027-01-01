//! What the ground of a map does to those who are on it. The numbers are those of the wiki and of recordings.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const EFFECT: SkillId = SkillId(493);
const MIASMA: SkillId = SkillId(1104);
const START: Position = Position { x: 0.0, y: 0.0 };

fn at(x: f32) -> Position {
    Position::new(x, 0.0)
}

fn effect(stay: Stay) -> GroundEffect {
    GroundEffect::new(EFFECT, GroundFor::All).leaves(stay)
}

fn unarmed() -> Fighter {
    Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750))
}

fn player() -> Character {
    Character::new().health(500).energy(100).fighter(unarmed())
}

fn field(effect: GroundEffect) -> Map {
    Map::explorable(MapId(1), START).ground_effect(effect)
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

fn walk(sim: &Sim, to: Position) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(Command::Move(to)).unwrap();
}

fn place(sim: &Sim) -> Position {
    sim.world(|world| world.player().unwrap().position)
}

fn health(sim: &Sim) -> f32 {
    sim.world(|world| {
        let player = world.player().unwrap();
        player.health * player.max_health as f32
    })
}

/// Icy Ground: looked at each 2 s, and only on those who stand.
fn ice() -> GroundEffect {
    let stay = Stay::new(ms(5_000)).gives(Gives::MovesAt(25));
    effect(stay)
        .every(ms(2_000))
        .only_standing()
        .circle(START, 5_000.0)
}

/// 72 of 288 in recordings, also with Fall Back!
#[test]
fn nothing_makes_faster_on_ice() {
    let faster = Stay::new(ms(60_000)).gives(Gives::FasterMove(33));
    let faster = GroundEffect::new(SkillId(2), GroundFor::All).leaves(faster);
    let map = field(ice()).ground_effect(faster.circle(START, 5_000.0));
    let sim = Scenario::new(map).player(player()).start();
    wait(&sim, 2_500);
    let from = place(&sim);
    walk(&sim, at(4_000.0));
    wait(&sim, 4_000);
    let way = place(&sim).distance_to(from);
    assert!((way - 4.0 * 72.0).abs() < 15.0, "{way}");
}

#[test]
fn ice_makes_those_slower_who_stand_on_it() {
    let way = |stands: u64| {
        let sim = Scenario::new(field(ice())).player(player()).start();
        wait(&sim, stands);
        let from = place(&sim);
        walk(&sim, at(4_000.0));
        wait(&sim, 2_000);
        place(&sim).distance_to(from)
    };
    let (at_once, after_standing) = (way(100), way(3_000));
    assert!(after_standing > 0.0);
    assert!(after_standing < at_once / 3.0, "{after_standing} {at_once}");
}

/// Miasma: 5 arrows, so 10 points in a second, and for 15 s after leaving it.
#[test]
fn gas_takes_health_also_for_a_time_after_leaving_it() {
    let gas = effect(Stay::new(ms(15_000)).gives(Gives::HealthPips(-5.0))).circle(START, 150.0);
    let sim = Scenario::new(field(gas)).player(player()).start();
    wait(&sim, 1_000);
    walk(&sim, at(2_000.0));
    wait(&sim, 8_000);
    let inside = health(&sim);
    wait(&sim, 1_000);
    assert!(health(&sim) < inside);
    wait(&sim, 10_000);
    let later = health(&sim);
    wait(&sim, 3_000);
    assert!(health(&sim) >= later);
}

/// https://wiki.guildwars.com/wiki/Blessing_of_the_Kirin: "the next time a nearby ally of this Kirin uses a skill, that ally is cured of
/// Miasma or one condition"
#[test]
fn a_blessing_cures_of_the_gas_or_else_of_a_condition() {
    let on_use = |what: Does, only_if: OnlyIf| {
        let cures = Deed::new(what, To::Holder).only_if(only_if);
        (When::UsesSkill, cures)
    };
    let blessing = [
        on_use(Does::RemoveNamed("Miasma"), OnlyIf::Always),
        on_use(Does::RemoveCondition(1, None), OnlyIf::NothingRemoved),
    ];
    let blessing = blessing
        .into_iter()
        .fold(Stay::new(ms(30_000)), |stay, (when, deed)| {
            stay.on(when, deed)
        });
    let blessing = Deed::new(Does::Leaves(blessing), To::Own);
    let poison = Stay::condition(Condition::Poison, ms(60_000));
    let poison = Deed::new(Does::Leaves(poison), To::Own);
    let skill = |id: u32, kind: SkillKind, deeds: Vec<Deed>| {
        SimSkill::new(id, Effect::Nothing)
            .energy(0)
            .activation(ms(0))
            .aftercast(ms(0))
            .recharge(ms(0))
            .does(kind, Aim::Own, deeds)
    };
    let gas = Stay::new(ms(60_000)).gives(Gives::HealthPips(-5.0));
    let gas = GroundEffect::new(MIASMA, GroundFor::All).leaves(gas);
    let player = player()
        .skill(skill(1, SkillKind::Enchantment, vec![blessing]))
        .skill(skill(3, SkillKind::Shout, Vec::new()))
        .skill(skill(4, SkillKind::Signet, vec![poison]));
    let map = field(gas.circle(START, 150.0));
    let sim = Scenario::new(map).player(player).start();
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let uses = |slot: u8| {
        let slot = SkillSlot::new(slot).unwrap();
        let target = None;
        session.send(Command::UseSkill { slot, target }).unwrap();
        wait(&sim, 300);
    };
    let has = || {
        let effects = session.effects(Member::Player).unwrap();
        let has_gas = effects.iter().any(|it| it.skill == MIASMA);
        let is_poisoned =
            sim.world(|world| world.player().unwrap().effects & Agent::EFFECT_POISONED != 0);
        (has_gas, is_poisoned)
    };
    wait(&sim, 500);
    uses(3);
    walk(&sim, at(1_000.0));
    wait(&sim, 4_000);
    assert_eq!(has(), (true, true));
    uses(1);
    uses(2);
    assert_eq!(has(), (false, true));
    uses(2);
    assert_eq!(has(), (false, false));
}

#[test]
fn what_ends_outside_is_gone_at_once() {
    let water = effect(Stay::new(ms(60_000)).gives(Gives::HealthPips(-5.0)))
        .ends_outside()
        .circle(START, 150.0);
    let sim = Scenario::new(field(water)).player(player()).start();
    wait(&sim, 1_000);
    let before = health(&sim);
    assert!(before < 500.0);
    walk(&sim, at(1_000.0));
    wait(&sim, 1_500);
    let outside = health(&sim);
    wait(&sim, 1_000);
    assert!(health(&sim) >= outside);
}

/// Two lakes of the same height with a hill between them: only the one with the point in it counts.
#[test]
fn a_lake_is_what_can_be_reached_without_leaving_its_heights() {
    let heights = [-20.0, -20.0, -20.0, 300.0, -20.0, -20.0, -20.0];
    let terrain = Terrain {
        west: -200.0,
        north: 200.0,
        apart: 200.0,
        columns: heights.len(),
        heights: heights.repeat(3),
    };
    let lost = |stands: f32, lake: Option<Position>| {
        let water = effect(Stay::new(ms(1_000)).gives(Gives::HealthPips(-5.0))).heights(
            lake,
            f32::NEG_INFINITY,
            20.0,
        );
        let ground = Ground::drawn(&["#######"]).terrain(terrain.clone());
        // In both orders, because the lakes can only be found with the ground
        let map = Map::explorable(MapId(1), Position::new(stands, 100.0));
        let map = map.ground_effect(water).ground(ground);
        let sim = Scenario::new(map).player(player()).start();
        wait(&sim, 3_000);
        500.0 - health(&sim)
    };
    let west = Some(Position::new(0.0, 100.0));
    assert!(lost(50.0, west) > 0.0);
    assert_eq!(lost(850.0, west), 0.0);
    assert_eq!(lost(400.0, west), 0.0);
    assert!(lost(850.0, None) > 0.0);
}

/// Haiju Lagoon Water: 25 health for each skill.
#[test]
fn water_can_heal_whoever_uses_a_skill() {
    let healed = |has_water: bool| {
        let heals = Deed::new(Does::Heal(25), To::Holder);
        let water = effect(Stay::new(ms(1_000)).on(When::UsesSkill, heals)).ends_outside();
        let radius = if has_water { 500.0 } else { 0.0 };
        let water = water.circle(at(0.0), radius);
        let hurts = Deed::new(Does::LoseHealth(100), To::Own);
        let skill = SimSkill::new(1, Effect::Nothing)
            .activation(ms(250))
            .recharge(ms(0));
        let skill = skill.energy(0).does(SkillKind::Other, Aim::Own, [hurts]);
        let map = field(water).foe(Foe::at(4_000.0, 0.0).notices(0.0));
        let sim = Scenario::new(map).player(player().skill(skill)).start();
        if !has_water {
            sim.world(|world| world.put_player(at(10.0)));
        }
        wait(&sim, 500);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let slot = SkillSlot::new(1).unwrap();
        // The first one finds nothing to heal
        for _ in 0..2 {
            session
                .send(Command::UseSkill { slot, target: None })
                .unwrap();
            wait(&sim, 2_000);
        }
        health(&sim)
    };
    assert_eq!(healed(true) - healed(false), 25.0);
}

/// Sulfurous Haze: it comes each 2 s, and who still has it then dies.
#[test]
fn haze_kills_at_the_second_time() {
    let haze = effect(Stay::new(ms(3_000)))
        .every(ms(2_000))
        .ends_outside()
        .deadly()
        .circle(START, 300.0);
    let is_dead = |walks: bool| {
        let sim = Scenario::new(field(haze.clone())).player(player()).start();
        wait(&sim, 300);
        if walks {
            walk(&sim, at(2_000.0));
        }
        wait(&sim, 5_000);
        sim.world(|world| world.player().unwrap().is_dead())
    };
    assert!(is_dead(false));
    assert!(!is_dead(true));
}

/// Lava: burning and crippled, for 3 s after the last time.
#[test]
fn lava_burns_for_a_while_after_leaving_it() {
    let lava = effect(Stay::condition(Condition::Burning, Duration::from_secs(3)));
    let sim = Scenario::new(field(lava.circle(START, 150.0)))
        .player(player())
        .start();
    wait(&sim, 2_000);
    let burning = health(&sim);
    // 7 arrows
    assert!(burning < 485.0, "{burning}");
    walk(&sim, at(3_000.0));
    wait(&sim, 5_000);
    let later = health(&sim);
    assert!(later < burning);
    wait(&sim, 1_000);
    assert!(health(&sim) >= later);
}

/// Miasma was not seen on foes.
#[test]
fn some_ground_does_nothing_to_foes() {
    let lost = |is_for: GroundFor| {
        let stay = Stay::new(ms(5_000)).gives(Gives::HealthPips(-5.0));
        let gas = GroundEffect::new(EFFECT, is_for).leaves(stay);
        let foe = Foe::at(3_000.0, 0.0).health(1_000).notices(0.0);
        let map = field(gas.circle(at(3_000.0), 300.0)).foe(foe.fighter(unarmed()));
        let sim = Scenario::new(map).player(player()).start();
        wait(&sim, 4_000);
        1.0 - sim.world(|world| world.foes()[0].health)
    };
    assert!(lost(GroundFor::All) > 0.0);
    assert_eq!(lost(GroundFor::Party), 0.0);
}

/// The acid traps of Raisu Palace: https://wiki.guildwars.com/wiki/Acid_Trap. In a recording they took 15 points at once from whoever stepped on them,
/// then 15 each second, and nothing for a while
#[test]
fn a_trap_goes_on_and_off_and_hurts_at_once() {
    let loses = || Deed::new(Does::LoseHealth(15), To::Holder);
    let trap = effect(Stay::new(ms(2_000)).on(When::EachSecond, loses()))
        .at_first(loses())
        .rests(ms(4_000), ms(4_000))
        .ends_outside()
        .circle(at(1_000.0), 300.0);
    let sim = Scenario::new(field(trap)).player(player()).start();
    let has_effect = || {
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let effects = session.effects(Member::Player).unwrap();
        effects.iter().any(|it| it.skill == EFFECT)
    };
    // The trap works from second 0 to 4 and 8 to 12. The player is there after 2.5 s
    walk(&sim, at(1_000.0));
    wait(&sim, 2_600);
    let lost = 500.0 - health(&sim);
    assert!((14.0..=15.0).contains(&lost), "{lost}");
    // One more after 3.5 s
    wait(&sim, 1_400);
    let before = health(&sim);
    assert!((470.0..=472.0).contains(&before), "{before}");
    // It rests, but still shows
    wait(&sim, 2_000);
    assert!(health(&sim) >= before);
    assert!(has_effect());
    // From second 8 on: at once, and then each second
    wait(&sim, 2_200);
    let after = health(&sim);
    assert!((14.0..=16.0).contains(&(before - after)), "{after}");
    walk(&sim, at(0.0));
    wait(&sim, 5_000);
    assert!(!has_effect());
}

/// In the recording, foes stood on the traps of Sunjiang District without getting anything.
#[test]
fn foes_can_stand_on_some_traps() {
    let is_bleeding = |is_for: GroundFor| {
        let bleeds = GroundEffect::new(SkillId(478), is_for);
        let bleeds = bleeds.leaves(Stay::condition(Condition::Bleeding, ms(3_000)));
        let trap = bleeds.on_stepping().circle(at(0.0), 2_000.0);
        let map = field(trap).foe(Foe::at(1_500.0, 0.0));
        let sim = Scenario::new(map).player(player()).start();
        wait(&sim, 1_000);
        let of_foe = sim.world(|world| world.foes()[0].effects & Agent::EFFECT_BLEEDING != 0);
        (has(&sim, Agent::EFFECT_BLEEDING), of_foe)
    };
    assert_eq!(is_bleeding(GroundFor::All), (true, true));
    assert_eq!(is_bleeding(GroundFor::NoFoes), (true, false));
}

fn has(sim: &Sim, condition: u32) -> bool {
    sim.world(|world| world.player().unwrap().effects & condition != 0)
}

/// The traps of Sunjiang District, as recorded: 10 s of bleeding for whoever steps on one. Somebody who stood on one for 20 s did not get it again.
#[test]
fn a_trap_works_only_on_stepping_on_it() {
    let bleeds = effect(Stay::condition(Condition::Bleeding, ms(3_000)));
    let trap = bleeds.on_stepping().circle(at(600.0), 150.0);
    let sim = Scenario::new(field(trap)).player(player()).start();
    let is_bleeding = || has(&sim, Agent::EFFECT_BLEEDING);
    wait(&sim, 1_000);
    assert!(!is_bleeding());
    walk(&sim, at(600.0));
    wait(&sim, 2_500);
    assert!(is_bleeding());
    wait(&sim, 3_000);
    assert!(!is_bleeding());
    // The way back is a second time
    walk(&sim, START);
    wait(&sim, 3_000);
    assert!(!is_bleeding());
    walk(&sim, at(600.0));
    wait(&sim, 2_500);
    assert!(is_bleeding());
}

/// The water of Sunjiang District, as recorded: poison on stepping in, and for all in it again each 3 s since the first of them came.
#[test]
fn poisoned_water_comes_again_for_those_who_stay() {
    let poison = effect(Stay::condition(Condition::Poison, ms(2_000)));
    let water = poison.on_stepping().every(ms(3_000));
    let sim = Scenario::new(field(water.circle(START, 300.0)))
        .player(player())
        .start();
    let is_poisoned = || has(&sim, Agent::EFFECT_POISONED);
    let seen = [1_000, 1_500, 1_000, 1_500].map(|time| {
        wait(&sim, time);
        is_poisoned()
    });
    // After 1, 2.5, 3.5 and 5 s
    assert_eq!(seen, [true, false, true, true]);
    walk(&sim, at(2_000.0));
    wait(&sim, 5_000);
    assert!(!is_poisoned());
}

/// Cathedral Collapse in Arborstone: 35 damage to whoever came to one of its places 2 s before, and also to those who have left it.
fn rocks() -> GroundEffect {
    let blow = vec![Deed::new(Does::Damage(35, None), To::Target)];
    GroundEffect::new(SkillId(1103), GroundFor::NoFoes)
        .at_first(Deed::new(Does::Later(ms(2_000), blow), To::Target))
}

#[test]
fn rocks_hit_later_whoever_was_there_when_they_began_to_fall() {
    let falls = rocks()
        .on_stepping()
        .every(ms(6_000))
        .circle(at(1_000.0), 500.0);
    let sim = Scenario::new(field(falls)).player(player()).start();
    // Which tenths of a second a blow came in
    let blows_within = |tenths: u32| {
        let blows = (1..=tenths).filter(|_| {
            let before = health(&sim);
            wait(&sim, 100);
            health(&sim) <= before - 30.0
        });
        blows.collect::<Vec<_>>()
    };
    walk(&sim, at(1_000.0));
    // At 288 a second it is there after 1.7 s, the rocks land 2 s later, and then 6 s later again
    let blows = blows_within(100);
    assert!(matches!(blows[..], [36..=40, 96..=100]), "{blows:?}");
    // The third ones have begun to fall when it leaves, and there are no fourth ones
    wait(&sim, 4_000);
    walk(&sim, at(3_000.0));
    assert_eq!(blows_within(150).len(), 1);
}

#[test]
fn rocks_that_fall_now_and_then_miss_some() {
    let hit_by = |percent: u32| {
        let blow = Deed::new(Does::Damage(1, None), To::Target);
        let falls = GroundEffect::new(SkillId(1174), GroundFor::NoFoes)
            .at_first(blow)
            .now_and_then(ms(10_000), ms(30_000))
            .hits(percent)
            .circle(START, 5_000.0);
        let sim = Scenario::new(field(falls)).player(player()).start();
        let mut hits = Vec::new();
        for second in 0..2_000 {
            let before = health(&sim);
            wait(&sim, 1_000);
            if health(&sim) < before {
                hits.push(second);
            }
        }
        hits
    };
    let all = hit_by(100);
    assert!(all[0] <= 1);
    // One each 20 s in the middle
    assert!((80..=125).contains(&all.len()), "{}", all.len());
    let waits: Vec<_> = all.windows(2).map(|it| it[1] - it[0]).collect();
    assert!(waits.iter().all(|it| (9..=31).contains(it)), "{waits:?}");
    assert!(waits.iter().any(|it| *it < 15) && waits.iter().any(|it| *it > 25));
    let some = hit_by(50).len() as f32 / all.len() as f32;
    assert!((0.3..=0.7).contains(&some), "{some}");
}

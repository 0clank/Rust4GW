//! Health, energy and adrenaline: what takes them, and when they come back. All numbers are worked out by hand from the wiki.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(60);

/// Its attacks hit, but take nothing.
fn unarmed() -> Fighter {
    Fighter::new(20)
        .weapon((0, 0), DamageKind::Physical, ms(1_750))
        .armor(60)
}

fn skill(id: u32, kind: SkillKind, aim: Aim, does: Does) -> SimSkill {
    let to = if aim == Aim::Own { To::Own } else { To::Target };
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .recharge(Duration::ZERO)
        .energy(0)
        .does(kind, aim, [Deed::new(does, to)])
}

fn for_self(id: u32, does: Does) -> SimSkill {
    skill(id, SkillKind::Other, Aim::Own, does)
}

/// It does nothing by itself.
fn idle(x: f32) -> Foe {
    Foe::at(x, 0.0)
        .health(1_000)
        .notices(0.0)
        .fighter(unarmed())
}

/// 500 health and 40 energy.
fn start(foe: Foe, skills: impl IntoIterator<Item = SimSkill>) -> Sim {
    start_as(unarmed(), foe, skills)
}

fn start_as(fighter: Fighter, foe: Foe, skills: impl IntoIterator<Item = SimSkill>) -> Sim {
    let character = Character::new().health(500).energy(40).reach(1_000.0);
    let character = character.fighter(fighter);
    let character = skills.into_iter().fold(character, Character::skill);
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe);
    Scenario::new(map).player(character).start()
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

/// Uses a skill on the foe, or on the player if it is for itself, and waits a second.
fn use_skill(sim: &Sim, slot: u8) {
    let slot = SkillSlot::new(slot).unwrap();
    let target = Some(sim.world(|world| world.foes()[0].id));
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(Command::UseSkill { slot, target }).unwrap();
    wait(sim, 1_000);
}

fn player(sim: &Sim) -> Agent {
    sim.world(|world| world.player().unwrap())
}

fn health(sim: &Sim) -> f32 {
    let player = player(sim);
    (player.health * player.max_health as f32).round()
}

fn energy(sim: &Sim) -> f32 {
    let player = player(sim);
    player.energy * player.max_energy as f32
}

fn set_health(sim: &Sim, part: f32) {
    sim.world(|world| {
        let id = world.player().unwrap().id;
        world.set_health(id, part);
    });
}

fn adrenaline(sim: &Sim, slot: usize) -> u32 {
    sim.skillbar(Member::Player).unwrap().slots[slot].adrenaline
}

fn wound(seconds: u64) -> Does {
    Does::Leaves(Stay::condition(
        Condition::DeepWound,
        Duration::from_secs(seconds),
    ))
}

/// https://wiki.guildwars.com/wiki/Overcast: the most energy is less by that, and a point comes back every 3 seconds.
#[test]
fn overcast_takes_from_the_most_energy() {
    let sim = start(idle(900.0), [for_self(1, Does::Overcast(10))]);
    use_skill(&sim, 1);
    assert_eq!(energy(&sim).round(), 30.0);
    wait(&sim, 15_000);
    assert_eq!(energy(&sim).round(), 35.0);
    wait(&sim, 20_000);
    assert_eq!(energy(&sim).round(), 40.0);
}

/// "Overcast has no effect on your available energy unless your post-overcast maximum energy is less than your current energy."
#[test]
fn overcast_costs_nothing_with_less_energy_than_that() {
    let sim = start(idle(900.0), [for_self(1, Does::Overcast(10))]);
    sim.world(|world| world.set_energy(20.0));
    use_skill(&sim, 1);
    assert!((20.0..23.0).contains(&energy(&sim)), "{}", energy(&sim));
}

/// https://wiki.guildwars.com/wiki/Deep_Wound: those with all the health that is left count as unhurt.
#[test]
fn a_deep_wound_alone_hurts_nobody() {
    let sim = start(idle(900.0), [for_self(1, wound(30))]);
    use_skill(&sim, 1);
    let player = player(&sim);
    assert_eq!((player.health, player.max_health), (1.0, 400));
}

/// "If deep wound is removed before the affected creature is healed or takes any damage, it won't have done anything", and "if deep wound
/// would bring you below 0 health, you will not die unless it is triggered".
#[test]
fn a_deep_wound_gives_back_no_more_than_it_took() {
    // Losing it also keeps it from coming back by itself for a while
    let first = for_self(2, Does::LoseHealth(450));
    let sim = start(idle(900.0), [for_self(1, wound(2)), first]);
    use_skill(&sim, 2);
    use_skill(&sim, 1);
    assert!(!player(&sim).is_dead());
    assert_eq!(health(&sim), 0.0);
    wait(&sim, 2_000);
    assert_eq!(health(&sim), 50.0);
}

#[test]
fn too_little_healing_kills_with_a_deep_wound() {
    let lives_after = |points| {
        let sim = start(
            idle(900.0),
            [
                for_self(1, wound(30)),
                for_self(2, Does::Heal(points)),
                for_self(3, Does::LoseHealth(450)),
            ],
        );
        use_skill(&sim, 3);
        use_skill(&sim, 1);
        use_skill(&sim, 2);
        !player(&sim).is_dead()
    };
    // 50 less 100, and 80% of the healing
    assert!(!lives_after(50));
    assert!(lives_after(80));
}

/// Nothing of it is left for the time after a resurrection.
#[test]
fn a_deep_wound_ends_with_death() {
    let revives = Does::Revive {
        health: Some(50),
        energy: 0,
    };
    let revives = skill(9, SkillKind::Spell, Aim::DeadAlly, revives);
    let somebody = || Character::new().health(500).fighter(unarmed());
    let sim = Scenario::new(Map::explorable(MapId(1), Position::new(0.0, 0.0)))
        .player(somebody().skill(for_self(1, wound(60))))
        .hero(HeroId(1), somebody().skill(revives))
        .start();
    let slot = SkillSlot::new(1).unwrap();
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    session
        .send(Command::UseSkill { slot, target: None })
        .unwrap();
    wait(&sim, 1_000);
    assert_eq!(player(&sim).max_health, 400);
    sim.world(|world| world.kill_player());
    wait(&sim, 2_000);
    for _ in 0..200 {
        if !player(&sim).is_dead() {
            // 15% of 480 less
            assert_eq!((health(&sim), player(&sim).max_health), (214.0, 428));
            return;
        }
        wait(&sim, 100);
    }
    panic!("nobody came back");
}

/// The wiki says nothing about it. In 33 of 36 recorded cases the newer one of two conditions went and the older one stayed.
#[test]
fn a_cure_takes_the_newest_condition() {
    let gives = |id, condition| for_self(id, Does::Leaves(Stay::condition(condition, LONG)));
    let left_after = |first, second| {
        let cure = for_self(3, Does::RemoveCondition(1, None));
        let sim = start(idle(500.0), [gives(1, first), gives(2, second), cure]);
        (1..=3).for_each(|slot| use_skill(&sim, slot));
        let player = player(&sim);
        let has = |effect| player.has_effect(effect);
        (has(Agent::EFFECT_BLEEDING), has(Agent::EFFECT_POISONED))
    };
    let (bleeds, poison) = (Condition::Bleeding, Condition::Poison);
    assert_eq!(left_after(bleeds, poison), (true, false));
    assert_eq!(left_after(poison, bleeds), (false, true));
}

/// https://wiki.guildwars.com/wiki/Deep_Wound: "Healing reduction from multiple sources stacks up to -40%."
#[test]
fn healing_is_never_made_less_by_more_than_40_percent() {
    let healed = |others: &[i32]| {
        let less = others.iter().zip(2..).map(|(percent, id)| {
            let stay = Stay::new(LONG).gives(Gives::MoreHealing(*percent));
            for_self(id, Does::Leaves(stay))
        });
        let first = [for_self(1, Does::Heal(100))];
        let sim = start(idle(900.0), first.into_iter().chain(less));
        for slot in 0..others.len() {
            use_skill(&sim, slot as u8 + 2);
        }
        set_health(&sim, 0.5);
        use_skill(&sim, 1);
        health(&sim) - 250.0
    };
    // And up to 14 come back by themselves
    let is_about = |healed: f32, points: f32| (points..points + 16.0).contains(&healed);
    assert!(is_about(healed(&[-20]), 80.0));
    assert!(is_about(healed(&[-33, -33]), 60.0));
}

/// https://wiki.guildwars.com/wiki/Sacrifice: "you can reduce sacrifice costs by lowering your maximum health".
#[test]
fn a_sacrifice_costs_less_with_a_deep_wound() {
    let pays = for_self(2, Does::Heal(0)).sacrifices(50);
    let sim = start(idle(900.0), [for_self(1, wound(30)), pays]);
    use_skill(&sim, 1);
    use_skill(&sim, 2);
    assert_eq!(health(&sim), 200.0);
}

/// https://wiki.guildwars.com/wiki/Health_regeneration: "Sacrificing health will end automatic regeneration", "Being targeted by enemy
/// spells or signets" too, "Activating shouts on enemies" not.
#[test]
fn health_comes_back_only_for_those_who_are_left_alone() {
    let after_10_seconds = |skill: Option<SimSkill>, foe: Foe| {
        let has_skill = skill.is_some();
        let sim = start(foe, skill);
        set_health(&sim, 0.5);
        for _ in 0..10 {
            if has_skill {
                use_skill(&sim, 1);
            } else {
                wait(&sim, 1_000);
            }
        }
        health(&sim)
    };
    let nothing = || Does::Heal(0);
    let on_foe = |kind| Some(skill(1, kind, Aim::Foe, nothing()));
    assert!(after_10_seconds(None, idle(900.0)) > 260.0);
    assert!(after_10_seconds(on_foe(SkillKind::Shout), idle(900.0)) > 260.0);
    assert_eq!(
        after_10_seconds(on_foe(SkillKind::Signet), idle(900.0)),
        250.0
    );
    let pays = for_self(1, nothing()).sacrifices(1);
    // Some of it comes back before the first one
    let left = after_10_seconds(Some(pays), idle(900.0));
    assert!((200.0..=205.0).contains(&left), "{left}");
    // It only casts, and that does nothing
    let hex = skill(5, SkillKind::Hex, Aim::Foe, nothing());
    let caster = Foe::at(600.0, 0.0).health(1_000).notices(1_500.0);
    let caster = caster.fighter(unarmed()).reach(1.0).speed(1.0);
    let caster = caster.skill(hex.recharge(ms(2_000)));
    let left = after_10_seconds(None, caster);
    assert!(left <= 252.0, "{left}");
}

/// https://wiki.guildwars.com/wiki/Adrenaline: a point for each percent of the health that damage takes.
#[test]
fn damage_gives_adrenaline_but_other_lost_health_does_not() {
    let after = |does: Does| {
        let shout = for_self(2, Does::Heal(0)).adrenaline(100);
        let sim = start(idle(900.0), [for_self(1, does), shout]);
        use_skill(&sim, 1);
        adrenaline(&sim, 1)
    };
    assert_eq!(after(Does::Damage(115, None)), 23);
    assert_eq!(after(Does::Damage(4, None)), 0);
    assert_eq!(after(Does::LoseHealth(115)), 0);
}

/// https://wiki.guildwars.com/wiki/Adrenaline: "after 25 seconds without attacking or taking damage". Also if nothing else is to come back.
#[test]
fn adrenaline_is_gone_some_time_after_a_fight() {
    let shout = for_self(2, Does::Heal(0)).adrenaline(100);
    let hurts = for_self(1, Does::Damage(115, None));
    let sim = start(idle(900.0), [hurts, shout]);
    use_skill(&sim, 1);
    set_health(&sim, 1.0);
    wait(&sim, 22_000);
    assert_eq!(adrenaline(&sim, 1), 23);
    wait(&sim, 3_000);
    assert_eq!(adrenaline(&sim, 1), 0);
}

/// "This is counted before damage reduction such as Shield of Absorption and Shielding Hands."
#[test]
fn damage_that_something_keeps_off_gives_adrenaline_too() {
    let guard = Stay::new(LONG).gives(Gives::LessPoints(100));
    let shout = for_self(3, Does::Heal(0)).adrenaline(100);
    let hit = for_self(2, Does::Damage(60, None));
    let sim = start(idle(900.0), [for_self(1, Does::Leaves(guard)), hit, shout]);
    use_skill(&sim, 1);
    use_skill(&sim, 2);
    assert_eq!((health(&sim), adrenaline(&sim, 2)), (500.0, 12));
}

/// "Several effects can increase the rate that you gain adrenaline ... In general, these only apply to the basic adrenaline gain from making
/// an attack", and "are capped at +100% in total".
#[test]
fn more_adrenaline_counts_for_attacks_and_not_more_than_twice() {
    let gained = |percents: &[i32], does: Option<Does>| {
        let more = percents.iter().zip(3..).map(|(percent, id)| {
            let stay = Stay::new(LONG).gives(Gives::MoreAdrenaline(*percent));
            for_self(id, Does::Leaves(stay))
        });
        let shout = for_self(1, Does::Heal(0)).adrenaline(1_000);
        let hit = skill(2, SkillKind::Attack, Aim::Foe, Does::StrikeHarder(0));
        let second = does.map_or(hit, |does| for_self(2, does));
        let sim = start(idle(100.0), [shout, second].into_iter().chain(more));
        for slot in 0..percents.len() {
            use_skill(&sim, slot as u8 + 3);
        }
        let slot = SkillSlot::new(2).unwrap();
        let target = Some(sim.world(|world| world.foes()[0].id));
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.send(Command::UseSkill { slot, target }).unwrap();
        for _ in 0..30 {
            wait(&sim, 100);
            if adrenaline(&sim, 0) > 0 {
                break;
            }
        }
        adrenaline(&sim, 0)
    };
    assert_eq!(gained(&[], None), 25);
    assert_eq!(gained(&[50], None), 37);
    assert_eq!(gained(&[60, 70], None), 50);
    assert_eq!(gained(&[150], None), 62);
    let strikes = || Some(Does::GainAdrenaline(2));
    assert_eq!(gained(&[50], strikes()), 50);
    // Soothing Images
    assert_eq!(gained(&[-100], strikes()), 0);
}

/// "If an adrenal skill is disabled or recharging, it will lose all adrenaline and cannot gain adrenaline."
#[test]
fn a_disabled_skill_has_no_adrenaline() {
    let strikes = for_self(1, Does::GainAdrenaline(2));
    let shout = for_self(3, Does::Heal(0)).adrenaline(100);
    let stops = Does::Disable(Which::Kind(SkillKind::Other), ms(3_000));
    let stops = skill(2, SkillKind::Signet, Aim::Own, stops);
    let sim = start(idle(900.0), [strikes, stops, shout]);
    use_skill(&sim, 1);
    assert_eq!(adrenaline(&sim, 2), 50);
    use_skill(&sim, 2);
    assert_eq!(adrenaline(&sim, 2), 0);
}

/// https://wiki.guildwars.com/wiki/Energy: "Anything that changes maximum energy will also have an effect on current energy ... it is
/// possible for characters to have negative energy, although the UI will still indicate 0 energy. Energy will continue to regenerate."
#[test]
fn energy_can_be_less_than_nothing() {
    let more = Stay::new(ms(3_000)).gives(Gives::Energy(20));
    let sim = start(idle(900.0), [for_self(1, Does::Leaves(more))]);
    use_skill(&sim, 1);
    sim.world(|world| world.set_energy(10.0));
    wait(&sim, 3_000);
    // 10, about 3 and 1 more, and 20 less
    assert_eq!(energy(&sim), 0.0);
    wait(&sim, 3_000);
    assert_eq!(energy(&sim), 0.0);
    wait(&sim, 5_000);
    assert!((1.0..8.0).contains(&energy(&sim)), "{}", energy(&sim));
}

/// https://wiki.guildwars.com/wiki/Aurora_Glade: "As with any bundle, [...] you do not gain the benefit of any of your weapon mods."
/// Recorded: a hero had 40 instead of 50 energy as long as it held the ashes of Protective Was Kaolai.
#[test]
fn whoever_holds_ashes_loses_the_energy_of_the_weapon() {
    let stay = Does::Leaves(Stay::new(ms(3_000)));
    let ashes = skill(1, SkillKind::Item, Aim::Own, stay);
    let sim = start_as(unarmed().energy_of_weapon(10), idle(900.0), [ashes]);
    use_skill(&sim, 1);
    assert_eq!((player(&sim).max_energy, energy(&sim)), (30, 30.0));
    wait(&sim, 3_000);
    assert_eq!((player(&sim).max_energy, energy(&sim)), (40, 40.0));
}

/// https://wiki.guildwars.com/wiki/Death: what consumables give ends then, but not that of consets.
#[test]
fn what_the_player_ate_ends_when_it_dies() {
    let (cupcake, grail) = (SkillId(1945), SkillId(2521));
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(idle(900.0));
    let revives = Does::Revive {
        health: None,
        energy: 25,
    };
    let revives = skill(1, SkillKind::Spell, Aim::DeadAlly, revives);
    let hero = Character::new().fighter(unarmed()).skill(revives);
    let food = Stuff::new(ModelId(1)).stack(1);
    let food = food.own_effect(cupcake, LONG).effect(grail, LONG);
    let sim = Scenario::new(map)
        .player(Character::new().health(500).fighter(unarmed()))
        .food_gives(cupcake, Stay::new(LONG).gives(Gives::Health(100)))
        .hero(HeroId(1), hero)
        .carries(food)
        .start();
    let effects = |of| -> Vec<_> {
        let effects = sim.effects(of).unwrap();
        effects.iter().map(|it| it.skill).collect()
    };
    let hero = Member::Hero(HeroIndex::new(1).unwrap());
    wait(&sim, 500);
    assert_eq!(player(&sim).max_health, 500);

    let bags = (1..=4).map(|bag| sim.bag(BagIndex::new(bag).unwrap()).unwrap());
    let item = bags.flatten().flat_map(|bag| bag.items).next().unwrap().1;
    sim.send(&Command::UseItem(item.id)).unwrap();
    wait(&sim, 500);
    assert_eq!(player(&sim).max_health, 600);
    assert_eq!(
        (effects(Member::Player), effects(hero)),
        (vec![grail, cupcake], vec![grail])
    );

    sim.world(|world| {
        let id = world.player().unwrap().id;
        world.kill(id);
    });
    wait(&sim, 10_000);
    assert!(!player(&sim).is_dead());
    assert_eq!(effects(Member::Player), [grail]);
    // 15% of 480 less: https://wiki.guildwars.com/wiki/Death_Penalty
    assert_eq!(player(&sim).max_health, 428);
}

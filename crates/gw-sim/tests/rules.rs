//! Rules that everybody in a fight goes by, whatever the skills are. All numbers are worked out by hand from the wiki, or are those
//! of recordings where it says nothing.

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
        .energy(0)
        .does(kind, aim, [Deed::new(does, to)])
}

fn at_foe(id: u32, does: Does) -> SimSkill {
    skill(id, SkillKind::Spell, Aim::Foe, does)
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

fn player(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let character = Character::new().health(500).energy(100).reach(1_000.0);
    let character = character.fighter(unarmed());
    skills.into_iter().fold(character, Character::skill)
}

fn field(foes: impl IntoIterator<Item = Foe>) -> Map {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    foes.into_iter().fold(map, Map::foe)
}

fn start(foes: impl IntoIterator<Item = Foe>, skills: impl IntoIterator<Item = SimSkill>) -> Sim {
    Scenario::new(field(foes)).player(player(skills)).start()
}

/// Heroes begin with a foe that has done nothing yet only if the player calls it, attacks it or uses a skill on it.
fn call(sim: &Sim) {
    let foe = sim.world(|world| world.foes()[0].id);
    sim.send(&Command::CallTarget(foe)).unwrap();
}

fn use_skill(sim: &Sim, slot: u8, foe: usize) {
    let slot = SkillSlot::new(slot).unwrap();
    let target = Some(sim.world(|world| world.foes()[foe].id));
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(Command::UseSkill { slot, target }).unwrap();
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

fn kill(sim: &Sim, foe: usize) {
    sim.world(|world| {
        let id = world.foes()[foe].id;
        world.kill(id);
    });
}

fn times_used(sim: &Sim, wanted: u32) -> usize {
    let log = sim.log().into_iter();
    let is_it =
        |it: &Entry| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == wanted);
    log.filter(is_it).count()
}

fn health(sim: &Sim) -> f32 {
    let player = sim.world(|world| world.player().unwrap());
    (player.health * player.max_health as f32).round()
}

/// https://wiki.guildwars.com/wiki/Cancel: a skill that was not finished does not recharge.
#[test]
fn a_spell_stops_without_a_recharge_when_its_target_dies() {
    let slow = at_foe(1, Does::Damage(10, None));
    let slow = slow.activation(ms(2_000)).recharge(LONG);
    let sim = start([idle(500.0), idle(900.0)], [slow]);
    use_skill(&sim, 1, 0);
    wait(&sim, 1_000);
    kill(&sim, 0);
    wait(&sim, 2_000);
    assert_eq!(times_used(&sim, 1), 0);
    use_skill(&sim, 1, 1);
    wait(&sim, 3_000);
    assert_eq!(times_used(&sim, 1), 1);
}

/// https://wiki.guildwars.com/wiki/Deep_Wound: 20% of the health, at most 100, which comes back with the end of it.
#[test]
fn a_deep_wound_takes_health_and_gives_it_back() {
    let wound = Stay::condition(Condition::DeepWound, ms(3_000));
    let sim = start([idle(900.0)], [for_self(1, Does::Leaves(wound))]);
    use_skill(&sim, 1, 0);
    wait(&sim, 1_500);
    assert_eq!(health(&sim), 400.0);
    wait(&sim, 3_000);
    assert_eq!(health(&sim), 500.0);
}

/// https://wiki.guildwars.com/wiki/Health: it comes back by itself only outside of a fight.
#[test]
fn health_does_not_come_back_while_fighting() {
    let after_10_seconds = |fights: bool| {
        let wound = for_self(1, Does::LoseHealth(200));
        let sting = at_foe(2, Does::Damage(1, None));
        let sim = start([idle(900.0)], [wound, sting]);
        use_skill(&sim, 1, 0);
        for _ in 0..10 {
            wait(&sim, 1_000);
            if fights {
                use_skill(&sim, 2, 0);
            }
        }
        health(&sim)
    };
    assert_eq!(after_10_seconds(true), 300.0);
    assert!(after_10_seconds(false) > 305.0);
}

/// https://wiki.guildwars.com/wiki/Spirit_Siphon: 30 energy. 68% of it is 20.4, and only whole points count. Recorded: 20.
#[test]
fn the_energy_of_a_spirit_can_be_taken_but_not_twice_at_once() {
    let make = for_self(1, Does::Summon(Spirit::new(10, LONG)));
    let drain = for_self(2, Does::DrainSpirit(68)).recharge(Duration::ZERO);
    let sim = start([idle(900.0)], [make.energy(60), drain]);
    use_skill(&sim, 1, 0);
    wait(&sim, 1_000);
    for _ in 0..2 {
        use_skill(&sim, 2, 0);
        wait(&sim, 1_500);
    }
    let gains = sim.log().into_iter().filter_map(|it| match it.what {
        Happened::Energised { points, .. } => Some(points),
        _ => None,
    });
    let gains: Vec<u32> = gains.collect();
    // The spirit gets back 1.33 in a second
    assert!(matches!(gains[..], [20, 1 | 2]), "{gains:?}");
}

/// https://wiki.guildwars.com/wiki/Boss: all skills are ready again. https://wiki.guildwars.com/wiki/Morale_Boost: 2% more.
#[test]
fn a_dead_boss_makes_the_skills_ready_and_raises_the_morale() {
    let uses_and_morale = |foe: Foe| {
        let slow = at_foe(1, Does::Damage(1, None)).recharge(LONG);
        let sim = start([idle(900.0), foe], [slow]);
        use_skill(&sim, 1, 0);
        wait(&sim, 1_000);
        kill(&sim, 1);
        wait(&sim, 500);
        use_skill(&sim, 1, 0);
        wait(&sim, 1_000);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let morale = session.morale(Member::Player).unwrap();
        (times_used(&sim, 1), morale)
    };
    assert_eq!(uses_and_morale(idle(1_200.0)), (1, 0));
    assert_eq!(uses_and_morale(idle(1_200.0).boss()), (2, 2));
}

/// https://wiki.guildwars.com/wiki/Spirit: they have no conditions but Burning.
#[test]
fn a_spirit_of_foes_burns_but_does_not_bleed() {
    let lose = |condition| {
        let ritual = for_self(1, Does::Summon(Spirit::new(10, LONG)));
        let foe = Foe::at(900.0, 0.0)
            .reach(1_000.0)
            .fighter(unarmed().energy(50));
        let around = To::FoesNear {
            range: 1_500.0,
            most: None,
        };
        let stay = Stay::condition(condition, LONG);
        let pain = SimSkill::new(2, Effect::Nothing).activation(ms(250)).does(
            SkillKind::Other,
            Aim::Own,
            [Deed::new(Does::Leaves(stay), around)],
        );
        let sim = start([foe.skill(ritual.recharge(LONG))], [pain]);
        wait(&sim, 20_000);
        use_skill(&sim, 1, 0);
        wait(&sim, 5_000);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let agents = session.agents().unwrap();
        let hurt = agents.iter().filter(|it| it.health < 1.0);
        hurt.count()
    };
    // The foe that made it loses health from both
    assert_eq!(lose(Condition::Burning), 2);
    assert_eq!(lose(Condition::Bleeding), 1);
}

/// In recordings it took at least 0.5 s.
#[test]
fn a_foe_does_not_begin_again_at_once_after_an_interrupt() {
    let spell = at_foe(1, Does::Damage(1, None)).activation(ms(3_000));
    let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
    let foe = foe.fighter(unarmed().energy(50)).skill(spell);
    let stop = at_foe(2, Does::Interrupt { only_spells: true });
    let begun = |sim: &Sim| -> Vec<Duration> {
        let log = sim.log().into_iter();
        let is_it =
            |it: &Entry| matches!(it.what, Happened::SkillBegun { skill, .. } if skill.0 == 1);
        log.filter(is_it).map(|it| it.at).collect()
    };
    for seed in 0..20 {
        let map = field([foe.clone()]);
        let scenario = Scenario::new(map).player(player([stop.clone()]));
        let sim = scenario.seed(seed).start();
        let mut stopped = None;
        for _ in 0..600 {
            wait(&sim, 100);
            let begun = begun(&sim).len();
            if begun == 1 && stopped.is_none() {
                use_skill(&sim, 1, 0);
                wait(&sim, 500);
                stopped = sim.log().into_iter().rfind(
                    |it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == 2),
                );
            } else if begun > 1 {
                break;
            }
        }
        let pause = begun(&sim)[1] - stopped.unwrap().at;
        assert!(pause >= ms(500), "{pause:?}");
    }
}

/// In recordings of 21 maps an attack came next after 96% of 1,179 interrupted skills of foes from afar that had attacked before that skill,
/// and after 27% of 1,009 of those that had not. So an interrupt changes nothing about what they do next.
#[test]
fn a_foe_attacks_after_an_interrupt_if_it_did_before() {
    let spell = at_foe(1, Does::Damage(1, None))
        .activation(ms(3_000))
        .recharge(ms(0));
    let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
    let foe = foe.fighter(unarmed().energy(50)).skill(spell);
    let stop = at_foe(2, Does::Interrupt { only_spells: true });
    let part_that_goes_on = |has_attacked: bool| {
        let goes_on = |seed: u64| {
            let scenario = Scenario::new(field([foe.clone()])).player(player([stop.clone()]));
            let sim = scenario.seed(seed).start();
            let deeds = || -> Vec<bool> {
                let log = sim.log();
                let deeds = log.iter().filter_map(|it| match it.what {
                    Happened::SkillBegun { skill, .. } if skill.0 == 1 => Some(true),
                    Happened::Attacks { by, .. } if by != AgentId(1) => Some(false),
                    _ => None,
                });
                deeds.collect()
            };
            while deeds().is_empty() {
                wait(&sim, 100);
            }
            // A foe that begins with an attack has no spell without one before it
            if !has_attacked && deeds() != [true] {
                return None;
            }
            while has_attacked && !deeds().ends_with(&[false, true]) {
                wait(&sim, 100);
            }
            let before = deeds().len();
            use_skill(&sim, 1, 0);
            wait(&sim, 8_000);
            deeds().get(before).copied()
        };
        let all: Vec<bool> = (0..60).filter_map(goes_on).collect();
        all.iter().filter(|it| **it).count() as f32 / all.len() as f32
    };
    let (after_attack, at_first) = (part_that_goes_on(true), part_that_goes_on(false));
    assert!(after_attack < 0.3, "{after_attack}");
    assert!(at_first > 0.6, "{at_first}");
}

/// A foe whose spell was interrupted, how long after the beginning of that it began the next one, and how long after the interruption it
/// attacked, if it did so first. Either it attacked before the spell, or that was its first deed.
fn after_an_interrupt(has_attacked: bool) -> Vec<(Duration, Option<Duration>)> {
    let spell = at_foe(1, Does::Damage(1, None)).activation(ms(3_000));
    let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
    let foe = foe.fighter(unarmed().energy(1_000));
    let foe = foe.skill(spell.energy(0).recharge(ms(0)));
    let stop = at_foe(2, Does::Interrupt { only_spells: true });
    let times = |seed: u64| {
        let scenario = Scenario::new(field([foe.clone()])).player(player([stop.clone()]));
        let sim = scenario.seed(seed).start();
        let deeds = || -> Vec<(Duration, bool)> {
            let log = sim.log();
            let deeds = log.iter().filter_map(|it| match it.what {
                Happened::SkillBegun { skill, .. } if skill.0 == 1 => Some((it.at, true)),
                Happened::Attacks { by, .. } if by != AgentId(1) => Some((it.at, false)),
                _ => None,
            });
            deeds.collect()
        };
        let is_there = |deeds: &[(Duration, bool)]| match has_attacked {
            true => deeds.windows(2).any(|two| !two[0].1 && two[1].1),
            false => !deeds.is_empty(),
        };
        while !is_there(&deeds()) {
            wait(&sim, 100);
        }
        let before = deeds();
        let (begun, is_spell) = *before.last().unwrap();
        if !is_spell || !has_attacked && before.len() > 1 {
            return None;
        }
        wait(&sim, 200 + 37 * seed % 800);
        use_skill(&sim, 1, 0);
        wait(&sim, 20_000);
        let stopped = sim.log().into_iter().find_map(|it| match it.what {
            Happened::Interrupted { .. } => Some(it.at),
            _ => None,
        })?;
        let after = deeds().split_off(before.len());
        let next = after.iter().find(|it| it.1)?.0 - begun;
        let attacked = (!after[0].1).then(|| after[0].0 - stopped);
        Some((next, attacked))
    };
    (0..80).filter_map(times).collect()
}

/// In recordings 57% of 1,250 such next skills began 2.0 to 2.4 s after the beginning of the one that was interrupted, and 6% before that.
/// Of 1,178 attacks 92% began within 0.4 s of the interruption.
#[test]
fn a_foe_that_attacks_does_so_again_at_once_after_an_interrupt_and_keeps_its_two_seconds() {
    let all = after_an_interrupt(true);
    assert!(all.len() > 40, "{}", all.len());
    let early = all.iter().filter(|it| it.0 < ms(1_990)).count();
    assert!(early * 7 < all.len(), "{early} of {}", all.len());
    let on_time = |it: &Duration| it.as_millis() % 2_000 < 600;
    let on_time = all.iter().filter(|it| on_time(&it.0)).count();
    assert!(on_time * 4 > all.len() * 3, "{on_time} of {}", all.len());
    let mut attacks: Vec<_> = all.iter().filter_map(|it| it.1).collect();
    attacks.sort_unstable();
    assert!(attacks.len() * 5 > all.len() * 4, "{}", attacks.len());
    let middle = attacks[attacks.len() / 2];
    assert!(middle <= ms(300), "{middle:?}");
}

/// In recordings 21% of 830 such next skills began 1.0 s after the beginning of the one that was interrupted, 27% 1.5 s and 14% 2.0 s after
/// it, and 1% at each tenth of a second between them.
#[test]
fn a_foe_that_uses_skill_after_skill_looks_at_a_half_second_after_an_interrupt() {
    let all = after_an_interrupt(false);
    assert!(all.len() > 30, "{}", all.len());
    // It thinks each 0.1 s
    let on_time = |it: &Duration| it.as_millis() % 500 <= 100;
    let on_time = all.iter().filter(|it| on_time(&it.0)).count();
    assert!(on_time * 3 > all.len() * 2, "{on_time} of {}", all.len());
}

/// In recordings a quarter of the skills that broke off an attack of a hero came in its first 0.4 s, and a quarter after 1.1 s.
#[test]
fn heroes_choose_a_skill_at_any_time_in_an_attack() {
    let mut times = Vec::new();
    // An attack takes 1.75 s, and the skill gets ready at another moment of it each time
    for recharge in [4_000, 4_400, 4_800, 5_200, 5_600] {
        let foe = Foe::at(700.0, 0.0).health(1_000_000);
        let foe = foe.fighter(unarmed().speed(0.0));
        let spell = at_foe(1, Does::Damage(1, None)).recharge(ms(recharge));
        let hero = player([spell.energy(0)]);
        let sim = Scenario::new(field([foe.notices(5_000.0)]))
            .player(player([]).health(100_000))
            .hero(HeroId(1), hero)
            .start();
        call(&sim);
        wait(&sim, 400_000);
        let log = sim.log();
        let hero = log.iter().find_map(|it| match it.what {
            Happened::SkillBegun { by, .. } => Some(by),
            _ => None,
        });
        let mut attacked_at = None;
        for entry in log {
            match entry.what {
                Happened::Attacks { by, .. } if Some(by) == hero => attacked_at = Some(entry.at),
                Happened::SkillBegun { .. } => {
                    times.extend(attacked_at.take().map(|at| entry.at - at));
                }
                _ => {}
            }
        }
    }
    let part = |range: std::ops::Range<u64>| {
        let those = times
            .iter()
            .filter(|it| (ms(range.start)..ms(range.end)).contains(it));
        those.count() as f32 / times.len() as f32
    };
    assert!(times.len() > 30, "{times:?}");
    assert!((0.1..0.4).contains(&part(0..400)), "{times:?}");
    assert!(part(900..2_000) > 0.25, "{times:?}");
}

/// In recordings of sixteen maps 984 of 1,008 attacks after a spell on somebody else were on the same target as before. That is all but 2%.
#[test]
fn a_foe_goes_on_with_its_target_after_a_skill() {
    let spell = at_foe(1, Does::Damage(1, None)).recharge(ms(4_000));
    let foe = Foe::at(700.0, 0.0).health(1_000).reach(1_000.0);
    let foe = foe.fighter(unarmed().energy(1_000)).skill(spell);
    let (mut skills, mut after_skills, mut after_attacks) = (0, 0, 0);
    for seed in 0..80 {
        let one = || player([]).health(100_000);
        let scenario = Scenario::new(field([foe.clone()])).player(one());
        let scenario = scenario.hero(HeroId(1), one()).hero(HeroId(2), one());
        let sim = scenario.seed(seed).start();
        wait(&sim, 60_000);
        let log = sim.log();
        let user = log.iter().find_map(|it| match it.what {
            Happened::SkillBegun { by, .. } => Some(by),
            _ => None,
        });
        let (mut last, mut used_on) = (None, None);
        for entry in log {
            match entry.what {
                Happened::SkillBegun { target, .. } => used_on = Some(target),
                Happened::Attacks { by, target } if Some(by) == user => {
                    skills += usize::from(used_on.is_some());
                    if last.is_some() && last != target {
                        match used_on {
                            Some(_) => after_skills += 1,
                            None => after_attacks += 1,
                        }
                    }
                    (last, used_on) = (target, None);
                }
                _ => {}
            }
        }
    }
    assert!(after_skills * 20 < skills, "{after_skills} of {skills}");
    assert!(after_attacks > 10, "{after_attacks}");
}

/// https://wiki.guildwars.com/wiki/Divine_Favor: it heals with each monk spell on an ally. A hex is removed also from somebody unhurt.
#[test]
fn a_spell_that_heals_with_divine_favor_is_not_used_to_heal() {
    let used = |wound: u32, seed: u64| {
        let heal = Deed::new(Does::Heal(30), To::Target);
        let block = Stay::new(ms(10_000)).gives(Gives::Block(50));
        let guardian = SimSkill::new(1, Effect::Nothing)
            .activation(ms(250))
            .recharge(ms(1_000))
            .does(
                SkillKind::Enchantment,
                Aim::Ally,
                [Deed::new(Does::Leaves(block), To::Target), heal],
            )
            .heals_aside();
        let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
        let foe = foe.fighter(unarmed().energy(500)).skill(guardian);
        let wounds = player([at_foe(2, Does::Damage(wound, None))]);
        let scenario = Scenario::new(field([foe])).player(wounds);
        let sim = scenario.seed(seed).start();
        wait(&sim, 3_000);
        use_skill(&sim, 1, 0);
        wait(&sim, 8_000);
        let log = sim.log().into_iter();
        log.filter(|it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == 1))
            .count()
    };
    // Not again, as it is there for 10 s then, also if the foe has lost much health
    for wound in [50, 700] {
        let times: Vec<_> = (0..40).map(|seed| used(wound, seed)).collect();
        assert!(times.iter().all(|times| *times <= 1), "{times:?}");
        assert!(times.iter().sum::<usize>() >= 15, "{times:?}");
    }
}

/// In recordings none of 106 Shields of Regeneration of foes was for somebody unhurt.
#[test]
fn foes_only_give_health_regeneration_to_somebody_who_is_hurt() {
    let used = |hit: u32, seed: u64| {
        let stay = Stay::new(ms(10_000)).gives(Gives::HealthPips(10.0));
        let shield = SimSkill::new(1, Effect::Nothing).activation(ms(250)).does(
            SkillKind::Enchantment,
            Aim::Ally,
            [Deed::new(Does::Leaves(stay), To::Target)],
        );
        let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
        let foe = foe.fighter(unarmed().energy(50)).skill(shield);
        let scenario = Scenario::new(field([foe]));
        let hits = at_foe(2, Does::Damage(hit, None));
        let sim = scenario.player(player([hits])).seed(seed).start();
        wait(&sim, 3_000);
        use_skill(&sim, 1, 0);
        wait(&sim, 3_000);
        let mut log = sim.log().into_iter();
        log.any(|it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == 1))
    };
    let times = |hit| (0..20).filter(|&seed| used(hit, seed)).count();
    assert_eq!(times(50), 0);
    assert!(times(500) > 10, "{}", times(500));
}

/// In recordings they stood within 200 to 300 of the player for three quarters of the time.
#[test]
fn heroes_who_shoot_stay_near_the_player() {
    let far = Foe::at(1_400.0, 0.0).health(100_000);
    let far = far.fighter(unarmed().speed(0.0)).reach(2_000.0);
    let hero = player([]).reach(1_000.0);
    let sim = Scenario::new(field([far.notices(5_000.0)]))
        .player(player([]))
        .hero(HeroId(1), hero)
        .start();
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    for _ in 0..100 {
        wait(&sim, 200);
        let agents = session.agents().unwrap();
        let team = agents.iter().filter(|it| it.allegiance == Allegiance::Team);
        let furthest = team.map(|it| it.position.x).fold(f32::MIN, f32::max);
        assert!(furthest < 300.0, "{furthest}");
    }
}

/// A foe that makes a spirit. The foe falls when that is there.
fn maker(at: (f32, f32), faster: u32) -> Foe {
    let spirit = Spirit::new(10, LONG).attacks(Does::Damage(1, None));
    let ritual = for_self(1, Does::Summon(spirit)).recharge(LONG);
    let fighter = unarmed().energy(50).attacks_faster(faster);
    Foe::at(at.0, at.1)
        .reach(1_000.0)
        .fighter(fighter)
        .skill(ritual)
}

fn hurt(sim: &Sim, which: Who) -> usize {
    let is_one = |it: &&Entry| matches!(it.what, Happened::Hurt { who, .. } if who == which);
    sim.log().iter().filter(is_one).count()
}

/// https://wiki.guildwars.com/wiki/Spirit: one can attack them like any foe.
#[test]
fn heroes_and_spirits_attack_the_spirit_that_a_foe_leaves() {
    let hits = |scenario: Scenario, uses_skill: bool| {
        let sim = scenario.start();
        wait(&sim, 5_000);
        if uses_skill {
            use_skill(&sim, 1, 0);
        }
        kill(&sim, 0);
        wait(&sim, 20_000);
        hurt(&sim, Who::SpiritOfFoe)
    };
    let field = || Scenario::new(field([maker((900.0, 0.0), 0)]));
    let strong = unarmed().weapon((10, 10), DamageKind::Physical, ms(1_750));
    let hero = player([]).fighter(strong);
    let with_hero = field().player(player([])).hero(HeroId(1), hero);
    assert!(hits(with_hero, false) > 0);
    let own = Spirit::new(10, LONG).attacks(Does::Damage(10, None));
    let with_spirit = field().player(player([for_self(1, Does::Summon(own))]));
    assert!(hits(with_spirit, true) > 0);
}

fn attacks_of_spirits(sim: &Sim) -> Vec<Duration> {
    let log = sim.log();
    let ids = sim.world(|world| {
        let all = world.fighting().into_iter();
        let spirits = all.filter(|(who, ..)| matches!(who, Who::Spirit | Who::SpiritOfFoe));
        spirits.map(|(_, _, agent, _)| agent.id).collect::<Vec<_>>()
    });
    let begins = log
        .iter()
        .filter(|it| matches!(it.what, Happened::Attacks { by, .. } if ids.contains(&by)));
    begins.map(|it| it.at).collect()
}

/// https://wiki.guildwars.com/wiki/Spirit: 2 s for each attack, and https://wiki.guildwars.com/wiki/Attack_speed: foes attack faster in
/// hard mode. Recordings show 1.4 s for the spirits of such foes, but 2 s for those of a party that attacks faster itself.
#[test]
fn spirits_of_foes_attack_as_much_faster_as_the_foe_and_those_of_the_party_do_not() {
    let between_attacks = |sim: Sim| {
        wait(&sim, 15_000);
        let at = attacks_of_spirits(&sim);
        (at[at.len() - 1] - at[at.len() - 2]).as_millis()
    };
    let of_foe = |faster| between_attacks(start([maker((900.0, 0.0), faster)], []));
    assert!((1_990..=2_020).contains(&of_foe(0)));
    assert!((1_320..=1_360).contains(&of_foe(50)));

    let own = Spirit::new(10, LONG).attacks(Does::Damage(1, None));
    let quick = player([for_self(1, Does::Summon(own))]).fighter(unarmed().attacks_faster(50));
    let target = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
    let sim = Scenario::new(field([target.fighter(unarmed())]))
        .player(quick)
        .start();
    use_skill(&sim, 1, 0);
    assert!((1_990..=2_020).contains(&between_attacks(sim)));
}

/// https://wiki.guildwars.com/wiki/Interrupt: any skill with an activation time, and the attacks of spirits are skills that take 2 s:
/// https://wiki.guildwars.com/wiki/Pain_(attack). Recorded spirits began the next one 1.1 s after an interruption, also when the
/// shot had left after 0.82 s already.
#[test]
fn the_attack_of_a_spirit_can_be_interrupted_also_after_its_shot() {
    // The foe makes the spirit, and the player interrupts it so long after its attack began
    let try_out = |after: u64, only_spells: bool| {
        let stops = at_foe(1, Does::Interrupt { only_spells }).activation(ms(0));
        let sim = start([maker((900.0, 0.0), 0)], [stops]);
        while attacks_of_spirits(&sim).is_empty() {
            wait(&sim, 50);
        }
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let spirit = sim.world(|world| {
            let mut all = world.fighting().into_iter();
            all.find(|(who, ..)| *who == Who::SpiritOfFoe).unwrap().2.id
        });
        let begun = attacks_of_spirits(&sim)[0];
        wait(&sim, after);
        let slot = SkillSlot::new(1).unwrap();
        let target = Some(spirit);
        session.send(Command::UseSkill { slot, target }).unwrap();
        wait(&sim, 3_000);
        let next = attacks_of_spirits(&sim)[1];
        let mut log = sim.log().into_iter();
        let stopped = log.find(|it| matches!(it.what, Happened::Interrupted { .. }));
        (stopped.map(|it| next - it.at), next - begun)
    };
    for after in [200, 1_300] {
        let (since, _) = try_out(after, false);
        let since = since.unwrap().as_millis();
        assert!((1_090..=1_120).contains(&since), "{after}: {since}");
    }
    let (stopped, next) = try_out(200, true);
    assert_eq!(stopped, None);
    assert!((1_990..=2_020).contains(&next.as_millis()), "{next:?}");
}

/// https://wiki.guildwars.com/wiki/Interrupt: "all attacks". In recordings that was so for all of their time, also after they had landed.
/// The next one began about 0.15 s more than half of the time of an attack after the interruption.
#[test]
fn an_attack_can_be_interrupted_until_its_time_is_over() {
    // How long after the interruption the foe attacks again, which attacks every 1.75 s and hits after 0.775 s
    let try_out = |after: u64, only_spells: bool| {
        let stops = at_foe(1, Does::Interrupt { only_spells }).activation(ms(0));
        let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
        let sim = start([foe.fighter(unarmed())], [stops]);
        let attacks = || -> Vec<Duration> {
            let log = sim.log().into_iter();
            let of_foe =
                |it: &Entry| matches!(it.what, Happened::Attacks { by, .. } if by != AgentId(1));
            log.filter(of_foe).map(|it| it.at).collect()
        };
        while attacks().is_empty() {
            wait(&sim, 50);
        }
        wait(&sim, after);
        use_skill(&sim, 1, 0);
        wait(&sim, 4_000);
        let mut log = sim.log().into_iter();
        let stopped = log.find(|it| matches!(it.what, Happened::Interrupted { .. }))?;
        let next = attacks().into_iter().find(|at| *at > stopped.at)?;
        Some((next - stopped.at).as_millis())
    };
    for after in [200, 1_300] {
        let next = try_out(after, false);
        let next = next.unwrap_or_else(|| panic!("not interrupted after {after} ms"));
        assert!((970..=1_230).contains(&next), "{after}: {next}");
        assert_eq!(try_out(after, true), None);
    }
}

/// The same page: skills that are attacks count as attacks. 21 of 25 recorded ones that had landed were still interrupted by Panic.
#[test]
fn an_attack_skill_can_be_interrupted_after_it_has_landed() {
    let stops = at_foe(1, Does::Interrupt { only_spells: false }).activation(ms(0));
    let blow = skill(2, SkillKind::Attack, Aim::Foe, Does::Damage(1, None));
    let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
    let foe = foe
        .fighter(unarmed())
        .skill(blow.activation(ms(0)).recharge(LONG));
    let sim = start([foe], [stops]);
    while times_used(&sim, 2) == 0 {
        wait(&sim, 50);
    }
    wait(&sim, 200);
    use_skill(&sim, 1, 0);
    wait(&sim, 100);
    let stopped = |it: &Entry| matches!(it.what, Happened::Interrupted { .. });
    assert!(sim.log().iter().any(stopped));
}

/// Cry of Frustration, for one: https://wiki.guildwars.com/wiki/Cry_of_Frustration. 6 of 24 recorded uses were on a spirit.
#[test]
fn foes_interrupt_the_attacks_of_spirits() {
    let uses = |only_spells: bool| -> usize {
        let used = |seed: u64| {
            let stops = at_foe(3, Does::Interrupt { only_spells }).recharge(ms(1_000));
            let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_000.0);
            // It makes up its mind after each attack
            let quick = unarmed().weapon((0, 0), DamageKind::Physical, ms(300));
            let foe = foe.fighter(quick.energy(500)).skill(stops);
            let own = Spirit::new(20, LONG).attacks(Does::Damage(1, None));
            let ritual = for_self(1, Does::Summon(own)).recharge(LONG);
            let sim = Scenario::new(field([foe])).player(player([ritual]));
            let sim = sim.seed(seed).start();
            use_skill(&sim, 1, 0);
            wait(&sim, 30_000);
            times_used(&sim, 3)
        };
        (0..10).map(used).sum()
    };
    assert!(uses(false) >= 5);
    assert_eq!(uses(true), 0);
}

/// https://wiki.guildwars.com/wiki/Spirit: also when an ally makes the second one.
#[test]
fn a_spirit_takes_the_place_of_the_same_one_of_an_ally_near_it() {
    let two = [maker((900.0, 0.0), 0), maker((900.0, 300.0), 0)];
    let sim = start(two, []);
    wait(&sim, 12_000);
    let left = sim.world(|world| {
        let all = world.fighting().into_iter();
        all.filter(|(who, ..)| *who == Who::SpiritOfFoe).count()
    });
    assert_eq!(left, 1);
}

/// How far the hero is from the player and from the foe, 5 times a second.
fn distances_of_hero(sim: &Sim, times: usize) -> Vec<(f32, f32)> {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    let mut distances = Vec::new();
    for _ in 0..times {
        wait(sim, 200);
        let agents = session.agents().unwrap();
        let player = sim.world(|world| world.player().unwrap().id);
        let is_hero = |it: &&Agent| it.allegiance == Allegiance::Team && it.id != player;
        let hero = agents.iter().find(is_hero).unwrap().position;
        let (player, foe) =
            sim.world(|world| (world.player().unwrap().position, world.foes()[0].position));
        distances.push((hero.distance_to(player), hero.distance_to(foe)));
    }
    distances
}

/// In recordings those who shoot or cast went 280 to 300 away from a foe that came close.
#[test]
fn heroes_who_shoot_step_back_from_a_close_foe_and_others_do_not() {
    let furthest = |reach: f32| {
        let foe = Foe::at(180.0, 0.0).health(100_000).notices(5_000.0);
        let sim = Scenario::new(field([foe.fighter(unarmed().speed(0.0))]))
            .player(player([]))
            .hero(HeroId(1), player([]).reach(reach))
            .start();
        let distances = distances_of_hero(&sim, 100).into_iter().skip(10);
        distances.map(|it| it.1).fold(0.0, f32::max)
    };
    assert!(furthest(1_000.0) > 300.0, "{}", furthest(1_000.0));
    assert!(furthest(100.0) < 200.0, "{}", furthest(100.0));
}

/// How far a hero that always has a skill to use is from the player, 5 times a second, after the player has gone away from it. The
/// foe is as far as this from the hero.
fn after_player_left(foe: f32, player_at: f32, seed: u64) -> Vec<f32> {
    let foe = Foe::at(foe, 0.0).health(100_000).notices(5_000.0);
    let foe = foe.fighter(unarmed().speed(0.0));
    let spell = at_foe(1, Does::Damage(1, None))
        .range(2_000.0)
        .recharge(ms(0));
    let sim = Scenario::new(field([foe]))
        .player(player([]))
        .hero(HeroId(1), player([spell]))
        .seed(seed)
        .start();
    wait(&sim, 3_000);
    sim.world(|world| world.put_player(Position::new(player_at, 0.0)));
    let distances = distances_of_hero(&sim, 25);
    distances.into_iter().map(|it| it.0).collect()
}

/// In recordings of sixteen maps 2 to 4% of those with a foe in reach went nearer to the player within a second, and 40% of others.
#[test]
fn heroes_go_back_to_the_player_seldom_with_a_foe_in_reach_and_soon_without() {
    let come_back = |foe: f32| {
        let seeds = 0..100;
        let nearer = |seed: &u64| {
            let distances = after_player_left(foe, -450.0, *seed);
            assert!(distances[0] > 400.0, "{distances:?}");
            distances.last().unwrap() + 100.0 < distances[0]
        };
        seeds.filter(nearer).count()
    };
    let with_foe = come_back(900.0);
    assert!((1..14).contains(&with_foe), "{with_foe}");
    let without = come_back(1_500.0);
    assert!(without > 80, "{without}");
}

/// In recordings of sixteen maps a foe that touched them made 18 to 20% go within a second, as many as one 200 away.
#[test]
fn heroes_who_shoot_step_back_as_soon_from_a_foe_that_touches_them() {
    let steps_back = |seed: &u64| {
        let foe = Foe::at(80.0, 0.0).health(100_000).notices(5_000.0);
        let sim = Scenario::new(field([foe.fighter(unarmed().speed(0.0))]))
            .player(player([]))
            .hero(HeroId(1), player([]).reach(1_000.0))
            .seed(*seed)
            .start();
        let distances = distances_of_hero(&sim, 25);
        distances.iter().any(|it| it.1 > 250.0)
    };
    let times = (0..40).filter(steps_back).count();
    assert!(times > 28, "{times}");
}

/// Of 750 steps in recordings of eleven maps 23% went straight away from the foe, a fifth at a right angle, and few towards it.
#[test]
fn heroes_step_away_from_a_close_foe_to_all_sides_but_not_towards_it() {
    let angle = |seed: u64| {
        let from = Position::new(180.0, 0.0);
        let foe = Foe::at(from.x, from.y).health(100_000).notices(5_000.0);
        let sim = Scenario::new(field([foe.fighter(unarmed().speed(0.0))]))
            .player(player([]))
            .hero(HeroId(1), player([]).reach(1_000.0))
            .seed(seed)
            .start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let place = || {
            let player = sim.world(|world| world.player().unwrap().id);
            let agents = session.agents().unwrap();
            let is_hero = |it: &&Agent| it.allegiance == Allegiance::Team && it.id != player;
            agents.iter().find(is_hero).unwrap().position
        };
        let start = place();
        for _ in 0..100 {
            wait(&sim, 100);
            let now = place();
            if now.distance_to(start) > 50.0 {
                let away = (start.y - from.y).atan2(start.x - from.x);
                let way = (now.y - start.y).atan2(now.x - start.x);
                let between = (way - away).to_degrees().rem_euclid(360.0);
                return Some(between.min(360.0 - between));
            }
        }
        None
    };
    let angles: Vec<_> = (0..60).filter_map(angle).collect();
    let part = |from: f32, to: f32| {
        let within = angles.iter().filter(|it| (from..to).contains(*it)).count();
        within as f32 / angles.len() as f32
    };
    assert!(angles.len() > 50);
    assert!((0.1..0.45).contains(&part(0.0, 5.0)), "{angles:?}");
    assert!((0.1..0.45).contains(&part(85.0, 95.0)), "{angles:?}");
    assert!(part(100.0, 181.0) < 0.05, "{angles:?}");
}

/// In recordings they hardly used skills when they were further than 1,300 from the player, but came back.
#[test]
fn heroes_far_from_the_player_come_back_even_if_they_have_a_skill_to_use() {
    let distances = after_player_left(500.0, -1_500.0, 1);
    assert!(distances[0] > 1_300.0, "{distances:?}");
    assert!(*distances.last().unwrap() < 1_300.0, "{distances:?}");
}

/// The place of the second one is 141 from the player.
#[test]
fn heroes_fight_on_after_they_have_come_back_to_the_player() {
    let foe = Foe::at(700.0, 0.0).health(1_000_000).notices(5_000.0);
    let foe = foe.fighter(unarmed().speed(0.0));
    let shout = || skill(1, SkillKind::Shout, Aim::Foe, Does::Damage(1, None)).energy(0);
    let mut scenario = Scenario::new(field([foe])).player(player([]));
    for number in 1..=3 {
        scenario = scenario.hero(HeroId(number), player([shout().range(1_200.0)]));
    }
    let sim = scenario.start();
    call(&sim);
    for number in 0..20 {
        let x = if number % 2 == 0 { -250.0 } else { 0.0 };
        sim.world(|world| world.put_player(Position::new(x, 0.0)));
        wait(&sim, 10_000);
    }
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    for hero in session.party().unwrap().heroes {
        let id = hero.agent.unwrap();
        let log = sim.log().into_iter();
        let acts = log.filter_map(|it| match it.what {
            Happened::SkillUsed { by, .. } | Happened::Attacks { by, .. } if by == id => {
                Some(it.at)
            }
            _ => None,
        });
        let acts: Vec<_> = acts.collect();
        let longest = acts.windows(2).map(|two| two[1] - two[0]).max().unwrap();
        assert!(longest < ms(8_000), "{longest:?}");
        assert!(*acts.last().unwrap() > ms(190_000));
    }
}

/// Ward Against Foes: 25 of 30 recorded ones were laid with somebody of the party within 300.
#[test]
fn foes_lay_a_ward_against_others_only_with_one_inside() {
    let used = |away: f32| {
        let zone = Zone {
            range: 322.0,
            lasts: LONG,
            is_for: ZoneFor::Foes,
            stay: Stay::new(LONG).gives(Gives::SlowerMove(50)),
        };
        let ward = SimSkill::new(1, Effect::Nothing).activation(ms(250)).does(
            SkillKind::Ward,
            Aim::Own,
            [Deed::new(Does::Place(zone), To::Own)],
        );
        let foe = Foe::at(away, 0.0).health(1_000).reach(1_000.0);
        let foe = foe.fighter(unarmed().energy(50)).skill(ward);
        let sim = start([foe], []);
        wait(&sim, 15_000);
        times_used(&sim, 1)
    };
    assert_eq!(used(900.0), 0);
    assert!(used(200.0) > 0);
}

/// Well of Weariness, which costs a foe 66% of its health without a corpse.
fn well() -> SimSkill {
    let zone = Zone {
        range: 312.0,
        lasts: LONG,
        is_for: ZoneFor::Foes,
        stay: Stay::new(LONG).gives(Gives::EnergyPips(-1.0)),
    };
    let well = SimSkill::new(1, Effect::Nothing).activation(ms(250)).does(
        SkillKind::Well,
        Aim::Own,
        [Deed::new(Does::Place(zone), To::Target)],
    );
    let well = well.recharge(ms(4_000)).energy(0);
    well.needs_corpse().without_corpse(66)
}

/// How often foes this far away laid a well in 15 s, after they have lost so many of their 1,000 health.
fn wells_laid(away: impl IntoIterator<Item = f32>, lost: u32) -> usize {
    let around = To::FoesNear {
        range: 1_500.0,
        most: None,
    };
    let hits = SimSkill::new(2, Effect::Nothing).does(
        SkillKind::Other,
        Aim::Own,
        [Deed::new(Does::Damage(lost, None), around)],
    );
    let foe = |away| {
        let foe = Foe::at(away, 0.0).health(1_000).reach(1_000.0);
        foe.fighter(unarmed()).skill(well())
    };
    let sim = start(away.into_iter().map(foe), [hits.activation(ms(0))]);
    use_skill(&sim, 1, 0);
    wait(&sim, 15_000);
    times_used(&sim, 1)
}

/// 60 recorded Wells of Weariness without a corpse all had somebody of the party within 353 of the foe.
#[test]
fn foes_lay_a_well_only_where_somebody_is_in_it() {
    assert_eq!(wells_laid([700.0], 0), 0);
    // With the 34% of its health that are left it does not pay for a second one
    assert_eq!(wells_laid([200.0], 0), 1);
}

/// None of 36 recorded choices of foes with less than three quarters of their health was one.
#[test]
fn foes_do_not_pay_for_a_well_while_they_are_hurt() {
    assert_eq!(wells_laid([200.0], 300), 0);
}

/// 11 Mantid Drones who came to the player together laid 3 to 6 in recordings, where each one alone nearly always does it.
#[test]
fn foes_lay_fewer_wells_where_others_have_laid_some() {
    // One arrives after the other
    let laid = wells_laid((0..11).map(|it| 100.0 + 90.0 * it as f32), 0);
    assert!((2..=8).contains(&laid), "{laid}");
}

/// With a corpse it costs nothing, and recorded drones laid the next one every 4 s, long before the last one was gone.
#[test]
fn foes_lay_one_well_after_the_other_as_long_as_there_are_corpses() {
    let dies = |x: f32| Foe::at(x, 100.0).health(1).fighter(unarmed()).notices(0.0);
    // It comes when they are dead already
    let lays = Foe::at(500.0, 0.0).health(100_000).reach(1_000.0);
    let lays = lays.fighter(unarmed()).skill(well());
    let around = To::FoesNear {
        range: 1_500.0,
        most: None,
    };
    let kills = SimSkill::new(2, Effect::Nothing).does(
        SkillKind::Other,
        Aim::Own,
        [Deed::new(Does::Damage(10, None), around)],
    );
    let corpses = (0..8).map(|it| dies(20.0 * it as f32));
    let kills = kills.activation(ms(0));
    let sim = start(corpses.chain([lays]), [kills]);
    use_skill(&sim, 1, 0);
    // In this time it can use up seven of the eight corpses
    wait(&sim, 30_000);
    assert!(times_used(&sim, 1) >= 2, "{}", times_used(&sim, 1));
    let health = sim.world(|world| world.foes().last().unwrap().health);
    assert!(health > 0.9, "{health}");
}

/// In two recordings the player used Signet of Spirits all the time, and a hero that had it too almost never did.
#[test]
fn a_hero_does_not_make_the_spirit_that_the_player_has_there() {
    let made = |by_player: bool| {
        let ritual = || for_self(1, Does::Summon(Spirit::new(10, LONG)));
        let at_once = ritual().activation(ms(0));
        let hero = player([ritual().recharge(ms(2_000))]);
        let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_000.0);
        let sim = Scenario::new(field([foe.fighter(unarmed()).notices(0.0)]))
            .player(player([at_once, at_foe(2, Does::Damage(1, None))]))
            .hero(HeroId(1), hero)
            .start();
        if by_player {
            use_skill(&sim, 1, 0);
            wait(&sim, 1_000);
        }
        use_skill(&sim, 2, 0);
        wait(&sim, 10_000);
        times_used(&sim, 1) - usize::from(by_player)
    };
    assert_eq!(made(true), 0);
    assert_eq!(made(false), 1);
}

/// Of 248 recorded foes with hammers, axes and the like that came from afar, most had one or more of the party nearer to them than
/// the one whom they attacked first.
#[test]
fn those_who_come_run_past_others_to_their_first_target() {
    let nearer_ones = |seed: u64| {
        let foe = Foe::at(1_200.0, 0.0).health(100_000).reach(144.0);
        let scenario = Scenario::new(field([foe.fighter(unarmed()).notices(1_250.0)]));
        let scenario = (1..=7).fold(scenario.player(player([])), |scenario, id| {
            scenario.hero(HeroId(id), player([]))
        });
        let sim = scenario.seed(seed).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let foe = sim.world(|world| world.foes()[0].id);
        // Two and two behind the player
        for (index, place) in (1..=7).zip(0u8..) {
            let hero = HeroIndex::new(index).unwrap();
            let (row, side) = (f32::from(place / 2), f32::from(place % 2) - 0.5);
            let at = Some(Position::new(-70.0 * row, 140.0 * side));
            session.send(Command::FlagHero { hero, at }).unwrap();
        }
        for _ in 0..150 {
            wait(&sim, 100);
            let first = sim.log().into_iter().find_map(|it| match it.what {
                Happened::Attacks { by, target } if by == foe => target,
                _ => None,
            });
            let Some(first) = first else {
                continue;
            };
            let all = session.agents().unwrap();
            let place = |id| all.iter().find(|it| it.id == id).unwrap().position;
            let away = place(first).distance_to(place(foe));
            let team = all.iter().filter(|it| it.allegiance == Allegiance::Team);
            return team
                .filter(|it| it.position.distance_to(place(foe)) < away)
                .count();
        }
        panic!("it never attacked");
    };
    let nearer: usize = (0..600).map(nearer_ones).sum();
    // The party stands close together here, so it is not often. If they went for the nearest, it would be never
    assert!(nearer >= 40, "{nearer}");
}

/// It takes 0.5 s, but strikes much sooner. Recorded Distracting Blows stopped spells of 0.6 s.
#[test]
fn foes_interrupt_short_spells_with_an_attack() {
    let blow = skill(
        1,
        SkillKind::Attack,
        Aim::Foe,
        Does::Interrupt { only_spells: false },
    );
    let blow = blow.range(144.0).activation(ms(500)).recharge(ms(1_000));
    let foe = Foe::at(100.0, 0.0).health(100_000);
    let foe = foe.fighter(unarmed().energy(500)).skill(blow);
    let short = at_foe(2, Does::Damage(1, None)).activation(ms(500));
    let sim = start([foe], [short.recharge(ms(0))]);
    for _ in 0..60 {
        use_skill(&sim, 1, 0);
        wait(&sim, 3_000);
    }
    let count = times_used(&sim, 1);
    assert!(count >= 5, "{count}");
}

/// https://wiki.guildwars.com/wiki/Power_Return: the target gets the energy, so it is no reason to interrupt just anybody.
#[test]
fn foes_only_interrupt_somebody_else_than_their_target_for_energy_of_their_own() {
    let uses = |gets_it: To| -> usize {
        let used = |seed: u64| {
            let interrupts = SimSkill::new(1, Effect::Nothing)
                .range(1_000.0)
                .activation(ms(250))
                .recharge(ms(1_000))
                .does(
                    SkillKind::Spell,
                    Aim::Foe,
                    [
                        Deed::new(Does::Interrupt { only_spells: true }, To::Target),
                        Deed::new(Does::GainEnergy(10), gets_it),
                    ],
                );
            let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_000.0);
            // It makes up its mind after each attack
            let quick = unarmed().weapon((0, 0), DamageKind::Physical, ms(300));
            let foe = foe.fighter(quick.energy(500)).skill(interrupts);
            let slow = at_foe(2, Does::Damage(1, None)).activation(ms(3_000));
            let slow = slow.recharge(ms(0));
            let scenario = Scenario::new(field([foe])).player(player([slow]));
            let sim = (1..=7)
                .fold(scenario, |it, id| it.hero(HeroId(id), player([])))
                .seed(seed)
                .start();
            for _ in 0..15 {
                use_skill(&sim, 1, 0);
                wait(&sim, 4_000);
            }
            times_used(&sim, 1)
        };
        (0..15).map(used).sum()
    };
    // Eight stand there, and only the player casts
    let (own, of_target) = (uses(To::Own), uses(To::Target));
    assert!(own >= 12, "{own}");
    assert!(of_target * 2 < own, "{of_target} and {own}");
}

/// Weapon of Warding: foes use it like a spell that heals at once.
#[test]
fn foes_give_health_regeneration_to_the_one_who_is_hurt_most() {
    let stay = Stay::new(ms(10_000)).gives(Gives::HealthPips(10.0));
    let weapon = SimSkill::new(1, Effect::Nothing).activation(ms(250)).does(
        SkillKind::Weapon,
        Aim::Ally,
        [Deed::new(Does::Leaves(stay), To::Target)],
    );
    let foe = |x: f32, y: f32, health: u32| {
        let foe = Foe::at(x, y).health(health).reach(1_000.0);
        foe.fighter(unarmed().energy(50))
    };
    let foes = [
        foe(850.0, 150.0, 1_000),
        foe(850.0, -150.0, 800),
        foe(900.0, 0.0, 100_000).skill(weapon.recharge(LONG)),
    ];
    // They have 30% and 13% left
    let around = To::FoesNear {
        range: 1_500.0,
        most: None,
    };
    let hits = SimSkill::new(2, Effect::Nothing).activation(ms(0)).does(
        SkillKind::Other,
        Aim::Own,
        [Deed::new(Does::Damage(700, None), around)],
    );
    let given: Vec<_> = (0..20)
        .filter_map(|seed| {
            let scenario = Scenario::new(field(foes.clone())).player(player([hits.clone()]));
            let sim = scenario.seed(seed).start();
            use_skill(&sim, 1, 0);
            wait(&sim, 8_000);
            let most_hurt = sim.world(|world| world.foes()[1].id);
            sim.log().into_iter().find_map(|it| match it.what {
                Happened::SkillUsed { skill, target, .. } if skill.0 == 1 => {
                    Some(target == most_hurt)
                }
                _ => None,
            })
        })
        .collect();
    assert!(given.len() >= 5, "{given:?}");
    assert!(given.iter().all(|it| *it), "{given:?}");
}

/// Gaze of Contempt does nothing to somebody without an enchantment.
#[test]
fn foes_take_enchantments_from_those_who_have_one() {
    let stay = Stay::new(LONG).gives(Gives::Armor(1));
    let enchantment = skill(2, SkillKind::Enchantment, Aim::Own, Does::Leaves(stay));
    let of_player = (0..10).filter(|seed| {
        let takes = at_foe(1, Does::RemoveEnchantment).recharge(LONG);
        let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_000.0);
        let foe = foe.fighter(unarmed().energy(50)).skill(takes);
        let scenario = Scenario::new(field([foe])).player(player([enchantment.clone()]));
        let sim = (1..=7)
            .fold(scenario, |it, id| it.hero(HeroId(id), player([])))
            .seed(*seed)
            .start();
        use_skill(&sim, 1, 0);
        wait(&sim, 20_000);
        let player = sim.world(|world| world.player().unwrap().id);
        sim.log().into_iter().any(|it| {
            matches!(it.what, Happened::SkillUsed { skill, target, .. }
                if skill.0 == 1 && target == player)
        })
    });
    let of_player = of_player.count();
    assert!(of_player >= 8, "{of_player}");
}

/// Level 20 strikes with 60: 90 armor lets 59 of 100 through, 78 armor 73 and 120 armor 35. Fire does 50 to those with 100, as spells
/// did in recordings.
#[test]
fn spirits_of_a_lower_level_have_less_armor_against_physical_damage() {
    let hit = |level: u32, kind: DamageKind| {
        let around = To::FoesAround {
            range: 2_000.0,
            with_target: true,
            most: None,
        };
        let storm = SimSkill::new(2, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(4_000))
            .recharge(LONG)
            .does(
                SkillKind::Other,
                Aim::Foe,
                [Deed::new(Does::Damage(100, Some(kind)), around)],
            );
        let foe = Foe::at(900.0, 0.0).reach(1_000.0);
        let foe = foe.fighter(unarmed().energy(50)).skill(storm);
        let ritual = for_self(1, Does::Summon(Spirit::new(level, LONG)));
        let sim = Scenario::new(field([foe]))
            .player(player([ritual]))
            .seed(1)
            .start();
        use_skill(&sim, 1, 0);
        wait(&sim, 7_000);
        let mut log = sim.log().into_iter();
        let hit = log.find_map(|it| match it.what {
            Happened::Hurt { who, points, .. } if who == Who::Spirit && points > 0.0 => {
                Some(points)
            }
            _ => None,
        });
        hit.unwrap().round()
    };
    assert_eq!(hit(15, DamageKind::Physical), 59.0);
    assert_eq!(hit(13, DamageKind::Physical), 73.0);
    assert_eq!(hit(13, DamageKind::Fire), 50.0);
    assert_eq!(hit(20, DamageKind::Physical), 35.0);
    assert_eq!(hit(20, DamageKind::Fire), 35.0);
}

/// A foe that fights, but takes nothing.
fn fighting(x: f32) -> Foe {
    let foe = Foe::at(x, 0.0).health(100_000).notices(5_000.0);
    foe.reach(1_300.0).fighter(unarmed().speed(0.0))
}

/// https://wiki.guildwars.com/wiki/Vampirism: it does not count as healing, and the health of the foe does not matter for it.
#[test]
fn whoever_made_a_spirit_gains_health_and_is_not_healed() {
    let spirit = Spirit::new(10, LONG)
        .attacks(Does::StealHealth(15))
        .heals_master(20);
    let less = Stay::new(LONG).gives(Gives::MoreHealing(-50));
    let hurts = Deed::new(Does::LoseHealth(400), To::Own);
    let less = Deed::new(Does::Leaves(less), To::Own);
    let weak = SimSkill::new(2, Effect::Nothing).does(SkillKind::Other, Aim::Own, [hurts, less]);
    let sim = start([fighting(900.0)], [for_self(1, Does::Summon(spirit)), weak]);
    let health = || sim.world(|world| world.player().unwrap().health * 500.0);
    wait(&sim, 500);
    use_skill(&sim, 2, 0);
    wait(&sim, 1_000);
    use_skill(&sim, 1, 0);
    let mut before = health();
    let mut gains = Vec::new();
    for _ in 0..200 {
        wait(&sim, 50);
        let now = health();
        if now - before > 5.0 {
            gains.push((now - before).round());
        }
        before = now;
    }
    assert!(!gains.is_empty());
    assert!(gains.iter().all(|&it| it == 20.0), "{gains:?}");
}

/// <https://wiki.guildwars.com/wiki/%22Fall_Back!%22>: heroes use it to be faster, but not if all have something else for that.
#[test]
fn heroes_shout_for_speed_only_while_the_party_walks_and_somebody_is_slow() {
    let uses = |walks: bool, has_other: bool, seed: u64| {
        let faster = |id: u32| {
            let stay = Stay::new(LONG).gives(Gives::FasterMove(33));
            let deed = Deed::new(Does::Leaves(stay), To::Party(2_500.0));
            SimSkill::new(id, Effect::Nothing).recharge(LONG).does(
                SkillKind::Other,
                Aim::Own,
                [deed],
            )
        };
        let foe = Foe::at(900.0, 0.0).health(100_000).notices(5_000.0);
        let foe = foe.fighter(unarmed().speed(0.0));
        let sim = Scenario::new(field([foe]))
            .player(player([faster(2)]))
            .hero(HeroId(1), player([faster(1)]))
            .seed(seed)
            .start();
        if has_other {
            use_skill(&sim, 1, 0);
            wait(&sim, 2_000);
        }
        for step in 0..12 {
            if walks {
                let y = if step % 2 == 0 { 600.0 } else { -600.0 };
                sim.send(&Command::Move(Position::new(0.0, y))).unwrap();
            }
            wait(&sim, 1_000);
        }
        times_used(&sim, 1)
    };
    let of_ten = |walks, has_other| {
        (0..10)
            .map(|seed| uses(walks, has_other, seed))
            .sum::<usize>()
    };
    assert_eq!(of_ten(false, false), 0);
    // Of 100 heroes 96 did it, nearly all of them at once
    assert!(of_ten(true, false) >= 8);
    assert_eq!(of_ten(true, true), 0);
}

/// On whom a hero uses this skill. The player attacks the first of three foes who fight, and the last one has the least health.
fn targets_of_hero(skill: SimSkill) -> [usize; 3] {
    let foe = |y| {
        let foe = Foe::at(700.0, y).health(100_000).notices(5_000.0);
        foe.reach(1_000.0).fighter(unarmed().speed(0.0))
    };
    let sim = Scenario::new(field([foe(0.0), foe(400.0), foe(-400.0)]))
        .player(player([]).health(100_000))
        .hero(HeroId(1), player([skill.recharge(ms(2_000))]))
        .start();
    let ids = sim.world(|world| {
        let ids: Vec<_> = world.foes().iter().map(|foe| foe.id).collect();
        world.set_health(ids[2], 0.4);
        ids
    });
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    session.send(Command::Attack(ids[0])).unwrap();
    wait(&sim, 120_000);
    let log = sim.log();
    let on = |id| {
        let is_it =
            |it: &&Entry| matches!(it.what, Happened::SkillUsed { target, .. } if target == id);
        log.iter().filter(is_it).count()
    };
    [on(ids[0]), on(ids[1]), on(ids[2])]
}

/// Of 767 recorded Spiritual Pains with somebody weaker there than the target of the player 66% were on the weakest and 25% on the
/// target.
#[test]
fn heroes_use_spiritual_pain_on_the_weakest() {
    let [first, other, weakest] = targets_of_hero(at_foe(1336, Does::Damage(1, None)));
    assert!(weakest > 2 * first && first > 0, "{first} and {weakest}");
    assert_eq!(other, 0);
    let [first, other, weakest] = targets_of_hero(at_foe(1, Does::Damage(1, None)));
    assert!(first > 10);
    assert_eq!((other, weakest), (0, 0));
}

/// 78% of 368 recorded Panics were on the target of the player, and 18% of 637 Mistrusts, which only one foe gets.
#[test]
fn heroes_use_a_hex_for_several_on_the_target_of_the_player() {
    let hex = |to| {
        let waits =
            Stay::new(ms(1_000)).on(When::Ends, Deed::new(Does::Damage(1, None), To::Holder));
        let deed = Deed::new(Does::Leaves(waits), to);
        let hex = SimSkill::new(1, Effect::Nothing).range(1_000.0);
        hex.activation(ms(250))
            .energy(0)
            .does(SkillKind::Hex, Aim::Foe, [deed])
    };
    let around = To::FoesAround {
        range: 100.0,
        with_target: true,
        most: None,
    };
    let [first, other, weakest] = targets_of_hero(hex(around));
    assert!(first > 10);
    assert_eq!((other, weakest), (0, 0));
    let [_, other, weakest] = targets_of_hero(hex(To::Target));
    assert!(other > 0 && weakest > 0);
}

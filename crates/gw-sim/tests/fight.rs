//! Fights by the rules of the game. All numbers are worked out by hand from the rules of the wiki.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(60);

fn field() -> Map {
    Map::explorable(MapId(1), Position::new(0.0, 0.0))
}

fn fire(points: u32) -> Does {
    Does::Damage(points, Some(DamageKind::Fire))
}

fn spell(id: u32, does: Does) -> SimSkill {
    at_foe(id, SkillKind::Spell, does)
}

fn at_foe(id: u32, kind: SkillKind, does: Does) -> SimSkill {
    let deed = Deed::new(does, To::Target);
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(500))
        .does(kind, Aim::Foe, [deed])
}

fn ritual(id: u32, spirit: Spirit) -> SimSkill {
    let deed = Deed::new(Does::Summon(spirit), To::Own);
    SimSkill::new(id, Effect::Nothing)
        .activation(ms(500))
        .does(SkillKind::Ritual, Aim::Own, [deed])
}

/// Its attacks hit, but take nothing.
fn unarmed() -> Fighter {
    Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750))
}

fn mage(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let character = Character::new()
        .health(500)
        .energy(100)
        .fighter(unarmed().armor(60));
    skills.into_iter().fold(character, Character::skill)
}

/// Level 20 and armor 60, so that damage of others at level 20 is what the skill says. It stays where it is, asleep.
fn target(fighter: Fighter) -> Foe {
    Foe::at(900.0, 0.0)
        .health(1_000)
        .notices(0.0)
        .fighter(fighter)
}

/// Heroes begin with a foe that has done nothing yet only if the player calls it, attacks it or uses a skill on it.
fn call(sim: &Sim) {
    let foe = sim.world(|world| world.foes()[0].id);
    sim.send(&Command::CallTarget(foe)).unwrap();
}

fn use_skill(sim: &Sim, slot: u8) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    let foe = sim.world(|world| world.foes()[0].id);
    session
        .send(Command::UseSkill {
            slot: SkillSlot::new(slot).unwrap(),
            target: Some(foe),
        })
        .unwrap();
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

/// Foes sometimes attack before they use a skill.
fn wait_until_begun(sim: &Sim, wanted: u32) {
    let is_it =
        |it: &Entry| matches!(it.what, Happened::SkillBegun { skill, .. } if skill.0 == wanted);
    let has_begun = (0..200).any(|_| {
        let has_begun = sim.log().iter().any(is_it);
        if !has_begun {
            wait(sim, 100);
        }
        has_begun
    });
    assert!(has_begun, "nobody began skill {wanted}");
}

/// The points of all hits on one side that took something, in their order.
fn hurt(sim: &Sim, wanted: Who) -> Vec<f32> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Hurt { who, points, .. } if who == wanted && points > 0.0 => Some(points.round()),
        _ => None,
    })
    .collect()
}

fn hit_on(fighter: Fighter, does: Does) -> Vec<f32> {
    let map = field().foe(target(fighter));
    let sim = Scenario::new(map).player(mage([spell(1, does)])).start();
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    hurt(&sim, Who::Foe)
}

#[test]
fn armor_halves_damage_every_40_points_but_only_that_of_a_kind() {
    let armored = |points| Fighter::new(20).armor(points);
    assert_eq!(hit_on(armored(60), fire(100)), [100.0]);
    assert_eq!(hit_on(armored(100), fire(100)), [50.0]);
    let weak_to_fire = armored(100).armor_against(DamageKind::Fire, 20);
    assert_eq!(hit_on(weak_to_fire, fire(100)), [200.0]);
    assert_eq!(hit_on(armored(100), Does::Damage(100, None)), [100.0]);
}

/// Turtle Shell of the Kappas takes the points of their level off each hit.
#[test]
fn a_shell_leaves_at_least_one_point_and_does_not_help_against_stolen_health() {
    let shell = || Fighter::new(20).armor(60).shell(22);
    assert_eq!(hit_on(shell(), fire(100)), [78.0]);
    assert_eq!(hit_on(shell(), Does::Damage(10, None)), [1.0]);
    assert_eq!(hit_on(shell(), Does::StealHealth(10)), [10.0]);
}

/// https://wiki.guildwars.com/wiki/Turtle_Shell and .../Spirit: attacks of spirits can be critical, which helps against a shell and
/// nothing else.
#[test]
fn a_critical_hit_of_a_spirit_goes_through_a_shell() {
    let hits_on = |fighter: Fighter| {
        let spirit = Spirit::new(10, ms(600_000)).attacks(Does::Damage(24, None));
        let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_000.0);
        let foe = foe.fighter(fighter.weapon((0, 0), DamageKind::Physical, ms(1_000)));
        let sim = Scenario::new(field().foe(foe))
            .player(mage([ritual(1, spirit)]))
            .start();
        wait(&sim, 500);
        use_skill(&sim, 1);
        wait(&sim, 400_000);
        hurt(&sim, Who::Foe)
    };
    let hits = hits_on(Fighter::new(22).shell(22));
    let critical = hits.iter().filter(|&&it| it == 24.0).count();
    assert!(hits.iter().all(|&it| it == 2.0 || it == 24.0), "{hits:?}");
    // 5% of about 200
    assert!((1..=25).contains(&critical), "{critical}");
    assert!(hits_on(Fighter::new(22)).iter().all(|&it| it == 24.0));
}

/// The health of the player, who has lost 200 of 500, before and after a skill on a foe with this much health.
fn health_after(skill: SimSkill, foe: Foe, stay: Option<Stay>) -> (f32, f32) {
    let wound = Deed::new(Does::LoseHealth(200), To::Own);
    let own = |id| SimSkill::new(id, Effect::Nothing).activation(ms(250));
    let wound = own(2).does(SkillKind::Other, Aim::Own, [wound]);
    let stay = stay.map(|it| Deed::new(Does::Leaves(it), To::Own));
    let stay = own(3).does(SkillKind::Other, Aim::Own, stay);
    let sim = Scenario::new(field().foe(foe))
        .player(mage([skill, wound, stay]))
        .start();
    let health = || sim.world(|world| world.player().unwrap().health * 500.0);
    wait(&sim, 500);
    use_skill(&sim, 2);
    wait(&sim, 1_500);
    use_skill(&sim, 3);
    wait(&sim, 1_500);
    let before = health();
    use_skill(&sim, 1);
    wait(&sim, 700);
    (before, health())
}

/// https://wiki.guildwars.com/wiki/Deep_Wound: it does not change what somebody steals, only healing.
#[test]
fn stolen_health_is_no_healing() {
    let foe = || target(Fighter::new(20));
    let gained = |does: Does, to| {
        let skill = SimSkill::new(1, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(500))
            .does(SkillKind::Spell, Aim::Foe, [Deed::new(does, to)]);
        let less = Stay::new(LONG).gives(Gives::MoreHealing(-50));
        let (before, after) = health_after(skill, foe(), Some(less));
        (after - before).round()
    };
    assert_eq!(gained(Does::Heal(50), To::Own), 25.0);
    assert_eq!(gained(Does::StealHealth(50), To::Target), 50.0);
}

/// https://wiki.guildwars.com/wiki/Life_stealing, .../Protective_Spirit, .../Shielding_Hands and .../Invulnerability
#[test]
fn only_what_says_so_protects_from_stolen_health() {
    let taken = |gives: Gives| {
        let protects = spell(2, Does::Leaves(Stay::new(LONG).gives(gives)));
        let sim = Scenario::new(field().foe(target(Fighter::new(20))))
            .player(mage([spell(1, Does::StealHealth(50)), protects]))
            .start();
        use_skill(&sim, 2);
        wait(&sim, 2_000);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(taken(Gives::LessPointsAndStolen(18)), [32.0]);
    assert_eq!(taken(Gives::LessPoints(18)), [50.0]);
    assert_eq!(taken(Gives::LessDamage(50)), [50.0]);
    assert_eq!(taken(Gives::Limit(1)), [50.0]);
    assert_eq!(taken(Gives::Immune(Immune::Damage)), [50.0]);
}

#[test]
fn a_skill_costs_energy_which_comes_back() {
    let map = field().foe(target(Fighter::new(20)));
    let costly = spell(1, fire(1)).energy(60);
    let sim = Scenario::new(map).player(mage([costly])).start();
    let energy = || sim.world(|world| world.player().unwrap().energy * 100.0);
    use_skill(&sim, 1);
    wait(&sim, 200);
    assert!((40.0..41.0).contains(&energy()), "{}", energy());
    // 4 arrows, each a third of a point per second
    wait(&sim, 9_000);
    assert!((51.5..53.0).contains(&energy()), "{}", energy());

    // 52 are not enough for another one
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert_eq!(hurt(&sim, Who::Foe).len(), 1);
}

#[test]
fn a_foe_uses_its_skill_on_the_party_only_with_enough_energy() {
    let damage_with = |energy| {
        let fighter = Fighter::new(20).energy(energy).energy_pips(0.0);
        let foe = Foe::at(900.0, 0.0)
            .fighter(fighter.weapon((1, 1), DamageKind::Physical, ms(1_000)))
            .reach(1_000.0)
            .skill(spell(1, fire(100)).energy(10));
        let sim = Scenario::new(field().foe(foe)).player(mage([])).start();
        wait(&sim, 20_000);
        let hits = hurt(&sim, Who::Party);
        (
            hits.iter().filter(|points| **points == 100.0).count(),
            hits.contains(&1.0),
        )
    };
    // Twice, and then it only attacks
    assert_eq!(damage_with(25), (2, true));
    assert_eq!(damage_with(5), (0, true));
}

/// In recordings, foes thought of a spell without a recharge in 30% of the cases after a skill and in 25% after an attack, and of the
/// others in 60%. With both in mind they used it 0.8 times for each time that they used the other one. For the first choice that is
/// (0.3 * 0.4 + 0.3 * 0.6 * 0.8 / 1.8) / (1 - 0.7 * 0.4), which is 28%, and a little less after an attack. As the first deed in a
/// fight it came a third as often, which is 26%. Two that both have a recharge come equally often.
#[test]
fn foes_keep_skills_without_a_recharge_for_when_nothing_else_is_ready() {
    let part_of_first = |recharge| {
        let first_ones = (0..400).filter(|seed| {
            let foe = Foe::at(900.0, 0.0)
                .fighter(unarmed().energy(50))
                .reach(1_000.0)
                .skill(spell(1, fire(1)).recharge(recharge))
                .skill(spell(2, fire(2)).recharge(LONG));
            let scenario = Scenario::new(field().foe(foe)).player(mage([]));
            let sim = scenario.seed(*seed).start();
            wait(&sim, 20_000);
            hurt(&sim, Who::Party).iter().find(|points| **points > 0.0) == Some(&1.0)
        });
        first_ones.count() as f32 / 400.0
    };
    let without = part_of_first(Duration::ZERO);
    assert!((0.2..0.34).contains(&without), "{without}");
    let with = part_of_first(ms(8_000));
    assert!((0.43..0.57).contains(&with), "{with}");
}

/// In recordings of eight maps a foe used what strengthens itself 4.8 times as often first as anything else, which is 83%. What does
/// more to a target with two hexes came 0.14 times as often while there were none, which is 12%.
#[test]
fn foes_begin_with_what_strengthens_them_and_keep_what_needs_hexes() {
    let part_of_first = |first: SimSkill| {
        let first_ones = (0..400).filter(|seed| {
            let foe = Foe::at(900.0, 0.0)
                .fighter(unarmed().energy(50))
                .reach(1_000.0)
                .skill(first.clone().recharge(LONG))
                .skill(spell(2, fire(2)).recharge(LONG));
            let scenario = Scenario::new(field().foe(foe)).player(mage([]));
            let sim = scenario.seed(*seed).start();
            wait(&sim, 20_000);
            let used = sim.log().into_iter().find_map(|it| match it.what {
                Happened::SkillUsed { skill, .. } => Some(skill),
                _ => None,
            });
            used == Some(SkillId(1))
        });
        first_ones.count() as f32 / 400.0
    };
    let stay = Stay::new(ms(24_000)).gives(Gives::MoreDamage(9));
    let arrows = Deed::new(Does::Leaves(stay), To::Own);
    let arrows = SimSkill::new(1, Effect::Nothing).activation(ms(500)).does(
        SkillKind::Preparation,
        Aim::Own,
        [arrows],
    );
    let part = part_of_first(arrows);
    assert!((0.77..0.89).contains(&part), "{part}");
    let more = Deed::new(Does::LoseHealth(9), To::Target).only_if(OnlyIf::Hexes(2));
    let pain = [Deed::new(fire(1), To::Target), more];
    let pain = spell(1, fire(1)).does(SkillKind::Spell, Aim::Foe, pain);
    let part = part_of_first(pain);
    assert!((0.07..0.18).contains(&part), "{part}");
}

/// In recordings of 21 maps foes used 1,034 spells of 1 s between attacks, and another skill within 4.5 s. That began 2.0 to 2.5 s after
/// the spell in 71%, 4.0 to 4.5 s in 14%, and at any other time in 10%.
#[test]
fn foes_look_for_a_skill_every_two_seconds_and_attack_in_between() {
    let foe = Foe::at(900.0, 0.0)
        .fighter(
            Fighter::new(20)
                .energy(1_000)
                .weapon((0, 0), DamageKind::Physical, ms(1_000)),
        )
        .reach(1_000.0)
        .skill(
            spell(1, fire(1))
                .activation(ms(1_000))
                .energy(0)
                .recharge(Duration::ZERO),
        );
    let player = mage([]).health(100_000);
    let sim = Scenario::new(field().foe(foe)).player(player).start();
    wait(&sim, 4_000_000);
    let log = sim.log();
    let uses: Vec<Duration> = log
        .iter()
        .filter(|it| matches!(it.what, Happened::SkillUsed { .. }))
        .map(|it| it.at)
        .collect();
    let between: Vec<_> = uses.windows(2).map(|two| two[1] - two[0]).collect();
    let part = |fits: &dyn Fn(u128) -> bool| {
        let fitting = between.iter().filter(|it| fits(it.as_millis())).count();
        fitting as f32 / between.len() as f32
    };
    let soon = part(&|time| time < 2_000);
    assert!(soon < 0.05, "{soon}");
    let (first, on_time) = (part(&|time| time < 2_500), part(&|time| time % 2_000 < 500));
    assert!((0.25..0.45).contains(&first), "{first}");
    // One in four looks is up to 0.45 s late, and all after that too
    assert!((0.75..0.93).contains(&on_time), "{on_time}");
    // It uses the spell at 0.35 of the looks, which makes 5.9 s with those that are late. The first attack begins after 1.75 s and one each
    // second after that, or up to a fifth later
    let is_attack = |it: &&Entry| matches!(it.what, Happened::Attacks { .. });
    let attacks = log.iter().filter(is_attack).count() as f32 / uses.len() as f32;
    assert!((3.4..4.6).contains(&attacks), "{attacks}");
}

/// How far a foe was in its attack when it began an attack skill, 1.0 is its end.
fn attack_skills_begin_at(activation: u64) -> Vec<f32> {
    let weapon = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    let strikes = Deed::new(Does::StrikeHarder(1), To::Target);
    let skill = SimSkill::new(1, Effect::Nothing).activation(ms(activation));
    let skill = skill.does(SkillKind::Attack, Aim::Foe, [strikes]);
    let skill = skill.energy(0).recharge(ms(4_000)).range(1_000.0);
    let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_000.0);
    let foe = foe.fighter(weapon.energy(1_000)).skill(skill);
    let sim = Scenario::new(field().foe(foe)).player(mage([]).health(100_000));
    let sim = sim.start();
    wait(&sim, 2_000_000);
    let (mut attacked_at, mut begun) = (None, Vec::new());
    for entry in sim.log() {
        match entry.what {
            Happened::Attacks { .. } => attacked_at = Some(entry.at),
            Happened::SkillBegun { .. } => {
                let since = attacked_at.take().map(|at| entry.at - at);
                begun.extend(since.map(|it| it.as_secs_f32() / 1.75));
            }
            _ => {}
        }
    }
    begun
}

/// https://wiki.guildwars.com/wiki/Attack_speed: an attack hits halfway through, and "the second half of that duration can be bypassed by
/// activating an attack skill with an activation time".
#[test]
fn an_attack_skill_without_activation_time_waits_for_the_end_of_an_attack_that_has_landed() {
    let part = |activation| {
        let begun = attack_skills_begin_at(activation);
        assert!(begun.len() > 100, "{}", begun.len());
        let late = begun.iter().filter(|it| (0.55..0.99).contains(*it)).count();
        let early = begun.iter().filter(|it| **it < 0.5).count();
        (late as f32 / begun.len() as f32, early)
    };
    let (none, one) = (part(0), part(1_000));
    assert!(none.0 < 0.01 && none.1 > 0, "{none:?}");
    assert!(one.0 > 0.2, "{one:?}");
}

#[test]
fn an_interrupted_spell_does_nothing_and_has_to_recharge() {
    let slow = spell(1, fire(100)).activation(ms(3_000)).recharge(LONG);
    let foe = Foe::at(900.0, 0.0)
        .fighter(
            Fighter::new(20)
                .energy(50)
                .weapon((0, 0), DamageKind::Physical, ms(1_000)),
        )
        .reach(1_000.0)
        .skill(slow);
    let stop = Does::Interrupt { only_spells: true };
    let gain = Deed::new(Does::GainEnergy(30), To::Own).only_if(OnlyIf::InterruptedSpell);
    let drain = SimSkill::new(2, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .energy(50)
        .does(
            SkillKind::Spell,
            Aim::Foe,
            [Deed::new(stop, To::Target), gain],
        );
    let sim = Scenario::new(field().foe(foe))
        .player(mage([drain]))
        .start();
    wait_until_begun(&sim, 1);
    use_skill(&sim, 1);
    wait(&sim, 20_000);
    assert!(hurt(&sim, Who::Party).is_empty());
    let energy = sim.world(|world| world.player().unwrap().energy);
    // 100 - 50 + 30, and at least 20 s of 1.33
    assert!(energy > 0.99, "{energy}");
}

/// Heroes have no reaction time and may interrupt the same skill: https://wiki.guildwars.com/wiki/Hero_behavior
/// As in recordings: each moment is as likely as the others, so what takes longer is stopped more often.
#[test]
fn heroes_are_as_likely_to_interrupt_at_each_moment_of_a_skill() {
    let part_stopped = |takes| {
        let stop = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let interrupt = SimSkill::new(2, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(250))
            .recharge(LONG)
            .does(SkillKind::Spell, Aim::Foe, [stop]);
        let stopped = (0..300).filter(|seed| {
            let foe = caster(spell(1, fire(1)).activation(ms(takes)).recharge(LONG));
            let sim = Scenario::new(field().foe(foe))
                .player(mage([]))
                .hero(HeroId(1), mage([interrupt.clone()]))
                .seed(*seed)
                .start();
            wait_until_begun(&sim, 1);
            wait(&sim, takes + 500);
            hurt(&sim, Who::Party).is_empty()
        });
        stopped.count() as f32 / 300.0
    };
    // It thinks 7 or 8 times in 0.75 s, goes by what is so now in 68% of them, and then acts in 22%. So 68 to 73% are in time
    let short = part_stopped(1_000);
    assert!((0.6..0.81).contains(&short), "{short}");
    // 37 times
    let long = part_stopped(4_000);
    assert!(long > 0.95, "{long}");
}

/// The wiki says that their interrupts are never late: https://wiki.guildwars.com/wiki/Hero_behavior. In recordings 17% are.
#[test]
fn heroes_rarely_interrupt_too_late_and_do_not_try_what_takes_too_long() {
    let stop = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
    // Whether the hero used its interrupt, and whether the foe got its spell through
    let ends = |takes: u64, spell_takes: u64, seed: u64| {
        let interrupt = SimSkill::new(2, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(takes))
            .recharge(LONG)
            .does(SkillKind::Spell, Aim::Foe, [stop.clone()]);
        let foe = caster(spell(1, fire(1)).activation(ms(spell_takes)).recharge(LONG));
        let sim = Scenario::new(field().foe(foe))
            .player(mage([]))
            .hero(HeroId(1), mage([interrupt]))
            .seed(seed)
            .start();
        wait(&sim, 40_000);
        let used = |id: u32| {
            let mut log = sim.log().into_iter();
            log.any(|it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == id))
        };
        (used(2), used(1))
    };
    let count = |takes, spell_takes, how| {
        let all = (0..100).filter(|&seed| ends(takes, spell_takes, seed) == how);
        all.count()
    };
    // In time are 2 or 3 moments, with 15% each. In 0.25 s more it goes 2 or 3 times by what it saw before, with 7% each
    let late = count(250, 500, (true, true));
    assert!((3..=22).contains(&late), "{late} of 100");
    assert!(count(250, 500, (true, false)) > late);
    assert_eq!(count(9_000, 8_000, (false, true)), 100);
}

/// In three recordings heroes used Cry of Frustration 154 times, and 2 of them were on an attack skill.
#[test]
fn heroes_leave_attack_skills_alone() {
    let is_interrupted = |kind| {
        let stop = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let interrupt = SimSkill::new(2, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(250))
            .recharge(LONG)
            .does(SkillKind::Spell, Aim::Foe, [stop]);
        let used = (0..10).filter(|seed| {
            let slow = SimSkill::new(1, Effect::Nothing)
                .range(1_000.0)
                .activation(ms(4_000))
                .recharge(LONG)
                .does(
                    kind,
                    Aim::Foe,
                    [fire(1)].map(|it| Deed::new(it, To::Target)),
                );
            let sim = Scenario::new(field().foe(caster(slow)))
                .player(mage([]))
                .hero(HeroId(1), mage([interrupt.clone()]))
                .seed(*seed)
                .start();
            wait_until_begun(&sim, 1);
            wait(&sim, 5_000);
            let mut log = sim.log().into_iter();
            log.any(|it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == 2))
        });
        used.count()
    };
    assert!(is_interrupted(SkillKind::Spell) >= 5);
    assert_eq!(is_interrupted(SkillKind::Attack), 0);
}

#[test]
fn bleeding_takes_6_points_each_second_until_it_ends() {
    let bleeding = Stay::condition(Condition::Bleeding, ms(5_000));
    let map = field().foe(target(Fighter::new(20)));
    let sim = Scenario::new(map)
        .player(mage([spell(1, Does::Leaves(bleeding))]))
        .start();
    let health = || sim.world(|world| world.foes()[0].health * 1_000.0);
    use_skill(&sim, 1);
    wait(&sim, 5_400);
    // 3 arrows of 2 points for not quite 5 s
    assert!((968.0..974.0).contains(&health()), "{}", health());
    assert!(sim.world(|world| world.foes()[0].effects & Agent::EFFECT_BLEEDING != 0));
    wait(&sim, 1_000);
    assert!(sim.world(|world| world.foes()[0].effects & Agent::EFFECT_BLEEDING == 0));
}

#[test]
fn a_spirit_attacks_a_foe_that_fights_until_its_time_is_over() {
    let spirit = Spirit::new(10, ms(7_000)).attacks(Does::Damage(24, None));
    let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_000));
    let foe = Foe::at(900.0, 0.0)
        .health(1_000)
        .reach(1_000.0)
        .fighter(fighter);
    let sim = Scenario::new(field().foe(foe))
        .player(mage([ritual(1, spirit)]))
        // The spirit finds the foe soon
        .seed(3)
        .start();
    wait(&sim, 500);
    use_skill(&sim, 1);
    wait(&sim, 30_000);
    // It begins an attack after 2.1 to 3.6 s, depending on how soon it finds the foe, and the next one 2 s later. Each aims for 0.9 s
    // and flies 0.4 s, so the second one hits after 5.4 to 6.9 s
    assert_eq!(hurt(&sim, Who::Foe), [24.0; 2]);
}

/// They reach as far as a longbow, 1,498, and like its arrows 6.5% more or less for each 100 that they stand higher or lower: 1,790 from
/// 300 above and 1,206 from 300 below. That holds for the spirits of foes too.
#[test]
fn spirits_reach_farther_from_above_and_less_far_from_below() {
    // How often a spirit at about 0 attacks somebody who stands so far away and so much higher, on an even slope
    let attacks = |away: f32, higher: f32, of_foe: bool| {
        let heights: Vec<_> = (0..12)
            .map(|it| higher * (300.0 * it as f32 - 300.0) / away)
            .collect();
        let terrain = Terrain {
            west: -300.0,
            north: 300.0,
            apart: 300.0,
            columns: heights.len(),
            heights: heights.repeat(3),
        };
        let ground = Ground::drawn(&["###########"; 2]).terrain(terrain);
        let spirit = Spirit::new(10, LONG).attacks(Does::Damage(24, None));
        let spirit = ritual(1, spirit).recharge(LONG);
        let (start, x) = if of_foe { (away, 0.0) } else { (0.0, away) };
        let map = Map::explorable(MapId(1), Position::new(start, 100.0)).ground(ground);
        let foe = Foe::at(x, 100.0).notices(5_000.0).reach(2_500.0);
        let foe = foe.fighter(unarmed().speed(0.0).energy(50));
        let (foe, player) = match of_foe {
            true => (foe.skill(spirit), mage([])),
            false => (foe, mage([spirit])),
        };
        let sim = Scenario::new(map.foe(foe)).player(player).start();
        wait(&sim, 500);
        if !of_foe {
            let (slot, target) = (SkillSlot::new(1).unwrap(), None);
            let session = Session::new(&sim, Control::new(), 1, |_| {});
            session.send(Command::UseSkill { slot, target }).unwrap();
        }
        wait(&sim, 15_000);
        let hurt = hurt(&sim, if of_foe { Who::Party } else { Who::Foe });
        hurt.iter().filter(|points| **points == 24.0).count()
    };
    for of_foe in [false, true] {
        let reaches = |away, higher| attacks(away, higher, of_foe) > 2;
        assert!(reaches(1_350.0, 0.0), "{of_foe}");
        assert!(!reaches(1_650.0, 0.0), "{of_foe}");
        assert!(reaches(1_050.0, 300.0), "{of_foe}");
        assert!(!reaches(1_350.0, 300.0), "{of_foe}");
        assert!(reaches(1_650.0, -300.0), "{of_foe}");
    }
}

/// Of two foes about as near, a spirit took the one that had lost more health in 85% of 2,714 recorded choices, when it was at least
/// 15% more.
#[test]
fn spirits_prefer_the_more_wounded_of_two_foes_that_are_as_near() {
    let takes_wounded = |seed: u64| {
        let spirit = Spirit::new(10, LONG).attacks(Does::Damage(24, None));
        let foe = |y| {
            let foe = Foe::at(900.0, y).health(100_000);
            let foe = foe.notices(5_000.0).reach(1_300.0);
            foe.fighter(unarmed().speed(0.0))
        };
        let map = field().foe(foe(100.0)).foe(foe(-100.0));
        let player = mage([ritual(1, spirit)]);
        let sim = Scenario::new(map).player(player).seed(seed).start();
        wait(&sim, 500);
        let wounded = sim.world(|world| {
            let wounded = world.foes()[(seed % 2) as usize].id;
            world.set_health(wounded, 0.7);
            wounded
        });
        use_skill(&sim, 1);
        wait(&sim, 8_000);
        let foes: Vec<_> = sim.world(|world| world.foes().iter().map(|foe| foe.id).collect());
        let is_foe = |id| foes.contains(&id);
        let first = sim.log().into_iter().find_map(|entry| match entry.what {
            Happened::Attacks { target, .. } if target.is_some_and(is_foe) => target,
            _ => None,
        });
        first == Some(wounded)
    };
    let wounded = (0..100).filter(|seed| takes_wounded(*seed)).count();
    assert!((76..=97).contains(&wounded), "{wounded} of 100");
}

/// Recorded spirits left a foe that still lived in 7% of 1,571 attacks when all others in reach had lost less health by half or more of
/// it, and in 70% of 487 when another one had lost more by that much.
#[test]
fn spirits_turn_to_a_foe_that_is_more_wounded_than_their_own() {
    let turns = |seed: u64, own: f32, other: f32| {
        let spirit = Spirit::new(10, LONG).attacks(Does::Damage(24, None));
        let foe = |y| {
            let foe = Foe::at(900.0, y).health(100_000);
            let foe = foe.notices(5_000.0).reach(1_300.0);
            foe.fighter(unarmed().speed(0.0))
        };
        let map = field().foe(foe(100.0)).foe(foe(-100.0));
        let player = mage([ritual(1, spirit)]);
        let sim = Scenario::new(map).player(player).seed(seed).start();
        let foes: Vec<_> = sim.world(|world| world.foes().iter().map(|foe| foe.id).collect());
        let attacked = || {
            let log = sim.log().into_iter();
            let on_foes = log.filter_map(|entry| match entry.what {
                Happened::Attacks { target, .. } => target.filter(|id| foes.contains(id)),
                _ => None,
            });
            on_foes.collect::<Vec<_>>()
        };
        wait(&sim, 500);
        use_skill(&sim, 1);
        while attacked().is_empty() && sim.world(|world| world.now()) < ms(10_000) {
            wait(&sim, 100);
        }
        let first = attacked()[0];
        sim.world(|world| {
            for id in &foes {
                world.set_health(*id, if *id == first { own } else { other });
            }
        });
        wait(&sim, 2_500);
        attacked()[1] != first
    };
    let count = |own, other| (0..60).filter(|seed| turns(*seed, own, other)).count();
    let (to_wounded, from_wounded) = (count(1.0, 0.4), count(0.4, 1.0));
    assert!(to_wounded >= 36, "{to_wounded} of 60");
    assert!(from_wounded <= 6, "{from_wounded} of 60");
}

/// The spirit begins after 2.1 s and shoots at the first foe at 3 s, and that arrives at 3.2 s. The other foe is much further away.
#[test]
fn what_a_spirit_shoots_is_lost_when_the_foe_dies_first() {
    let spirit = Spirit::new(10, LONG).attacks(Does::Damage(24, None));
    let foe = |x| {
        let foe = Foe::at(x, 0.0).notices(5_000.0).reach(1_300.0);
        foe.fighter(unarmed().speed(0.0))
    };
    let begins_with_the_near_one = |seed| {
        let player = mage([ritual(1, spirit.clone())]);
        let map = field().foe(foe(500.0)).foe(foe(1_240.0));
        let sim = Scenario::new(map).player(player).seed(seed).start();
        wait(&sim, 500);
        use_skill(&sim, 1);
        wait(&sim, 3_000);
        let near = sim.world(|world| world.foes()[0].id);
        let is_shot = |it: &Entry| matches!(it.what, Happened::Attacks { target: Some(at), .. } if at == near);
        sim.log().iter().any(is_shot).then_some(sim)
    };
    let sims: Vec<_> = (0..40).filter_map(begins_with_the_near_one).collect();
    assert!(sims.len() > 5, "{} of 40", sims.len());
    for sim in sims {
        kill(&sim, 0..1);
        wait(&sim, 900);
        assert!(hurt(&sim, Who::Foe).is_empty());
        // Then it finds the other one, sooner or later
        let finds = || {
            wait(&sim, 1_000);
            hurt(&sim, Who::Foe).contains(&24.0)
        };
        assert!((0..30).any(|_| finds()));
    }
}

#[test]
fn spirits_protect_the_party_and_pay_for_it_with_their_health() {
    let strikes = |guard, costs| {
        let spirit = Spirit::new(10, LONG).guards(guard).pays(costs);
        let foe = Foe::at(900.0, 0.0)
            .reach(1_000.0)
            .fighter(
                Fighter::new(20)
                    .energy(50)
                    .weapon((0, 0), DamageKind::Physical, ms(1_000)),
            );
        let foe = foe.skill(spell(2, fire(100)).activation(ms(2_000)).recharge(LONG));
        let sim = Scenario::new(field().foe(foe))
            .player(mage([ritual(1, spirit)]))
            .start();
        use_skill(&sim, 1);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let left = || {
            let agents = session.agents().unwrap();
            let mut spirits = agents
                .iter()
                .filter(|agent| agent.allegiance == Allegiance::Spirit);
            spirits.next().map(|it| (it.health * 200.0).round())
        };
        // Long enough for every foe to use its skill between its attacks. Later the spirit regains its health
        let mut least = None;
        for _ in 0..40 {
            wait(&sim, 500);
            least = least.into_iter().chain(left()).reduce(f32::min);
        }
        let hits = hurt(&sim, Who::Party).into_iter().fold(0.0, f32::max);
        (hits, least)
    };
    // A spirit of level 10 has 200 points. 10% of 500 is the most that a hit takes
    let limit = Guard::Limit {
        percent: 10,
        costs: 0,
    };
    assert_eq!(strikes(limit, 48), (50.0, Some(152.0)));
    assert_eq!(strikes(Guard::Less(15), 15), (85.0, Some(185.0)));
}

/// https://wiki.guildwars.com/wiki/Shelter: the two work in the order in which they were made. Of 100 points 10% of 500 are left and
/// then 15 less, or 85 and then 50.
#[test]
fn the_spirit_that_was_made_first_protects_first() {
    let hit_with = |slots: [u8; 2]| {
        let limit = Guard::Limit {
            percent: 10,
            costs: 1,
        };
        let spirits = [limit, Guard::Less(15)].map(|guard| Spirit::new(10, LONG).guards(guard));
        let [limits, lessens] = spirits;
        let slow = spell(3, fire(100)).activation(ms(6_000)).recharge(LONG);
        let foe = Foe::at(900.0, 0.0).reach(1_000.0);
        let sim = Scenario::new(field().foe(foe.fighter(unarmed().energy(50)).skill(slow)))
            .player(mage([ritual(1, limits), ritual(2, lessens)]))
            .start();
        for slot in slots {
            use_skill(&sim, slot);
            wait(&sim, 1_500);
        }
        wait(&sim, 20_000);
        hurt(&sim, Who::Party).into_iter().fold(0.0, f32::max)
    };
    assert_eq!(hit_with([1, 2]), 35.0);
    assert_eq!(hit_with([2, 1]), 50.0);
}

/// In recordings the effect of Displacement came 2 s after the spirit, as https://wiki.guildwars.com/wiki/Displacement says.
#[test]
fn a_new_spirit_blocks_only_after_two_seconds() {
    let block = Guard::Block {
        percent: 100,
        costs: 0,
    };
    let weapon = Fighter::new(20).weapon((10, 10), DamageKind::Physical, ms(500));
    let foe = Foe::at(100.0, 0.0).fighter(weapon);
    let last_hit = |seed| {
        let spirit = Spirit::new(10, LONG).guards(block);
        let sim = Scenario::new(field().foe(foe.clone()))
            .player(mage([ritual(1, spirit)]).health(10_000))
            .seed(seed)
            .start();
        use_skill(&sim, 1);
        wait(&sim, 10_000);
        let log = sim.log().into_iter();
        let hits = log.filter_map(|it| match it.what {
            // The foe can turn to the spirit, which does not protect itself
            Happened::Hurt { target, points, .. } if target == AgentId(1) && points > 0.0 => {
                Some(it.at)
            }
            _ => None,
        });
        hits.max().unwrap()
    };
    let last = (0..20).map(last_hit).max().unwrap();
    // It was made after 0.55 s, and the foe hits every 0.5 s
    assert!((ms(2_000)..ms(2_600)).contains(&last), "{last:?}");
}

#[test]
fn spirits_of_foes_fight_too_but_do_not_count_for_the_vanquish() {
    let spirit = Spirit::new(10, LONG).attacks(Does::Damage(30, None));
    let foe = Foe::at(900.0, 0.0)
        .reach(1_000.0)
        .fighter(
            Fighter::new(20)
                .energy(50)
                .weapon((0, 0), DamageKind::Physical, ms(1_000)),
        )
        .skill(ritual(1, spirit).recharge(LONG));
    let sim = Scenario::new(field().foe(foe))
        .player(mage([]))
        .hard_mode()
        .start();
    wait(&sim, 10_000);
    assert!(hurt(&sim, Who::Party).contains(&30.0));
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    assert_eq!(session.vanquish().unwrap().left, 1);
}

/// The recorded player finished them in 68 of 69 cases after the last foe had died. The bot only does so if it does not take them for idle
/// spirits.
#[test]
fn the_bot_sees_that_the_spirit_of_a_dead_foe_still_fights() {
    let spirit = Spirit::new(10, LONG).attacks(Does::Damage(30, None));
    let foe = Foe::at(900.0, 0.0).reach(1_000.0);
    let foe = foe
        .fighter(unarmed().energy(50))
        .skill(ritual(1, spirit).recharge(LONG));
    let sim = Scenario::new(field().foe(foe)).player(mage([])).start();
    wait(&sim, 10_000);
    kill(&sim, 0..1);
    wait(&sim, 1_000);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let agents = session.agents().unwrap();
    let is_left = |agent: &&Agent| agent.is_enemy() && !agent.is_dead();
    let left: Vec<_> = agents.iter().filter(is_left).collect();
    assert_eq!(left.len(), 1);
    assert!(!left[0].is_spirit());
}

/// The bot of the first recordings, which only knew the types of idle spirits, did not take those of the party for spirits, neither in a
/// fight nor long after it.
#[test]
fn spirits_of_the_party_never_look_idle() {
    let spirit = Spirit::new(10, LONG).attacks(Does::Damage(30, None));
    let sim = Scenario::new(field())
        .player(mage([ritual(1, spirit).recharge(LONG)]))
        .start();
    sim.send(&Command::UseSkill {
        slot: SkillSlot::new(1).unwrap(),
        target: None,
    })
    .unwrap();
    wait(&sim, 20_000);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let agents = session.agents().unwrap();
    let mut spirits = agents
        .iter()
        .filter(|it| it.allegiance == Allegiance::Spirit);
    assert!(!spirits.next().unwrap().is_spirit());
}

/// In recordings spirits attacked one of a foe in 7% of 2,252 attacks while a foe was in reach too, simulated ones in 32%.
#[test]
fn spirits_rather_attack_foes_than_their_spirits() {
    let on_spirits = |seed: u64| {
        let theirs = Spirit::new(20, LONG);
        let foe = Foe::at(900.0, 0.0).health(100_000).reach(1_300.0);
        let foe = foe
            .fighter(unarmed().energy(50).speed(0.0))
            .skill(ritual(2, theirs).recharge(LONG));
        let ours = Spirit::new(10, LONG).attacks(Does::Damage(1, None));
        let sim = Scenario::new(field().foe(foe))
            .player(mage([ritual(1, ours)]))
            .seed(seed)
            .start();
        use_skill(&sim, 1);
        wait(&sim, 60_000);
        let foe = sim.world(|world| world.foes()[0].id);
        let log = sim.log().into_iter();
        let by_ours = log.filter_map(|entry| match entry.what {
            Happened::Attacks { by, target } if by != foe && by != AgentId(1) => target,
            _ => None,
        });
        let attacked: Vec<_> = by_ours.collect();
        let on_foe = attacked.iter().filter(|id| **id == foe).count();
        (attacked.len() - on_foe, attacked.len())
    };
    let counts: Vec<_> = (0..10).map(on_spirits).collect();
    let spirits: usize = counts.iter().map(|it| it.0).sum();
    let all: usize = counts.iter().map(|it| it.1).sum();
    assert!(all > 150, "{all}");
    let part = spirits as f32 / all as f32;
    assert!(part < 0.15, "{part} of {all}");
}

#[test]
fn soul_twisting_makes_rituals_cheap_and_ready_again_for_a_few_times() {
    let easy = Stay::new(LONG).gives(Gives::EasyRituals).times(1);
    let twist = SimSkill::new(1, Effect::Nothing)
        .energy(0)
        .activation(ms(100))
        .does(
            SkillKind::Other,
            Aim::Own,
            [Deed::new(Does::Leaves(easy), To::Own)],
        );
    let shelter = ritual(2, Spirit::new(10, LONG)).energy(25).recharge(LONG);
    let map = field().foe(target(Fighter::new(20)));
    let sim = Scenario::new(map).player(mage([twist, shelter])).start();
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    let energy = || sim.world(|world| world.player().unwrap().energy * 100.0);
    use_skill(&sim, 2);
    wait(&sim, 100);
    // 25 - 15
    assert!((90.0..91.0).contains(&energy()), "{}", energy());
    wait(&sim, 3_000);
    let used = |sim: &Sim| {
        let log = sim.log().into_iter();
        log.filter(|it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == 2))
            .count()
    };
    // Ready at once, but this time for the whole price, and then it recharges
    use_skill(&sim, 2);
    wait(&sim, 3_000);
    use_skill(&sim, 2);
    wait(&sim, 3_000);
    assert_eq!(used(&sim), 2);
}

/// Three heroes against a group with skills that is weaker than they are.
fn battle(seed: u64) -> Vec<Entry> {
    let foes = (0..2).map(|number| {
        Foe::at(1_100.0, 100.0 * number as f32)
            .health(1_000)
            .reach(1_000.0)
            .in_group(1)
            .fighter(Fighter::new(22).energy(40))
            .skill(spell(10, fire(60)).energy(5).recharge(ms(4_000)))
    });
    let heal = SimSkill::new(3, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(1_000))
        .energy(5)
        .does(
            SkillKind::Spell,
            Aim::Ally,
            [Deed::new(Does::Heal(100), To::Target)],
        );
    let hero = || {
        mage([
            spell(2, fire(70)).energy(5).recharge(ms(3_000)),
            heal.clone(),
        ])
    };
    let sim = Scenario::new(foes.fold(field(), Map::foe))
        .player(mage([]))
        .hero(HeroId(1), hero())
        .hero(HeroId(2), hero())
        .hero(HeroId(3), hero())
        .seed(seed)
        .start();
    wait(&sim, 90_000);
    sim.log()
}

#[test]
fn heroes_win_with_their_skills_and_the_seed_decides_the_luck() {
    let log = battle(1);
    let used = |id| {
        let is =
            |it: &&Entry| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == id);
        log.iter().filter(is).count()
    };
    assert!(used(2) > 10 && used(3) > 0 && used(10) > 5);
    let foe_died = |it: &&Entry| matches!(it.what, Happened::Died(id) if id.0 > 4);
    assert_eq!(log.iter().filter(foe_died).count(), 2);
    assert_eq!(log, battle(1));
    assert_ne!(log, battle(2));
}

/// Healing Burst: an ally near the target gets only the smaller healing, and one far away nothing.
#[test]
fn healing_around_the_target_reaches_allies_that_are_near() {
    let big = Deed::new(Does::Heal(100), To::Target);
    let small = Deed::new(Does::Heal(30), To::AlliesAround(500.0));
    let burst = SimSkill::new(1, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(500))
        .recharge(ms(60_000))
        .does(SkillKind::Spell, Aim::Ally, [big, small]);
    let foe = |x: f32, health: f32| {
        // It cannot get to anybody, because who fights regains no health
        let foe = Foe::at(x, 0.0).health(1_000).reach(10.0);
        (foe.in_group(1).fighter(unarmed().speed(0.0)), health)
    };
    let foes = [foe(900.0, 0.2), foe(1_000.0, 0.5), foe(1_900.0, 0.5)];
    let map = foes
        .iter()
        .fold(field(), |map, (foe, _)| map.foe(foe.clone()));
    let healer = Foe::at(950.0, 0.0)
        .health(1_000)
        .in_group(1)
        .fighter(unarmed().energy(40))
        .skill(burst);
    let sim = Scenario::new(map.foe(healer)).player(mage([]));
    // Mostly the one with the least health is healed, and with this seed too
    let sim = sim.seed(2).start();
    sim.world(|world| {
        let found = world.foes();
        for (foe, (_, health)) in found.iter().zip(&foes) {
            world.set_health(foe.id, *health);
        }
    });
    wait(&sim, 10_000);
    let healths: Vec<f32> = sim.world(|world| world.foes().iter().map(|it| it.health).collect());
    let gained: Vec<i32> = healths
        .iter()
        .zip(&foes)
        .map(|(now, (_, before))| ((now - before) * 1_000.0).round() as i32)
        .collect();
    // All regain health by themselves too, as nobody hurts them
    assert_eq!([gained[0] - gained[2], gained[1] - gained[2]], [100, 30]);
}

/// Armor 60 and strike level 60: the damage of the weapon, 40. With 50% less armor it is 40 x 2^(30 / 40) = 67.3, but only for
/// attack skills.
#[test]
fn attack_skills_pierce_armor() {
    let fighter = || {
        let weapon = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
        weapon.pierces(50)
    };
    let attack = at_foe(1, SkillKind::Attack, Does::StrikeHarder(0));
    let map = field().foe(target(Fighter::new(20).armor(60)));
    let character = Character::new()
        .health(500)
        .energy(100)
        .reach(1_000.0)
        .fighter(fighter())
        .skill(attack);
    let sim = Scenario::new(map).player(character).start();
    use_skill(&sim, 1);
    wait(&sim, 20_000);
    let hits: Vec<i32> = hurt(&sim, Who::Foe)
        .iter()
        .map(|it| it.round() as i32)
        .collect();
    assert_eq!(hits[..2], [67, 40]);
}

/// Armor 60 and level 20: an attack for 40 with 20 less armor is 40 x 2^(20 / 40) = 56.6, and a critical one 1.41 times that. A spell
/// for 40 stays the same.
#[test]
fn foes_can_ignore_some_armor_with_attacks_but_not_with_spells() {
    let foe = Foe::at(900.0, 0.0)
        .fighter(
            Fighter::new(20)
                .energy(50)
                .weapon((40, 40), DamageKind::Physical, ms(1_750))
                .criticals(30, 0)
                .ignores_armor(20),
        )
        .reach(1_000.0)
        .skill(spell(1, fire(40)).recharge(LONG));
    let player = mage([]).health(100_000);
    let sim = Scenario::new(field().foe(foe)).player(player).start();
    wait(&sim, 60_000);
    let mut hits: Vec<i32> = hurt(&sim, Who::Party)
        .iter()
        .map(|it| it.round() as i32)
        .collect();
    hits.sort_unstable();
    hits.dedup();
    assert_eq!(hits, [40, 57, 80]);
}

/// 10 energy buys two, and the recharge lets both through in 20 seconds.
#[test]
fn foes_spend_energy_on_skills_of_which_nothing_is_simulated() {
    let unknown = SimSkill::new(1, Effect::Nothing)
        .activation(ms(500))
        .energy(5)
        .recharge(ms(3_000))
        .does(SkillKind::Enchantment, Aim::Own, []);
    let foe = Foe::at(900.0, 0.0)
        .fighter(unarmed().energy(10).energy_pips(0.0))
        .reach(1_000.0)
        .skill(unknown);
    let sim = Scenario::new(field().foe(foe)).player(mage([])).start();
    wait(&sim, 60_000);
    let log = sim.log();
    let used = |it: &&Entry| matches!(it.what, Happened::SkillUsed { .. });
    assert_eq!(log.iter().filter(used).count(), 2);
}

/// Four die at the same time, but only three of them give energy.
#[test]
fn energy_of_the_dead_comes_three_times_in_15_seconds() {
    let deed = Deed::new(
        Does::Damage(1_000, None),
        To::FoesAround {
            range: 300.0,
            with_target: true,
            most: None,
        },
    );
    let blast = SimSkill::new(1, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(500))
        .energy(50)
        .does(SkillKind::Spell, Aim::Foe, [deed]);
    let map = (0..4).fold(field(), |map, _| map.foe(target(Fighter::new(20))));
    let character = Character::new()
        .health(500)
        .energy(100)
        .fighter(unarmed().energy_pips(0.0).energy_of_dead(10))
        .skill(blast);
    let sim = Scenario::new(map).player(character).start();
    use_skill(&sim, 1);
    wait(&sim, 10_000);
    let energy = sim.world(|world| world.player().unwrap().energy);
    assert_eq!((energy * 100.0).round(), 80.0);
}

/// 100 per second: after 3 s it is back at the first of the two points, 100 and 200 away.
#[test]
fn a_foe_on_patrol_walks_from_point_to_point() {
    let at = |x: f32| Position::new(x, 5_000.0);
    let foe = Foe::at(0.0, 5_000.0).patrols(100.0, [at(100.0), at(200.0)]);
    let sim = Scenario::new(field().foe(foe)).player(mage([])).start();
    let mut furthest = 0.0_f32;
    let mut turned_back = false;
    for _ in 0..40 {
        wait(&sim, 250);
        let x = sim.world(|world| world.foes()[0].position.x);
        turned_back |= x < furthest - 50.0;
        furthest = furthest.max(x);
        assert!((0.0..=200.0).contains(&x), "{x}");
    }
    assert!(furthest > 190.0, "{furthest}");
    assert!(turned_back);
}

/// Land that is 0 high, with a hill at x = 600 and a wall from x = 400 to 410.
fn land(hill: f32, wall: Option<f32>) -> Ground {
    // Points 300 apart, from (-300, 300) on
    let row = [0.0, 0.0, 0.0, hill, 0.0, 0.0];
    let terrain = Terrain {
        west: -300.0,
        north: 300.0,
        apart: 300.0,
        columns: row.len(),
        heights: row.repeat(3),
    };
    let wall = wall.map(|top| {
        vec![
            [-1.0, 0.0, 0.0, 400.0],
            [1.0, 0.0, 0.0, -410.0],
            [0.0, -1.0, 0.0, -500.0],
            [0.0, 1.0, 0.0, -500.0],
            [0.0, 0.0, 1.0, -top],
        ]
    });
    Ground::drawn(&["#######", "#######"])
        .terrain(terrain)
        .props(wall.into_iter().collect())
}

/// With something between the player at (50, 100) and the foe at (900, 0). Gives the points of all hits in 4 seconds: a skill with
/// 70 at first, then attacks with 40.
fn hits_behind(hill: f32, wall: Option<f32>, skill: SimSkill) -> Vec<f32> {
    let map = Map::explorable(MapId(1), Position::new(50.0, 100.0))
        .ground(land(hill, wall))
        .foe(target(Fighter::new(20).armor(60).speed(0.0)));
    let weapon = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
    let character = Character::new()
        .health(500)
        .energy(100)
        .reach(1_000.0)
        .fighter(weapon)
        .skill(skill);
    let sim = Scenario::new(map).player(character).start();
    use_skill(&sim, 1);
    wait(&sim, 4_000);
    hurt(&sim, Who::Foe)
}

/// The line of sight is 95 above the ground.
#[test]
fn hills_and_walls_stop_attacks_and_projectiles_but_no_other_spells() {
    let spell = || spell(1, Does::Damage(70, None));
    for (hill, wall) in [(300.0, None), (0.0, Some(100.0))] {
        assert_eq!(hits_behind(hill, wall, spell()), [70.0]);
        assert_eq!(hits_behind(hill, wall, spell().flies()), [0.0; 0]);
    }
    let hits = hits_behind(50.0, Some(80.0), spell().flies());
    assert_eq!(hits[..2], [70.0, 40.0]);
}

/// None of 30 recorded foes whose shots a wall had stopped walked anywhere. They went on shooting.
#[test]
fn a_foe_shoots_in_vain_at_somebody_behind_a_wall() {
    let bow = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
    let foe = Foe::at(900.0, 0.0).reach(1_000.0).notices(1_200.0);
    let map = Map::explorable(MapId(1), Position::new(50.0, 100.0))
        .ground(land(0.0, Some(100.0)))
        .foe(foe.fighter(bow));
    let sim = Scenario::new(map).player(mage([]).health(10_000)).start();
    wait(&sim, 20_000);
    let log = sim.log();
    let attacks = log
        .iter()
        .filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by != AgentId(1)));
    assert!(attacks.count() >= 8);
    assert_eq!(hurt(&sim, Who::Party), [0.0; 0]);
}

/// Nothing tells how high this platform is. Recorded attacks from such places hit as often as others, whatever hill lies below.
#[test]
fn hills_do_not_stop_who_stands_on_a_platform() {
    let hits = |plane| {
        let bow = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
        let foe = Foe::at(900.0, 0.0).reach(1_000.0).notices(1_200.0);
        let map = Map::explorable(MapId(1), Position::new(50.0, 100.0))
            .ground(land(300.0, None))
            .foe(foe.fighter(bow).plane(plane));
        let sim = Scenario::new(map).player(mage([]).health(10_000)).start();
        wait(&sim, 20_000);
        hurt(&sim, Who::Party).len()
    };
    assert_eq!(hits(0), 0);
    assert!(hits(1) >= 4);
}

/// A block of 200 high and wide, on which the foe stands at (900, 0), and a wall from x = 400 to 410 or none. The line from 95 to 295
/// is at 178 there.
#[test]
fn whoever_stands_on_a_bridge_shoots_over_what_is_lower() {
    let block = |[left, right]: [f32; 2], top: f32| {
        vec![
            [-1.0, 0.0, 0.0, left],
            [1.0, 0.0, 0.0, -right],
            [0.0, -1.0, 0.0, -500.0],
            [0.0, 1.0, 0.0, -500.0],
            [0.0, 0.0, 1.0, -top],
        ]
    };
    let hits = |wall: f32| {
        let blocks = [[800.0, 1_000.0], [400.0, 410.0]].into_iter();
        let blocks = blocks.zip([200.0, wall]);
        let blocks = blocks.map(|(sides, top)| block(sides, top));
        let bow = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
        let foe = Foe::at(900.0, 0.0).reach(1_000.0).notices(1_200.0);
        let map = Map::explorable(MapId(1), Position::new(50.0, 100.0))
            .ground(land(0.0, None).props(blocks.collect()))
            .foe(foe.fighter(bow).plane(1));
        let sim = Scenario::new(map).player(mage([]).health(10_000)).start();
        wait(&sim, 20_000);
        hurt(&sim, Who::Party).len()
    };
    assert!(hits(150.0) >= 4);
    assert_eq!(hits(250.0), 0);
}

/// The wall is in the middle of the way, so the shot is gone after half of its time. The game tells it only then.
#[test]
fn a_shot_flies_until_something_stops_it() {
    let spell = spell(1, Does::Damage(70, None)).flies();
    let map = Map::explorable(MapId(1), Position::new(50.0, 100.0))
        .ground(land(0.0, Some(100.0)))
        .foe(target(Fighter::new(20).speed(0.0)));
    let sim = Scenario::new(map).player(mage([spell])).start();
    use_skill(&sim, 1);
    wait(&sim, 4_000);
    let log = sim.log();
    let at = |is: fn(&Happened) -> bool| log.iter().find(|it| is(&it.what)).unwrap().at;
    let flies = at(|it| {
        matches!(
            it,
            Happened::ShotLost {
                why: Lost::InTheWay,
                ..
            }
        )
    }) - at(|it| matches!(it, Happened::Shot { .. }));
    // 350 of the 850 to the foe, at 1,600 per second
    let flies = flies.as_millis();
    assert!((200..=270).contains(&flies), "{flies}");
}

#[test]
fn walls_stop_the_attacks_of_spirits_too() {
    let hits = |wall| {
        let spirit = Spirit::new(10, LONG).attacks(Does::Damage(24, None));
        let foe = target(Fighter::new(20).speed(0.0)).notices(5_000.0);
        let map = Map::explorable(MapId(1), Position::new(50.0, 100.0))
            .ground(land(0.0, Some(wall)))
            .foe(foe.reach(100.0));
        let sim = Scenario::new(map).player(mage([ritual(1, spirit)])).start();
        use_skill(&sim, 1);
        wait(&sim, 9_000);
        hurt(&sim, Who::Foe).len()
    };
    assert!(hits(80.0) >= 2);
    assert_eq!(hits(100.0), 0);
}

/// How often a hero uses this on a minion that suffers from something, in several fights.
fn uses_on_minion(
    helps: impl IntoIterator<Item = Does>,
    (kind, suffers): (SkillKind, Stay),
) -> usize {
    let helps: Vec<_> = helps.into_iter().collect();
    let uses = |seed| uses_in_a_fight(helps.clone(), kind, &suffers, seed);
    (0..5).map(uses).sum()
}

fn uses_in_a_fight(helps: Vec<Does>, kind: SkillKind, suffers: &Stay, seed: u64) -> usize {
    let helps = helps.into_iter().map(|it| Deed::new(it, To::Target));
    let raise = SimSkill::new(1, Effect::Nothing).activation(ms(500)).does(
        SkillKind::Spell,
        Aim::Own,
        [Deed::new(Does::Raise(minion()), To::Own)],
    );
    let help = SimSkill::new(2, Effect::Nothing)
        .range(2_000.0)
        .activation(ms(500))
        .recharge(ms(1_000))
        .does(SkillKind::Spell, Aim::Ally, helps);
    let foe = Foe::at(1_300.0, 0.0)
        .health(100_000)
        .reach(500.0)
        .notices(800.0)
        .fighter(unarmed().energy(1_000).speed(0.0));
    let spells = (3..23).map(|id| at_foe(id, kind, Does::Leaves(suffers.clone())).range(500.0));
    let foe = spells.fold(foe, Foe::skill);
    let map = field().foe(target(Fighter::new(20))).foe(foe);
    let sim = Scenario::new(map)
        .player(mage([raise]))
        .hero(HeroId(1), mage([help]))
        .seed(seed)
        .start();
    // Only the minion comes into the reach of the foe
    let stay = Command::FlagParty(Some(Position::new(0.0, 0.0)));
    Session::new(&sim, Control::new(), 1, |_| {})
        .send(stay)
        .unwrap();
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    let minion = minions(&sim)[0].id;
    wait(&sim, 25_000);
    let log = sim.log().into_iter();
    log.filter(|it| {
        matches!(it.what, Happened::SkillUsed { skill: SkillId(2), target, .. } if target == minion)
    })
    .count()
}

/// Of 497 recorded uses of Mend Body and Soul on minions 494 were on one that had less than 70% of its health, whether it had a
/// condition or not.
#[test]
fn heroes_leave_conditions_on_minions() {
    let is_weak = || {
        let weakness = Stay::condition(Condition::Weakness, LONG);
        (SkillKind::Spell, weakness)
    };
    let mends = [Does::Heal(50), Does::RemoveConditions];
    assert_eq!(uses_on_minion(mends, is_weak()), 0);
}

/// https://wiki.guildwars.com/wiki/Shatter_Hex: "The AI will only use this on party members, not other allies"
#[test]
fn heroes_keep_a_hex_removal_that_does_damage_for_the_party() {
    let is_hexed = || {
        (
            SkillKind::Hex,
            Stay::new(LONG).gives(Gives::HealthPips(-1.0)),
        )
    };
    assert!(uses_on_minion([Does::RemoveHex], is_hexed()) > 0);
    let shatters = [Does::RemoveHex, Does::Damage(50, None)];
    assert_eq!(uses_on_minion(shatters, is_hexed()), 0);
}

#[test]
fn heroes_use_hexes_that_wait_for_attacks_or_spells_only_on_those_who_do_that() {
    let used_on = |when: When, fighter: Fighter, profession: Option<Profession>| {
        let harm = Deed::new(Does::Damage(30, None), To::Target);
        let stay = Stay::new(LONG).on(when, harm);
        let hex = at_foe(1, SkillKind::Hex, Does::Leaves(stay));
        let foe = target(fighter.speed(0.0)).notices(5_000.0);
        let foe = profession.into_iter().fold(foe, Foe::profession);
        let sim = Scenario::new(field().foe(foe))
            .player(mage([]))
            .hero(HeroId(1), mage([hex]))
            .start();
        call(&sim);
        wait(&sim, 5_000);
        let log = sim.log();
        let mut all = log.iter();
        all.any(|it| matches!(it.what, Happened::SkillUsed { .. }))
    };
    let used = |when: When, fighter: Fighter| used_on(when, fighter, None);
    let with_weapons = || Fighter::new(20).weapon_rank("Swordsmanship", 12);
    assert!(used(When::Attacks, with_weapons()));
    assert!(!used(When::Attacks, Fighter::new(20)));
    assert!(used(When::SpellFailed, Fighter::new(20)));
    assert!(!used(When::SpellFailed, with_weapons()));
    // The profession comes first: Kappas are elementalists who fight hand to hand
    let kappa = || (with_weapons(), Some(Profession::Elementalist));
    let (fighter, profession) = kappa();
    assert!(!used_on(When::Attacks, fighter, profession));
    let (fighter, profession) = kappa();
    assert!(used_on(When::SpellFailed, fighter, profession));
    let ranger = Some(Profession::Ranger);
    assert!(used_on(When::Attacks, Fighter::new(20), ranger));
    let monk = Some(Profession::Monk);
    assert!(!used_on(When::SpellFailed, Fighter::new(20), monk));
}

/// The foes that a minion attacks, in this order, with the time of each attack. It comes from 75 left of the player, so both are as near.
fn attacks_of_a_minion(health: u32, seed: u64) -> Vec<(Duration, AgentId)> {
    let foe = |x, y| {
        let foe = Foe::at(x, y).health(health).notices(0.0);
        foe.fighter(unarmed().armor(60).speed(0.0))
    };
    let foes = [
        target(Fighter::new(20)),
        foe(1_000.0, 175.0),
        foe(1_000.0, -25.0),
    ];
    let sim = necromancer_with(minion(), foes, seed);
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    let own = minions(&sim)[0].id;
    wait(&sim, 60_000);
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Attacks {
            by,
            target: Some(target),
        } if by == own => Some((entry.at, target)),
        _ => None,
    })
    .collect()
}

/// In recordings 810 of 3,639 attacks of minions were on another foe than the one before, while that one still lived.
#[test]
fn a_minion_sometimes_turns_to_another_foe_while_its_own_still_lives() {
    let attacks = attacks_of_a_minion(100_000, 0);
    let turns = attacks.windows(2).filter(|it| it[0].1 != it[1].1).count();
    let part = turns as f32 / attacks.len() as f32;
    assert!(attacks.len() > 10, "{} attacks", attacks.len());
    assert!((0.05..0.45).contains(&part), "{part} of them");
}

/// How far a minion walks to its first attack on a foe that is this far from where it was raised. It reaches 600 far.
fn way_of_a_minion(away: f32, seed: u64) -> f32 {
    let foe = |at: f32| Foe::at(at, 0.0).fighter(unarmed().speed(0.0));
    let foes = [target(unarmed()), foe(5_000.0).health(100_000).notices(0.0)];
    let sim = necromancer_with(minion(), foes, seed);
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    let own = minions(&sim)[0].clone();
    sim.world(|world| {
        let foe = world.foes()[1].id;
        world.put(foe, Position::new(own.position.x + away, own.position.y));
    });
    wait(&sim, 9_000);
    let attacks = |it: &Happened| matches!(it, Happened::Attacks { by, .. } if *by == own.id);
    assert!(sim.log().iter().any(|it| attacks(&it.what)));
    minions(&sim)[0].position.distance_to(own.position)
}

/// Recorded bone fiends walked 0.5, 1 or 1.5 s to a foe that stood still, or 1.75 s and more to one far away, and hardly ever for a time
/// between those. At 288 in a second that is 144, 288, 432 and 504.
#[test]
fn minions_walk_to_a_foe_in_legs() {
    let is_about = |way: f32, legs: f32| (way - legs * 288.0).abs() < 15.0;
    for seed in 0..10 {
        let ways = [650.0, 800.0].map(|away| way_of_a_minion(away, seed));
        assert!(is_about(ways[0], 0.5) && is_about(ways[1], 1.0), "{ways:?}");
    }
    let ways: Vec<_> = (0..30).map(|seed| way_of_a_minion(990.0, seed)).collect();
    let long = ways.iter().filter(|way| is_about(**way, 1.75)).count();
    let short = ways.iter().filter(|way| is_about(**way, 1.5)).count();
    assert!(long + short >= 29, "{ways:?}");
    assert!((5..=25).contains(&long), "{long} of 30");
}

/// Recorded bone fiends that were far away did not walk towards the foe, but passed it by up to 250, each one by another distance: half of
/// 253 by more than 179. Those that needed only a short leg went straight to it.
#[test]
fn a_minion_that_is_far_away_does_not_go_straight_to_the_foe() {
    let misses = |away: f32, seed: u64| {
        let foe = Foe::at(5_000.0, 0.0).health(100_000).notices(0.0);
        let foes = [target(unarmed()), foe.fighter(unarmed().speed(0.0))];
        let sim = necromancer_with(minion(), foes, seed);
        kill(&sim, 0..1);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        let from = minions(&sim)[0].position;
        sim.world(|world| {
            let foe = world.foes()[1].id;
            world.put(foe, Position::new(from.x + away, from.y));
        });
        let at = || minions(&sim)[0].position;
        while at() == from {
            wait(&sim, 100);
        }
        wait(&sim, 300);
        let to = at();
        ((to.y - from.y) / (to.x - from.x) * away).abs()
    };
    let all: Vec<_> = (0..60).map(|seed| misses(990.0, seed)).collect();
    let by = |least: f32| all.iter().filter(|it| **it > least).count() as f32;
    // The others took a short leg. All others are off by at least 5, except for one in 80
    let part = by(177.0) / by(5.0);
    assert!((0.35..0.65).contains(&part) && by(260.0) == 0.0, "{all:?}");
    for seed in 0..5 {
        assert!(misses(800.0, seed) < 5.0);
    }
}

/// Five minions of the player.
fn five_minions(seed: u64) -> Sim {
    let corpses = (0..5).map(|_| target(unarmed()));
    let sim = necromancer_with(minion().most(5), corpses, seed);
    kill(&sim, 0..5);
    for _ in 0..5 {
        use_skill(&sim, 1);
        wait(&sim, 2_000);
    }
    sim
}

fn walk(sim: &Sim, x: f32, y: f32) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(Command::Move(Position::new(x, y))).unwrap();
}

/// On nineteen maps recorded minions stood in rows of four, 50 apart, behind the hero that had raised them, and went there again when it had
/// walked only 30 to 60.
#[test]
fn minions_stand_in_rows_behind_their_master() {
    let sim = five_minions(0);
    let stand = |ahead: (f32, f32)| {
        let player = sim.world(|world| world.player().unwrap().position);
        let own = minions(&sim).into_iter().map(|it| {
            let (x, y) = (it.position.x - player.x, it.position.y - player.y);
            let behind = x * ahead.0 + y * ahead.1;
            let left = y * ahead.0 - x * ahead.1;
            // They stop up to 1 before it
            let fives = |way: f32| (way / 5.0).round() as i32 * 5;
            (fives(behind), fives(left))
        });
        let mut own: Vec<_> = own.collect();
        own.sort();
        own
    };
    let rows = [(-100, 75), (-50, -75), (-50, -25), (-50, 25), (-50, 75)];
    walk(&sim, -600.0, 0.0);
    wait(&sim, 9_000);
    assert_eq!(stand((-1.0, 0.0)), rows);
    walk(&sim, -600.0, 60.0);
    wait(&sim, 9_000);
    assert_eq!(stand((0.0, 1.0)), rows);
}

/// Of 374 recorded ones that had stood for more than a second, each followed at another moment: half within 0.8 s and all within 2.5 s.
#[test]
fn minions_follow_their_master_one_by_one() {
    let mut after = Vec::new();
    for seed in 0..12 {
        let sim = five_minions(seed);
        walk(&sim, -600.0, 0.0);
        wait(&sim, 9_000);
        let before = minions(&sim);
        walk(&sim, -2_000.0, 0.0);
        let has_left = |own: &Agent| {
            let was = before.iter().find(|it| it.id == own.id).unwrap();
            own.position != was.position
        };
        let left: Vec<_> = (0..26)
            .map(|_| {
                wait(&sim, 100);
                minions(&sim).iter().filter(|it| has_left(it)).count()
            })
            .collect();
        assert_eq!(left[25], 5, "{left:?}");
        assert!(left.iter().any(|it| (1..5).contains(it)), "{left:?}");
        after.extend((0..5).map(|own| left.iter().filter(|it| **it <= own).count()));
    }
    let early = after.iter().filter(|it| **it <= 8).count();
    assert!((18..=42).contains(&early), "{after:?}");
}

/// Recorded were 5.8% of the attacks, all of them in the first half of the time that an attack takes.
#[test]
fn a_minion_breaks_off_some_attacks_for_another_foe_before_it_has_hit() {
    let attacks: Vec<_> = (0..12)
        .map(|seed| attacks_of_a_minion(100_000, seed))
        .collect();
    let pairs = attacks.iter().flat_map(|it| it.windows(2));
    let between = pairs.map(|it| (it[1].0 - it[0].0, it[0].1 != it[1].1));
    let (early, others): (Vec<_>, Vec<_>) = between.partition(|(time, _)| *time < ms(1_900));
    let is_right = |(time, is_other): &(Duration, bool)| *is_other && *time <= ms(1_100);
    assert!(early.iter().all(is_right), "{early:?}");
    let part = early.len() as f32 / (early.len() + others.len()) as f32;
    assert!((0.02..0.12).contains(&part), "{part} of them");
}

/// How often a minion first attacks the one of two foes that has only this part of its health left, or this armor. Both are as near,
/// and the other one is unhurt and has armor 60.
fn minion_takes_weaker(health: f32, armor: i32) -> usize {
    let takes_wounded = |seed: u64| {
        let foe = |y, armor| {
            let foe = Foe::at(1_000.0, y).health(100_000).notices(0.0);
            foe.fighter(unarmed().armor(armor).speed(0.0))
        };
        let of = |place| if seed % 2 == place { armor } else { 60 };
        let foes = [
            target(Fighter::new(20)),
            foe(100.0, of(0)),
            foe(-100.0, of(1)),
        ];
        let sim = necromancer_with(minion(), foes, seed);
        let wounded = sim.world(|world| {
            let wounded = world.foes()[1 + (seed % 2) as usize].id;
            world.set_health(wounded, health);
            wounded
        });
        kill(&sim, 0..1);
        use_skill(&sim, 1);
        wait(&sim, 8_000);
        let own = minions(&sim)[0].id;
        let first = sim.log().into_iter().find_map(|entry| match entry.what {
            Happened::Attacks { by, target } if by == own => target,
            _ => None,
        });
        first == Some(wounded)
    };
    (0..100).filter(|seed| takes_wounded(*seed)).count()
}

/// Of two foes about as near, the first minion of a group took the one that had lost more health in 85% of 405 recorded choices, when it
/// was at least 15% more.
#[test]
fn minions_prefer_the_more_wounded_of_two_foes_that_are_as_near() {
    let wounded = minion_takes_weaker(0.7, 60);
    assert!((76..=97).contains(&wounded), "{wounded} of 100");
}

/// With as much of everything else, recorded minions took casters 3 times as often as warriors, who have 40 more armor against weapons.
#[test]
fn minions_prefer_foes_with_less_armor() {
    let armored = minion_takes_weaker(1.0, 100);
    assert!((15..=38).contains(&armored), "{armored} of 100");
}

/// It turns away from a foe that lives in one of five attacks, but only after it has attacked it.
#[test]
fn a_minion_does_not_turn_away_before_its_first_attack() {
    let wounded = minion_takes_weaker(0.05, 60);
    assert!(wounded >= 94, "{wounded} of 100");
}

/// The one that is hurt when the last foe dies is well again before the minion sets out, and the other one is hurt instead. How hurt
/// foes are one second after a death told more about 1,024 recorded choices than how hurt they are at that moment.
#[test]
fn minions_choose_by_the_wounds_that_foes_have_when_they_set_out() {
    let takes_later_one = |seed: u64| {
        let foe = |y| {
            let foe = Foe::at(1_100.0, y).health(100_000).notices(0.0);
            foe.fighter(unarmed().armor(60).speed(0.0))
        };
        let first = Foe::at(1_000.0, 0.0).health(1_000).notices(0.0);
        let first = first.fighter(unarmed().armor(60).speed(0.0));
        let foes = [target(Fighter::new(20)), first, foe(-9_000.0), foe(9_000.0)];
        let sim = necromancer_with(minion(), foes, seed);
        kill(&sim, 0..1);
        use_skill(&sim, 1);
        wait(&sim, 8_000);
        let [one, other] = sim.world(|world| [world.foes()[2].id, world.foes()[3].id]);
        sim.world(|world| {
            world.put(one, Position::new(1_100.0, 100.0));
            world.put(other, Position::new(1_100.0, -100.0));
            world.set_health(one, 0.4);
        });
        kill(&sim, 1..2);
        let at = sim.world(|world| world.now());
        wait(&sim, 200);
        sim.world(|world| {
            world.set_health(one, 1.0);
            world.set_health(other, 0.4);
        });
        wait(&sim, 5_000);
        let own = minions(&sim)[0].id;
        let mut later = sim.log().into_iter().filter(|entry| entry.at > at);
        let next = later.find_map(|entry| match entry.what {
            Happened::Attacks { by, target } if by == own => target,
            _ => None,
        });
        next.expect("it attacks one of them") == other
    };
    let later = (0..50).filter(|seed| takes_later_one(*seed)).count();
    assert!(later >= 35, "{later} of 50");
}

/// When a foe was within 350 of a recorded minion that had just walked, it attacked that one, or one hardly further, in 45% of the cases.
#[test]
fn a_minion_on_its_way_turns_to_a_foe_that_is_nearer() {
    let foe = |x, y| {
        Foe::at(x, y)
            .health(100_000)
            .notices(0.0)
            .fighter(unarmed().speed(0.0))
    };
    let turns = |seed: u64| {
        let y = (seed % 8) as f32 * 30.0;
        let foes = [target(unarmed()), foe(2_000.0, y), foe(-4_000.0, 0.0)];
        let sim = necromancer_with(minion(), foes, seed);
        kill(&sim, 0..1);
        sim.world(|world| {
            let first = world.foes()[1].id;
            world.put(first, Position::new(1_800.0, y));
        });
        use_skill(&sim, 1);
        for _ in 0..80 {
            wait(&sim, 100);
            if minions(&sim)
                .first()
                .is_some_and(|it| it.position.x > 1_050.0)
            {
                break;
            }
        }
        let own = minions(&sim)[0].clone();
        let near = Position::new(own.position.x + 200.0, own.position.y - 250.0);
        let other = sim.world(|world| {
            let other = world.foes()[2].id;
            world.put(other, near);
            other
        });
        wait(&sim, 6_000);
        let first = sim.log().into_iter().find_map(|it| match it.what {
            Happened::Attacks { by, target } if by == own.id => target,
            _ => None,
        });
        first == Some(other)
    };
    let turned = (0..40).filter(|seed| turns(*seed)).count();
    assert!((12..=32).contains(&turned), "{turned} of 40");
}

/// Recorded on four maps: 2.0 to 2.4 s after it was raised. Another foe stands right next to it.
#[test]
fn a_minion_does_nothing_right_after_it_was_raised() {
    let near = target(Fighter::new(20).speed(0.0)).notices(0.0);
    let sim = necromancer(minion(), [near.clone(), near]);
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    let own = minions(&sim)[0].id;
    wait(&sim, 10_000);
    let log = sim.log();
    let at =
        |wanted: &dyn Fn(&Happened) -> bool| log.iter().find(|it| wanted(&it.what)).unwrap().at;
    let raised = at(&|it| matches!(it, Happened::SkillUsed { .. }));
    let attacks = at(&|it| matches!(it, Happened::Attacks { by, .. } if *by == own));
    let waits = attacks - raised;
    assert!(waits >= ms(2_000) && waits < ms(3_500), "{waits:?}");
}

/// https://wiki.guildwars.com/wiki/Blood_of_the_Master#Hero_Usage: "when at least two allied minions are below 50% health". In
/// recordings of four maps they did that 107 times while no foe was near. Of 424 uses on twenty maps hardly any was with the second one
/// further away than 2,500.
#[test]
fn heroes_heal_minions_between_fights_when_two_are_below_half() {
    let heals_at = |parts: [f32; 2], away: f32| {
        let servant = Minion::new(unarmed(), 100_000, 144.0);
        let raise = Deed::new(Does::Spawn(servant), To::Own);
        let both = [raise.clone(), raise];
        let raise = SimSkill::new(1, Effect::Nothing).does(SkillKind::Spell, Aim::Own, both);
        let heal = Deed::new(Does::HealUndead(10), To::Own);
        let heal = SimSkill::new(2, Effect::Nothing).does(SkillKind::Spell, Aim::Own, [heal]);
        let asleep = Foe::at(4_500.0, 0.0).notices(0.0);
        let sim = Scenario::new(field().foe(asleep))
            .player(mage([raise.recharge(LONG)]))
            .hero(HeroId(1), mage([heal.recharge(ms(2_000))]))
            .start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let slot = SkillSlot::new(1).unwrap();
        let raise = Command::UseSkill { slot, target: None };
        session.send(raise).unwrap();
        wait(&sim, 2_000);
        let all = minions(&sim).into_iter().zip(parts);
        assert_eq!(all.len(), 2);
        for _ in 0..600 {
            sim.world(|world| {
                for (minion, part) in all.clone() {
                    world.set_health(minion.id, part);
                    if away > 0.0 {
                        world.put(minion.id, Position::new(0.0, away));
                    }
                }
            });
            wait(&sim, 100);
        }
        let log = sim.log().into_iter();
        log.filter(|it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == 2))
            .count()
    };
    assert_eq!(heals_at([0.55, 0.2], 0.0), 0);
    assert!(heals_at([0.45, 0.45], 0.0) > 0);
    assert!(heals_at([0.45, 0.45], 2_000.0) > 0);
    assert_eq!(heals_at([0.45, 0.45], 2_700.0), 0);
}

/// Recorded ritualists and monks took any skill that was ready, also with somebody of their group hurt.
#[test]
fn foes_do_not_heal_before_all_else() {
    let heals_first = (0..200).filter(|&seed| {
        let heal = SimSkill::new(1, Effect::Nothing)
            .range(1_000.0)
            .recharge(LONG);
        let heal = heal.does(
            SkillKind::Spell,
            Aim::Ally,
            [Deed::new(Does::Heal(50), To::Target)],
        );
        let hurt_one = Foe::at(900.0, 0.0).health(1_000).in_group(1);
        let healer = Foe::at(950.0, 0.0).in_group(1).reach(1_000.0);
        let healer = healer.fighter(unarmed().energy(50)).skill(heal);
        let map = field()
            .foe(hurt_one.reach(10.0).fighter(unarmed().speed(0.0)))
            .foe(healer.skill(spell(2, fire(2)).recharge(LONG)));
        let sim = Scenario::new(map).player(mage([])).seed(seed).start();
        sim.world(|world| world.set_health(world.foes()[0].id, 0.3));
        wait(&sim, 20_000);
        let mut log = sim.log().into_iter();
        let first = log.find_map(|it| match it.what {
            Happened::SkillUsed { skill, .. } => Some(skill.0),
            _ => None,
        });
        first == Some(1)
    });
    let part = heals_first.count() as f32 / 200.0;
    assert!((0.38..0.62).contains(&part), "{part}");
}

/// Two minions attack the same foe when it dies. After 504 recorded deaths, those who had attacked the foe set out for the next one
/// within 0.1 s of each other.
#[test]
fn minions_move_on_together_after_their_foe_died() {
    let still = |x| {
        let foe = Foe::at(x, 0.0).health(1_000).notices(0.0);
        foe.fighter(unarmed().armor(60).speed(0.0))
    };
    let corpse = || target(Fighter::new(20));
    let foes = [corpse(), corpse(), still(1_300.0), still(2_000.0)];
    let sim = necromancer(minion(), foes);
    kill(&sim, 0..2);
    for _ in 0..2 {
        use_skill(&sim, 1);
        wait(&sim, 2_000);
    }
    wait(&sim, 6_000);
    let before = minions(&sim);
    assert_eq!(before.len(), 2);
    kill(&sim, 0..3);
    let has_left = |own: &Agent| {
        let was = before.iter().find(|it| it.id == own.id).unwrap();
        own.position.distance_to(was.position) > 40.0
    };
    let left: Vec<_> = (0..30)
        .map(|_| {
            wait(&sim, 100);
            minions(&sim).iter().filter(|it| has_left(it)).count()
        })
        .collect();
    assert_eq!(left[0], 0, "{left:?}");
    assert_eq!(left.last(), Some(&2), "{left:?}");
    let on_the_way = left.iter().filter(|&&it| it == 1).count();
    assert!(on_the_way <= 1, "{left:?}");
}

/// When two recorded minions beside each other chose at the same time and another foe was as good, as all are here, they took the same one
/// in 67% of 1,313 cases.
#[test]
fn minions_beside_each_other_choose_the_same_foe() {
    let still = |x, y| {
        let foe = Foe::at(x, y).health(100_000).notices(0.0);
        foe.fighter(unarmed().armor(60).speed(0.0))
    };
    let chose_the_same = |seed| {
        let corpse = || target(Fighter::new(20));
        let foes = [corpse(), corpse(), still(1_300.0, 0.0)];
        let later = [still(-9_000.0, 0.0), still(-9_000.0, 500.0)];
        let sim = necromancer_with(minion(), foes.into_iter().chain(later), seed);
        kill(&sim, 0..2);
        for _ in 0..2 {
            use_skill(&sim, 1);
            wait(&sim, 2_000);
        }
        wait(&sim, 6_000);
        sim.world(|world| {
            let later: Vec<_> = world.foes()[3..].iter().map(|foe| foe.id).collect();
            // Near enough, so that they do not think again on the way
            world.put(later[0], Position::new(1_300.0, 400.0));
            world.put(later[1], Position::new(1_300.0, -400.0));
        });
        kill(&sim, 0..3);
        let at = sim.world(|world| world.now());
        wait(&sim, 6_000);
        let next = |own: &Agent| {
            let log = sim.log().into_iter().filter(|entry| entry.at > at);
            log.filter_map(|entry| match entry.what {
                Happened::Attacks { by, target } if by == own.id => target,
                _ => None,
            })
            .next()
        };
        let next: Vec<_> = minions(&sim).iter().map(next).collect();
        assert_eq!(next.len(), 2);
        next[0] == next[1]
    };
    let same = (0..200).filter(|seed| chose_the_same(*seed)).count();
    assert!((115..=155).contains(&same), "{same} of 200");
}

/// After 531 recorded deaths of the last foe, its minions went back to their master 0.4 s later in the middle.
#[test]
fn a_minion_goes_back_at_once_when_its_last_foe_died() {
    let goes_back = |seed| {
        let foe = Foe::at(1_300.0, 0.0).health(1_000).notices(0.0);
        let foe = foe.fighter(unarmed().armor(60).speed(0.0));
        let sim = necromancer_with(minion(), [target(Fighter::new(20)), foe], seed);
        kill(&sim, 0..1);
        use_skill(&sim, 1);
        wait(&sim, 10_000);
        assert!(!hurt(&sim, Who::Foe).is_empty());
        let from_master = || minions(&sim)[0].position.x;
        let before = from_master();
        kill(&sim, 0..2);
        wait(&sim, 800);
        from_master() < before - 40.0
    };
    // 0.4 s until it sets out, and 0.14 s for the way
    let back = (0..200).filter(|seed| goes_back(*seed)).count();
    assert!(back > 100, "{back} of 200");
}

/// Where a minion is 8 s after its foe at `last` died, with another foe in the fight at `next`. Its master stands at 0.
fn minion_after(last: f32, next: f32, seed: u64) -> f32 {
    let foe = |x| {
        let foe = Foe::at(x, 0.0).health(1_000).notices(5_000.0);
        foe.reach(5_000.0).fighter(unarmed().armor(60).speed(0.0))
    };
    let foes = [target(Fighter::new(20)), foe(last), foe(next)];
    let sim = necromancer_with(minion(), foes, seed);
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 10_000);
    let before = minions(&sim)[0].position.x;
    assert!((before - last).abs() < 200.0, "{before} with {seed}");
    kill(&sim, 0..2);
    wait(&sim, 8_000);
    minions(&sim)[0].position.x
}

/// In the recordings 84% of 766 did not go for a foe that was more than 1,250 from them and from their master.
#[test]
fn a_minion_leaves_a_foe_alone_that_is_far_from_it_and_its_master() {
    for seed in 0..10 {
        let at = minion_after(1_000.0, 2_350.0, seed);
        assert!(at < 600.0, "{at} with {seed}");
    }
}

#[test]
fn a_minion_goes_for_a_far_foe_that_is_near_its_master() {
    for seed in 0..10 {
        let at = minion_after(1_000.0, -1_100.0, seed);
        assert!(at < -400.0, "{at} with {seed}");
    }
}

/// It takes 0.1 to 2.4 s before it attacks the next one, whenever the last one died.
#[test]
fn a_minion_looks_around_after_its_foe_died() {
    let attacks = attacks_of_a_minion(1, 0);
    let [(first, one), (second, other), ..] = attacks[..] else {
        panic!("{attacks:?}");
    };
    assert_ne!(one, other);
    // Its first hit lands in less than half of the 2 s that an attack takes
    let waits = second - first;
    assert!(waits > ms(800) && waits < ms(3_700), "{waits:?}");
}

/// The two streets are joined by a bridge at x = 600 to 800, which is another plane.
#[test]
fn foes_walk_around_walls_and_over_bridges() {
    let ground = Ground::drawn(&["####", "....", "####"])
        .plane(&["....", "...#", "...."])
        .joined(
            (0, Position::new(700.0, 200.0)),
            (1, Position::new(700.0, 200.0)),
        )
        .joined(
            (0, Position::new(700.0, 400.0)),
            (1, Position::new(700.0, 400.0)),
        );
    let weapon = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
    let foe = Foe::at(100.0, 500.0).reach(100.0).fighter(weapon);
    let map = Map::explorable(MapId(1), Position::new(100.0, 100.0))
        .ground(ground)
        .foe(foe);
    let sim = Scenario::new(map).player(mage([])).start();
    let mut was_on_bridge = false;
    for _ in 0..80 {
        wait(&sim, 100);
        let foe = sim.world(|world| world.foes()[0].clone());
        let Position { x, y } = foe.position;
        if y > 201.0 && y < 399.0 {
            assert!((600.0..=800.0).contains(&x), "{x}, {y}");
            assert_eq!(foe.plane, 1);
            was_on_bridge = true;
        } else if !(200.0..=400.0).contains(&y) {
            assert_eq!(foe.plane, 0, "{x}, {y}");
        }
    }
    assert!(was_on_bridge);
    assert!(!hurt(&sim, Who::Party).is_empty());
}

/// The foe is 1,490 from the player, which is near enough to fight it, but too far for a hero who has to stand beside it.
#[test]
fn heroes_go_back_to_a_player_who_is_too_far_away() {
    let foe = target(Fighter::new(20).speed(0.0)).notices(5_000.0);
    let map = Map::explorable(MapId(1), Position::new(-590.0, 0.0)).foe(foe);
    let sim = Scenario::new(map)
        .player(mage([]))
        .hero(HeroId(1), mage([]).reach(100.0))
        .start();
    call(&sim);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let mut furthest = 0.0_f32;
    for _ in 0..200 {
        session.sleep(ms(100)).unwrap();
        let agents = session.agents().unwrap();
        let hero = agents.iter().filter(|it| it.allegiance == Allegiance::Team);
        let x = hero.map(|it| it.position.x).fold(f32::MIN, f32::max);
        furthest = furthest.max(x + 590.0);
    }
    // It walks 290 in a second, and thinks several times in it
    assert!((1_200.0..1_400.0).contains(&furthest), "{furthest}");
}

/// Level 20 against armor 100: half of the 100. Only the spirits of whoever uses the skill get half of that.
#[test]
fn spirits_have_armor_100_and_only_ones_own_are_protected() {
    let hits = |is_of_player: bool| {
        let stay = Stay::new(LONG).gives(Gives::LessDamage(50));
        let protect = SimSkill::new(3, Effect::Nothing).activation(ms(500)).does(
            SkillKind::Other,
            Aim::Own,
            [Deed::new(Does::Leaves(stay), To::Spirits(1_000.0))],
        );
        let around = To::FoesAround {
            range: 2_000.0,
            with_target: true,
            most: None,
        };
        let storm = SimSkill::new(2, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(4_000))
            .recharge(LONG)
            .does(SkillKind::Spell, Aim::Foe, [Deed::new(fire(100), around)]);
        let foe = Foe::at(900.0, 0.0)
            .reach(1_000.0)
            .fighter(unarmed().energy(50))
            .skill(storm);
        let ritual = ritual(1, Spirit::new(10, LONG));
        let (own, of_hero) = match is_of_player {
            true => (vec![ritual, protect], vec![]),
            false => (vec![ritual], vec![protect]),
        };
        let sim = Scenario::new(field().foe(foe))
            .player(mage(own))
            .hero(HeroId(1), mage(of_hero))
            // With this luck the foe uses its skill in time
            .seed(3)
            .start();
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        if is_of_player {
            use_skill(&sim, 2);
        }
        wait(&sim, 4_000);
        let hits = hurt(&sim, Who::Spirit);
        hits.into_iter()
            .filter(|points| *points > 0.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(hits(true), [25.0]);
    assert_eq!(hits(false), [50.0]);
}

/// Vapor Blade costs 5 points of Overcast, which are gone after 15 seconds.
#[test]
fn some_skills_do_more_while_overcast() {
    let more = [Deed::new(Does::Damage(70, None), To::Target).only_if(OnlyIf::Overcast)];
    let overcasts = SimSkill::real(SkillId(866), 12, Effect::Nothing).unwrap();
    let overcasts = overcasts.does(SkillKind::Spell, Aim::Foe, []);
    let other = spell(1, fire(0)).does(SkillKind::Spell, Aim::Foe, more);
    let hits = |waits| {
        let sim = Scenario::new(field().foe(target(unarmed())))
            .player(mage([overcasts.clone(), other.clone()]))
            .start();
        use_skill(&sim, 1);
        wait(&sim, waits);
        use_skill(&sim, 2);
        wait(&sim, 2_000);
        hurt(&sim, Who::Foe).contains(&70.0)
    };
    assert!(hits(6_000));
    assert!(!hits(20_000));
}

#[test]
fn some_skills_do_more_with_more_energy_than_the_foe() {
    let hits = |energy| {
        let more = [Deed::new(Does::Damage(70, None), To::Target).only_if(OnlyIf::MoreEnergy)];
        let skill = spell(1, fire(0)).does(SkillKind::Spell, Aim::Foe, more);
        let foe = target(unarmed().energy(energy));
        let sim = Scenario::new(field().foe(foe))
            .player(mage([skill]))
            .start();
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        hurt(&sim, Who::Foe).contains(&70.0)
    };
    assert!(hits(50));
    assert!(!hits(200));
}

fn minion() -> Minion {
    let fighter = Fighter::new(20).armor(60);
    let fighter = fighter.weapon((7, 7), DamageKind::Physical, ms(2_000));
    Minion::new(fighter, 100, 600.0)
}

/// Raises minions with its first skill. The foes are far apart and asleep.
fn necromancer(minion: Minion, foes: impl IntoIterator<Item = Foe>) -> Sim {
    necromancer_with(minion, foes, 0)
}

fn necromancer_with(minion: Minion, foes: impl IntoIterator<Item = Foe>, seed: u64) -> Sim {
    let raise = SimSkill::new(1, Effect::Nothing)
        .activation(ms(500))
        .recharge(ms(1_000))
        .does(
            SkillKind::Spell,
            Aim::Own,
            [Deed::new(Does::Raise(minion), To::Own)],
        );
    let map = foes.into_iter().fold(field(), Map::foe);
    let scenario = Scenario::new(map).player(mage([raise]));
    scenario.seed(seed).start()
}

fn minions(sim: &Sim) -> Vec<Agent> {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    let agents = session.agents().unwrap().into_iter();
    agents
        .filter(|agent| agent.allegiance == Allegiance::Minion && !agent.is_dead())
        .collect()
}

fn kill(sim: &Sim, foes: std::ops::Range<usize>) {
    sim.world(|world| {
        for foe in &world.foes()[foes] {
            world.kill(foe.id);
        }
    });
}

/// It stands far from the player, next to a corpse, and uses this skill once.
fn raised_by_a_foe(minion: Minion, player: Character) -> Sim {
    let raise = SimSkill::new(1, Effect::Nothing)
        .activation(ms(500))
        .recharge(LONG)
        .does(
            SkillKind::Spell,
            Aim::Own,
            [Deed::new(Does::Raise(minion), To::Own)],
        );
    let master = Foe::at(1_300.0, 0.0)
        .health(1_000)
        .reach(1_300.0)
        .notices(1_500.0)
        .fighter(unarmed().energy(100).speed(0.0))
        .skill(raise);
    let map = field()
        .foe(target(Fighter::new(20)).notices(0.0))
        .foe(master);
    let sim = Scenario::new(map).player(player).start();
    kill(&sim, 0..1);
    // Foes choose by chance between a skill and an attack
    wait(&sim, 20_000);
    sim
}

/// Bone fiends of foes shoot at the party, and are neither a foe that has to be killed nor on the side of the player.
#[test]
fn foes_raise_minions_that_attack_the_party() {
    let sim = raised_by_a_foe(minion().count(2), mage([]));
    assert!(hurt(&sim, Who::Party).contains(&7.0));
    assert!(minions(&sim).is_empty());
    let fighting = sim.world(|world| world.fighting());
    let count = |who| fighting.iter().filter(|(it, ..)| *it == who).count();
    assert_eq!((count(Who::MinionOfFoe), count(Who::Foe)), (2, 1));
    assert_eq!(sim.world(|world| world.foes().len()), 2);
}

/// The corpse of a shambling horror becomes a jagged horror, but only as long as there is a master.
#[test]
fn a_minion_can_leave_another_one() {
    let left = |master_dies: bool| {
        let second = Does::Spawn(minion());
        let first = minion().stays(Stay::new(LONG).on(When::Dies, Deed::new(second, To::Holder)));
        let sim = raised_by_a_foe(first, mage([]));
        let of_foes = || {
            let all = sim.world(|world| world.fighting());
            let all = all.into_iter().filter(|(who, ..)| *who == Who::MinionOfFoe);
            all.map(|(_, _, agent, _)| agent.id).collect::<Vec<_>>()
        };
        let first = of_foes();
        assert_eq!(first.len(), 1);
        if master_dies {
            kill(&sim, 1..2);
        }
        sim.world(|world| world.kill(first[0]));
        wait(&sim, 3_000);
        let last = of_foes();
        assert!(!last.contains(&first[0]));
        last.len()
    };
    assert_eq!(left(false), 1);
    assert_eq!(left(true), 0);
}

/// A second flesh golem takes the place of the first one, although there is room for two minions.
#[test]
fn some_minions_can_only_be_there_once() {
    let count = |minion: Minion| {
        let foes = [target(Fighter::new(20)), target(Fighter::new(20))];
        let sim = necromancer(minion, foes);
        kill(&sim, 0..2);
        for _ in 0..2 {
            use_skill(&sim, 1);
            wait(&sim, 2_000);
        }
        minions(&sim).len()
    };
    assert_eq!(count(minion()), 2);
    assert_eq!(count(minion().only_one()), 1);
}

/// Vampiric horrors: the master gets the health that they take.
#[test]
fn a_minion_can_heal_its_master_with_what_it_takes() {
    let heals =
        Deed::new(Does::Heal(0), To::Own).for_each(Each::Percent(100), Per::DamageDealt, None);
    let health_after = |minion: Minion| {
        // Their blows do nothing, so whom they go for does not change the health of the master
        let unarmed = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
        let foes = [target(unarmed.clone()), target(unarmed)];
        let sim = necromancer(minion, foes);
        kill(&sim, 0..1);
        sim.world(|world| {
            let me = world.player().unwrap().id;
            world.set_health(me, 0.2);
        });
        use_skill(&sim, 1);
        // The foe may go past the minion to the master, and the minion has to come after it
        wait(&sim, 10_000);
        sim.world(|world| world.player().unwrap().health)
    };
    let with = health_after(minion().stays(Stay::new(LONG).on(When::Hits, heals)));
    assert!(with > health_after(minion()), "{with}");
}

#[test]
fn each_corpse_gives_one_minion_and_some_foes_leave_none() {
    let raised = |foe: Foe, is_dead: bool| {
        let sim = necromancer(minion(), [foe]);
        if is_dead {
            kill(&sim, 0..1);
        }
        for _ in 0..2 {
            use_skill(&sim, 1);
            wait(&sim, 2_000);
        }
        minions(&sim).len()
    };
    let foe = || target(Fighter::new(20));
    assert_eq!(raised(foe(), true), 1);
    assert_eq!(raised(foe(), false), 0);
    assert_eq!(raised(foe().no_corpse(), true), 0);
}

/// Corpses of the party count as well, and whoever dies again leaves a new one.
#[test]
fn a_fallen_hero_gives_a_minion_after_each_death() {
    let spell = |id, aim, what, to| {
        SimSkill::new(id, Effect::Nothing)
            .activation(ms(500))
            .recharge(ms(1_000))
            .does(SkillKind::Spell, aim, [Deed::new(what, to)])
    };
    let raise = spell(1, Aim::Own, Does::Raise(minion()), To::Own);
    let revive = Does::Revive {
        health: Some(50),
        energy: 50,
    };
    let revive = spell(2, Aim::DeadAlly, revive, To::Target);
    let sim = Scenario::new(field().foe(target(unarmed()).notices(0.0)))
        .player(mage([raise, revive]))
        .hero(HeroId(1), mage([]))
        .start();
    let hero = sim.world(|world| world.heroes()[0].id);
    let raised = || {
        for _ in 0..2 {
            use_skill(&sim, 1);
            wait(&sim, 2_000);
        }
        minions(&sim).len()
    };
    assert_eq!(raised(), 0);
    sim.world(|world| world.kill(hero));
    assert_eq!(raised(), 1);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let slot = SkillSlot::new(2).unwrap();
    let target = Some(hero);
    session.send(Command::UseSkill { slot, target }).unwrap();
    wait(&sim, 2_000);
    assert!(!sim.world(|world| world.heroes()[0].is_dead()));
    sim.world(|world| world.kill(hero));
    assert_eq!(raised(), 2);
}

/// Fleshy foes lie there for 45 seconds, and bosses until the end.
#[test]
fn corpses_disappear_but_not_those_of_bosses() {
    let raised = |foe: Foe, after: u64| {
        let sim = necromancer(minion(), [foe, target(Fighter::new(20)).notices(0.0)]);
        kill(&sim, 0..1);
        wait(&sim, after);
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        minions(&sim).len()
    };
    let foe = || target(Fighter::new(20));
    assert_eq!(raised(foe(), 40_000), 1);
    assert_eq!(raised(foe(), 50_000), 0);
    assert_eq!(raised(foe().boss(), 50_000), 1);
}

/// The foe is 900 away from the player.
#[test]
fn a_foe_that_explodes_hurts_those_near_it_when_it_dies() {
    let lost = |range: f32| {
        let foe = target(Fighter::new(24).explodes(90, range));
        let sim = Scenario::new(field().foe(foe))
            .player(mage([spell(1, fire(1))]))
            .start();
        wait(&sim, 1_000);
        assert_eq!(hurt(&sim, Who::Party), []);
        kill(&sim, 0..1);
        wait(&sim, 5_000);
        hurt(&sim, Who::Party)
    };
    assert_eq!(lost(5_000.0), [90.0]);
    assert_eq!(lost(100.0), []);
}

#[test]
fn the_oldest_minion_dies_when_there_are_too_many() {
    let foe = || target(Fighter::new(20));
    let sim = necromancer(minion().most(2), [foe(), foe(), foe()]);
    kill(&sim, 0..3);
    let mut seen = Vec::new();
    for _ in 0..3 {
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        let ids: Vec<AgentId> = minions(&sim).iter().map(|it| it.id).collect();
        seen.push(ids);
    }
    assert_eq!(seen[1].len(), 2);
    assert_eq!(seen[2].len(), 2);
    assert!(!seen[2].contains(&seen[0][0]), "{seen:?}");
}

/// One arrow is 2 points a second: 40 of the 100 in the first 20 seconds, and then 4 points a second for 15 more.
#[test]
fn a_minion_loses_health_faster_and_faster() {
    let sim = necromancer(minion(), [target(Fighter::new(20))]);
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 34_000);
    assert_eq!(minions(&sim).len(), 1);
    wait(&sim, 3_000);
    assert_eq!(minions(&sim).len(), 0);
}

#[test]
fn a_minion_fights_foes_and_they_fight_it() {
    let corpse = target(Fighter::new(20));
    let fighter = Fighter::new(20).weapon((9, 9), DamageKind::Physical, ms(1_000));
    let other = Foe::at(1_300.0, 0.0)
        .health(1_000)
        .reach(1_000.0)
        .notices(800.0)
        .fighter(fighter.armor(60));
    let sim = necromancer(minion(), [corpse, other]);
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 10_000);
    assert!(hurt(&sim, Who::Foe).contains(&7.0));
    assert!(hurt(&sim, Who::Minion).contains(&9.0));
}

/// Characters would do 40 x 1.41 = 57 with each of these. Minions do 1.41 times what they would have done, so 14 to 57.
#[test]
fn a_critical_hit_of_a_minion_is_not_always_its_strongest() {
    let fighter = Fighter::new(20).weapon((10, 40), DamageKind::Physical, ms(1_000));
    let strong = Minion::new(fighter.criticals(100, 0), 1_000, 600.0);
    let other = target(Fighter::new(20).armor(60)).health(5_000);
    let sim = necromancer(strong, [target(Fighter::new(20)), other]);
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 20_000);
    let hits = hurt(&sim, Who::Foe);
    assert!(hits.iter().any(|it| *it < 50.0), "{hits:?}");
    assert!(hits.iter().all(|it| *it >= 14.0), "{hits:?}");
}

/// 20 more armor than 60 leave 28 of 40 points.
#[test]
fn consumables_of_the_master_help_its_minion_too() {
    let tough = Minion::new(Fighter::new(20).armor(60), 1_000, 600.0);
    let hit_on = |armor| {
        let raise = SimSkill::new(1, Effect::Nothing).activation(ms(500)).does(
            SkillKind::Spell,
            Aim::Own,
            [Deed::new(Does::Raise(tough.clone()), To::Own)],
        );
        let foe = Foe::at(1_300.0, 0.0).reach(1_000.0).notices(800.0);
        let fighter = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_000));
        let map = field()
            .foe(target(Fighter::new(20)))
            .foe(foe.fighter(fighter));
        let master = unarmed().lent_armor(armor);
        let sim = Scenario::new(map)
            .player(mage([raise]).fighter(master))
            .start();
        kill(&sim, 0..1);
        use_skill(&sim, 1);
        wait(&sim, 4_000);
        (
            minions(&sim)[0].max_health,
            hurt(&sim, Who::Minion).first().copied(),
        )
    };
    assert_eq!(hit_on(0), (1_000, Some(40.0)));
    // 40 x 2^(-20 / 40)
    assert_eq!(hit_on(20), (1_000, Some(28.0)));
}

/// Its master attacks the foe at 2,300, but the one at 1,200 is much nearer to the minion.
#[test]
fn a_minion_attacks_a_near_foe_and_not_the_one_of_its_master() {
    let foe = |x| {
        let foe = Foe::at(x, 0.0)
            .health(1_000)
            .notices(5_000.0)
            .reach(5_000.0);
        foe.fighter(unarmed().armor(60).speed(0.0))
    };
    let sim = necromancer(
        minion(),
        [target(Fighter::new(20)), foe(1_200.0), foe(2_300.0)],
    );
    kill(&sim, 0..1);
    use_skill(&sim, 1);
    wait(&sim, 700);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let ids = sim.world(|world| [world.foes()[1].id, world.foes()[2].id]);
    session.send(Command::Attack(ids[1])).unwrap();
    wait(&sim, 5_000);
    let log = sim.log().into_iter();
    let hit: Vec<AgentId> = log
        .filter_map(|entry| match entry.what {
            Happened::Hurt {
                target,
                points: 7.0,
                ..
            } => Some(target),
            _ => None,
        })
        .collect();
    assert!(!hit.is_empty());
    assert!(hit.iter().all(|id| *id == ids[0]), "{hit:?}");
}

/// A foe that only uses this one skill, on the party.
fn caster(skill: SimSkill) -> Foe {
    Foe::at(900.0, 0.0)
        .health(1_000)
        .reach(1_000.0)
        .fighter(unarmed().armor(60).energy(50))
        .skill(skill)
}

fn hex(id: u32, stay: Stay) -> SimSkill {
    at_foe(id, SkillKind::Hex, Does::Leaves(stay)).activation(ms(250))
}

/// Mistrust: the next spell does nothing to the party, and hurts the caster. The one after it works again.
#[test]
fn a_hex_lets_only_the_next_spell_fail() {
    let harm = Deed::new(Does::Damage(40, None), To::Target);
    let mistrust = Stay::new(LONG)
        .gives(Gives::SpellFails)
        .on(When::SpellFailed, harm);
    let foe = caster(
        spell(1, fire(100))
            .activation(ms(2_000))
            .recharge(ms(5_000)),
    );
    let sim = Scenario::new(field().foe(foe))
        .player(mage([hex(2, mistrust)]))
        .start();
    use_skill(&sim, 1);
    let until_hurt = || {
        for _ in 0..60 {
            if !hurt(&sim, Who::Foe).is_empty() {
                break;
            }
            wait(&sim, 500);
        }
    };
    until_hurt();
    assert_eq!(hurt(&sim, Who::Foe), [40.0]);
    assert!(hurt(&sim, Who::Party).is_empty());
    wait(&sim, 30_000);
    assert!(hurt(&sim, Who::Party).contains(&100.0));
    assert_eq!(hurt(&sim, Who::Foe), [40.0]);
}

/// Panic does something to the others nearby each time that the hexed foe has used a skill, but not to itself.
#[test]
fn a_hex_can_wait_for_skills_and_reach_the_others_nearby() {
    let others = To::FoesAround {
        range: 240.0,
        with_target: false,
        most: None,
    };
    let panic = Stay::new(LONG).on(When::UsesSkill, Deed::new(Does::Damage(30, None), others));
    // It stays there, also when the first one wakes it
    let near = Foe::at(950.0, 0.0).health(777).notices(0.0);
    let far = Foe::at(4_800.0, 0.0).health(888).notices(0.0);
    let foe = caster(spell(1, fire(100)).activation(ms(2_000)).recharge(LONG));
    let map = field()
        .foe(foe)
        .foe(near.fighter(unarmed().armor(60).speed(0.0)));
    let map = map.foe(far.fighter(unarmed().armor(60)));
    let sim = Scenario::new(map).player(mage([hex(2, panic)])).start();
    use_skill(&sim, 1);
    wait(&sim, 30_000);
    assert_eq!(hurt(&sim, Who::Party), [100.0]);
    assert_eq!(hurt(&sim, Who::Foe), [30.0]);
}

/// Cry of Frustration stops skills and hurts those who used one: what they did before the skill counts, not after it. Spiritual
/// Pain hurts others only if they are spirits or minions.
#[test]
fn some_effects_only_reach_those_who_do_or_are_something() {
    let hits = |against| {
        let all = |with_target| To::FoesAround {
            range: 240.0,
            with_target,
            most: None,
        };
        let stop = Deed::new(Does::Interrupt { only_spells: false }, all(true));
        let harm = Deed::new(Does::Damage(50, None), all(true)).against(against);
        let cry = SimSkill::new(2, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(250))
            .does(SkillKind::Spell, Aim::Foe, [stop, harm]);
        let busy = spell(1, fire(100)).activation(ms(20_000)).recharge(LONG);
        // The other one brings it into the fight, and it stays where it is
        let idle = Foe::at(950.0, 0.0).health(1_000).reach(1_000.0);
        let map = field()
            .foe(caster(busy))
            .foe(idle.fighter(unarmed().armor(60)));
        let sim = Scenario::new(map).player(mage([cry])).start();
        wait(&sim, 10_000);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        hurt(&sim, Who::Foe).len()
    };
    assert_eq!(hits(vec![]), 2);
    assert_eq!(hits(vec![Against::Casting]), 1);
    assert_eq!(hits(vec![Against::Summoned]), 0);
}

/// The Spirit of Portals holds a rift: https://wiki.guildwars.com/wiki/Spirit_of_Portals. Spiritual Pain hurts it more, conditions do nothing to
/// it, and its own hits took 0 to 5 points in a recording.
#[test]
fn a_foe_can_be_a_spirit() {
    let lost = |is_spirit: bool| {
        let harm = Deed::new(Does::Damage(50, None), To::Target);
        let harm = harm.against(vec![Against::Summoned]);
        let bleeds = Stay::condition(Condition::Bleeding, ms(20_000));
        let bleeds = Deed::new(Does::Leaves(bleeds), To::Target);
        let pain = SimSkill::new(2, Effect::Nothing)
            .range(1_000.0)
            .activation(ms(250))
            .recharge(LONG)
            .does(SkillKind::Spell, Aim::Foe, [harm, bleeds]);
        let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
        let foe = foe.fighter(unarmed().armor(60).speed(0.0));
        let foe = match is_spirit {
            true => foe.spirit(2),
            false => foe,
        };
        let sim = Scenario::new(field().foe(foe)).player(mage([pain])).start();
        use_skill(&sim, 1);
        wait(&sim, 10_000);
        let hits = hurt(&sim, Who::Party);
        assert_eq!(hits.contains(&2.0), is_spirit, "{hits:?}");
        let health = || sim.world(|world| world.foes()[0].health);
        let lost = 1_000.0 - health() * 1_000.0;
        // As recorded, its body still lies there for a while
        sim.world(|world| world.kill(world.foes()[0].id));
        wait(&sim, 5_000);
        assert!(sim.world(|world| world.foes()[0].is_dead()));
        lost
    };
    assert_eq!(lost(true), 50.0);
    // 3 arrows for about 9 s
    let bled = lost(false);
    assert!((40.0..65.0).contains(&bled), "{bled}");
}

/// 24 more armor let through 66 of 100, but only those who stand still have it.
#[test]
fn armor_for_standing_still_does_not_help_while_walking() {
    let try_out = |walks: bool, seed: u64| {
        let stay = Stay::new(LONG).gives(Gives::ArmorStanding(24));
        let shout = SimSkill::new(1, Effect::Nothing).does(
            SkillKind::Other,
            Aim::Own,
            [Deed::new(Does::Leaves(stay), To::Party(1_000.0))],
        );
        // Slow, so that the shout always comes first
        let blow = spell(2, fire(100)).activation(ms(1_000)).recharge(LONG);
        let sim = Scenario::new(field().foe(caster(blow)))
            .player(mage([shout]))
            .seed(seed)
            .start();
        use_skill(&sim, 1);
        if walks {
            let session = Session::new(&sim, Control::new(), 1, |_| {});
            let far = Position::new(-9_000.0, 0.0);
            session.send(Command::Move(far)).unwrap();
        }
        wait(&sim, 6_000);
        hurt(&sim, Who::Party)
    };
    // Not every foe begins with its skill, and then the player is gone
    let hits = |walks| {
        let mut tries = (0..20).map(|seed| try_out(walks, seed));
        tries.find(|hits| !hits.is_empty()).unwrap()
    };
    assert_eq!(hits(false), [66.0]);
    assert_eq!(hits(true), [100.0]);
}

#[test]
fn whoever_makes_a_spirit_gets_what_waits_for_it() {
    let energy = |is_there: bool| {
        let gain = Deed::new(Does::GainEnergy(6), To::Own);
        let stay = Stay::new(LONG).on(When::Creates, gain);
        let boon = SimSkill::new(1, Effect::Nothing).energy(0).does(
            SkillKind::Enchantment,
            Aim::Own,
            [Deed::new(Does::Leaves(stay), To::Own)],
        );
        let own = [boon, ritual(2, Spirit::new(10, LONG)).energy(50)];
        let sim = Scenario::new(field().foe(target(unarmed())))
            .player(mage(own))
            .start();
        if is_there {
            use_skill(&sim, 1);
        }
        wait(&sim, 3_000);
        use_skill(&sim, 2);
        wait(&sim, 1_000);
        sim.world(|world| world.player().unwrap().energy * 100.0)
    };
    let more = energy(true) - energy(false);
    assert!((5.9..6.1).contains(&more), "{more}");
}

/// Blood Bond: the hex is on the foe, and its attacker gets the health.
#[test]
fn whoever_hits_a_foe_with_such_a_hex_is_healed() {
    let left = |is_there: bool| {
        let heal = Deed::new(Does::Heal(20), To::Target);
        let hex = Does::Leaves(Stay::new(LONG).on(When::Struck, heal));
        let hurts = SimSkill::new(2, Effect::Nothing).does(
            SkillKind::Other,
            Aim::Own,
            [Deed::new(Does::LoseHealth(300), To::Own)],
        );
        let sim = Scenario::new(field().foe(target(unarmed())))
            .player(mage([at_foe(1, SkillKind::Hex, hex), hurts]).reach(1_000.0))
            .start();
        use_skill(&sim, 2);
        wait(&sim, 500);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let foe = sim.world(|world| world.foes()[0].id);
        if is_there {
            use_skill(&sim, 1);
            wait(&sim, 1_500);
        }
        session.send(Command::Attack(foe)).unwrap();
        wait(&sim, 5_000);
        sim.world(|world| world.player().unwrap().health * 500.0)
    };
    let more = left(true) - left(false);
    assert!(more >= 40.0, "{more}");
}

/// Weapon of Shadow: who attacks in vain has not struck anybody.
#[test]
fn an_attack_that_is_blocked_does_not_set_off_what_waits_for_a_strike() {
    let hits = |blocks: u32| {
        let deed = Deed::new(Does::LoseHealth(20), To::Target);
        let stay = Stay::new(LONG).on(When::Struck, deed);
        let stay = Does::Leaves(stay.gives(Gives::Block(blocks)));
        let sim = Scenario::new(field().foe(target(unarmed())))
            .player(mage([at_foe(1, SkillKind::Hex, stay)]).reach(1_000.0))
            .start();
        use_skill(&sim, 1);
        wait(&sim, 1_500);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let foe = sim.world(|world| world.foes()[0].id);
        session.send(Command::Attack(foe)).unwrap();
        wait(&sim, 5_000);
        hurt(&sim, Who::Party).len()
    };
    assert!(hits(0) >= 2);
    assert_eq!(hits(100), 0);
}

fn worn(when: While, points: i32) -> MoreArmor {
    MoreArmor {
        when,
        against: Vec::new(),
        from: Vec::new(),
        piece: None,
        points,
        is_bonus: false,
    }
}

/// https://wiki.guildwars.com/wiki/Armor_calculation: insignias have no limit, and parts of weapons give no more than 25 together or
/// what one of them gives alone.
#[test]
fn only_armor_that_is_no_core_has_a_limit() {
    let hit = |is_bonus, each: &[i32]| {
        let fighter = each.iter().fold(Fighter::new(20).armor(60), |it, points| {
            it.more_armor(MoreArmor {
                is_bonus,
                ..worn(While::Always, *points)
            })
        });
        hit_on(fighter, fire(100))
    };
    assert_eq!(hit(false, &[20, 20]), [50.0]);
    // 2 to the power of -25 / 40
    assert_eq!(hit(true, &[20, 20]), [65.0]);
    assert_eq!(hit(true, &[40, 20]), [50.0]);
}

/// From the same page: less armor leaves 60, or the core if that is lower.
#[test]
fn less_armor_does_not_go_below_60_or_the_core() {
    let hit = |core: i32, less: i32| {
        let less = MoreArmor {
            is_bonus: true,
            ..worn(While::Always, -less)
        };
        hit_on(Fighter::new(20).armor(core).more_armor(less), fire(100))
    };
    assert_eq!(hit(100, 20), [71.0]);
    assert_eq!(hit(100, 60), [100.0]);
    assert_eq!(hit(40, 20), [141.0]);
}

/// Some foes have another armor against one of the three kinds of physical damage, and shields against all of them.
#[test]
fn physical_damage_has_three_kinds() {
    let hit = |armored: DamageKind, by: DamageKind| {
        let fighter = Fighter::new(20).armor(60).armor_against(armored, 100);
        hit_on(fighter, Does::Damage(100, Some(by)))[0]
    };
    use DamageKind::{Blunt, Cold, Physical, Slashing};
    assert_eq!(hit(Blunt, Blunt), 50.0);
    assert_eq!(hit(Blunt, Slashing), 100.0);
    assert_eq!(hit(Physical, Slashing), 50.0);
    assert_eq!(hit(Physical, Cold), 100.0);
}

/// https://wiki.guildwars.com/wiki/User:Praise/Hostile_NPC_Damage: 1.41 x 22 = 31, and not 1.41 x 27 = 38. In recordings those of
/// weapons that only foes have did 1.41 times anything that a hit can do: here 28 to 38.
#[test]
fn critical_hits_in_hard_mode_do_the_most_of_a_weapon_or_anything_of_one_that_only_foes_have() {
    let hits = |fighter: fn(Fighter) -> Fighter| {
        let sword = Fighter::new(20).weapon((15, 22), DamageKind::Slashing, ms(1_330));
        let sword = sword.weapon_harder(20, 27).criticals(100, 0);
        let foe = Foe::at(100.0, 0.0).reach(144.0).notices(1_000.0);
        let foe = foe.fighter(fighter(sword));
        let sim = Scenario::new(field().foe(foe)).player(mage([])).start();
        wait(&sim, 15_000);
        hurt(&sim, Who::Party)
    };
    let of_players = hits(|sword| sword);
    let is_most = of_players.iter().all(|it| *it == 31.0);
    assert!(of_players.len() > 3 && is_most, "{of_players:?}");
    let of_foes = hits(Fighter::criticals_vary);
    let is_any = of_foes.iter().all(|it| (28.0..=38.0).contains(it));
    let first = of_foes.first().copied();
    let differ = of_foes.iter().any(|it| Some(*it) != first);
    assert!(is_any && differ, "{of_foes:?}");
}

/// 40 points of armor halve the damage. Each of these counts only while something is so, and nothing is so here.
#[test]
fn armor_of_insignias_counts_only_while_its_condition_is_met() {
    let hit = |when| {
        let fighter = Fighter::new(20).armor(60).more_armor(worn(when, 40));
        hit_on(fighter, fire(100))
    };
    for when in [While::Always, While::NotEnchanted, While::HealthAbove(50)] {
        assert_eq!(hit(when), [50.0], "{when:?}");
    }
    for when in [
        While::Enchanted(1),
        While::Hexed,
        While::Suffering,
        While::Spirits(1),
        While::Minions(1),
        While::Recharging(1),
        While::UsingSkill,
        While::Attacking,
        While::HealthBelow(50),
        While::Has(SkillKind::Stance),
    ] {
        assert_eq!(hit(when), [100.0], "{when:?}");
    }
    let only_cold = MoreArmor {
        against: vec![DamageKind::Cold],
        ..worn(While::Always, 40)
    };
    let fighter = Fighter::new(20).armor(60).more_armor(only_cold);
    assert_eq!(hit_on(fighter, fire(100)), [100.0]);
}

/// What the player takes from the first spell for 100 after using its own skill.
fn hit_after(own: SimSkill, when: While) -> f32 {
    let foe = Foe::at(900.0, 0.0)
        .fighter(unarmed().energy(50))
        .skill(spell(9, fire(100)).recharge(LONG));
    let mut player = mage([own.recharge(LONG)]);
    player = player.health(1_000).fighter(
        unarmed()
            .armor(60)
            .more_armor(worn(when, 40))
            .more_armor(worn(when, 40)),
    );
    // Some of them choose the spirit
    let field = (0..8).fold(field(), |field, _| field.foe(foe.clone()));
    let sim = Scenario::new(field).player(player).start();
    use_skill(&sim, 1);
    wait(&sim, 20_000);
    hurt(&sim, Who::Party)[0]
}

/// Shaman's insignias need a spirit, Prodigy's a skill that recharges. Two times 40 points leave a quarter.
#[test]
fn a_spirit_or_a_recharging_skill_gives_armor_for_insignias() {
    let quick = |skill: SimSkill| skill.activation(ms(50));
    let binds = || quick(ritual(1, Spirit::new(10, LONG)));
    assert_eq!(hit_after(binds(), While::Spirits(1)), 25.0);
    assert_eq!(hit_after(binds(), While::Spirits(2)), 100.0);
    assert_eq!(hit_after(binds(), While::Recharging(1)), 25.0);
    assert_eq!(hit_after(binds(), While::Recharging(2)), 100.0);
}

#[test]
fn a_rune_of_absorption_takes_points_off_physical_damage_only() {
    let absorbs = |chance| {
        Fighter::new(20).armor(60).less_from(LessDamage {
            when: While::Always,
            from: DamageKind::Physical,
            piece: None,
            points: 3,
            chance,
        })
    };
    let blade = || Does::Damage(100, Some(DamageKind::Physical));
    assert_eq!(hit_on(absorbs(100), blade()), [97.0]);
    assert_eq!(hit_on(absorbs(0), blade()), [100.0]);
    assert_eq!(hit_on(absorbs(100), fire(100)), [100.0]);
}

/// How many milliseconds something stays on a foe.
fn stays_on(fighter: Fighter, kind: SkillKind, stay: Stay, sign: u32) -> u64 {
    leaves_on(fighter, at_foe(1, kind, Does::Leaves(stay)), sign)
}

fn leaves_on(fighter: Fighter, skill: SimSkill, sign: u32) -> u64 {
    let sim = Scenario::new(field().foe(target(fighter)))
        .player(mage([skill.activation(ms(50))]))
        .start();
    use_skill(&sim, 1);
    let is_on = || sim.world(|world| world.foes()[0].effects & sign != 0);
    let mut lasted = 0;
    for _ in 0..200 {
        wait(&sim, 100);
        lasted += if is_on() { 100 } else { 0 };
    }
    lasted
}

/// Of 10 seconds, 20% less are 8.
#[test]
fn a_rune_of_clarity_shortens_only_its_own_conditions() {
    let bleeds = || Stay::condition(Condition::Bleeding, Duration::from_secs(10));
    let with = |condition| {
        let fighter = Fighter::new(20).shorter_condition(condition);
        stays_on(fighter, SkillKind::Spell, bleeds(), Agent::EFFECT_BLEEDING)
    };
    let other = with(Condition::Blind);
    let own = with(Condition::Bleeding);
    assert!((9_800..=10_200).contains(&other), "{other}");
    assert!((7_800..=8_200).contains(&own), "{own}");
}

/// https://wiki.guildwars.com/wiki/Rune: two times 20% less of 8 s leave 4 s, and of 7 s 5 s.
/// https://wiki.guildwars.com/wiki/Soul_Ignition: half of 1 s is still 1 s.
#[test]
fn a_condition_loses_whole_seconds_for_each_thing_that_shortens_it() {
    let left_of = |seconds, fighter| {
        let bleeds = Stay::condition(Condition::Bleeding, Duration::from_secs(seconds));
        stays_on(fighter, SkillKind::Spell, bleeds, Agent::EFFECT_BLEEDING)
    };
    let less = |percent: i32| Stay::new(LONG).gives(Gives::ConditionsLonger(-percent));
    let twice = || {
        let rune = Fighter::new(20).shorter_condition(Condition::Bleeding);
        rune.always(SkillId(547), less(20))
    };
    let half = Fighter::new(20).always(SkillId(547), less(50));
    for (lasted, wanted) in [
        (left_of(8, twice()), 4_000),
        (left_of(7, twice()), 5_000),
        (left_of(1, half), 1_000),
    ] {
        assert!(lasted.abs_diff(wanted) <= 200, "{lasted} not {wanted}");
    }
}

/// https://wiki.guildwars.com/wiki/Of_Enchanting: at least 1 s more. https://wiki.guildwars.com/wiki/Tranquility: rounded down.
#[test]
fn an_enchantment_gains_and_loses_whole_seconds() {
    let left_of = |seconds, longer, fighter| {
        let stay = Stay::new(Duration::from_secs(seconds));
        let skill = at_foe(1, SkillKind::Enchantment, Does::Leaves(stay));
        let skill = match longer {
            0 => skill,
            _ => skill.leaves_longer(longer),
        };
        leaves_on(fighter, skill, Agent::EFFECT_ENCHANTED)
    };
    let usual = || Fighter::new(20);
    let tranquility = Stay::new(LONG).gives(Gives::EnchantmentsLonger(-30));
    let hurried = usual().always(SkillId(547), tranquility);
    for (lasted, wanted) in [
        (left_of(2, 20, usual()), 3_000),
        (left_of(8, 20, usual()), 10_000),
        (left_of(8, 0, hurried), 5_000),
    ] {
        assert!(lasted.abs_diff(wanted) <= 200, "{lasted} not {wanted}");
    }
}

/// Recorded under Vocal Was Sogolon with 40% more and another 50%: "Fall Back!" of 10 s lasted 21 s, "Make Haste!" of 13 s 27 s, and "Brace
/// Yourself!" of 17 s 36 s, but Enduring Harmony its usual 23 s. https://wiki.guildwars.com/wiki/Echo_(skill_type): it is no shout.
#[test]
fn a_shout_gains_each_part_of_what_it_already_has_and_an_echo_nothing() {
    let longer = |percent| Gives::Longer(Which::Kind(SkillKind::Shout), percent);
    let lasts = |kind, seconds| {
        let stay = Stay::new(Duration::from_secs(seconds));
        let own = Deed::new(Does::Leaves(stay), To::Own);
        let skill = SimSkill::new(1, Effect::Nothing).activation(ms(0));
        let fighter =
            [(547, 40), (548, 50)]
                .into_iter()
                .fold(Fighter::new(20), |fighter, (id, percent)| {
                    fighter.always(SkillId(id), Stay::new(LONG).gives(longer(percent)))
                });
        let player = Character::new().energy(100).fighter(fighter);
        let player = player.skill(skill.energy(0).does(kind, Aim::Own, [own]));
        let map = field().foe(target(Fighter::new(20)));
        let sim = Scenario::new(map).player(player).start();
        use_skill(&sim, 1);
        wait(&sim, 200);
        let effects = sim.effects(Member::Player).unwrap();
        let left = effects.iter().find(|it| it.skill == SkillId(1)).unwrap();
        left.duration.unwrap().as_secs()
    };
    assert_eq!(lasts(SkillKind::Shout, 10), 21);
    assert_eq!(lasts(SkillKind::Shout, 13), 27);
    assert_eq!(lasts(SkillKind::Shout, 17), 36);
    assert_eq!(lasts(SkillKind::Echo, 23), 23);
}

#[test]
fn hexes_stay_shorter_on_somebody_with_such_insignias() {
    let fighter = Fighter::new(20).shorter_hexes(20);
    let hex = Stay::new(Duration::from_secs(10));
    let lasted = stays_on(fighter, SkillKind::Hex, hex, Agent::EFFECT_HEX);
    assert!((7_800..=8_200).contains(&lasted), "{lasted}");
}

/// A spell of 2 s that recharges in 8 s, used again as soon as possible.
#[test]
fn an_upgrade_can_halve_the_casting_and_the_recharge() {
    let second_hit = |casting, recharge| {
        let slow = spell(1, fire(10)).activation(ms(2_000));
        let slow = slow.recharge(ms(8_000)).halves(casting, recharge);
        let sim = Scenario::new(field().foe(target(Fighter::new(20))))
            .player(mage([slow]))
            .start();
        for _ in 0..200 {
            use_skill(&sim, 1);
            wait(&sim, 100);
        }
        let log = sim.log().into_iter();
        let hits = log.filter(
            |it| matches!(it.what, Happened::Hurt { who: Who::Foe, points, .. } if points > 0.0),
        );
        let at: Vec<_> = hits.map(|it| it.at.as_secs_f32()).collect();
        (at[0], at[1] - at[0])
    };
    let plain = second_hit(0, 0);
    let saves = |(cast, again): (f32, f32)| {
        let round = |seconds: f32| (seconds * 2.0).round() / 2.0;
        (round(plain.0 - cast), round(plain.1 - again))
    };
    // One second of the casting is in the time until the next hit too
    assert_eq!(saves(second_hit(100, 0)), (1.0, 1.0));
    assert_eq!(saves(second_hit(0, 100)), (0.0, 4.0));
}

// https://wiki.guildwars.com/wiki/Recharge_time: "Effects that alter recharge time round to the nearest second"
#[test]
fn a_changed_recharge_time_is_in_whole_seconds() {
    let recharges = |usual, part| -> u64 {
        let quick = spell(1, fire(10)).recharge(ms(usual));
        let mage = mage([quick]).fighter(unarmed().recharges_in(part));
        let sim = Scenario::new(field().foe(target(Fighter::new(20))))
            .player(mage)
            .start();
        use_skill(&sim, 1);
        let is_ready = || sim.skillbar(Member::Player).unwrap().slots[0].recharged;
        let waits = |wanted: bool| {
            (0..200).find(|_| {
                is_ready() == wanted || {
                    wait(&sim, 50);
                    false
                }
            })
        };
        waits(false).unwrap();
        waits(true).unwrap() * 50
    };
    for (usual, part, wanted) in [
        (2_000, 0.67, 1_000),
        (5_000, 0.67, 3_000),
        (10_000, 0.67, 7_000),
        (4_000, 0.8, 3_000),
        (4_000, 1.0, 4_000),
    ] {
        let lasted = recharges(usual, part);
        assert!(
            lasted.abs_diff(wanted) <= 100,
            "{usual}: {lasted} not {wanted}"
        );
    }
}

/// The first hits of a weapon for 40 at strike level 60 against armor 60, and the health that is stolen.
fn first_hits(upgrades: WeaponUpgrades) -> Vec<f32> {
    hits_on(Fighter::new(20).armor(60), upgrades)
}

fn first_hit_on(fighter: Fighter, upgrades: WeaponUpgrades) -> f32 {
    hits_on(fighter, upgrades)[0]
}

fn hits_on(fighter: Fighter, upgrades: WeaponUpgrades) -> Vec<f32> {
    let weapon = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
    let character = Character::new()
        .health(500)
        .energy(100)
        .reach(1_000.0)
        .fighter(weapon.weapon_upgrades(upgrades))
        .skill(at_foe(1, SkillKind::Attack, Does::StrikeHarder(0)));
    let map = field().foe(target(fighter));
    let sim = Scenario::new(map).player(character).start();
    use_skill(&sim, 1);
    wait(&sim, 3_000);
    let mut hits = hurt(&sim, Who::Foe);
    hits.truncate(2);
    hits
}

#[test]
fn parts_of_a_weapon_make_its_attacks_stronger() {
    let plain = WeaponUpgrades::default;
    assert_eq!(first_hits(plain())[0], 40.0);
    // 15% more, but not while enchanted, because nothing is
    let stronger = WeaponUpgrades {
        stronger: vec![(While::Always, 15), (While::Enchanted(1), 15)],
        ..plain()
    };
    assert_eq!(first_hits(stronger.clone())[0], 46.0);
    // Customised, which multiplies: 40 x 1.2 x 1.15 = 55.2, and not 40 x 1.35 = 54
    let customised = WeaponUpgrades {
        more_base: 20,
        ..stronger
    };
    assert_eq!(first_hits(customised)[0], 55.0);
    // 20% less armor are 12 points: 40 x 2^(12 / 40) = 49.2
    let sundering = |chance| WeaponUpgrades {
        pierces: (chance, 20),
        ..plain()
    };
    assert_eq!(first_hits(sundering(100))[0], 49.0);
    assert_eq!(first_hits(sundering(0))[0], 40.0);
    let vampiric = WeaponUpgrades {
        steals_health: 5,
        ..plain()
    };
    assert_eq!(first_hits(vampiric), [40.0, 5.0]);
}

/// 40 points against Charr only halve what a Charr does, and slaying works the other way round.
#[test]
fn some_mods_count_only_against_one_creature() {
    let only_charr = MoreArmor {
        from: vec!["Charr".into()],
        ..worn(While::Always, 40)
    };
    let hit_by = |creature: &str| {
        let foe = Foe::at(900.0, 0.0)
            .fighter(unarmed().energy(50).creature(creature))
            .skill(spell(9, fire(100)).recharge(LONG));
        let player = mage([]).fighter(unarmed().armor(60).more_armor(only_charr.clone()));
        let sim = Scenario::new(field().foe(foe)).player(player).start();
        wait(&sim, 20_000);
        hurt(&sim, Who::Party)[0]
    };
    assert_eq!(hit_by("Charr"), 50.0);
    assert_eq!(hit_by("Tengu"), 100.0);
}

#[test]
fn slaying_mods_hit_only_their_creature_harder() {
    let hit_on = |creature: &str| {
        let slaying = WeaponUpgrades {
            slays: vec![(vec!["Charr".into()], 20)],
            ..WeaponUpgrades::default()
        };
        first_hit_on(Fighter::new(20).armor(60).creature(creature), slaying)
    };
    assert_eq!(hit_on("Charr"), 48.0);
    assert_eq!(hit_on("Tengu"), 40.0);
}

/// "of Devotion": 45 more health while enchanted. The enchantment stays 3 s.
#[test]
fn health_of_a_mod_is_there_only_while_its_condition_is_met() {
    let stay = Stay::new(ms(3_000));
    let blessing = SimSkill::new(1, Effect::Nothing).activation(ms(500)).does(
        SkillKind::Enchantment,
        Aim::Own,
        [Deed::new(Does::Leaves(stay), To::Own)],
    );
    let fighter = unarmed().armor(60).more_at_most(While::Enchanted(1), 45, 5);
    let sim = Scenario::new(field().foe(target(unarmed())))
        .player(mage([blessing]).fighter(fighter))
        .start();
    let most = || {
        sim.world(|world| {
            let player = world.player().unwrap();
            (player.max_health, player.max_energy)
        })
    };
    assert_eq!(most(), (500, 100));
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    assert_eq!(most(), (545, 105));
    wait(&sim, 4_000);
    assert_eq!(most(), (500, 100));
}

#[test]
fn a_skill_can_sometimes_work_with_one_rank_more() {
    let hit = |percent| {
        let lucky = spell(1, fire(100)).sometimes(percent, spell(1, fire(110)));
        let sim = Scenario::new(field().foe(target(Fighter::new(20).armor(60))))
            .player(mage([lucky]))
            .start();
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(hit(100), [110.0]);
    assert_eq!(hit(0), [100.0]);
}

/// Which of these foes, each a group of its own, come to the player at 0. Only the first one notices it.
fn who_comes(places: &[f32], seed: u64) -> Vec<bool> {
    let foes = (1..).zip(places).map(|(group, x)| {
        let foe = Foe::at(*x, 0.0).in_group(group).fighter(unarmed());
        foe.notices(if group == 1 { 1_010.0 } else { 0.0 })
    });
    let sim = Scenario::new(foes.fold(field(), Map::foe))
        .player(mage([]).health(100_000))
        .seed(seed)
        .start();
    wait(&sim, 15_000);
    let foes = sim.world(|world| world.foes()).into_iter().zip(places);
    foes.map(|(foe, x)| foe.position.x < x - 50.0).collect()
}

/// Each is 150 from the one before it. So the fourth is 450 from the first, and has heard it from the third.
#[test]
fn a_foe_that_begins_to_fight_brings_others_and_they_bring_more() {
    let places = [900.0, 1_050.0, 1_200.0, 1_350.0, 7_000.0];
    for seed in 0..10 {
        let come = who_comes(&places, seed);
        assert_eq!(come, [true, true, true, true, false], "{seed}");
    }
}

/// Those in the middle of the last room of Tahnnakai Temple went on with their patrols while others fought 500 to 900 away.
#[test]
fn a_foe_that_hears_nobody_only_fights_whom_its_own_group_notices() {
    let comes = |own_group: bool| {
        let foe = |x, group| {
            Foe::at(x, 0.0)
                .in_group(group)
                .fighter(unarmed())
                .notices(0.0)
        };
        let first = foe(900.0, 1).notices(1_010.0);
        let group = if own_group { 1 } else { 2 };
        let other = foe(1_000.0, group).hears_nobody();
        let sim = Scenario::new(field().foe(first).foe(other))
            .player(mage([]).health(100_000))
            .start();
        wait(&sim, 15_000);
        sim.world(|world| world.foes())[1].position.x < 950.0
    };
    assert!(!comes(false));
    assert!(comes(true));
}

/// In the recording of Nahpui Quarter each Essence began to fight when somebody was about 1,000 away from it, and not with those 200 from it.
#[test]
fn a_foe_that_is_alone_brings_nobody() {
    let comes = |is_alone: bool| {
        let foe = |x| Foe::at(x, 0.0).fighter(unarmed()).notices(0.0);
        let first = foe(900.0).notices(1_010.0);
        let first = if is_alone { first.alone() } else { first };
        let sim = Scenario::new(field().foe(first).foe(foe(1_000.0)))
            .player(mage([]).health(100_000))
            .start();
        wait(&sim, 15_000);
        sim.world(|world| world.foes())[1].position.x < 950.0
    };
    assert!(!comes(true));
    assert!(comes(false));
}

/// In recordings 82% of the groups with up to 500 to the one that began came within 6 s and 96% within 12 s, 49 and 68% of those with 750
/// to 1,000, and 2 and 4% with 2,000 to 2,500. Here it is less, because nobody notices the player by itself, and nobody else can bring them.
#[test]
fn fewer_foes_come_from_further_away() {
    let part = |away: f32| {
        let comes = |seed: &u64| who_comes(&[900.0, 900.0 + away], *seed)[1];
        (0..200).filter(comes).count() as f32 / 200.0
    };
    let (near, middle, far) = (part(400.0), part(875.0), part(2_000.0));
    assert!(near > 0.82, "{near}");
    assert!((0.33..0.6).contains(&middle), "{middle}");
    assert!(far < 0.06, "{far}");
}

/// 10 points let through 84 of 100 and 25 points 65, but 34 would only let through 55.
#[test]
fn consumables_and_skills_together_give_at_most_25_armor() {
    let hit = |lent, own| {
        let stay = Stay::new(LONG).gives(Gives::Armor(own));
        let shout = SimSkill::new(1, Effect::Nothing).does(
            SkillKind::Other,
            Aim::Own,
            [Deed::new(Does::Leaves(stay), To::Own)],
        );
        // Slow, so that the shout always comes first
        let blow = spell(2, fire(100)).activation(ms(1_000)).recharge(LONG);
        let sim = Scenario::new(field().foe(caster(blow)))
            .player(mage([shout]).fighter(unarmed().armor(60).lent_armor(lent)))
            .start();
        use_skill(&sim, 1);
        wait(&sim, 6_000);
        hurt(&sim, Who::Party)
    };
    assert_eq!(hit(10, 0), [84.0]);
    assert_eq!(hit(10, 24), [65.0]);
}

/// The times between two skills that follow each other directly. A spell takes 1 second and what comes after it 0.75.
fn gaps_between_skills(sim: &Sim) -> Vec<u128> {
    let log = sim.log().into_iter();
    let used = log.filter(|it| matches!(it.what, Happened::SkillUsed { .. }));
    let at: Vec<Duration> = used.map(|it| it.at).collect();
    let gaps = at.windows(2).map(|two| (two[1] - two[0]).as_millis());
    // The others have an attack in between
    gaps.filter(|it| *it <= 2_150).collect()
}

fn twenty_spells() -> impl Iterator<Item = SimSkill> {
    (1..=20).map(|id| spell(id, fire(1)).activation(ms(1_000)).recharge(LONG))
}

/// Foes wait up to 0.35 seconds more. Of 37,326 recorded skills of heroes 30% had a longer pause of up to 0.55 seconds after them.
#[test]
fn foes_wait_a_moment_between_two_skills_and_heroes_only_sometimes() {
    let foe = || Foe::at(900.0, 0.0).health(100_000);
    let fighter = unarmed().energy(1_000);
    let caster = twenty_spells().fold(foe().fighter(fighter), Foe::skill);
    let of_foe = || Scenario::new(field().foe(caster.clone())).player(mage([]).health(100_000));
    let of_hero = || {
        Scenario::new(field().foe(foe().fighter(unarmed())))
            .player(mage([]).health(100_000))
            .hero(HeroId(1), mage(twenty_spells()).energy(1_000))
    };
    let gaps_of = |scenario: &dyn Fn() -> Scenario| {
        let gaps = (1..=4).flat_map(|seed| {
            let sim = scenario().seed(seed).start();
            wait(&sim, 120_000);
            gaps_between_skills(&sim)
        });
        gaps.collect::<Vec<_>>()
    };
    let all = [
        (gaps_of(&of_foe), 2_200, 0.5..1.0),
        (gaps_of(&of_hero), 2_350, 0.05..0.5),
    ];
    for (gaps, longest, usual) in all {
        assert!(gaps.len() >= 20, "{gaps:?}");
        assert!(gaps.iter().all(|it| *it >= 1_750), "{gaps:?}");
        let waits = gaps.iter().filter(|it| (1_850..=longest).contains(*it));
        let part = waits.count() as f32 / gaps.len() as f32;
        assert!(usual.contains(&part), "{part} {gaps:?}");
    }
}

/// Somebody with a scythe that always takes 40 stands at (0, 0). Tells the places of those who were hit.
fn struck_by_scythe(foes: &[(f32, f32)]) -> Vec<usize> {
    let scythe = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_500));
    let still = |at: &(f32, f32)| {
        let foe = Foe::at(at.0, at.1).health(1_000).notices(0.0);
        foe.fighter(Fighter::new(20).armor(60).speed(0.0).weapon(
            (0, 0),
            DamageKind::Physical,
            LONG,
        ))
    };
    let character = Character::new()
        .health(500)
        .reach(144.0)
        .fighter(scythe.strikes_more(2));
    let map = foes.iter().map(still).fold(field(), Map::foe);
    let sim = Scenario::new(map).player(character).start();
    let ids: Vec<_> = sim.world(|world| world.foes().iter().map(|it| it.id).collect());
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    session.send(Command::Attack(ids[0])).unwrap();
    wait(&sim, 1_200);
    let log = sim.log().into_iter();
    let hit = log.filter_map(|it| match it.what {
        Happened::Hurt { target, points, .. } if points > 0.0 => {
            ids.iter().position(|id| *id == target)
        }
        _ => None,
    });
    let mut hit: Vec<_> = hit.collect();
    hit.sort_unstable();
    hit
}

/// https://wiki.guildwars.com/wiki/Scythe: two more near the target, and no further than 180 from the player.
#[test]
fn a_scythe_strikes_up_to_three_foes_who_stand_together() {
    // The second one is too far from the target, and the last one from both
    let foes = [(100.0, 0.0), (-100.0, 0.0), (90.0, 90.0), (0.0, 300.0)];
    assert_eq!(struck_by_scythe(&foes), [0, 2]);
    let four = [(100.0, 0.0), (90.0, 40.0), (90.0, -50.0), (60.0, 110.0)];
    assert_eq!(struck_by_scythe(&four), [0, 1, 2]);
    // Whoever came to the map first counts, not the nearest. No recording tells it of scythes, but of all else that is for a few
    let last_is_near = [(100.0, 0.0), (90.0, 40.0), (60.0, 110.0), (90.0, -50.0)];
    assert_eq!(struck_by_scythe(&last_is_near), [0, 1, 2]);
    // 178 away, 183 away, and one behind the player that is 120 from the target
    assert_eq!(struck_by_scythe(&[(100.0, 0.0), (140.0, 110.0)]), [0, 1]);
    assert_eq!(struck_by_scythe(&[(100.0, 0.0), (140.0, 118.0)]), [0]);
    assert_eq!(struck_by_scythe(&[(60.0, 0.0), (-60.0, 0.0)]), [0, 1]);
}

/// With 40 points, and 40 x 1.41 = 57 if critical. The player walks past the foe, which is faster and follows.
#[test]
fn a_hit_from_behind_on_somebody_who_walks_away_is_critical() {
    let fighter = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_330));
    let hits = |reach: f32, walks: bool| {
        let foe = Foe::at(-100.0, 0.0).reach(reach).notices(1_000.0);
        let map = field().foe(foe.fighter(fighter.clone().speed(400.0)));
        let sim = Scenario::new(map).player(mage([])).start();
        if walks {
            let session = Session::new(&sim, Control::new(), 1, |_| {});
            let to = Position::new(5_000.0, 0.0);
            session.send(Command::Move(to)).unwrap();
        }
        wait(&sim, 5_000);
        hurt(&sim, Who::Party)
    };
    let from_behind = hits(144.0, true);
    assert!(
        from_behind.contains(&57.0) && !from_behind.contains(&40.0),
        "{from_behind:?}"
    );
    assert!(!hits(144.0, false).contains(&57.0));
    // Only melee attacks
    assert!(!hits(1_000.0, true).contains(&57.0));
}

/// When the hits on foes landed, in milliseconds after the start, with an attack of 2 s that takes 40.
fn hit_times(fighter: Fighter, reach: f32, at: f32, seconds: u64) -> Vec<u64> {
    let still = Fighter::new(20).armor(60).speed(0.0);
    let still = still.weapon((0, 0), DamageKind::Physical, LONG);
    let foe = Foe::at(at, 0.0).health(5_000).notices(0.0).fighter(still);
    let character = Character::new().reach(reach).fighter(fighter);
    let sim = Scenario::new(field().foe(foe)).player(character).start();
    let foe = sim.world(|world| world.foes()[0].id);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    session.send(Command::Attack(foe)).unwrap();
    let begun = sim.log().len();
    wait(&sim, seconds * 1_000);
    let log = sim.log().split_off(begun);
    let begins = log
        .iter()
        .find(|it| matches!(it.what, Happened::Attacks { .. }));
    let begins = begins.unwrap().at;
    let hits = log
        .iter()
        .filter(|it| matches!(it.what, Happened::Hurt { points, .. } if points > 0.0));
    hits.map(|it| (it.at - begins).as_millis() as u64).collect()
}

/// Within two moments of the simulation.
fn assert_near(found: &[u64], wanted: &[u64]) {
    let is_near = |(a, b): (&u64, &u64)| a.abs_diff(*b) <= 2 * TICK.as_millis() as u64;
    let same = found.len() == wanted.len() && found.iter().zip(wanted).all(is_near);
    assert!(same, "{found:?} instead of {wanted:?}");
}

/// Half of 2 s without 0.1 s, and again 2 s later. An arrow flies 900 in 0.5 s at 1,800 in a second.
#[test]
fn attacks_land_before_half_of_their_time_and_arrows_later() {
    let fighter = || Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(2_000));
    assert_near(&hit_times(fighter(), 144.0, 100.0, 4), &[900, 2_900]);
    let bow = fighter().shot_speed(1_800.0);
    assert_near(&hit_times(bow, 1_000.0, 900.0, 4), &[1_400, 3_400]);
}

/// It walks from (900, 0) to the side with 288 in a second. The first shot aims at where it will be if it goes on.
fn shots_that_hit(turns: bool) -> usize {
    let way = |y: f32| Position::new(900.0, y);
    let points = if turns {
        vec![way(150.0), way(-150.0), way(150.0), way(-150.0)]
    } else {
        vec![way(4_000.0)]
    };
    let foe = Foe::at(900.0, 0.0)
        .health(5_000)
        .passive()
        .patrols(288.0, points);
    let foe = foe.fighter(Fighter::new(20).armor(60));
    let slow = Fighter::new(20)
        .weapon((40, 40), DamageKind::Physical, ms(1_000))
        .shot_speed(600.0);
    let character = Character::new().reach(1_500.0).fighter(slow);
    let sim = Scenario::new(field().foe(foe)).player(character).start();
    let foe = sim.world(|world| world.foes()[0].id);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    session.send(Command::Attack(foe)).unwrap();
    wait(&sim, 2_200);
    hurt(&sim, Who::Foe).len()
}

#[test]
fn a_shot_misses_whoever_turns_while_it_flies() {
    assert_eq!(shots_that_hit(false), 1);
    assert_eq!(shots_that_hit(true), 0);
}

/// A foe attacks once in 2 s, and lands after 0.9 s. The player uses a skill of 0.5 s on it as soon as it has begun.
#[test]
fn an_attack_can_be_interrupted_but_not_by_what_only_stops_spells() {
    let hits = |only_spells| {
        let fighter = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(2_000));
        let foe = Foe::at(100.0, 0.0).health(1_000).fighter(fighter.armor(60));
        let stops = spell(1, Does::Interrupt { only_spells });
        let sim = Scenario::new(field().foe(foe))
            .player(mage([stops]))
            .start();
        while !sim
            .log()
            .iter()
            .any(|it| matches!(it.what, Happened::Attacks { .. }))
        {
            wait(&sim, 50);
        }
        use_skill(&sim, 1);
        wait(&sim, 1_500);
        hurt(&sim, Who::Party).len()
    };
    assert_eq!(hits(true), 1);
    assert_eq!(hits(false), 0);
}

/// The foe needs 3 s for its spell.
#[test]
fn becoming_dazed_interrupts_a_spell() {
    let finishes = |condition| {
        let slow = spell(2, fire(10)).activation(ms(3_000));
        let foe = caster(slow.recharge(LONG));
        let spell = spell(1, Does::Leaves(Stay::condition(condition, ms(5_000))));
        let sim = Scenario::new(field().foe(foe))
            .player(mage([spell]))
            .start();
        wait_until_begun(&sim, 2);
        use_skill(&sim, 1);
        wait(&sim, 3_000);
        let mut log = sim.log().into_iter();
        log.any(|it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill.0 == 2))
    };
    assert!(finishes(Condition::Burning));
    assert!(!finishes(Condition::Dazed));
}

/// Hits by a spell of 100 on somebody with 40 more armor on the chest, and 20 more damage on the legs.
#[test]
fn a_hit_strikes_one_piece_of_armor() {
    let hits = |seed| {
        let chest = MoreArmor {
            piece: Some(Piece::Chest),
            ..worn(While::Always, 40)
        };
        let legs = LessDamage {
            when: While::Always,
            from: DamageKind::Fire,
            piece: Some(Piece::Legs),
            points: -20,
            chance: 100,
        };
        let fighter = Fighter::new(20).armor(60).more_armor(chest).less_from(legs);
        let sim = Scenario::new(field().foe(target(fighter)))
            .player(mage([spell(1, fire(100))]))
            .seed(seed)
            .start();
        use_skill(&sim, 1);
        wait(&sim, 3_000);
        hurt(&sim, Who::Foe)[0].round() as u32
    };
    let all: Vec<_> = (0..800).map(hits).collect();
    let part = |points| all.iter().filter(|it| **it == points).count() as f32 / 8.0;
    // Three, two and three of eight
    assert!((part(50) - 37.5).abs() < 5.0, "{}", part(50));
    assert!((part(120) - 25.0).abs() < 5.0, "{}", part(120));
    assert!((part(100) - 37.5).abs() < 5.0, "{}", part(100));
}

/// The player stands at (50, 100), so much higher than a foe at (900, 0), and shoots with 40. The land between them is even. Tells
/// the points of the first hit, and whether the player walked.
fn shot_from(higher: f32, reach: f32, speed: Option<f32>) -> (f32, bool) {
    let row: Vec<_> = (0..6)
        .map(|it| higher * (1_200.0 - 300.0 * it as f32) / 850.0)
        .collect();
    let terrain = Terrain {
        west: -300.0,
        north: 300.0,
        apart: 300.0,
        columns: row.len(),
        heights: row.repeat(3),
    };
    let start = Position::new(50.0, 100.0);
    let map = Map::explorable(MapId(1), start)
        .ground(Ground::drawn(&["#######", "#######"]).terrain(terrain))
        .foe(target(Fighter::new(20).armor(60).speed(0.0)));
    let mut weapon = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(1_750));
    if let Some(speed) = speed {
        weapon = weapon.shot_speed(speed).shoots_farther_from_above();
    }
    let character = Character::new().health(500).reach(reach).fighter(weapon);
    let sim = Scenario::new(map).player(character).start();
    let foe = sim.world(|world| world.foes()[0].id);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    session.send(Command::Attack(foe)).unwrap();
    wait(&sim, 4_000);
    let walked = sim.world(|world| world.player().unwrap().position.distance_to(start) > 1.0);
    (hurt(&sim, Who::Foe)[0], walked)
}

/// 750 higher doubles the damage, and more does not add to that.
#[test]
fn shots_from_above_do_more_damage() {
    let points = |higher| shot_from(higher, 1_000.0, None).0;
    let is = |found: f32, wanted: f32| assert!((found - wanted).abs() < 0.5, "{found}");
    is(points(0.0), 40.0);
    is(points(750.0), 80.0);
    is(points(1_500.0), 80.0);
    is(points(-750.0), 20.0);
}

/// 856 away. 400 higher or lower is 26% more or less: 882 instead of 700, and 666 instead of 900.
#[test]
fn arrows_fly_further_from_above_but_what_wands_shoot_does_not() {
    let walks = |higher, reach, speed| shot_from(higher, reach, speed).1;
    let bow = Some(1_800.0);
    assert!(walks(0.0, 700.0, bow));
    assert!(!walks(400.0, 700.0, bow));
    assert!(walks(400.0, 700.0, None));
    assert!(!walks(0.0, 900.0, bow));
    assert!(walks(-400.0, 900.0, bow));
}

/// With these on, each from a skill of its own.
fn with(fighter: Fighter, all: impl IntoIterator<Item = Gives>) -> Fighter {
    let numbered = all.into_iter().zip(50..);
    numbered.fold(fighter, |fighter, (gives, skill)| {
        fighter.always(SkillId(skill), Stay::new(LONG).gives(gives))
    })
}

// https://wiki.guildwars.com/wiki/Effect_stacking
#[test]
fn percent_of_several_skills_multiply_but_the_same_skill_counts_once() {
    let hit = |all: Vec<Gives>| hit_on(with(Fighter::new(20).armor(60), all), fire(100));
    let half = Gives::LessDamage(50);
    assert_eq!(hit(vec![half, half]), [25.0]);
    assert_eq!(hit(vec![half, Gives::MoreDamage(40)]), [70.0]);
    let same = |fighter: Fighter| fighter.always(SkillId(50), Stay::new(LONG).gives(half));
    assert_eq!(
        hit_on(same(same(Fighter::new(20).armor(60))), fire(100)),
        [50.0]
    );
}

/// 60 and the most of 25 from skills. The special 40 come on top of that: 65 more than 60 leave 32 of 100.
#[test]
fn special_armor_does_not_count_for_the_limit() {
    let more = [Gives::Armor(40), Gives::Armor(25), Gives::SpecialArmor(40)];
    let hit = |all: &[Gives]| {
        let fighter = Fighter::new(20).armor(60);
        hit_on(with(fighter, all.iter().copied()), fire(100))
    };
    // One skill alone can go beyond the limit
    assert_eq!(hit(&more[..2]), [50.0]);
    assert_eq!(hit(&more[1..]), [32.0]);
}

/// How long an attack of 2 s takes.
fn time_of_attack(all: &[Gives]) -> u64 {
    let fighter = Fighter::new(20).weapon((40, 40), DamageKind::Physical, ms(2_000));
    let hits = hit_times(with(fighter, all.iter().copied()), 144.0, 100.0, 9);
    hits[1] - hits[0]
}

// https://wiki.guildwars.com/wiki/Attack_speed
#[test]
fn attacks_get_at_most_a_third_faster_and_a_half_slower_by_several_skills() {
    let is = |all: &[Gives], wanted| assert_near(&[time_of_attack(all)], &[wanted]);
    is(&[Gives::FasterAttack(25)], 1_500);
    is(&[Gives::FasterAttack(25), Gives::FasterAttack(25)], 1_340);
    is(&[Gives::FasterAttack(33), Gives::SlowerAttack(50)], 2_010);
    is(&[Gives::SlowerAttack(30), Gives::SlowerAttack(30)], 3_000);
}

/// Each lets half of the attacks through, so a quarter of 400 are left.
// https://wiki.guildwars.com/wiki/Miss
#[test]
fn chances_to_miss_come_one_after_the_other() {
    let fighter = Fighter::new(20).weapon((1, 1), DamageKind::Physical, ms(1_000));
    let fighter = with(fighter, [Gives::Miss(50), Gives::Miss(50)]);
    let hits = hit_times(fighter, 144.0, 100.0, 400).len();
    assert!((70..=130).contains(&hits), "{hits}");
}

/// Part of the usual way that the player walks in 4 s.
fn walks(all: &[Gives]) -> f32 {
    walks_as(Fighter::new(20), all)
}

fn walks_as(fighter: Fighter, all: &[Gives]) -> f32 {
    let way = |fighter: Fighter| {
        let sim = Scenario::new(field())
            .player(Character::new().fighter(fighter))
            .start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session
            .send(Command::Move(Position::new(3_000.0, 0.0)))
            .unwrap();
        wait(&sim, 4_000);
        sim.world(|world| world.player().unwrap().position.x)
    };
    way(with(fighter, all.iter().copied())) / way(Fighter::new(20))
}

/// The example of the wiki: Flail and "Fall Back!" are 89.1%.
// https://wiki.guildwars.com/wiki/Effect_stacking and https://wiki.guildwars.com/wiki/Speed_boost
#[test]
fn faster_and_slower_multiply_and_several_skills_have_a_limit() {
    let is = |all: &[Gives], wanted: f32| {
        let found = walks(all);
        assert!((found - wanted).abs() < 0.02, "{found} instead of {wanted}");
    };
    is(&[Gives::FasterMove(33), Gives::SlowerMove(33)], 0.891);
    is(&[Gives::FasterMove(33), Gives::FasterMove(25)], 1.34);
    is(&[Gives::FasterMove(50)], 1.5);
    is(&[Gives::SlowerMove(50), Gives::SlowerMove(50)], 0.5);
}

/// Speeds of heroes in recordings, who have 288 without anything.
#[test]
fn limits_of_speed_are_for_faster_and_slower_together() {
    let is = |all: &[Gives], recorded: f32| {
        let found = walks(all) * 288.0;
        assert!((found - recorded).abs() < 5.0, "{found} not {recorded}");
    };
    let [shout, celerity] = [Gives::FasterMove(33), Gives::FasterMove(20)];
    // "Fall Back!", "Incoming!", Essence of Celerity and Crippled
    is(&[shout, shout, celerity, Gives::SlowerMove(50)], 306.0);
    // Essence of Celerity with Crippling Anguish and Imagined Burden
    let twice = [Gives::SlowerMove(50), Gives::SlowerMove(50), celerity];
    is(&twice, 144.0);
    // Nothing helps against Ice Spikes and Binding Chains
    is(&[shout, celerity, Gives::SlowerMove(66)], 98.0);
    is(&[shout, Gives::SlowerMove(90), Gives::SlowerMove(50)], 29.0);
}

/// Foes in hard mode are 33% faster. https://wiki.guildwars.com/wiki/Shadowy_Soul_Explosion: more speed "has no effect in hard mode".
/// Recorded: 386 instead of 383 with it, and 495 of 330 with a skill that gives 50% by itself.
#[test]
fn being_faster_by_itself_counts_for_the_limit() {
    let is = |all: &[Gives], wanted: f32| {
        let found = walks_as(Fighter::new(20).moves_faster(33), all);
        assert!((found - wanted).abs() < 0.02, "{found} instead of {wanted}");
    };
    is(&[], 1.33);
    is(&[Gives::FasterMove(25)], 1.34);
    is(&[Gives::FasterMove(50)], 1.5);
    is(&[Gives::SlowerMove(50)], 0.665);
    is(&[Gives::NoFasterMove], 1.0);
}

/// A player with Essence of Celerity, 20%, and a Birthday Cupcake, 25%, was recorded with 386 of 288, also with "Fall Back!", and with
/// 216 while something made it slower by half. Only one skill that gives more than the limit gets beyond it.
// https://wiki.guildwars.com/wiki/Speed_boost
#[test]
fn consumables_do_not_get_beyond_the_limit_of_speed() {
    let is = |all: &[Gives], wanted: f32| {
        let found = walks_as(Fighter::new(20).moves_faster(50), all);
        assert!((found - wanted).abs() < 0.02, "{found} instead of {wanted}");
    };
    is(&[], 1.34);
    is(&[Gives::FasterMove(33)], 1.34);
    is(&[Gives::FasterMove(50)], 1.5);
    is(&[Gives::SlowerMove(50)], 0.75);
}

/// When a spell of 2 s is finished.
// https://wiki.guildwars.com/wiki/Activation_time
#[test]
fn several_skills_make_casting_at_most_a_quarter_faster() {
    let takes_as = |own: Fighter, all: &[Gives]| {
        let spell = spell(1, fire(10)).activation(ms(2_000));
        let caster = mage([spell]).fighter(with(own, all.iter().copied()));
        let map = field().foe(target(unarmed().armor(60)));
        let sim = Scenario::new(map).player(caster).start();
        use_skill(&sim, 1);
        wait(&sim, 4_000);
        let log = sim.log();
        let at = |is: fn(&Happened) -> bool| log.iter().find(|it| is(&it.what)).unwrap().at;
        let begun = at(|it| matches!(it, Happened::SkillBegun { .. }));
        let used = at(|it| matches!(it, Happened::SkillUsed { .. }));
        (used - begun).as_millis() as u64
    };
    let takes = |all: &[Gives]| takes_as(unarmed(), all);
    let faster = |percent| Gives::FasterCast(Which::Spells, percent);
    let usual = takes(&[]);
    assert_near(&[takes(&[faster(20), faster(20)])], &[usual - 500]);
    assert_near(&[takes(&[faster(40)])], &[usual - 800]);
    // The same with Essence of Celerity
    let with_essence = |all: &[Gives]| takes_as(unarmed().faster_casts(0.8), all);
    assert_near(&[with_essence(&[])], &[usual - 400]);
    assert_near(&[with_essence(&[faster(20)])], &[usual - 500]);
    assert_near(&[with_essence(&[faster(40)])], &[usual - 800]);
}

/// Each takes 4 arrows of energy of the 4 that there are. Without energy only the oldest one can stay.
// https://wiki.guildwars.com/wiki/Upkeep
#[test]
fn without_energy_the_newest_enchantments_end_first() {
    let keeps = |id| {
        let stay = Stay::new(LONG)
            .upkeep(4)
            .gives(Gives::Health(100 * id as i32));
        let does = Deed::new(Does::Leaves(stay), To::Own);
        SimSkill::new(id, Effect::Nothing).activation(ms(50)).does(
            SkillKind::Enchantment,
            Aim::Own,
            [does],
        )
    };
    let character = mage([keeps(1), keeps(2), keeps(3)]).energy(30);
    let sim = Scenario::new(field().foe(target(unarmed())))
        .player(
            character
                .health(500)
                .fighter(unarmed().energy(10).energy_pips(4.0)),
        )
        .start();
    let health = || sim.world(|world| world.player().unwrap().max_health);
    for slot in 1..=3 {
        use_skill(&sim, slot);
        wait(&sim, 1_000);
    }
    assert_eq!(health(), 1_100);
    wait(&sim, 20_000);
    assert_eq!(health(), 600);
}

/// In recordings three of four of those 250 to 500 from the first foe were on their way 0.5 s after its first deed, and nearly all of
/// the nearest ones within some seconds.
#[test]
fn foes_come_to_help_one_after_the_other() {
    let moved_after = |time, seed| {
        let foe = |x| {
            let foe = Foe::at(x, 0.0).notices(950.0).reach(300.0);
            foe.fighter(unarmed())
        };
        let sim = Scenario::new(field().foe(foe(900.0)).foe(foe(1_050.0)))
            .player(mage([]).health(100_000))
            .seed(seed)
            .start();
        wait(&sim, time);
        sim.world(|world| world.foes()[1].position.x < 1_049.0)
    };
    let part = |time| (0..200).filter(|&seed| moved_after(time, seed)).count() as f32 / 200.0;
    let at_once = part(400);
    assert!((0.65..0.88).contains(&at_once), "{at_once}");
    assert!(part(15_000) > 0.97);
}

/// In recordings as many of those 300 to 1,000 away walked to the party within 3 s, whatever the distance. That is about 8 of 10
/// of those who come at all. Here it is 95%, because none of these has turned around first.
#[test]
fn those_far_from_the_first_foe_come_as_soon_as_those_near_it() {
    let comes_in_time = |away: f32, seed| {
        let foe = |x| {
            let foe = Foe::at(x, 0.0).notices(950.0).reach(300.0);
            foe.fighter(unarmed()).in_group(1)
        };
        let foes = [foe(900.0), foe(900.0 + away)];
        let sim = Scenario::new(foes.into_iter().fold(field(), Map::foe))
            .player(mage([]).health(100_000))
            .seed(seed)
            .start();
        wait(&sim, 3_300);
        sim.world(|world| world.foes()[1].position.x < 899.0 + away)
    };
    for away in [300.0, 900.0] {
        let part = (0..200).filter(|&seed| comes_in_time(away, seed)).count() as f32 / 200.0;
        assert!((0.75..0.99).contains(&part), "{away}: {part}");
    }
}

/// "Auto attacking can be cancelled by moving": https://wiki.guildwars.com/wiki/Auto_attack
#[test]
fn the_player_ends_an_attack_that_has_not_hit_yet_by_moving() {
    let hits = |walks: bool| {
        let weapon = Fighter::new(20).weapon((50, 50), DamageKind::Physical, ms(2_000));
        let player = Character::new().reach(1_000.0).fighter(weapon);
        let map = field().foe(target(Fighter::new(20)));
        let sim = Scenario::new(map).player(player).start();
        let foe = sim.world(|world| world.foes()[0].id);
        sim.send(&Command::Attack(foe)).unwrap();
        wait(&sim, 200);
        if walks {
            sim.send(&Command::Move(Position::new(0.0, 300.0))).unwrap();
        }
        wait(&sim, 1_500);
        let log = sim.log().into_iter();
        log.filter(|it| matches!(it.what, Happened::Hurt { who: Who::Foe, .. }))
            .count()
    };
    assert_eq!(hits(false), 1);
    assert_eq!(hits(true), 0);
}

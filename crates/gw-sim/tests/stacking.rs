//! What skills do together, and who else gets something from what one has on. All numbers are worked out by hand from the rules of
//! the wiki.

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

fn skill(id: u32, kind: SkillKind, aim: Aim, deeds: impl IntoIterator<Item = Deed>) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .recharge(ms(0))
        .energy(0)
        .does(kind, aim, deeds)
}

fn at_foe(id: u32, does: Does) -> SimSkill {
    let deed = Deed::new(does, To::Target);
    skill(id, SkillKind::Spell, Aim::Foe, [deed])
}

fn for_self(id: u32, does: Does) -> SimSkill {
    skill(id, SkillKind::Other, Aim::Own, [Deed::new(does, To::Own)])
}

fn stays(gives: Gives) -> Does {
    Does::Leaves(Stay::new(LONG).gives(gives))
}

fn damage(points: u32) -> Does {
    Does::Damage(points, None)
}

fn character(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let character = Character::new().health(500).energy(100).reach(1_000.0);
    skills
        .into_iter()
        .fold(character.fighter(unarmed()), Character::skill)
}

/// It does nothing by itself, and stays where it is.
fn rooted(x: f32) -> Foe {
    let foe = Foe::at(x, 0.0).health(1_000).notices(0.0);
    foe.moves(Moves::Never).fighter(unarmed())
}

fn scenario(foes: impl IntoIterator<Item = Foe>) -> Scenario {
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    Scenario::new(foes.into_iter().fold(field, Map::foe))
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

/// The player uses it, on the first foe if it is for foes.
fn use_skill(sim: &Sim, slot: u8) {
    let slot = SkillSlot::new(slot).unwrap();
    let target = Some(sim.world(|world| world.foes()[0].id));
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(Command::UseSkill { slot, target }).unwrap();
}

/// So many times somebody of the other side lost exactly this much.
fn hits(sim: &Sim, wanted: f32) -> usize {
    let log = sim.log().into_iter();
    log.filter(|it| {
        matches!(it.what, Happened::Hurt { who: Who::Foe, points, .. } if points.round() == wanted)
    })
    .count()
}

fn healed(sim: &Sim) -> Vec<f32> {
    let log = sim.log().into_iter();
    log.filter_map(|it| match it.what {
        Happened::Healed { points, .. } => Some(points.round()),
        _ => None,
    })
    .collect()
}

/// "These foes take damage each time they gain or lose a condition", and "Fragility deals no damage upon reapplying a condition".
/// https://wiki.guildwars.com/wiki/Fragility
#[test]
fn a_condition_that_comes_or_goes_can_do_something_but_not_the_same_one_once_more() {
    let hex = [When::GetsCondition, When::LosesCondition]
        .into_iter()
        .fold(Stay::new(LONG), |stay, when| {
            stay.on(when, Deed::new(damage(17), To::Holder))
        });
    let weak = |seconds| Does::Leaves(Stay::condition(Condition::Weakness, ms(seconds)));
    let skills = [
        at_foe(1, Does::Leaves(hex)),
        at_foe(2, weak(10_000)),
        at_foe(3, weak(12_000)),
        at_foe(4, Does::RemoveConditions),
    ];
    let sim = scenario([rooted(900.0)]).player(character(skills)).start();
    let after = |slot: Option<u8>, milliseconds| {
        if let Some(slot) = slot {
            use_skill(&sim, slot);
        }
        wait(&sim, milliseconds);
        hits(&sim, 17.0)
    };
    assert_eq!(after(Some(1), 1_500), 0);
    assert_eq!(after(Some(2), 1_500), 1);
    assert_eq!(after(Some(3), 1_500), 1);
    // Its time is over
    assert_eq!(after(None, 12_000), 2);
    assert_eq!(after(Some(2), 1_500), 3);
    // Taken away
    assert_eq!(after(Some(4), 1_500), 4);
}

/// "Damage to creatures in its range whenever a creature of the same type dies": https://wiki.guildwars.com/wiki/Edge_of_Extinction
#[test]
fn a_death_can_hurt_others_of_the_same_kind() {
    let hurts = Deed::new(damage(43), To::LikeHolder).against([Against::HealthBelow(90)]);
    let zone = Stay::new(LONG).on(When::Dies, hurts);
    let spirit = Spirit::new(8, LONG).zone(ZoneFor::All, zone);
    let all = To::FoesAround {
        range: 2_000.0,
        with_target: true,
        most: None,
    };
    let is_a = |x, creature| rooted(x).fighter(unarmed().creature(creature));
    let foes = [
        is_a(900.0, "Yeti"),
        is_a(700.0, "Yeti"),
        is_a(500.0, "Naga"),
    ];
    let skills = [
        for_self(1, Does::Summon(spirit)),
        skill(2, SkillKind::Spell, Aim::Foe, [Deed::new(damage(200), all)]),
        at_foe(3, damage(2_000)),
    ];
    let lost_by_wounded = |are_wounded: bool| {
        let sim = scenario(foes.clone())
            .player(character(skills.clone()))
            .start();
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        if are_wounded {
            use_skill(&sim, 2);
            wait(&sim, 2_000);
        }
        use_skill(&sim, 3);
        wait(&sim, 2_000);
        hits(&sim, 43.0)
    };
    assert_eq!(lost_by_wounded(true), 1);
    assert_eq!(lost_by_wounded(false), 0);
}

/// "Heals two additional allies near target ally": https://wiki.guildwars.com/wiki/Healing_Ribbon
#[test]
fn only_so_many_others_can_get_something() {
    let others = To::SomeAlliesAround {
        range: 5_000.0,
        most: 2,
    };
    let heals = skill(
        1,
        SkillKind::Spell,
        Aim::Own,
        [Deed::new(Does::Heal(82), others)],
    );
    let party = scenario([rooted(900.0)]).player(character([heals]));
    let sim = (1..=4)
        .fold(party, |all, id| all.hero(HeroId(id), character([])))
        .start();
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert_eq!(healed(&sim), [82.0, 82.0]);
}

/// "Nature Rituals will kill existing allied and enemy spirits of the same type", and Binding Rituals only those of allies.
/// https://wiki.guildwars.com/wiki/Effect_stacking
#[test]
fn a_nature_ritual_also_ends_that_of_the_other_side() {
    const WINTER: u32 = 462;
    const SHELTER: u32 = 982;
    let stand = |id: u32| {
        let summons = Deed::new(Does::Summon(Spirit::new(10, LONG)), To::Own);
        let ritual = skill(id, SkillKind::Ritual, Aim::Own, [summons]).recharge(LONG);
        let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
        let foe = foe.fighter(unarmed().energy(50)).skill(ritual.clone());
        let sim = scenario([foe]).player(character([ritual])).start();
        let made = || {
            let log = sim.log().into_iter();
            log.filter(|it| matches!(it.what, Happened::SkillUsed { .. }))
                .count()
        };
        while made() == 0 {
            wait(&sim, 100);
            assert!(sim.world(|world| world.now()) < LONG);
        }
        wait(&sim, 1_000);
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let agents = session.agents().unwrap();
        let spirits = agents.iter().filter(|it| {
            sim.world(|world| world.made_with(it.id)).is_some() && !it.is_dead() && it.health > 0.0
        });
        spirits.count()
    };
    assert_eq!(stand(WINTER), 1);
    assert_eq!(stand(SHELTER), 2);
}

/// https://wiki.guildwars.com/wiki/Effect_stacking#Effect_caps: movement at most 50% slower and healing at most 40% less by several
/// skills together, and "in most cases, this cap can be exceeded by a single source".
#[test]
fn several_skills_together_have_a_limit_that_one_by_itself_does_not() {
    // How far it comes in 4 s
    let way = |percents: &[u32]| {
        let slower = |percent: &u32| Gives::SlowerMove(*percent);
        let skills = percents.iter().zip(1..);
        let skills = skills.map(|(it, id)| for_self(id, stays(slower(it))));
        let sim = scenario([rooted(900.0)]).player(character(skills)).start();
        for slot in 1..=percents.len() as u8 {
            use_skill(&sim, slot);
            wait(&sim, 1_500);
        }
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let to = Position::new(0.0, 3_000.0);
        session.send(Command::Move(to)).unwrap();
        wait(&sim, 4_000);
        sim.world(|world| world.player().unwrap().position.y)
    };
    let usual = way(&[]);
    let part = |percents: &[u32]| (way(percents) / usual * 100.0).round();
    assert_eq!(part(&[30]), 70.0);
    assert_eq!(part(&[40, 50]), 50.0);
    assert_eq!(part(&[90, 50]), 10.0);

    let heals = |percents: &[i32]| {
        let skills = percents.iter().zip(2..);
        let skills = skills.map(|(it, id)| for_self(id, stays(Gives::MoreHealing(*it))));
        let heal = std::iter::once(for_self(1, Does::Heal(100)));
        let sim = scenario([rooted(900.0)])
            .player(character(heal.chain(skills)))
            .start();
        for slot in (1..=percents.len() as u8 + 1).rev() {
            use_skill(&sim, slot);
            wait(&sim, 1_500);
        }
        healed(&sim)
    };
    assert_eq!(heals(&[-20]), [80.0]);
    assert_eq!(heals(&[-30, -20]), [60.0]);
    assert_eq!(heals(&[-50, -20]), [50.0]);
    assert_eq!(heals(&[-20, 50]), [120.0]);
}

/// Each of them has only so much health left that it dies when one more than for the last one is dead. In four recordings of the bot
/// Mantids all that had come together died like this, up to 20 of them within a second.
#[test]
fn a_death_can_kill_the_next_one_and_so_on() {
    const LOSES: u32 = 43;
    let hurts = Deed::new(damage(LOSES), To::LikeHolder).against([Against::HealthBelow(90)]);
    let zone = Stay::new(LONG).on(When::Dies, hurts);
    let spirit = Spirit::new(8, LONG).zone(ZoneFor::All, zone);
    let all = To::FoesAround {
        range: 2_000.0,
        with_target: true,
        most: None,
    };
    // The player kills the first one, and the last one is the next to die
    let deaths = std::iter::once(0).chain((1..10).rev());
    let foes = deaths.map(|deaths| {
        let left = (LOSES * deaths).max(10) - 5;
        rooted(500.0 + 40.0 * deaths as f32).health(200 + left)
    });
    let foes: Vec<_> = foes.collect();
    let skills = [
        for_self(1, Does::Summon(spirit)),
        skill(2, SkillKind::Spell, Aim::Foe, [Deed::new(damage(200), all)]),
        at_foe(3, damage(5)),
    ];
    let sim = scenario(foes).player(character(skills)).start();
    let living = || sim.world(|world| world.foes().iter().filter(|foe| !foe.is_dead()).count());
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    use_skill(&sim, 2);
    wait(&sim, 2_000);
    assert_eq!(living(), 10);
    use_skill(&sim, 3);
    wait(&sim, 2_000);
    assert_eq!(living(), 0);
}

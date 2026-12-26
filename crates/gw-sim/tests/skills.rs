//! The table with the real numbers of the skills.

#![allow(clippy::unwrap_used)]

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const HEALING_SIGNET: SkillId = SkillId(1);
const WHIRLING_DEFENSE: SkillId = SkillId(450);

/// Wiki, Healing Signet: 82...154...172 health at the ranks 0, 12 and 15.
#[test]
fn values_grow_with_the_rank() {
    let scale = skills::numbers(HEALING_SIGNET).unwrap().scale;
    assert_eq!(
        [0, 12, 15].map(|rank| skills::at_rank(scale, rank)),
        [82, 154, 172]
    );
    // Some get smaller: 10 - 6 * 5 / 15
    assert_eq!(skills::at_rank((10, 4), 5), 8);
}

#[test]
fn a_real_skill_costs_and_lasts_what_it_does_in_the_game() {
    // 10 energy, 60 s recharge. 8 to 20 s: 17.6 at rank 12
    let skill = SimSkill::real(WHIRLING_DEFENSE, 12, Effect::Nothing).unwrap();
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let player = Character::new().skill(skill);
    let sim = Scenario::new(field).player(player).start();
    let data = sim.skill(WHIRLING_DEFENSE).unwrap();
    assert_eq!(
        (data.energy, data.recharge, data.activation),
        (10, ms(60_000), ms(0))
    );

    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let me = session.player_id().unwrap();
    session
        .send(Command::UseSkill {
            slot: SkillSlot::new(1).unwrap(),
            target: Some(me),
        })
        .unwrap();
    let is_there = || {
        let effects = session.effects(Member::Player).unwrap();
        effects.iter().any(|it| it.skill == WHIRLING_DEFENSE)
    };
    session.sleep(ms(17_000)).unwrap();
    assert!(is_there());
    session.sleep(ms(2_000)).unwrap();
    assert!(!is_there());
}

#[test]
fn a_skill_that_does_not_exist_has_no_numbers() {
    assert!(SimSkill::real(SkillId(60_000), 12, Effect::Nothing).is_none());
}

/// The wurm of the Desolation gives the player fewer skills, also right after or in the middle of a skill from a place that the new bar
/// does not have.
#[test]
fn another_skill_bar_forgets_the_last_skill_of_the_old_one() {
    let spell = |id: u32| {
        let heals = Deed::new(Does::Heal(10), To::Own);
        SimSkill::new(id, Effect::Nothing)
            .activation(ms(1_000))
            .does(SkillKind::Spell, Aim::Own, [heals])
    };
    for (waits, casts) in [(300, vec![4]), (1_500, vec![3, 4])] {
        let player = (1..=3).fold(Character::new(), |player, id| player.skill(spell(id)));
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let sim = Scenario::new(field).player(player).start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let use_skill = |slot: u8| {
            let slot = SkillSlot::new(slot).unwrap();
            sim.send(&Command::UseSkill { slot, target: None }).unwrap();
        };
        use_skill(3);
        session.sleep(ms(waits)).unwrap();
        sim.world(|world| world.change_skills(&[spell(4)]));
        use_skill(1);
        session.sleep(ms(2_000)).unwrap();
        let done = sim.log().into_iter().filter_map(|entry| match entry.what {
            Happened::SkillUsed { skill, .. } => Some(skill.0),
            _ => None,
        });
        assert_eq!(done.collect::<Vec<_>>(), casts, "after {waits} ms");
    }
}

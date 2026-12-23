//! The table with the real numbers of the skills.

#![allow(clippy::unwrap_used)]

use gw_core::*;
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

//! What each skill was good for in a fight. All numbers are worked out by hand from the rules of the wiki.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const PLAYER: AgentId = AgentId(1);

fn at_foe(id: u32, kind: SkillKind, deeds: impl IntoIterator<Item = Deed>) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(250))
        .recharge(Duration::from_secs(60))
        .does(kind, Aim::Foe, deeds)
}

fn player(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let bow = Fighter::new(20).weapon((10, 10), DamageKind::Piercing, ms(1_000));
    let character = Character::new()
        .health(5_000)
        .energy(100)
        .reach(1_000.0)
        .fighter(bow.armor(60));
    skills.into_iter().fold(character, Character::skill)
}

fn foe() -> Foe {
    let unarmed = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_750));
    Foe::at(900.0, 0.0)
        .health(5_000)
        .reach(1_000.0)
        .fighter(unarmed.armor(60).energy(50))
}

fn fight(skills: impl IntoIterator<Item = SimSkill>, foe: Foe) -> Sim {
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe);
    Scenario::new(map).player(player(skills)).start()
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

fn use_skill(sim: &Sim, slot: u8) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    let foe = sim.world(|world| world.foes()[0].id);
    let slot = SkillSlot::new(slot).unwrap();
    let target = Some(foe);
    session.send(Command::UseSkill { slot, target }).unwrap();
}

/// By whom, with which skill, and how many points foes have lost at once.
fn blamed(sim: &Sim) -> Vec<(AgentId, u32, f32)> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Hurt {
            who: Who::Foe,
            by,
            skill,
            points,
            ..
        } => Some((by, skill.0, points.round())),
        _ => None,
    })
    .collect()
}

#[test]
fn each_hit_has_the_skill_that_it_comes_from() {
    let fire = Deed::new(Does::Damage(100, Some(DamageKind::Fire)), To::Target);
    let harder = Deed::new(Does::StrikeHarder(25), To::Target);
    let skills = [
        at_foe(7, SkillKind::Spell, [fire]),
        at_foe(8, SkillKind::Attack, [harder]),
    ];
    let sim = fight(skills, foe().notices(0.0));
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    use_skill(&sim, 2);
    wait(&sim, 5_000);
    let all = blamed(&sim);
    assert_eq!(all[0], (PLAYER, 7, 100.0), "{all:?}");
    let with_attack = all.iter().find(|(_, skill, _)| *skill == 8);
    assert!(with_attack.is_some_and(|it| it.2 >= 35.0), "{all:?}");
    // Afterwards the weapon goes on alone
    assert_eq!(all.last(), Some(&(PLAYER, 0, 10.0)), "{all:?}");
}

/// Backfire: the foe hurts itself with its own spell, and still the player did it.
#[test]
fn a_hex_is_blamed_for_what_it_does_later() {
    let hurts = Deed::new(Does::Damage(119, None), To::Holder);
    let stay = Stay::new(Duration::from_secs(30)).on(When::Uses(Which::Spells), hurts);
    let backfire = Deed::new(Does::Leaves(stay), To::Target);
    let nothing = Deed::new(Does::Damage(1, None), To::Target);
    let own = at_foe(9, SkillKind::Spell, [nothing]).activation(ms(3_000));
    let sim = fight([at_foe(7, SkillKind::Hex, [backfire])], foe().skill(own));
    use_skill(&sim, 1);
    wait(&sim, 12_000);
    assert!(blamed(&sim).contains(&(PLAYER, 7, 119.0)));
}

/// https://wiki.guildwars.com/wiki/Health_degeneration: an arrow is 2 health in a second. Burning has 7, and this hex 3 more.
#[test]
fn arrows_are_shared_by_what_has_brought_them() {
    let four = Duration::from_secs(4);
    let leaves = |stay| Deed::new(Does::Leaves(stay), To::Target);
    let burning = leaves(Stay::condition(Condition::Burning, four));
    let hex = leaves(Stay::new(four).gives(Gives::HealthPips(-3.0)));
    let skills = [
        at_foe(7, SkillKind::Spell, [burning]),
        at_foe(8, SkillKind::Hex, [hex]),
    ];
    let sim = fight(skills, foe().notices(0.0));
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    use_skill(&sim, 2);
    wait(&sim, 8_000);
    let lost = |of: u32| {
        sim.world(|world| {
            let all = world.lost_to_arrows();
            let own =
                all.filter(|(who, by, skill, _)| (*who, *by, skill.0) == (Who::Foe, PLAYER, of));
            own.map(|(.., points)| points).sum::<f32>()
        })
    };
    // 2 x 7 x 4 and 2 x 3 x 4, and it is looked at every tenth of a second
    assert!((lost(7) - 56.0).abs() <= 3.0, "{}", lost(7));
    assert!((lost(8) - 24.0).abs() <= 3.0, "{}", lost(8));
}

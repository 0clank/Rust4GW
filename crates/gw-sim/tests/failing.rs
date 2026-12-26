//! Skills that come to nothing, because a hex lets them fail or because their target has died, and how long skills take.
//! https://wiki.guildwars.com/wiki/Fail

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(60);
const FAR: f32 = 1_000.0;

fn unarmed() -> Fighter {
    Fighter::new(20)
        .weapon((0, 0), DamageKind::Physical, ms(1_750))
        .armor(60)
}

fn spell(id: u32, aim: Aim, does: Does, to: To) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(FAR)
        .activation(ms(250))
        .energy(0)
        .recharge(ms(0))
        .does(SkillKind::Spell, aim, [Deed::new(does, to)])
}

fn at_foe(id: u32, does: Does) -> SimSkill {
    spell(id, Aim::Foe, does, To::Target)
}

fn damage(points: u32) -> Does {
    Does::Damage(points, None)
}

/// Mistrust, but without its damage.
fn mistrust(id: u32) -> SimSkill {
    let fails = Stay::new(LONG).gives(Gives::SpellFails);
    at_foe(id, Does::Leaves(fails))
}

fn player(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let character = Character::new().health(5_000).energy(100).reach(FAR);
    let character = character.fighter(unarmed().energy_pips(0.0));
    skills.into_iter().fold(character, Character::skill)
}

fn foe(x: f32) -> Foe {
    let foe = Foe::at(x, 0.0).health(1_000).reach(FAR);
    foe.moves(Moves::Never).fighter(unarmed().energy(50))
}

/// It does not begin to fight by itself.
fn idle(x: f32) -> Foe {
    foe(x).notices(0.0)
}

fn start(foes: impl IntoIterator<Item = Foe>, player: Character) -> Sim {
    start_with(foes, player, 0)
}

fn start_with(foes: impl IntoIterator<Item = Foe>, player: Character, seed: u64) -> Sim {
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(field, Map::foe);
    Scenario::new(map).player(player).seed(seed).start()
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

/// On the foe that stands at this place.
fn use_at(sim: &Sim, slot: u8, x: f32) {
    let foes = sim.world(|world| world.foes());
    let near = foes.iter().find(|it| (it.position.x - x).abs() < 1.0);
    let command = Command::UseSkill {
        slot: SkillSlot::new(slot).unwrap(),
        target: Some(near.unwrap().id),
    };
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(command).unwrap();
}

/// When this skill began, failed and was used.
fn times(sim: &Sim, wanted: u32) -> [Vec<Duration>; 3] {
    let mut all = [const { Vec::new() }; 3];
    for entry in sim.log() {
        let (place, skill) = match entry.what {
            Happened::SkillBegun { skill, .. } => (0, skill),
            Happened::SkillFailed { skill, .. } => (1, skill),
            Happened::SkillUsed { skill, .. } => (2, skill),
            _ => continue,
        };
        if skill.0 == wanted {
            all[place].push(entry.at);
        }
    }
    all
}

fn foes_hurt(sim: &Sim) -> Vec<f32> {
    let hurt = sim.log().into_iter().filter_map(|entry| match entry.what {
        Happened::Hurt { who, points, .. } if who == Who::Foe && points > 0.0 => Some(points),
        _ => None,
    });
    hurt.collect()
}

fn wait_until_begun(sim: &Sim, skill: u32) {
    let has_begun = (0..400).any(|_| {
        let has_begun = !times(sim, skill)[0].is_empty();
        if !has_begun {
            wait(sim, 100);
        }
        has_begun
    });
    assert!(has_begun, "nobody began skill {skill}");
}

/// "the affected skill will fail as soon as its activation begins"
#[test]
fn a_spell_fails_when_it_begins_if_the_hex_is_there_already() {
    let slow = at_foe(1, damage(100)).activation(ms(3_000));
    let sim = start([idle(900.0).skill(slow)], player([mistrust(2)]));
    use_at(&sim, 1, 900.0);
    wait_until_begun(&sim, 1);
    let [begun, failed, used] = times(&sim, 1);
    assert_eq!(begun[..1], failed);
    assert!(used.is_empty());
}

/// "If the skill is already being activated when the effect causing it to fail is applied, the skill will instead fail at the end"
#[test]
fn a_spell_that_is_hexed_while_it_is_cast_fails_at_its_end() {
    let slow = at_foe(1, damage(100)).activation(ms(3_000));
    let sim = start([foe(900.0).skill(slow)], player([mistrust(2)]));
    wait_until_begun(&sim, 1);
    use_at(&sim, 1, 900.0);
    wait(&sim, 3_500);
    let [begun, failed, used] = times(&sim, 1);
    assert_eq!(failed, [begun[0] + ms(3_000)]);
    assert!(used.is_empty());
}

/// "it recharges instantly and the skill cost [...] is lost". Recorded foes wait 6 s before they use the same one again.
#[test]
fn a_failed_spell_is_ready_again_at_once_but_foes_wait_a_while() {
    let own = at_foe(1, damage(100)).energy(10).recharge(LONG);
    let hexer = foe(900.0).skill(mistrust(2).recharge(LONG));
    let sim = start([hexer], player([own]));
    wait_until_begun(&sim, 2);
    wait(&sim, 300);
    let energy = || sim.world(|world| world.player().unwrap().energy);
    let before = energy();
    use_at(&sim, 1, 900.0);
    wait(&sim, 100);
    assert_eq!(times(&sim, 1)[1].len(), 1);
    assert!((before - energy() - 0.1).abs() < 0.01);
    use_at(&sim, 1, 900.0);
    wait(&sim, 400);
    assert_eq!(times(&sim, 1)[2].len(), 1);

    let waited = |seed| {
        let caster = foe(900.0).skill(at_foe(1, damage(100)));
        let sim = start_with([caster], player([mistrust(2)]), seed);
        use_at(&sim, 1, 900.0);
        wait(&sim, 30_000);
        let [begun, failed, _] = times(&sim, 1);
        let next = begun.iter().find(|at| **at > failed[0]);
        next.map(|at| *at - failed[0])
    };
    // They often attack before they use it
    let shortest = (0..20).filter_map(waited).min().unwrap();
    assert!((ms(6_000)..ms(6_500)).contains(&shortest), "{shortest:?}");
}

/// What kills the first foe at 900 while the player uses the second skill.
fn target_dies(second: SimSkill, foes: impl IntoIterator<Item = Foe>) -> Sim {
    let later = vec![Deed::new(damage(5_000), To::Target)];
    let doom = at_foe(1, Does::Later(ms(2_000), later)).aftercast(ms(0));
    let sim = start(foes, player([doom, second]));
    use_at(&sim, 1, 900.0);
    wait(&sim, 300);
    use_at(&sim, 2, 900.0);
    wait(&sim, 4_500);
    sim
}

/// "Some AoE skills will still activate successfully because they actually consider the target's location". The others fail, but
/// not before their usual end: 824 recorded ones stopped within 0.03 s of it.
#[test]
fn only_a_skill_for_a_place_goes_on_when_its_target_dies() {
    let around = To::FoesAround {
        range: 200.0,
        with_target: true,
        most: None,
    };
    let around = spell(2, Aim::Foe, damage(70), around).activation(ms(3_000));
    let foes = || [idle(900.0), idle(1_000.0), idle(1_200.0)];
    let sim = target_dies(around.clone(), foes());
    let [begun, failed, _] = times(&sim, 2);
    assert_eq!(failed, [begun[0] + ms(3_000)]);
    assert_eq!(foes_hurt(&sim), [1_000.0]);
    let sim = target_dies(around.for_place(), foes());
    assert_eq!(times(&sim, 2)[2].len(), 1);
    assert_eq!(foes_hurt(&sim), [1_000.0, 70.0]);
}

/// In recordings nobody finished a skill on an ally that had died.
#[test]
fn a_skill_on_an_ally_ends_when_that_one_dies() {
    let heal = spell(3, Aim::OtherAlly, Does::Heal(50), To::Target).activation(ms(4_000));
    let healer = foe(950.0).in_group(1).skill(heal.recharge(LONG));
    let patient = foe(900.0).in_group(1);
    let kill = at_foe(2, damage(5_000));
    let sim = start([healer, patient], player([at_foe(1, damage(700)), kill]));
    use_at(&sim, 1, 900.0);
    wait_until_begun(&sim, 3);
    use_at(&sim, 2, 900.0);
    wait(&sim, 6_000);
    let [begun, failed, used] = times(&sim, 3);
    assert_eq!(failed, [begun[0] + ms(4_000)]);
    assert!(used.is_empty());
}

/// Healing Burst of a foe reached only those of its own group in recordings.
#[test]
fn the_party_of_a_foe_is_its_own_group() {
    let healed = |to: To| {
        let burst = spell(3, Aim::Own, Does::Heal(50), to).recharge(LONG);
        let healer = foe(950.0).in_group(1).skill(burst);
        let foes = [
            healer,
            foe(900.0).in_group(1),
            foe(800.0).in_group(2),
            foe(700.0).in_group(2),
        ];
        let around = To::FoesNear {
            range: FAR,
            most: None,
        };
        let harm = spell(1, Aim::Foe, damage(500), around);
        let sim = start(foes, player([harm]));
        use_at(&sim, 1, 900.0);
        wait(&sim, 10_000);
        let log = sim.log().into_iter();
        log.filter(|it| matches!(it.what, Happened::Healed { points, .. } if points > 0.0))
            .count()
    };
    assert_eq!(healed(To::Party(FAR)), 2);
    assert_eq!(healed(To::Allies(FAR)), 4);
}

/// https://wiki.guildwars.com/wiki/Activation_time: what makes skills faster takes 25% at most, all of it together. Fast Casting and
/// the halved time of bosses have no such limit.
#[test]
fn everything_that_makes_casting_faster_shares_one_limit() {
    let took_with = |fighter: Fighter, worn: u32| {
        let faster = Stay::new(LONG).gives(Gives::FasterCast(Which::Spells, 20));
        let faster = spell(1, Aim::Own, Does::Leaves(faster), To::Own);
        let slow = at_foe(2, damage(10)).activation(ms(4_000));
        let slow = slow.worn_faster(worn);
        let player = Character::new().health(500).energy(100).reach(FAR);
        let player = player.fighter(fighter).skill(faster).skill(slow);
        let sim = start([idle(900.0)], player);
        use_at(&sim, 1, 900.0);
        wait(&sim, 2_000);
        use_at(&sim, 2, 900.0);
        wait(&sim, 5_000);
        let [begun, _, used] = times(&sim, 2);
        used[0] - begun[0]
    };
    let took = |fighter| took_with(fighter, 0);
    assert_eq!(took(unarmed()), ms(3_200));
    assert_eq!(took(unarmed().faster_casts(0.8)), ms(3_000));
    // Recorded necromancers with a Bloodstained Insignia cast Animate Bone Fiend in 0.75 s instead of 1 s, with Essence of Celerity too
    assert_eq!(took_with(unarmed(), 25), ms(3_000));
    assert_eq!(took(unarmed().casts_in(0.5)), ms(1_600));
}

/// Signet of Rejuvenation heals once for all in recordings, Wielder's Boon twice.
#[test]
fn points_under_a_condition_can_join_those_before_them() {
    let hits = |second: Deed| {
        let first = Deed::new(damage(30), To::Target);
        let skill = at_foe(1, damage(0)).does(SkillKind::Spell, Aim::Foe, [first, second]);
        let sim = start([idle(900.0)], player([skill]));
        use_at(&sim, 1, 900.0);
        wait(&sim, 1_000);
        foes_hurt(&sim)
    };
    let more = || Deed::new(damage(12), To::Target);
    assert_eq!(hits(more()), [30.0, 12.0]);
    assert_eq!(hits(more().joins()), [42.0]);
    let only = more().joins().against([Against::HealthBelow(50)]);
    assert_eq!(hits(only), [30.0]);
}

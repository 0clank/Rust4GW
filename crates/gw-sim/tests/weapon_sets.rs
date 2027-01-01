//! What changes when the player takes another weapon set in its hands. https://wiki.guildwars.com/wiki/Weapon_swap

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(60);

fn sword() -> Fighter {
    Fighter::new(20)
        .weapon((10, 10), DamageKind::Slashing, ms(1_330))
        .armor(60)
        .energy_pips(0.0)
}

fn spell(id: u32, does: Does) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_000.0)
        .activation(ms(1_000))
        .recharge(ms(4_000))
        .energy(5)
        .does(SkillKind::Spell, Aim::Foe, [Deed::new(does, To::Target)])
}

fn damage(points: u32) -> Does {
    Does::Damage(points, None)
}

fn with(fighter: Fighter, (health, energy): (u32, u32), skill: SimSkill) -> Character {
    let character = Character::new().health(health).energy(energy);
    character.reach(144.0).fighter(fighter).skill(skill)
}

/// With 500 health and 40 energy, and another set with 560 and 25, a bow that hits for 30, and a spell that casts faster.
fn start(foe: Foe) -> Sim {
    let bow = sword().weapon((30, 30), DamageKind::Piercing, ms(2_000));
    let other = with(bow, (560, 25), spell(1, damage(70)).halves(100, 100)).reach(1_000.0);
    let player = with(sword(), (500, 40), spell(1, damage(50))).weapon_set(other);
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(foe);
    Scenario::new(map).player(player).start()
}

fn idle(x: f32) -> Foe {
    let foe = Foe::at(x, 0.0).health(100_000).notices(0.0);
    foe.fighter(sword().weapon((0, 0), DamageKind::Physical, LONG))
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

fn send(sim: &Sim, command: Command) {
    sim.send(&command).unwrap();
}

fn take(sim: &Sim, set: u8) {
    send(sim, Command::ChangeWeaponSet(WeaponSet::new(set).unwrap()));
    wait(sim, 200);
}

fn player(sim: &Sim) -> Agent {
    sim.world(|world| world.player().unwrap())
}

fn foe(sim: &Sim) -> AgentId {
    sim.world(|world| world.foes()[0].id)
}

fn worn(sim: &Sim) -> Option<u8> {
    sim.weapon_set().unwrap().map(WeaponSet::number)
}

fn hurt(sim: &Sim) -> Vec<f32> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Hurt {
            who: Who::Foe,
            points,
            ..
        } => Some(points.round()),
        _ => None,
    })
    .collect()
}

fn use_skill(sim: &Sim) {
    let slot = SkillSlot::all().next().unwrap();
    let target = Some(foe(sim));
    send(sim, Command::UseSkill { slot, target });
}

/// https://guildwars.fandom.com/wiki/Energy: "Changes to capacity also change current energy by the same amount".
#[test]
fn health_and_energy_change_with_the_set_and_come_back_with_the_first_one() {
    let sim = start(idle(900.0));
    use_skill(&sim);
    wait(&sim, 2_000);
    let now = |sim: &Sim| {
        let me = player(sim);
        let health = (me.health * me.max_health as f32).round();
        (
            health,
            me.max_health,
            me.energy_points().round(),
            me.max_energy,
        )
    };
    assert_eq!((worn(&sim), now(&sim)), (Some(1), (500.0, 500, 35.0, 40)));
    take(&sim, 2);
    assert_eq!((worn(&sim), now(&sim)), (Some(2), (560.0, 560, 20.0, 25)));
    take(&sim, 1);
    assert_eq!((worn(&sim), now(&sim)), (Some(1), (500.0, 500, 35.0, 40)));
}

/// https://wiki.guildwars.com/wiki/Weapon_swap: energy that a low set hides cannot be taken away. A foe that takes 30 from 25 leaves
/// none, and the 15 of the other set are there again.
#[test]
fn a_set_with_less_energy_hides_the_rest_from_foes() {
    let takes = |set: u8| {
        let drain = SimSkill::new(9, Effect::Nothing)
            .range(2_000.0)
            .activation(ms(500))
            .recharge(LONG)
            .energy(0);
        let burns = Deed::new(Does::LoseEnergy(30), To::Target);
        let drain = drain.does(SkillKind::Spell, Aim::Foe, [burns]);
        let foe = Foe::at(700.0, 0.0).health(100_000).skill(drain);
        let foe = foe.fighter(
            sword()
                .energy(100)
                .weapon((0, 0), DamageKind::Physical, LONG),
        );
        let sim = start(foe);
        take(&sim, set);
        wait(&sim, 8_000);
        take(&sim, 1);
        player(&sim).energy_points().round()
    };
    assert_eq!(takes(1), 10.0);
    assert_eq!(takes(2), 15.0);
}

/// After a skill, the player attacks by itself.
#[test]
fn attacks_and_skills_are_those_of_the_set_in_the_hands() {
    let sim = start(idle(900.0));
    use_skill(&sim);
    wait(&sim, 6_000);
    let sword = hurt(&sim);
    assert_eq!(sword[0], 50.0);
    assert!(sword.len() > 1, "{sword:?}");
    let is_one = |all: &[f32], damage: f32| {
        // Critical hits are 1.41 times as hard
        let critical = (damage * 1.414).round();
        all.iter().all(|it| *it == damage || *it == critical)
    };
    assert!(is_one(&sword[1..], 10.0), "{sword:?}");

    take(&sim, 2);
    // Half as long to cast, and half as long to recharge: the next one can begin after 0.5 + 2 s and what comes after a spell
    for _ in 0..3 {
        use_skill(&sim);
        wait(&sim, 3_300);
    }
    let bow = hurt(&sim).split_off(sword.len());
    let (spells, shots): (Vec<_>, Vec<_>) = bow.iter().partition(|it| **it == 70.0);
    assert_eq!(spells.len(), 3, "{bow:?}");
    assert!(!shots.is_empty() && is_one(&shots, 30.0), "{bow:?}");
}

/// With a bow it shoots from where it stands, and with a sword it goes there.
#[test]
fn a_set_decides_how_far_the_player_goes_to_attack() {
    let goes = |set: u8| {
        let sim = start(idle(900.0));
        take(&sim, set);
        send(&sim, Command::Attack(foe(&sim)));
        wait(&sim, 5_000);
        assert!(!hurt(&sim).is_empty());
        player(&sim).position.x > 0.0
    };
    assert!(goes(1));
    assert!(!goes(2));
}

/// "Swaps are queued like other actions": a spell goes on, and does what it does with the set with which it began.
#[test]
fn a_set_is_taken_after_the_skill_that_is_being_used() {
    let sim = start(idle(900.0));
    use_skill(&sim);
    wait(&sim, 300);
    take(&sim, 2);
    assert_eq!(worn(&sim), Some(1));
    wait(&sim, 2_000);
    assert_eq!((worn(&sim), hurt(&sim)), (Some(2), vec![50.0]));
}

#[test]
fn a_set_that_nobody_has_said_anything_about_changes_nothing() {
    let sim = start(idle(900.0));
    take(&sim, 4);
    assert_eq!((worn(&sim), player(&sim).max_health), (Some(1), 500));
}

/// A blow that only a sword can do, as Silverwing Slash, for a player with a staff and a sword.
fn start_with_a_staff() -> Sim {
    let blow = |fighter: Fighter, energy| {
        let blow = SimSkill::new(1, Effect::Nothing).weapon(128).energy(0);
        let harder = [Deed::new(Does::StrikeHarder(40), To::Target)];
        let blow = blow.does(SkillKind::Attack, Aim::Foe, harder);
        with(fighter, (500, energy), blow)
    };
    let player = blow(sword().holds(0), 30).weapon_set(blow(sword().holds(128), 10));
    let map = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(idle(100.0));
    Scenario::new(map).player(player).start()
}

/// https://wiki.guildwars.com/wiki/Attack_skill: with the wrong kind of weapon there is only a message.
#[test]
fn an_attack_skill_needs_its_kind_of_weapon() {
    let sim = start_with_a_staff();
    use_skill(&sim);
    wait(&sim, 3_000);
    assert_eq!(hurt(&sim), []);
    let refused = sim.log().into_iter().find_map(|entry| match entry.what {
        Happened::Refused { reason, .. } => Some(reason),
        _ => None,
    });
    assert_eq!(refused, Some("the skill is for another kind of weapon"));
    take(&sim, 2);
    use_skill(&sim);
    wait(&sim, 1_500);
    assert_eq!(hurt(&sim)[0], 50.0);
}

/// Energy can be below 0 after changing to a set with less, https://wiki.guildwars.com/wiki/Energy.
#[test]
fn a_skill_that_takes_no_energy_can_be_used_with_less_than_none() {
    let sim = start_with_a_staff();
    sim.world(|world| world.set_energy(5.0));
    take(&sim, 2);
    assert!(player(&sim).energy_points() <= 0.0);
    use_skill(&sim);
    wait(&sim, 1_500);
    assert_eq!(hurt(&sim)[0], 50.0);
}

//! What skills do to somebody, one kind of effect after the other. All numbers are worked out by hand from the rules of the wiki.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(60);
const NEARBY: f32 = 240.0;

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
        .energy(0)
        .does(kind, aim, deeds)
}

fn at_foe(id: u32, does: Does) -> SimSkill {
    skill(
        id,
        SkillKind::Spell,
        Aim::Foe,
        [Deed::new(does, To::Target)],
    )
}

/// For whoever uses it.
fn for_self(id: u32, does: Does) -> SimSkill {
    skill(id, SkillKind::Other, Aim::Own, [Deed::new(does, To::Own)])
}

fn damage(points: u32) -> Does {
    Does::Damage(points, None)
}

fn stays(gives: Gives) -> Does {
    Does::Leaves(Stay::new(LONG).gives(gives))
}

fn player(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let character = Character::new().health(500).energy(100).reach(1_000.0);
    let character = character.fighter(unarmed());
    skills.into_iter().fold(character, Character::skill)
}

/// It does nothing by itself.
fn idle(x: f32) -> Foe {
    Foe::at(x, 0.0)
        .health(1_000)
        .notices(0.0)
        .fighter(unarmed())
}

/// It uses its skill on the party from where it stands.
fn caster(skill: SimSkill) -> Foe {
    Foe::at(900.0, 0.0)
        .health(1_000)
        .reach(1_000.0)
        .fighter(unarmed().energy(50))
        .skill(skill)
}

fn start(foes: impl IntoIterator<Item = Foe>, skills: impl IntoIterator<Item = SimSkill>) -> Sim {
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let map = foes.into_iter().fold(field, Map::foe);
    Scenario::new(map).player(player(skills)).start()
}

fn send(sim: &Sim, command: Command) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(command).unwrap();
}

fn use_skill(sim: &Sim, slot: u8) {
    let slot = SkillSlot::new(slot).unwrap();
    let target = Some(sim.world(|world| world.foes()[0].id));
    send(sim, Command::UseSkill { slot, target });
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

fn hurt(sim: &Sim, wanted: Who) -> Vec<f32> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Hurt { who, points, .. } if who == wanted && points > 0.0 => Some(points.round()),
        _ => None,
    })
    .collect()
}

/// What the foes lose when the player has used these skills, one after the other.
fn foes_lose(foes: impl IntoIterator<Item = Foe>, skills: Vec<SimSkill>) -> Vec<f32> {
    let count = skills.len() as u8;
    let sim = start(foes, skills);
    for slot in 1..=count {
        use_skill(&sim, slot);
        wait(&sim, 2_000);
    }
    hurt(&sim, Who::Foe)
}

/// https://wiki.guildwars.com/wiki/Knock_down: whoever lies does nothing, and what it was casting is lost.
#[test]
fn a_knock_down_stops_a_spell_except_of_those_who_cannot_fall() {
    let party_loses = |gives: Option<Gives>| {
        let slow = at_foe(1, damage(100)).activation(ms(4_000)).recharge(LONG);
        let stand = gives.map_or(damage(0), stays);
        let sim = start(
            [caster(slow)],
            [at_foe(2, stand), at_foe(3, Does::KnockDown(ms(2_000)))],
        );
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        use_skill(&sim, 2);
        wait(&sim, 8_000);
        hurt(&sim, Who::Party)
    };
    assert!(party_loses(None).is_empty());
    assert_eq!(party_loses(Some(Gives::Immune(Immune::KnockDown))), [100.0]);
}

/// Mind Wrack and Energy Surge: only the energy that was there counts.
#[test]
fn damage_can_go_by_the_energy_that_a_foe_has_lost() {
    let lost = |energy: u32| {
        let burn = Deed::new(Does::LoseEnergy(10), To::Target);
        let harm =
            Deed::new(damage(0), To::Target).for_each(Each::Points(9), Per::EnergyLost, None);
        let surge = skill(1, SkillKind::Spell, Aim::Foe, [burn, harm]);
        let fighter = unarmed().energy(energy).energy_pips(0.0);
        foes_lose([idle(900.0).fighter(fighter)], vec![surge])
    };
    assert_eq!(lost(30), [90.0]);
    assert_eq!(lost(4), [36.0]);
}

/// Everything that a trap does waits for the first who comes near, and it happens once.
#[test]
fn a_trap_waits_until_a_foe_comes_near() {
    let around = To::FoesAround {
        range: NEARBY,
        with_target: true,
        most: None,
    };
    let trap = Does::Lay(vec![Deed::new(damage(50), around)]);
    let trap = skill(1, SkillKind::Trap, Aim::Own, [Deed::new(trap, To::Own)]);
    let foe = |notices: f32| {
        Foe::at(900.0, 0.0)
            .health(1_000)
            .notices(notices)
            .fighter(unarmed())
    };
    let lost = |notices: f32| {
        let sim = start([foe(notices)], [trap.clone()]);
        use_skill(&sim, 1);
        wait(&sim, 15_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(lost(1_200.0), [50.0]);
    assert!(lost(0.0).is_empty());
}

/// Ward Against Elements: 24 more armor let through 66 of 100, as long as one stands in it.
#[test]
fn a_ward_helps_only_those_who_are_in_it() {
    let lost = |walks: bool| {
        let zone = Zone {
            range: NEARBY,
            lasts: LONG,
            is_for: ZoneFor::Allies,
            stay: Stay::new(LONG).gives(Gives::Armor(24)),
        };
        let ward = Deed::new(Does::Place(zone), To::Own);
        let fire = Does::Damage(100, Some(DamageKind::Fire));
        let fire = at_foe(2, fire).activation(ms(4_000)).recharge(LONG);
        let sim = start(
            [caster(fire)],
            [skill(1, SkillKind::Ward, Aim::Own, [ward])],
        );
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        if walks {
            send(&sim, Command::Move(Position::new(0.0, 500.0)));
        }
        wait(&sim, 9_000);
        hurt(&sim, Who::Party)
    };
    assert_eq!(lost(false), [66.0]);
    assert_eq!(lost(true), [100.0]);
}

/// Death Nova and the like: those around the one who dies, and not one who stands far away.
#[test]
fn something_can_wait_until_its_holder_dies() {
    let around = To::FoesAroundHolder {
        range: NEARBY,
        with_holder: false,
    };
    let stay = Stay::new(LONG).on(When::Dies, Deed::new(damage(70), around));
    let hex = at_foe(1, Does::Leaves(stay));
    let kill = at_foe(2, damage(2_000));
    let lost = foes_lose([idle(900.0), idle(1_000.0), idle(1_600.0)], vec![hex, kill]);
    let of_others: Vec<f32> = lost.into_iter().filter(|it| *it == 70.0).collect();
    assert_eq!(of_others, [70.0]);
}

/// https://wiki.guildwars.com/wiki/Sacrifice: a part of the most health.
#[test]
fn a_sacrifice_costs_health() {
    let sim = start([idle(900.0)], [at_foe(1, damage(10)).sacrifices(17)]);
    use_skill(&sim, 1);
    // It comes back by itself soon
    let least = (0..10).map(|_| {
        wait(&sim, 100);
        sim.world(|world| world.player().unwrap().health * 500.0)
    });
    assert_eq!(least.fold(500.0, f32::min).round(), 415.0);
    assert_eq!(hurt(&sim, Who::Foe), [10.0]);
}

/// Masochism adds ranks to some attributes, and only as long as it is on.
#[test]
fn a_skill_can_do_more_while_something_adds_ranks_to_its_attribute() {
    let spell = |attribute| {
        let strong = at_foe(2, damage(60));
        at_foe(2, damage(50)).of(attribute).with_more_ranks(strong)
    };
    let more = for_self(1, stays(Gives::Ranks("Death Magic")));
    let lost = |skills| foes_lose([idle(900.0)], skills);
    assert_eq!(lost(vec![more.clone(), spell("Death Magic")]), [60.0]);
    assert_eq!(lost(vec![more, spell("Curses")]), [50.0]);
    assert_eq!(lost(vec![spell("Death Magic")]), [50.0]);
}

/// Spell Breaker and Obsidian Flesh.
#[test]
fn spells_do_nothing_to_those_who_are_immune_to_them_but_other_skills_do() {
    let other = |id| {
        let deed = Deed::new(damage(30), To::Target);
        skill(id, SkillKind::Signet, Aim::Foe, [deed])
    };
    let guard = at_foe(1, stays(Gives::Immune(Immune::Spells)));
    let lost = foes_lose([idle(900.0)], vec![guard, at_foe(2, damage(50)), other(3)]);
    assert_eq!(lost, [30.0]);
}

/// A spell of 4 s takes 2 s with 50% less, and 6 s with 50% more.
#[test]
fn spells_can_be_cast_faster_and_slower() {
    let arrives = |gives: Option<Gives>, after: u64| {
        let slow = at_foe(2, damage(50)).activation(ms(4_000));
        let first = for_self(1, gives.map_or(Does::Heal(0), stays));
        let sim = start([idle(900.0)], [first, slow]);
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        use_skill(&sim, 2);
        wait(&sim, after);
        !hurt(&sim, Who::Foe).is_empty()
    };
    let faster = Some(Gives::FasterCast(Which::Spells, 50));
    let slower = Some(Gives::SlowerCast(Which::Spells, 50));
    let of_signets = Some(Gives::FasterCast(Which::Kind(SkillKind::Signet), 50));
    assert!(!arrives(faster, 1_700) && arrives(faster, 2_500));
    assert!(!arrives(None, 3_700) && arrives(None, 4_500));
    assert!(!arrives(slower, 5_700) && arrives(slower, 6_500));
    assert!(!arrives(of_signets, 3_700));
}

/// Well of the Profane and other skills that use up a corpse: without one nothing happens, and each is there only once.
#[test]
fn a_skill_that_needs_a_corpse_uses_it_up() {
    let well = at_foe(1, damage(40)).needs_corpse();
    let sim = start([idle(900.0), idle(1_000.0)], [well]);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert!(hurt(&sim, Who::Foe).is_empty());
    let corpse = sim.world(|world| world.foes()[1].id);
    sim.world(|world| world.kill(corpse));
    for _ in 0..2 {
        use_skill(&sim, 1);
        wait(&sim, 6_000);
    }
    assert_eq!(hurt(&sim, Who::Foe), [40.0]);
}

/// Blood is Power is for others, and for those who have little energy left.
#[test]
fn heroes_give_energy_to_a_tired_ally_and_not_to_themselves() {
    let used = |costs: u32| {
        let gift = Deed::new(stays(Gives::EnergyPips(5.0)), To::Target);
        let gift = skill(5, SkillKind::Enchantment, Aim::OtherAlly, [gift]);
        let costly = at_foe(1, damage(1)).energy(costs);
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let sim = Scenario::new(field.foe(caster(at_foe(9, damage(1)))))
            .player(player([costly]))
            .hero(HeroId(1), player([gift]))
            .start();
        use_skill(&sim, 1);
        wait(&sim, 8_000);
        let player = sim.world(|world| world.player().unwrap().id);
        let targets = sim.log().into_iter().filter_map(|entry| match entry.what {
            Happened::SkillUsed { skill, target, .. } if skill.0 == 5 => Some(target == player),
            _ => None,
        });
        targets.collect::<Vec<_>>()
    };
    assert_eq!(used(70), [true]);
    assert!(used(0).is_empty());
}

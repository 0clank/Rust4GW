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

/// It does nothing by itself, and stays where it is when others begin to fight, so that they keep their distance.
fn rooted(x: f32) -> Foe {
    idle(x).moves(Moves::Never)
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

/// Foes sometimes attack before they use a skill.
fn wait_until_begun(sim: &Sim, wanted: u32) {
    let is_it =
        |it: &Entry| matches!(it.what, Happened::SkillBegun { skill, .. } if skill.0 == wanted);
    let has_begun = (0..400).any(|_| {
        let has_begun = sim.log().iter().any(is_it);
        if !has_begun {
            wait(sim, 100);
        }
        has_begun
    });
    assert!(has_begun, "nobody began skill {wanted}");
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
        wait_until_begun(&sim, 1);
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

/// Whoever a foe has made, and what it loses by one skill of the player.
fn made_by_a_foe_loses(made: Does, wanted: Who, deeds: impl IntoIterator<Item = Deed>) -> Vec<f32> {
    let made = for_self(1, made).recharge(LONG);
    let harm = skill(2, SkillKind::Spell, Aim::Foe, deeds);
    let sim = start([caster(made)], [harm]);
    wait_until_begun(&sim, 1);
    wait(&sim, 500);
    let target = Some(everybody(&sim, wanted)[0].id);
    let slot = SkillSlot::new(1).unwrap();
    send(&sim, Command::UseSkill { slot, target });
    wait(&sim, 5_000);
    hurt(&sim, wanted)
}

/// https://wiki.guildwars.com/wiki/Minion: "Minions have energy, even though they don't use it."
#[test]
fn minions_and_spirits_can_lose_energy_too() {
    let deeds = || {
        let burn = Deed::new(Does::LoseEnergy(3), To::Target);
        let harm = Deed::new(damage(0), To::Target);
        [burn, harm.for_each(Each::Points(9), Per::EnergyLost, None)]
    };
    let minion = Does::Spawn(servant());
    assert_eq!(
        made_by_a_foe_loses(minion, Who::MinionOfFoe, deeds()),
        [27.0]
    );
    let spirit = Does::Summon(Spirit::new(10, LONG));
    assert_eq!(
        made_by_a_foe_loses(spirit, Who::SpiritOfFoe, deeds()),
        [27.0]
    );
}

/// All of 22 Enfeebling Touches on spirits were told in recordings, unlike what Spirit Transfer takes from them.
#[test]
fn what_a_skill_takes_from_a_spirit_is_told_but_not_if_it_is_its_price() {
    let spirit = || Does::Summon(Spirit::new(10, LONG));
    let touch = Deed::new(Does::LoseHealth(85), To::Target);
    assert_eq!(
        made_by_a_foe_loses(spirit(), Who::SpiritOfFoe, [touch]),
        [85.0]
    );
    // None of 540 Spirit Transfers told what it takes
    let price = Deed::new(Does::LoseHealth(85), To::NearestAnySpirit);
    assert_eq!(made_by_a_foe_loses(spirit(), Who::SpiritOfFoe, [price]), []);
}

/// https://wiki.guildwars.com/wiki/Armor_of_Salvation_(skill): "damage dealt to you is reduced by 5". Recorded hits of Energy Surge were
/// 5 less too, though it ignores armor. Health that is lost or stolen is no damage.
#[test]
fn damage_that_ignores_armor_is_less_for_those_who_take_less_from_all_damage() {
    let loses = |does| {
        let sturdy = idle(900.0).fighter(unarmed().less_damage(5));
        foes_lose([sturdy], vec![at_foe(1, does)])
    };
    assert_eq!(loses(damage(77)), [72.0]);
    assert_eq!(loses(Does::LoseHealth(77)), [77.0]);
    assert_eq!(loses(Does::StealHealth(77)), [77.0]);
}

/// The ashes of a spirit, which take 11 from the foes so near when their holder drops them.
fn ashes(range: f32, stay: Stay) -> SimSkill {
    let foes = To::FoesNear { range, most: None };
    let stay = stay.on(When::Dropped, Deed::new(damage(11), foes));
    let takes = Deed::new(Does::Leaves(stay), To::Own);
    skill(1, SkillKind::Item, Aim::Own, [takes])
}

fn attacks_of(sim: &Sim, wanted: AgentId) -> Vec<Duration> {
    let log = sim.log().into_iter();
    log.filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by == wanted))
        .map(|it| it.at)
        .collect()
}

/// https://wiki.guildwars.com/wiki/Bundle: "Your weapons are disabled: you cannot use them to attack". In 53 of 60 recorded cases foes
/// had begun an attack between two uses of an item spell. Those who still held the ashes nearly never took others.
#[test]
fn foes_drop_ashes_to_attack_and_take_up_others_then() {
    let fight = |stay: Stay| {
        let foe = caster(ashes(1_000.0, stay).recharge(ms(5_000)));
        let sim = start([foe], [at_foe(2, Does::LoseHealth(1))]);
        // It would not take up what only protects without a wound
        use_skill(&sim, 1);
        wait_until_begun(&sim, 1);
        wait(&sim, 30_000);
        sim
    };
    let times = |sim: &Sim, is_it: fn(&Happened) -> bool| {
        let log = sim.log().into_iter().filter(|it| is_it(&it.what));
        log.map(|it| it.at).collect::<Vec<_>>()
    };
    let is_used = |it: &Happened| matches!(it, Happened::SkillUsed { skill, .. } if skill.0 == 1);
    let is_dropped = |it: &Happened| matches!(it, Happened::Hurt { points, .. } if *points > 10.0);

    let sim = fight(Stay::new(LONG));
    let foe = sim.world(|world| world.foes()[0].id);
    let (used, dropped) = (times(&sim, is_used), times(&sim, is_dropped));
    let attacks = attacks_of(&sim, foe);
    assert!(used.len() >= 3, "{used:?}");
    let next = |used: &Duration| attacks.iter().find(|it| *it >= used).copied();
    let next: Vec<_> = used.iter().filter_map(next).collect();
    assert_eq!(dropped, next);

    // Without a reason to drop them it keeps them
    let sim = fight(Stay::new(LONG).gives(Gives::NoAttacks));
    assert_eq!(times(&sim, is_used).len(), 1);
    assert!(times(&sim, is_dropped).is_empty());
}

/// "You cannot use them to attack (nor use attack skills)", https://wiki.guildwars.com/wiki/Bundle. "You always drop bundles when you
/// shadow step", https://wiki.guildwars.com/wiki/Shadow_step, "before, not after, the step".
#[test]
fn the_player_attacks_only_after_a_shadow_step_has_taken_the_ashes() {
    let strikes = Deed::new(Does::StrikeHarder(1), To::Target);
    let skills = [
        ashes(NEARBY, Stay::new(LONG)),
        skill(
            2,
            SkillKind::Spell,
            Aim::Foe,
            [Deed::new(Does::StepToTarget, To::Own)],
        ),
        skill(3, SkillKind::Attack, Aim::Foe, [strikes]),
    ];
    let sim = start([rooted(900.0), rooted(-150.0)], skills);
    let (me, [far, near]) = sim.world(|world| {
        let foes = [world.foes()[0].id, world.foes()[1].id];
        (world.player().unwrap().id, foes)
    });
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    use_skill(&sim, 3);
    wait(&sim, 5_000);
    send(&sim, Command::Attack(near));
    wait(&sim, 5_000);
    assert!(attacks_of(&sim, me).is_empty());

    use_skill(&sim, 2);
    wait(&sim, 1_500);
    let lost: Vec<_> = sim
        .log()
        .into_iter()
        .filter_map(|it| match it.what {
            Happened::Hurt { target, points, .. } if points > 10.0 => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(lost, [near]);
    send(&sim, Command::Attack(far));
    wait(&sim, 3_000);
    assert!(!attacks_of(&sim, me).is_empty());
}

/// The command for bundles drops ashes too, and recorded heroes were seen without a weapon for as long as they held some.
#[test]
fn ashes_are_held_instead_of_a_weapon_until_they_are_dropped() {
    let sim = start([rooted(150.0)], [ashes(NEARBY, Stay::new(LONG))]);
    let has_weapon = || sim.world(|world| world.player().unwrap().weapon_type != 0);
    assert!(has_weapon());
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    assert!(!has_weapon());
    assert!(hurt(&sim, Who::Foe).is_empty());

    send(&sim, Command::DropBundle);
    wait(&sim, 500);
    assert!(has_weapon());
    assert_eq!(hurt(&sim, Who::Foe), [11.0]);
}

/// "Shadow stepping while activating a skill cancels the skill, e.g. if a stance such as Shadow Walk ends while casting."
/// https://wiki.guildwars.com/wiki/Shadow_step
#[test]
fn a_shadow_step_stops_the_skill_that_is_being_used() {
    let lost = |lasts| {
        let back = Stay::new(ms(lasts)).on(When::Ends, Deed::new(Does::StepBack, To::Own));
        let deeds = [
            Deed::new(Does::StepToTarget, To::Own),
            Deed::new(Does::Leaves(back), To::Own),
        ];
        let walk = skill(1, SkillKind::Stance, Aim::Foe, deeds);
        let slow = at_foe(2, damage(50)).activation(ms(3_000));
        let sim = start([rooted(900.0)], [walk, slow]);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        use_skill(&sim, 2);
        wait(&sim, 5_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(lost(20_000), [50.0]);
    assert!(lost(3_000).is_empty());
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

/// "Its effects will trigger if a foe walks in adjacent range of where it is placed", which is 166:
/// https://wiki.guildwars.com/wiki/Trap. Recorded ones waited a second after the last who came near.
#[test]
fn a_trap_goes_off_a_second_after_the_last_foe_has_come() {
    let around = To::FoesAround {
        range: NEARBY,
        with_target: true,
        most: None,
    };
    // The foes that come later are put 250 away, one after the other
    let hits = |foes: Vec<Foe>, later: &[u64]| {
        let trap = Does::Lay(vec![Deed::new(damage(50), around)]);
        let trap = skill(1, SkillKind::Trap, Aim::Own, [Deed::new(trap, To::Own)]);
        let sim = start(foes, [trap]);
        use_skill(&sim, 1);
        let done = |it: &&Entry| matches!(it.what, Happened::SkillUsed { .. });
        while !sim.log().iter().any(|it| done(&it)) {
            wait(&sim, 10);
        }
        for (place, after) in later.iter().enumerate() {
            wait(&sim, *after);
            sim.world(|world| {
                let foe = world.foes()[place].id;
                world.put(foe, Position::new(250.0, 0.0));
            });
        }
        wait(&sim, 10_000);
        let log = sim.log();
        let laid = log.iter().find(done).unwrap().at;
        let hits = log
            .iter()
            .filter(|it| matches!(it.what, Happened::Hurt { points, .. } if points > 0.0));
        hits.map(|it| it.at - laid).collect::<Vec<_>>()
    };
    let after = hits(vec![idle(160.0)], &[]);
    assert_eq!(after.len(), 1);
    assert!(after[0].abs_diff(ms(1_000)) <= ms(20), "{after:?}");
    assert!(hits(vec![idle(180.0)], &[]).is_empty());
    // The second one comes 0.87 s later, and so the first one is not hit alone
    let comes = || idle(1_600.0).notices(1_500.0);
    let after = hits(vec![comes(), comes()], &[0, 870]);
    assert_eq!(after.len(), 2);
    assert_eq!(after[0], after[1]);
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
    let lost = foes_lose(
        [rooted(900.0), rooted(1_000.0), rooted(1_600.0)],
        vec![hex, kill],
    );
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

/// Splinter Weapon and Nightmare Weapon: recorded blows of them come from the one that has it on, and not from the one that cast it. They are
/// only for fighters. "That ally steals", <https://wiki.guildwars.com/wiki/Nightmare_Weapon>, so the holder gets the health too.
#[test]
fn what_a_weapon_spell_does_comes_from_the_one_that_has_it_on() {
    let beside = To::FoesAround {
        range: 166.0,
        with_target: false,
        most: None,
    };
    let splinters = || on_self(When::Hits, damage(40), beside);
    let steals = || on_self(When::Hits, Does::StealHealth(40), To::Target);
    let deeds = [
        (SkillKind::Weapon, splinters(), false),
        (SkillKind::Weapon, steals(), true),
        (SkillKind::Enchantment, splinters(), false),
        (SkillKind::Enchantment, steals(), true),
    ];
    for (kind, does, is_stolen) in deeds {
        let is_from_player = kind == SkillKind::Weapon;
        let helps = skill(5, kind, Aim::OtherAlly, [Deed::new(does, To::Target)]);
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = [idle(100.0), idle(200.0)].into_iter().fold(field, Map::foe);
        let sim = Scenario::new(map)
            .player(player([]).professions(Profession::Warrior, None))
            .hero(HeroId(1), player([helps]))
            .start();
        let target = sim.world(|world| world.foes()[0].id);
        send(&sim, Command::Attack(target));
        wait(&sim, 20_000);
        let player = sim.world(|world| world.player().unwrap().id);
        let log = sim.log().into_iter().filter_map(|entry| match entry.what {
            Happened::Hurt { by, skill, .. } if skill.0 == 5 => Some((false, by == player)),
            Happened::Healed { target, skill, .. } if skill.0 == 5 => {
                Some((true, target == player))
            }
            _ => None,
        });
        let log: Vec<_> = log.collect();
        assert!(log.iter().any(|(is_healed, _)| !is_healed), "{kind:?}");
        assert_eq!(log.iter().any(|(is_healed, _)| *is_healed), is_stolen);
        assert!(
            log.iter().all(|(_, is_it)| *is_it == is_from_player),
            "{kind:?}: {log:?}"
        );
    }
}

fn on_self(when: When, does: Does, to: To) -> Does {
    Does::Leaves(Stay::new(LONG).on(when, Deed::new(does, to)))
}

/// Soul Barbs: a hex that comes later hurts, but not the arrival of Soul Barbs itself.
#[test]
fn something_can_wait_for_the_next_hex() {
    let barbs = |id| {
        let deed = on_self(When::GetsHexOrEnchantment, damage(27), To::Holder);
        skill(id, SkillKind::Hex, Aim::Foe, [Deed::new(deed, To::Target)])
    };
    let hex = Deed::new(stays(Gives::Armor(0)), To::Target);
    let hex = skill(2, SkillKind::Hex, Aim::Foe, [hex]);
    assert!(foes_lose([idle(900.0)], vec![barbs(1)]).is_empty());
    assert_eq!(foes_lose([idle(900.0)], vec![barbs(1), hex]), [27.0]);
}

/// Faithful Intervention: once, when the health falls below half, and not at a hit before or after that.
#[test]
fn something_can_wait_until_less_than_half_of_the_health_is_left() {
    let wait_for_half = on_self(When::BelowHalf, damage(7), To::Holder);
    let skills = vec![
        at_foe(1, wait_for_half),
        at_foe(2, damage(400)),
        at_foe(3, damage(200)),
        at_foe(4, damage(50)),
    ];
    let lost = foes_lose([idle(900.0)], skills);
    assert_eq!(lost.iter().filter(|it| **it == 7.0).count(), 1, "{lost:?}");
    assert!(lost[..2].iter().all(|it| *it != 7.0), "{lost:?}");
}

/// Epidemic: those next to the target burn too, and one who stands further away does not.
#[test]
fn conditions_can_spread_to_those_next_to_the_target() {
    let burn = Does::Leaves(Stay::condition(Condition::Burning, LONG));
    let foes = [rooted(900.0), rooted(1_000.0), rooted(1_400.0)];
    let sim = start(
        foes,
        [at_foe(1, burn), at_foe(2, Does::SpreadConditions(166.0))],
    );
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    use_skill(&sim, 2);
    wait(&sim, 5_000);
    let health = sim.world(|world| world.foes().iter().map(|it| it.health).collect::<Vec<_>>());
    assert!(health[0] < 1.0 && health[1] < 1.0, "{health:?}");
    assert_eq!(health[2], 1.0);
}

/// Shroud of Silence and Pacifism.
#[test]
fn a_foe_can_be_kept_from_spells_or_from_attacks() {
    let party_loses = |gives: Gives| {
        let strong = unarmed()
            .energy(100)
            .weapon((20, 20), DamageKind::Physical, ms(1_750));
        let foe = Foe::at(120.0, 0.0).health(1_000).fighter(strong);
        let foe = foe.skill(
            at_foe(1, damage(100))
                .activation(ms(500))
                .recharge(ms(2_000)),
        );
        let sim = start([foe], [at_foe(2, stays(gives))]);
        use_skill(&sim, 1);
        wait(&sim, 40_000);
        let lost = hurt(&sim, Who::Party);
        // The first of both can have begun before. A spell that kills takes only what is left
        let count = |points: f32| lost.iter().filter(|it| **it == points).count();
        (count(100.0) > 1, count(20.0) > 1)
    };
    assert_eq!(party_loses(Gives::Armor(0)), (true, true));
    assert_eq!(party_loses(Gives::Cannot(Which::Spells)), (false, true));
    assert_eq!(party_loses(Gives::NoAttacks), (true, false));
}

/// Resurrect and Restore Life say how much health somebody comes back with, and Flesh of My Flesh gives half of one's own.
#[test]
fn somebody_can_come_back_with_a_part_of_the_health() {
    let comes_back_with = |health| {
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let revive = Does::Revive { health, energy: 50 };
        let revive = skill(
            1,
            SkillKind::Spell,
            Aim::DeadAlly,
            [Deed::new(revive, To::Target)],
        );
        let sim = Scenario::new(field)
            .player(player([]))
            .hero(HeroId(1), player([revive]))
            .start();
        let id = sim.world(|world| world.player().unwrap().id);
        sim.world(|world| world.kill(id));
        for _ in 0..100 {
            wait(&sim, 100);
            let now = sim.world(|world| world.player().unwrap().health);
            if now > 0.0 {
                return (now * 100.0).round();
            }
        }
        0.0
    };
    assert_eq!(comes_back_with(Some(25)), 25.0);
    assert_eq!(comes_back_with(None), 100.0);
}

/// https://wiki.guildwars.com/wiki/Range: creatures further away than 5,020 fade from sight.
#[test]
fn foes_can_be_seen_up_to_the_range_of_the_wiki() {
    let sim = start([idle(5_015.0), idle(5_030.0)], []);
    let session = Session::new(&sim, Control::new(), 1, |_| {});
    let agents = session.agents().unwrap();
    let mut seen = agents.iter().map(|it| it.position.x);
    assert!(seen.any(|x| x == 5_015.0));
    assert!(agents.iter().all(|it| it.position.x != 5_030.0));
}

/// Patient Spirit heals only if nobody has taken it away, and Watchful Healing only if somebody has.
#[test]
fn something_can_wait_for_its_time_to_run_out_or_for_an_early_end() {
    let hex = Stay::new(ms(5_000))
        .on(When::RunsOut, Deed::new(damage(27), To::Holder))
        .on(When::EndsEarly, Deed::new(damage(13), To::Holder));
    let hex = || {
        let deed = Deed::new(Does::Leaves(hex.clone()), To::Target);
        skill(1, SkillKind::Hex, Aim::Foe, [deed])
    };
    let lost = |second: Does| {
        let sim = start([idle(900.0)], [hex(), at_foe(2, second)]);
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        use_skill(&sim, 2);
        wait(&sim, 8_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(lost(Does::Heal(1)), [27.0]);
    assert_eq!(lost(Does::RemoveKind(SkillKind::Hex, 1)), [13.0]);
}

/// Divine Intervention: the first deadly hit does nothing, and the second one kills.
#[test]
fn a_deadly_hit_can_be_kept_off_once() {
    let alive_after = |hits: u8| {
        let guard = at_foe(1, stays(Gives::Survives(100)));
        let hit = |id| at_foe(id, damage(2_000));
        let sim = start([idle(900.0)], [guard, hit(2), hit(3)]);
        for slot in 1..=1 + hits {
            use_skill(&sim, slot);
            wait(&sim, 2_000);
        }
        sim.world(|world| world.foes()[0].health > 0.0)
    };
    assert!(alive_after(1));
    assert!(!alive_after(2));
}

/// Glyph of Immolation: spells on a foe do more, signets do not.
#[test]
fn something_can_be_added_to_spells_on_a_foe() {
    let when = When::UsesOnFoe(Which::Spells);
    let glyph = || for_self(1, on_self(when, damage(7), To::Target));
    let deed = Deed::new(damage(50), To::Target);
    let signet = skill(2, SkillKind::Signet, Aim::Foe, [deed]);
    let with = |second| {
        let mut lost = foes_lose([idle(900.0)], vec![glyph(), second]);
        lost.sort_by(f32::total_cmp);
        lost
    };
    assert_eq!(with(at_foe(2, damage(50))), [7.0, 50.0]);
    assert_eq!(with(signet), [50.0]);
}

/// Hits for 10 with armor 60, and leaves its master without skills for 8 s when it dies.
fn pet() -> Minion {
    let fighter = Fighter::new(20).weapon((10, 10), DamageKind::Physical, ms(1_000));
    Minion::new(fighter.armor(60), 200, 144.0).as_pet(ms(8_000))
}

fn with_pet(skills: impl IntoIterator<Item = SimSkill>) -> Sim {
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let owner = player(skills).fighter(unarmed().pet(pet()));
    Scenario::new(field.foe(idle(900.0))).player(owner).start()
}

fn pets(sim: &Sim) -> Vec<(AgentId, f32)> {
    let all = sim.world(|world| world.fighting()).into_iter();
    let all = all.filter(|(who, ..)| *who == Who::Minion);
    all.map(|(_, _, agent, health)| (agent.id, health.round()))
        .collect()
}

/// What the hits of a pet took, each of which deals 100 to armor 60 with 12 ranks, and when its attacks began.
fn fights_with(pet: Fighter, master: Fighter, skills: Vec<SimSkill>) -> (Vec<f32>, Vec<Duration>) {
    let pet = pet
        .weapon((100, 100), DamageKind::Slashing, ms(2_000))
        .armor(80);
    let pet = Minion::new(pet, 480, 144.0).as_pet(ms(8_000));
    let count = skills.len() as u8;
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let owner = player(skills).fighter(master.pet(pet));
    let target = idle(900.0).health(100_000);
    let sim = Scenario::new(field.foe(target)).player(owner).start();
    wait(&sim, 500);
    for slot in 1..=count {
        use_skill(&sim, slot);
        wait(&sim, 500);
    }
    let foe = sim.world(|world| world.foes()[0].id);
    let owner = sim.world(|world| world.player().map(|it| it.id));
    send(&sim, Command::Attack(foe));
    wait(&sim, 60_000);
    let log = sim.log().into_iter();
    let begun = log.filter_map(|entry| match entry.what {
        Happened::Attacks { by, .. } if by != foe && Some(by) != owner => Some(entry.at),
        _ => None,
    });
    (hurt(&sim, Who::Foe), begun.collect())
}

/// Measured on https://wiki.guildwars.com/wiki/User:Praise/Pet_Damage: 35.6% without any rank, 50% with 4, 70.7% with 8 and 107% with
/// 14. Critical hits are 1.41 times as hard. Its own level has nothing to do with it.
#[test]
fn a_pet_hits_as_hard_as_the_beast_mastery_of_its_master_makes_it() {
    let least = |rank, skills| {
        let pet = Fighter::new(20).beast_mastery(rank);
        let master = unarmed().rank("Beast Mastery", rank);
        let (hits, _) = fights_with(pet, master, skills);
        hits.into_iter().fold(f32::MAX, f32::min)
    };
    assert_eq!(least(0, vec![]), 35.0);
    assert_eq!(least(4, vec![]), 50.0);
    assert_eq!(least(8, vec![]), 71.0);
    assert_eq!(least(12, vec![]), 100.0);
    assert_eq!(least(14, vec![]), 107.0);
    // Food and the like count for it too
    let more = Gives::MoreRanks(Attributes::All, 4);
    assert_eq!(least(4, vec![for_self(1, stays(more))]), 71.0);
}

/// https://wiki.guildwars.com/wiki/Critical_hit: with 12 ranks, 12 of 100 attacks are critical, and with none no attack.
#[test]
fn a_pet_hits_critically_by_the_beast_mastery_of_its_master() {
    let part = |rank| {
        let pet = Fighter::new(20).beast_mastery(rank);
        let (hits, _) = fights_with(pet, unarmed(), vec![]);
        let usual = hits.iter().copied().fold(f32::MAX, f32::min);
        let critical = hits.iter().filter(|it| **it > usual * 1.3).count();
        critical as f32 / hits.len() as f32
    };
    assert_eq!(part(0), 0.0);
    assert!((0.3..0.7).contains(&part(50)), "{}", part(50));
}

/// https://wiki.guildwars.com/wiki/Brutal_Mauling: it takes 4 s, and does no more than other attacks. Of a black bear, every fourth
/// attack is one: https://wiki.guildwars.com/wiki/User:Praise/Pet_Damage measured 2.589 s for each on average.
#[test]
fn a_pet_with_a_slow_attack_uses_it_after_three_others() {
    let pet = Fighter::new(20).beast_mastery(0);
    let bear = pet.slow_attack(3, SkillId(511), ms(4_000));
    let (hits, begun) = fights_with(bear, unarmed(), vec![]);
    assert!(hits.iter().all(|it| *it == 35.0), "{hits:?}");
    let seconds = |pair: &[Duration]| (pair[1] - pair[0]).as_secs_f32();
    let between: Vec<_> = begun.windows(2).map(seconds).collect();
    assert!(between.len() > 16, "{between:?}");
    for (at, time) in between.iter().enumerate() {
        let usual = if at % 4 == 3 { 4.0 } else { 2.0 };
        assert!((usual..usual + 0.5).contains(time), "{between:?}");
    }
}

/// https://wiki.guildwars.com/wiki/Spawning_Power is for "creatures you create (or animate)", and a pet is neither.
#[test]
fn a_pet_is_no_healthier_by_spawning_power() {
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let owner = player([]).fighter(unarmed().spirits_stronger(48).pet(pet()));
    let sim = Scenario::new(field).player(owner).start();
    wait(&sim, 500);
    let health: Vec<_> = pets(&sim).into_iter().map(|(_, health)| health).collect();
    assert_eq!(health, [200.0]);
}

/// https://wiki.guildwars.com/wiki/Pet_attack: the next attack of the pet does it, and the ones after that do not.
#[test]
fn a_pet_fights_beside_its_master_and_a_pet_attack_counts_once() {
    let harm = Deed::new(damage(33), To::Target);
    let waits = Stay::new(ms(10_000))
        .on(When::Hits, harm)
        .counted(1, When::Hits);
    let attack = skill(
        1,
        SkillKind::PetAttack,
        Aim::Own,
        [Deed::new(Does::Leaves(waits), To::Pet)],
    );
    let sim = with_pet([attack]);
    wait(&sim, 500);
    use_skill(&sim, 1);
    wait(&sim, 500);
    let foe = sim.world(|world| world.foes()[0].id);
    send(&sim, Command::Attack(foe));
    wait(&sim, 9_000);
    let lost = hurt(&sim, Who::Foe);
    assert_eq!(lost.iter().filter(|it| **it == 33.0).count(), 1, "{lost:?}");
    assert!(
        lost.iter().filter(|it| **it == 10.0).count() > 2,
        "{lost:?}"
    );
}

/// https://wiki.guildwars.com/wiki/Luxon_Soldier: those of The Eternal Grove are "accompanied by an Elder Reef Lurker"
#[test]
fn an_ally_of_the_map_has_its_pet_beside_it() {
    let soldier = Summoned::new(unarmed().pet(pet()), 480, 144.0);
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let field = field.ally(MapAlly::new(soldier, Position::new(300.0, 0.0)));
    let sim = Scenario::new(field.foe(idle(4_000.0)))
        .player(player([]).fighter(unarmed()))
        .start();
    wait(&sim, 1_000);
    assert_eq!(pets(&sim).len(), 1);
}

/// https://wiki.guildwars.com/wiki/Pet: its death keeps the master from using skills, and only a skill brings it back.
#[test]
fn a_dead_pet_stays_away_until_a_skill_brings_it_back() {
    let sim = with_pet([at_foe(1, damage(50)), for_self(2, Does::RevivePet(25))]);
    wait(&sim, 1_000);
    let [(first, 200.0)] = pets(&sim)[..] else {
        panic!("{:?}", pets(&sim));
    };
    sim.world(|world| world.kill(first));
    wait(&sim, 5_000);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert!(hurt(&sim, Who::Foe).is_empty());
    assert!(pets(&sim).is_empty());
    wait(&sim, 4_000);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert_eq!(hurt(&sim, Who::Foe), [50.0]);
    use_skill(&sim, 2);
    wait(&sim, 400);
    assert_eq!(pets(&sim).iter().map(|it| it.1).collect::<Vec<_>>(), [50.0]);
}

/// The foe is 900 away and has nothing on at first.
#[test]
fn harm_can_be_only_for_those_close_enough_or_with_a_hex() {
    let only = |id: u32, against: Against| {
        let harm = Deed::new(damage(20), To::Target).against([against]);
        skill(id, SkillKind::Spell, Aim::Foe, [harm])
    };
    let lost = |first: SimSkill| foes_lose([idle(900.0)], vec![first]);
    assert!(lost(only(1, Against::Within(800.0))).is_empty());
    assert_eq!(lost(only(1, Against::Within(1_000.0))), [20.0]);
    // It takes both, and one of them is not enough
    let hex = skill(
        1,
        SkillKind::Hex,
        Aim::Foe,
        [Deed::new(stays(Gives::Armor(0)), To::Target)],
    );
    let poison = at_foe(2, Does::Leaves(Stay::condition(Condition::Crippled, LONG)));
    let then = only(3, Against::SufferingAndMore);
    let nothing = at_foe(1, damage(0));
    let all = [
        (hex.clone(), nothing.clone(), 0),
        (nothing, poison.clone(), 0),
        (hex, poison, 1),
    ];
    for (first, second, hits) in all {
        let lost = foes_lose([idle(900.0)], vec![first, second, then.clone()]);
        assert_eq!(lost.len(), hits);
    }
}

/// Mind Wrack and Wither: once, when the last energy is gone.
#[test]
fn something_can_wait_until_no_energy_is_left() {
    let hex = Stay::new(LONG)
        .on(When::Drained, Deed::new(damage(83), To::Holder))
        .counted(1, When::Drained);
    let lost = |energy| {
        let foe = || idle(900.0).fighter(unarmed().energy(20));
        let hex = Does::Leaves(hex.clone());
        let drain = |id| at_foe(id, Does::LoseEnergy(energy));
        foes_lose([foe()], vec![at_foe(1, hex), drain(2), drain(3)])
    };
    assert!(lost(5).is_empty());
    assert_eq!(lost(20), [83.0]);
}

/// Life Bond: whoever made it takes half of the damage of attacks, less 5.
#[test]
fn somebody_else_can_take_a_part_of_the_damage_of_attacks() {
    let bond = Deed::new(stays(Gives::MakerTakes(50, 5)), To::Target);
    let bond = skill(1, SkillKind::Enchantment, Aim::OtherAlly, [bond]);
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let armed = unarmed().weapon((40, 40), DamageKind::Holy, ms(1_750));
    let sim = Scenario::new(field.foe(idle(100.0)).foe(caster(bond)))
        .player(player([]).fighter(armed))
        .start();
    let attacked = sim.world(|world| world.foes()[0].id);
    send(&sim, Command::Attack(attacked));
    wait(&sim, 10_000);
    let lost = hurt(&sim, Who::Foe);
    assert_eq!(lost[0], 40.0);
    assert!(lost.ends_with(&[15.0, 20.0]), "{lost:?}");
}

/// Shield of Absorption: 5 less from the first hit, 10 less from the second, 15 less from the third.
#[test]
fn a_protection_can_grow_with_each_hit() {
    let shield = at_foe(1, stays(Gives::LessEachTime(5)));
    let hit = |id| at_foe(id, damage(50));
    let lost = foes_lose([idle(900.0)], vec![shield, hit(2), hit(3), hit(4)]);
    assert_eq!(lost, [45.0, 40.0, 35.0]);
}

/// Lightning Javelin: those on the way to the target, and nobody beside or behind it.
#[test]
fn a_skill_can_hit_those_on_the_way_to_the_target() {
    let javelin = at_foe(1, damage(50));
    let on_the_way = Deed::new(damage(30), To::FoesBetween);
    let javelin = javelin.does(SkillKind::Spell, Aim::Foe, [on_the_way]);
    let beside = Foe::at(500.0, 300.0)
        .health(1_000)
        .notices(0.0)
        .fighter(unarmed());
    let foes = [idle(800.0), idle(400.0), beside, idle(1_100.0)];
    let sim = start(foes, [javelin]);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    let is_hurt = |foe: &Agent| foe.health < 1.0;
    let hurt: Vec<_> = sim.world(|world| world.foes().iter().map(is_hurt).collect());
    assert_eq!(hurt, [false, true, false, false]);
}

/// Aggressive Refrain: a shout that ends begins its time anew.
#[test]
fn the_end_of_a_shout_can_renew_something() {
    let refrain = Stay::new(ms(10_000))
        .on(
            When::ShoutEnds,
            Deed::new(Does::Renew(ms(10_000)), To::Holder),
        )
        .on(When::RunsOut, Deed::new(damage(9), To::Holder));
    let refrain = skill(
        1,
        SkillKind::Hex,
        Aim::Foe,
        [Deed::new(Does::Leaves(refrain), To::Target)],
    );
    let shout = Stay::new(ms(4_000)).gives(Gives::Armor(0));
    let after_12_seconds = |kind| {
        let shout = Deed::new(Does::Leaves(shout.clone()), To::Target);
        let sim = start(
            [idle(900.0)],
            [refrain.clone(), skill(2, kind, Aim::Foe, [shout])],
        );
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        use_skill(&sim, 2);
        wait(&sim, 10_000);
        hurt(&sim, Who::Foe).len()
    };
    assert_eq!(after_12_seconds(SkillKind::Shout), 0);
    assert_eq!(after_12_seconds(SkillKind::Hex), 1);
}

/// Wastrel's Demise: 8 more each second.
#[test]
fn harm_can_grow_each_second() {
    let each = Deed::new(damage(0), To::Holder).for_each(Each::Points(8), Per::SecondOn, None);
    let hex = Stay::new(ms(3_500)).on(When::EachSecond, each);
    let lost = foes_lose([idle(900.0)], vec![at_foe(1, Does::Leaves(hex))]);
    let sim_goes_on = lost.windows(2).all(|two| two[1] - two[0] == 8.0);
    assert!(sim_goes_on && !lost.is_empty(), "{lost:?}");
}

/// Desperation Blow: one of the conditions, and never two.
#[test]
fn one_of_several_things_happens_by_chance() {
    let one_of = Does::OneOf(vec![
        Deed::new(damage(3), To::Target),
        Deed::new(damage(4), To::Target),
    ]);
    let skills = (1..=8).map(|id| at_foe(id, one_of.clone())).collect();
    let lost = foes_lose([idle(900.0)], skills);
    assert_eq!(lost.len(), 8);
    assert!(lost.contains(&3.0) && lost.contains(&4.0), "{lost:?}");
}

/// Grenth's Balance: both have the same afterwards, as far as somebody can have it.
#[test]
fn two_can_share_their_health() {
    let sim = start([idle(900.0)], [at_foe(1, Does::ShareHealth)]);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    // 1,000 and 500: the foe gives 250, and the player is full already
    let left = sim.world(|world| (world.foes()[0].health, world.player().unwrap().health));
    assert!((left.0 - 0.75).abs() < 0.01, "{left:?}");
    assert_eq!(left.1, 1.0);
}

/// Drain Delusions takes only hexes of mesmers, which Backfire is, and Barbs is one of a necromancer.
#[test]
fn a_hex_can_be_taken_by_its_profession() {
    const BACKFIRE: u32 = 28;
    const BARBS: u32 = 101;
    let left = |id| {
        let ends = on_self(When::EndsEarly, damage(6), To::Holder);
        let hex = skill(id, SkillKind::Hex, Aim::Foe, [Deed::new(ends, To::Target)]);
        let take = at_foe(2, Does::RemoveHexOf(Profession::Mesmer));
        foes_lose([idle(900.0)], vec![hex, take]).len()
    };
    assert_eq!((left(BACKFIRE), left(BARBS)), (1, 0));
}

/// Shadow Form: the same skill keeps off spells and makes attacks weaker. Burning Speed: it is over after its own time, and not after
/// that of the burning which it leaves then.
#[test]
fn one_skill_can_leave_several_things_on_somebody() {
    let cannot_be_hit = Stay::new(ms(5_000)).gives(Gives::Immune(Immune::Spells));
    let weaker = Stay::new(ms(5_000)).gives(Gives::LessPoints(10));
    let burn = Does::Leaves(Stay::condition(Condition::Burning, ms(30_000)));
    let at_the_end = Stay::new(ms(30_000)).on(When::Ends, Deed::new(damage(9), To::Holder));
    let at_the_end = at_the_end.on(When::Ends, Deed::new(burn, To::Holder));
    let all = [cannot_be_hit, weaker, at_the_end].map(Does::Leaves);
    let all = all.map(|it| Deed::new(it, To::Target));
    let sim = start(
        [idle(900.0)],
        [
            skill(1, SkillKind::Other, Aim::Foe, all),
            at_foe(2, damage(50)),
            skill(
                3,
                SkillKind::Signet,
                Aim::Foe,
                [Deed::new(damage(50), To::Target)],
            ),
        ],
    );
    for slot in 1..=3 {
        use_skill(&sim, slot);
        wait(&sim, 1_500);
    }
    assert_eq!(hurt(&sim, Who::Foe), [40.0]);
    wait(&sim, 3_000);
    assert_eq!(hurt(&sim, Who::Foe)[..2], [40.0, 9.0]);
}

/// https://wiki.guildwars.com/wiki/Shadow_step: beside the target at once, 100 from it as recorded, or away from it.
#[test]
fn a_shadow_step_goes_to_the_target_or_away_from_it() {
    let is_at = |does| {
        let step = Deed::new(does, To::Own);
        let step = skill(1, SkillKind::Spell, Aim::Foe, [step]);
        let sim = start([idle(900.0)], [step]);
        use_skill(&sim, 1);
        wait(&sim, 500);
        sim.world(|world| world.player().unwrap().position.x)
    };
    assert_eq!(is_at(Does::StepToTarget).round(), 800.0);
    assert_eq!(is_at(Does::StepAway(240.0)).round(), -240.0);
}

/// The bridge is another plane over the same street.
#[test]
fn who_shadow_steps_to_somebody_on_a_bridge_is_on_the_bridge() {
    let ground = Ground::drawn(&["######"]).plane(&["...###"]);
    let map = Map::explorable(MapId(1), Position::new(100.0, 100.0))
        .ground(ground)
        .foe(idle(900.0).plane(1));
    let step = Deed::new(Does::StepToTarget, To::Own);
    let step = skill(1, SkillKind::Spell, Aim::Foe, [step]);
    let sim = Scenario::new(map).player(player([step])).start();
    let plane = || sim.world(|world| world.player().unwrap().plane);
    assert_eq!(plane(), 0);
    use_skill(&sim, 1);
    wait(&sim, 500);
    assert_eq!(plane(), 1);
}

/// Scourge Healing: whoever heals the one with the hex is hurt.
#[test]
fn a_healer_can_be_hurt_for_healing() {
    let hex = on_self(When::Healed, damage(67), To::Target);
    let heal = Deed::new(Does::Heal(20), To::Target);
    let heal = skill(1, SkillKind::Spell, Aim::Ally, [heal]);
    let lost = |hex: SimSkill| {
        let foes = [idle(900.0), caster(heal.clone())];
        let sim = start(foes, [hex, at_foe(2, damage(600))]);
        for slot in 1..=2 {
            use_skill(&sim, slot);
            wait(&sim, 1_000);
        }
        wait(&sim, 5_000);
        hurt(&sim, Who::Foe)
    };
    assert!(lost(at_foe(1, hex)).contains(&67.0));
    assert!(!lost(at_foe(1, stays(Gives::Armor(0)))).contains(&67.0));
}

/// Spoil Victor: only when the one it hits has less health than itself.
#[test]
fn a_hex_can_hurt_whoever_attacks_somebody_weaker() {
    let hex = Deed::new(Does::LoseHealth(85), To::Holder).only_if(OnlyIf::HolderHealthier);
    let hex = Does::Leaves(Stay::new(LONG).on(When::Hits, hex));
    let lost = |health: u32| {
        let foe = Foe::at(100.0, 0.0).health(health).fighter(unarmed());
        let sim = start([foe], [at_foe(1, hex.clone())]);
        use_skill(&sim, 1);
        wait(&sim, 6_000);
        hurt(&sim, Who::Foe).contains(&85.0)
    };
    assert_eq!((lost(1_000), lost(400)), (true, false));
}

/// Chilling Winds: the next hex of its attribute stays longer, and the one after that does not.
/// https://wiki.guildwars.com/wiki/Deep_Freeze and https://wiki.guildwars.com/wiki/Backfire have the attributes.
#[test]
fn the_next_hex_of_an_attribute_can_stay_longer() {
    const WATER: &str = "Water Magic";
    const DEEP_FREEZE: u32 = 234;
    const BACKFIRE: u32 = 28;
    let winds = Stay::new(LONG)
        .gives(Gives::LongerOnIt(
            Which::KindOfAttribute(SkillKind::Hex, WATER),
            100,
        ))
        .counted(1, When::GetsHexOf(WATER));
    let is_over_after_five_seconds = |id: u32| {
        let hex = Stay::new(ms(3_000)).on(When::RunsOut, Deed::new(damage(5), To::Holder));
        let hex = Deed::new(Does::Leaves(hex), To::Target);
        let hex = skill(id, SkillKind::Hex, Aim::Foe, [hex]);
        let sim = start([idle(900.0)], [at_foe(1, Does::Leaves(winds.clone())), hex]);
        use_skill(&sim, 1);
        wait(&sim, 1_500);
        use_skill(&sim, 2);
        wait(&sim, 5_000);
        !hurt(&sim, Who::Foe).is_empty()
    };
    assert!(!is_over_after_five_seconds(DEEP_FREEZE));
    assert!(is_over_after_five_seconds(BACKFIRE));
}

/// Judge's Intervention: what kept somebody alive also hurts those around.
#[test]
fn being_kept_alive_can_do_something_to_others() {
    let around = To::FoesAroundHolder {
        range: NEARBY,
        with_holder: true,
    };
    let guard = Stay::new(LONG)
        .gives(Gives::Survives(100))
        .on(When::Survives, Deed::new(damage(9), around));
    let skills = vec![at_foe(1, Does::Leaves(guard)), at_foe(2, damage(2_000))];
    assert_eq!(foes_lose([idle(900.0)], skills), [9.0]);
}

/// Life Transfer and Star Burst: as much for each foe at the target.
#[test]
fn something_can_go_by_how_many_foes_are_at_the_target() {
    let harm = Deed::new(damage(0), To::Target);
    let harm = harm.for_each(Each::Points(10), Per::FoeAtTarget(166), None);
    let harm = || skill(1, SkillKind::Spell, Aim::Foe, [harm.clone()]);
    let far = || idle(1_200.0);
    assert_eq!(foes_lose([idle(900.0), far()], vec![harm()]), [10.0]);
    let three = [idle(900.0), idle(950.0), idle(1_000.0), far()];
    assert_eq!(foes_lose(three, vec![harm()]), [30.0]);
}

/// Contagion and Extend Conditions: conditions go on to others, and stay where they were.
#[test]
fn conditions_can_be_copied_to_foes_and_last_longer_there() {
    let burn = Does::Leaves(Stay::condition(Condition::Burning, ms(4_000)));
    let health_after = |spread: Does| {
        let foes = [rooted(900.0), rooted(1_000.0)];
        let sim = start(foes, [at_foe(1, burn.clone()), at_foe(2, spread)]);
        use_skill(&sim, 1);
        wait(&sim, 500);
        use_skill(&sim, 2);
        wait(&sim, 10_000);
        sim.world(|world| world.foes().iter().map(|it| it.health).collect::<Vec<_>>())
    };
    let same = health_after(Does::SpreadConditions(166.0));
    let longer = health_after(Does::SpreadConditionsFor(166.0, 100));
    assert!(same[0] < 1.0 && (same[0] - longer[0]).abs() < 0.001);
    assert!(longer[1] < same[1] && same[1] < 1.0, "{same:?} {longer:?}");
}

/// Earthbind: a knock down of 2 seconds lasts 3.
#[test]
fn whoever_is_knocked_down_can_lie_there_for_longer() {
    let lies_after_two_and_a_half = |gives| {
        let down = Does::KnockDown(ms(2_000));
        let sim = start([idle(900.0)], [at_foe(1, stays(gives)), at_foe(2, down)]);
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        use_skill(&sim, 2);
        wait(&sim, 2_600);
        sim.world(|world| world.foes()[0].model_state == Agent::STATE_KNOCKED_DOWN)
    };
    assert!(lies_after_two_and_a_half(Gives::LiesFor(ms(3_000))));
    assert!(!lies_after_two_and_a_half(Gives::Armor(0)));
}

/// https://wiki.guildwars.com/wiki/Stonefist_Insignia: a second more, up to three. Longer ones stay as they are, and so do those of the
/// own skills that make oneself fall, except Grapple.
#[test]
fn knock_downs_can_be_longer_because_of_who_does_them() {
    const GRAPPLE: u32 = 2011;
    let lasts = |id, time, to| {
        let falls = Deed::new(Does::KnockDown(ms(time)), to);
        let falls = skill(id, SkillKind::Other, Aim::Foe, [falls]);
        let player = player([falls]).fighter(unarmed().longer_knock_downs());
        let sim = start_with(idle(900.0), player);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        let mut log = sim.log().into_iter();
        log.find_map(|it| match it.what {
            Happened::KnockedDown { lasts, .. } => Some(lasts),
            _ => None,
        })
    };
    assert_eq!(lasts(1, 2_000, To::Target), Some(ms(3_000)));
    assert_eq!(lasts(1, 2_500, To::Target), Some(ms(3_000)));
    assert_eq!(lasts(1, 4_000, To::Target), Some(ms(4_000)));
    assert_eq!(lasts(1, 2_000, To::Own), Some(ms(2_000)));
    assert_eq!(lasts(GRAPPLE, 2_000, To::Own), Some(ms(3_000)));
}

/// Frozen Soil: nobody comes back while the spirit is there.
#[test]
fn a_spirit_can_keep_everybody_from_reviving() {
    let is_revived = |gives| {
        let revive = Does::Revive {
            health: Some(50),
            energy: 50,
        };
        let revive = Deed::new(revive, To::Target);
        let revive = skill(1, SkillKind::Spell, Aim::DeadAlly, [revive]);
        let spirit = Spirit::new(8, LONG).zone(ZoneFor::All, Stay::new(LONG).gives(gives));
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let sim = Scenario::new(field.foe(idle(900.0)))
            .player(player([for_self(1, Does::Summon(spirit))]))
            .hero(HeroId(1), player([revive]))
            .hero(HeroId(2), player([]))
            .start();
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        let hero = sim.world(|world| world.heroes()[1].id);
        sim.world(|world| world.kill(hero));
        wait(&sim, 10_000);
        sim.world(|world| !world.heroes()[1].is_dead())
    };
    assert!(is_revived(Gives::Armor(0)));
    assert!(!is_revived(Gives::Cannot(Which::Revives)));
}

fn poison(milliseconds: u64) -> Does {
    Does::Leaves(Stay::condition(Condition::Poison, ms(milliseconds)))
}

/// https://wiki.guildwars.com/wiki/Natural_Resistance: hexes and conditions stay half as long on those who have it.
#[test]
fn what_is_always_in_effect_needs_no_use() {
    let part_left = |fighter: Fighter| {
        let foe = idle(900.0).fighter(fighter);
        let sim = start([foe], [at_foe(1, poison(4_000))]);
        use_skill(&sim, 1);
        wait(&sim, 5_500);
        sim.world(|world| world.foes()[0].health)
    };
    let resists = Stay::new(LONG).gives(Gives::ConditionsLonger(-50));
    let usual = 1.0 - part_left(unarmed());
    let resisting = 1.0 - part_left(unarmed().always(SkillId(547), resists));
    // Poison takes 8 health a second: 32 of 1,000, and 16
    assert!((usual - 0.032).abs() < 0.004, "{usual}");
    assert!((resisting - 0.016).abs() < 0.004, "{resisting}");
}

/// False Death: whoever comes back has what is always in effect again.
#[test]
fn a_foe_can_come_back_by_itself_and_again() {
    let back = Does::Revive {
        health: Some(25),
        energy: 25,
    };
    let later = Does::Later(ms(3_000), vec![Deed::new(back, To::Target)]);
    let again = Stay::new(LONG).on(When::Dies, Deed::new(later, To::Target));
    let foe = idle(900.0).fighter(unarmed().always(SkillId(2491), again));
    let sim = start([foe], [at_foe(1, damage(2_000)).recharge(ms(0))]);
    for _ in 0..2 {
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        assert!(sim.world(|world| world.foes()[0].is_dead()));
        wait(&sim, 3_000);
        let health = sim.world(|world| world.foes()[0].health);
        assert!((0.25..0.3).contains(&health), "{health}");
    }
}

/// Recurring Insecurity: over after 5 seconds without another hex, and otherwise it begins anew.
#[test]
fn a_hex_can_begin_anew_while_something_is_so() {
    let last_hurt = |other: SkillKind| {
        let hurts = Deed::new(damage(5), To::Target);
        let again = Stay::new(ms(5_000)).on(When::EachSecond, hurts);
        let again = Does::Leaves(again.again_if(While::Hexes(2)));
        let hex = |id, kind, does| skill(id, kind, Aim::Foe, [Deed::new(does, To::Target)]);
        let skills = [
            hex(1, other, stays(Gives::Armor(0))),
            hex(2, SkillKind::Hex, again),
        ];
        let sim = start([idle(900.0)], skills);
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        use_skill(&sim, 2);
        wait(&sim, 12_000);
        hurt(&sim, Who::Foe).len()
    };
    assert!((4..=5).contains(&last_hurt(SkillKind::Other)));
    assert!(last_hurt(SkillKind::Hex) >= 10);
}

/// Ashes: whoever takes up other ones drops the first ones, and what they do then happens.
#[test]
fn only_one_item_can_be_held() {
    let ashes = |id, points| {
        let drop = Deed::new(
            damage(points),
            To::FoesNear {
                range: 1_000.0,
                most: None,
            },
        );
        let stay = Stay::new(LONG).on(When::Ends, drop);
        skill(
            id,
            SkillKind::Item,
            Aim::Own,
            [Deed::new(Does::Leaves(stay), To::Own)],
        )
    };
    assert_eq!(foes_lose([idle(900.0)], vec![ashes(1, 11)]), []);
    assert_eq!(
        foes_lose([idle(900.0)], vec![ashes(1, 11), ashes(2, 7)]),
        [11.0]
    );
}

/// Smiter's Boon and others go by what whoever has the thing on does, but Siphon Strength only helps its maker.
#[test]
fn a_mark_can_make_the_attacks_of_its_maker_critical() {
    let taken = |gives| {
        let armed = unarmed().weapon((10, 10), DamageKind::Physical, ms(1_750));
        let hero = Character::new().health(500).fighter(armed).reach(1_000.0);
        let hero = hero.skill(at_foe(1, stays(gives)));
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let sim = Scenario::new(field.foe(idle(900.0))).player(hero).start();
        use_skill(&sim, 1);
        wait(&sim, 6_000);
        hurt(&sim, Who::Foe)
    };
    // 41% more damage
    let usual = taken(Gives::Armor(0));
    let critical = taken(Gives::CriticalByMaker(100));
    assert!(
        !usual.is_empty() && usual.iter().all(|it| *it == 10.0),
        "{usual:?}"
    );
    assert!(critical.iter().all(|it| *it == 14.0), "{critical:?}");
}

/// Scourge Sacrifice: 10% of 500 health, and twice as much with the hex.
#[test]
fn a_sacrifice_can_cost_twice_as_much() {
    let left = |gives| {
        let skills = [
            for_self(1, stays(gives)),
            for_self(2, damage(0)).sacrifices(10),
        ];
        let sim = start([idle(900.0)], skills);
        use_skill(&sim, 1);
        wait(&sim, 1_500);
        use_skill(&sim, 2);
        wait(&sim, 1_000);
        sim.world(|world| world.player().unwrap().health)
    };
    assert!((left(Gives::Armor(0)) - 0.9).abs() < 0.001);
    assert!((left(Gives::MoreSacrifice(100)) - 0.8).abs() < 0.001);
}

/// "Can't Touch This!": it keeps off touch skills of foes, and only so many of them.
#[test]
fn skills_that_need_a_touch_can_fail() {
    let touch = at_foe(1, damage(20)).range(144.0).recharge(ms(1_000));
    let foe = Foe::at(140.0, 0.0)
        .health(1_000)
        .fighter(unarmed().energy(50))
        .skill(touch);
    let guard = Stay::new(LONG)
        .gives(Gives::TouchFails)
        .counted(2, When::Untouched);
    let used_and_hurt = |does| {
        let sim = start([foe.clone()], [for_self(2, does)]);
        use_skill(&sim, 1);
        wait(&sim, 50_000);
        let used = sim.log().into_iter().filter(
            |it| matches!(it.what, Happened::SkillUsed { skill, .. } if skill == SkillId(1)),
        );
        (used.count(), hurt(&sim, Who::Party).len())
    };
    let (used, hurt) = used_and_hurt(Does::Leaves(guard));
    assert!(used > 2);
    assert_eq!(hurt, used - 2);
}

/// Dodge: only against attacks from further away than beside it.
#[test]
fn shots_can_be_blocked_while_others_hit() {
    let party_loses = |reach: f32| {
        let armed = unarmed().weapon((10, 10), DamageKind::Physical, ms(1_750));
        let foe = Foe::at(130.0, 0.0)
            .health(1_000)
            .reach(reach)
            .fighter(armed);
        let sim = start([foe], [for_self(1, stays(Gives::BlockShots(100)))]);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        let before = hurt(&sim, Who::Party).len();
        wait(&sim, 10_000);
        hurt(&sim, Who::Party).len() - before
    };
    assert_eq!(party_loses(1_000.0), 0);
    assert!(party_loses(144.0) > 3);
}

/// https://wiki.guildwars.com/wiki/Preservation: every 4 seconds whoever has the least health, but no spirit.
#[test]
fn a_spirit_can_heal_one_ally_after_the_other() {
    let spirit = Spirit::new(10, LONG).heals_ally(30, ms(4_000));
    let sim = start(
        [idle(900.0)],
        [
            for_self(1, Does::LoseHealth(200)),
            for_self(2, Does::Summon(spirit)),
        ],
    );
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    use_skill(&sim, 2);
    wait(&sim, 5_700);
    // At 1 and at 5 seconds after it was made. Nothing else heals so soon after a wound
    let health = sim.world(|world| world.player().unwrap().health) * 500.0;
    assert!((355.0..=365.0).contains(&health), "{health}");
}

/// Mirror of Disenchantment: its party loses the same enchantment, and keeps others.
#[test]
fn a_party_can_lose_the_same_enchantment() {
    let enchants = |id, to| {
        let stay = Stay::new(LONG).gives(Gives::Armor(0));
        skill(
            id,
            SkillKind::Enchantment,
            Aim::Own,
            [Deed::new(Does::Leaves(stay), to)],
        )
    };
    let mates = To::Party(1_000.0);
    let foe = || {
        idle(900.0)
            .notices(1_100.0)
            .reach(1_000.0)
            .fighter(unarmed().energy(50))
    };
    let mirror = [
        Deed::new(Does::RemoveEnchantment, To::Target),
        Deed::new(Does::RemoveSame, To::PartyOfTarget(1_000.0)),
    ];
    let mirror = skill(3, SkillKind::Spell, Aim::Foe, mirror);
    let sim = start([foe().skill(enchants(1, mates)), idle(1_000.0)], [mirror]);
    wait(&sim, 5_000);
    let enchanted = |sim: &Sim| {
        sim.world(|world| {
            let foes = world.foes();
            foes.iter().filter(|it| it.effects & 0x80 != 0).count()
        })
    };
    assert_eq!(enchanted(&sim), 2);
    use_skill(&sim, 1);
    wait(&sim, 700);
    assert_eq!(enchanted(&sim), 0);
}

/// Unyielding Aura: at its end somebody of the party comes back beside its user.
#[test]
fn the_end_of_something_can_bring_somebody_back() {
    let back = Does::ReviveOneHere {
        health: 100,
        energy: 100,
    };
    let aura = Stay::new(ms(3_000)).on(When::Ends, Deed::new(back, To::Own));
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let sim = Scenario::new(field.foe(idle(900.0)))
        .player(player([for_self(1, Does::Leaves(aura))]))
        .hero(HeroId(1), player([]))
        .start();
    let hero = sim.world(|world| world.heroes()[0].id);
    sim.world(|world| world.kill(hero));
    use_skill(&sim, 1);
    wait(&sim, 2_500);
    assert!(sim.world(|world| world.heroes()[0].is_dead()));
    wait(&sim, 2_000);
    let hero = sim.world(|world| world.heroes()[0].clone());
    assert!(!hero.is_dead() && hero.health > 0.99, "{}", hero.health);
}

/// Aura of Displacement: to the foe, and back at the end.
#[test]
fn whoever_steps_away_at_once_can_come_back() {
    let back = Stay::new(ms(3_000)).on(When::Ends, Deed::new(Does::StepBack, To::Own));
    let deeds = [
        Deed::new(Does::StepToTarget, To::Own),
        Deed::new(Does::Leaves(back), To::Own),
    ];
    let sim = start(
        [idle(900.0)],
        [skill(1, SkillKind::Enchantment, Aim::Foe, deeds)],
    );
    let x = |sim: &Sim| sim.world(|world| world.player().unwrap().position.x);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    assert!(x(&sim) > 790.0, "{}", x(&sim));
    wait(&sim, 3_000);
    assert!(x(&sim).abs() < 1.0, "{}", x(&sim));
}

/// Glyph of Sacrifice: at once, but 30 seconds more until the spell is ready again.
#[test]
fn a_glyph_can_make_the_next_spell_instant_and_its_recharge_longer() {
    let glyph = Stay::new(LONG)
        .gives(Gives::FasterCast(Which::Spells, 100))
        .gives(Gives::RechargeLonger(Which::Spells, ms(30_000)))
        .counted(1, When::Uses(Which::Spells));
    let spell = at_foe(2, damage(10))
        .activation(ms(4_000))
        .recharge(ms(1_000));
    let sim = start([idle(900.0)], [for_self(1, Does::Leaves(glyph)), spell]);
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    use_skill(&sim, 2);
    wait(&sim, 300);
    assert_eq!(hurt(&sim, Who::Foe), [10.0]);
    wait(&sim, 28_000);
    use_skill(&sim, 2);
    wait(&sim, 1_000);
    assert_eq!(hurt(&sim, Who::Foe).len(), 1);
    wait(&sim, 3_000);
    use_skill(&sim, 2);
    // The glyph is used up
    wait(&sim, 3_000);
    assert_eq!(hurt(&sim, Who::Foe).len(), 1);
    wait(&sim, 2_000);
    assert_eq!(hurt(&sim, Who::Foe).len(), 2);
}

/// Signet of Binding: a spirit that belongs to somebody else fights for them.
#[test]
fn a_spirit_can_be_taken_over() {
    let spirit = Spirit::new(10, LONG).attacks(damage(10));
    let summons = for_self(1, Does::Summon(spirit)).recharge(LONG);
    let foe = caster(summons);
    let takes = skill(
        2,
        SkillKind::Signet,
        Aim::Own,
        [Deed::new(Does::TakeOver, To::NearestFoeSpirit)],
    );
    let sim = start([foe], [takes]);
    wait(&sim, 15_000);
    assert!(!hurt(&sim, Who::Party).is_empty());
    assert!(hurt(&sim, Who::Foe).is_empty());
    use_skill(&sim, 1);
    wait(&sim, 3_500);
    let before = hurt(&sim, Who::Party).len();
    wait(&sim, 8_000);
    assert_eq!(hurt(&sim, Who::Party).len(), before);
    assert!(!hurt(&sim, Who::Foe).is_empty());
}

/// Hurts for ten times its rank.
fn by_rank(id: u32, attribute: &'static str, rank: u32) -> SimSkill {
    let spell = at_foe(id, damage(10 * rank)).of(attribute);
    spell.at_ranks(move |now| Some(by_rank(id, attribute, now(attribute))))
}

fn with_ranks(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let fighter = unarmed().rank("Fire Magic", 12).rank("Death Magic", 9);
    player(skills).fighter(fighter.rank("Curses", 0))
}

fn start_with(foe: Foe, player: Character) -> Sim {
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    Scenario::new(field.foe(foe)).player(player).start()
}

/// Uses them one after the other, and tells what the foe lost each time.
fn losses(skills: Vec<SimSkill>) -> Vec<f32> {
    let count = skills.len();
    let sim = start_with(idle(900.0), with_ranks(skills));
    for slot in 1..=count {
        use_skill(&sim, slot as u8);
        wait(&sim, 2_000);
    }
    hurt(&sim, Who::Foe)
}

/// https://wiki.guildwars.com/wiki/Weakness: one rank less, but not below 0, and no rank goes above 20.
#[test]
fn skills_go_by_the_ranks_of_the_moment() {
    let spells = || [by_rank(2, "Fire Magic", 12), by_rank(3, "Death Magic", 9)];
    let after = |does| losses([for_self(1, does)].into_iter().chain(spells()).collect());
    let more = |of, ranks| stays(Gives::MoreRanks(of, ranks));
    assert_eq!(
        after(more(Attributes::One("Death Magic"), 2)),
        [120.0, 110.0]
    );
    assert_eq!(after(more(Attributes::All, 10)), [200.0, 190.0]);
    let fire = Attributes::These(&["Fire Magic", "Air Magic"]);
    assert_eq!(after(stays(Gives::SetRanks(fire, 14))), [140.0, 90.0]);
    assert_eq!(after(stays(Gives::SetRanks(Attributes::All, 0))), []);
    let weak = Does::Leaves(Stay::condition(Condition::Weakness, LONG));
    assert_eq!(after(weak), [110.0, 80.0]);
}

/// Ritual Lord: for one skill, and then everything is as before.
#[test]
fn ranks_can_be_higher_for_only_one_skill() {
    let more = Gives::MoreRanksOfSkills(Attributes::One("Fire Magic"), 4);
    let more = Does::Leaves(Stay::new(LONG).gives(more).counted(1, When::UsesSkill));
    let spells = [2, 3].map(|id| by_rank(id, "Fire Magic", 12));
    let skills = [for_self(1, more)].into_iter().chain(spells);
    assert_eq!(losses(skills.collect()), [160.0, 120.0]);
}

/// https://wiki.guildwars.com/wiki/Primary_attribute: 3 energy for each rank of Energy Storage.
#[test]
fn less_energy_storage_means_less_energy() {
    let weak = Does::Leaves(Stay::condition(Condition::Weakness, ms(3_000)));
    let player = with_ranks([for_self(1, weak)]).fighter(unarmed().rank("Energy Storage", 10));
    let sim = start_with(idle(900.0), player);
    let most = |sim: &Sim| sim.world(|world| world.player().unwrap().max_energy);
    let usual = most(&sim);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert_eq!(most(&sim), usual - 3);
    wait(&sim, 3_000);
    assert_eq!(most(&sim), usual);
}

/// https://wiki.guildwars.com/wiki/Requirement: a third of the damage, but all that is added to it stays. Seven Weapons Stance gives
/// ranks for a while, and other things take them.
#[test]
fn a_weapon_is_weak_as_long_as_its_rank_is_missing() {
    let lost = |rank, before: Does| {
        let holds = unarmed().weapon((30, 30), DamageKind::Physical, ms(1_750));
        let holds = holds.rank("Swordsmanship", rank);
        let holds = holds.needs("Swordsmanship", 9, Unmet::WeakerWeapon(3));
        let skills = [for_self(1, before), attack(2, [harder(5)])];
        let foe = Foe::at(100.0, 0.0).health(1_000).notices(0.0);
        let foe = foe.fighter(unarmed().avoids_criticals(100));
        let sim = start_with(foe, player(skills).fighter(holds));
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        use_skill(&sim, 2);
        wait(&sim, 3_000);
        hurt(&sim, Who::Foe)[0]
    };
    let nothing = || stays(Gives::Armor(0));
    assert_eq!(lost(9, nothing()), 35.0);
    assert_eq!(lost(8, nothing()), 15.0);
    let more = Gives::MoreRanks(Attributes::These(&["Swordsmanship"]), 1);
    assert_eq!(lost(8, stays(more)), 35.0);
    assert_eq!(lost(9, stays(Gives::SetRanks(Attributes::All, 0))), 15.0);
}

/// https://wiki.guildwars.com/wiki/Requirement: 40 armor less is twice the damage. One spell strikes before the rank is there, and one
/// after it.
#[test]
fn a_shield_protects_less_as_long_as_its_rank_is_missing() {
    let shield = |rank| {
        let holds = unarmed().armor(100).rank("Tactics", rank);
        holds.needs("Tactics", 9, Unmet::LessArmor(40))
    };
    let lost = |rank, more| {
        let spell = at_foe(5, Does::Damage(100, Some(DamageKind::Fire)));
        let stance = for_self(1, stays(Gives::MoreRanks(Attributes::All, more)));
        let sim = start_with(caster(spell), player([stance]).fighter(shield(rank)));
        use_skill(&sim, 1);
        wait_until_begun(&sim, 5);
        wait(&sim, 1_000);
        hurt(&sim, Who::Party)[0]
    };
    assert_eq!(lost(9, 0), 50.0);
    assert_eq!(lost(8, 0), 100.0);
    assert_eq!(lost(8, 1), 50.0);
}

/// https://wiki.guildwars.com/wiki/Requirement: a focus with 12 energy gives 6 without the rank.
#[test]
fn a_focus_gives_less_energy_as_long_as_its_rank_is_missing() {
    let most = |rank, more| {
        let unmet = Unmet::LessEnergy {
            points: 6,
            is_counted: rank < 9,
        };
        let holds = unarmed().rank("Curses", rank).needs("Curses", 9, unmet);
        let change = for_self(1, stays(Gives::MoreRanks(Attributes::All, more)));
        let sim = start_with(idle(900.0), player([change]).fighter(holds));
        let most = || sim.world(|world| world.player().unwrap().max_energy);
        let usual = most();
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        (usual, most())
    };
    assert_eq!(most(9, 1), (100, 100));
    assert_eq!(most(9, -1), (100, 94));
    assert_eq!(most(8, 0), (100, 100));
    assert_eq!(most(8, 1), (100, 106));
}

/// The first slot of the skillbar.
fn first_skill(sim: &Sim) -> u32 {
    sim.skillbar(Member::Player).unwrap().slots[0]
        .skill
        .unwrap()
        .0
}

/// https://wiki.guildwars.com/wiki/Arcane_Echo: it becomes the next spell for 20 seconds, and then has to recharge.
#[test]
fn an_echo_becomes_the_next_skill_for_a_while() {
    let echo = |which| {
        let copies = Stay::new(ms(20_000)).gives(Gives::CopiesNext(which, ms(20_000)));
        for_self(1, Does::Leaves(copies)).recharge(ms(20_000))
    };
    let sim = start_with(
        idle(900.0),
        with_ranks([echo(Which::Spells), by_rank(2, "Fire Magic", 12)]),
    );
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert_eq!(first_skill(&sim), 1);
    use_skill(&sim, 2);
    wait(&sim, 2_000);
    assert_eq!(first_skill(&sim), 2);
    // At once, although the first one has to recharge
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert_eq!(hurt(&sim, Who::Foe), [120.0, 120.0]);
    wait(&sim, 18_000);
    assert_eq!(first_skill(&sim), 1);
    let is_ready = || sim.skillbar(Member::Player).unwrap().slots[0].recharged;
    assert!(!is_ready());
    wait(&sim, 20_000);
    assert!(is_ready());

    // Another skill than a spell ends it
    let signet = skill(
        2,
        SkillKind::Signet,
        Aim::Own,
        [Deed::new(damage(0), To::Own)],
    );
    let sim = start_with(
        idle(900.0),
        with_ranks([echo(Which::Spells), signet, by_rank(3, "Fire Magic", 12)]),
    );
    for slot in 1..=3 {
        use_skill(&sim, slot);
        wait(&sim, 2_000);
    }
    assert_eq!(first_skill(&sim), 1);
}

/// Simple Thievery and Monkey See, Monkey Do: what somebody else is using, at the own rank.
#[test]
fn the_skill_of_a_foe_can_be_copied() {
    let slow = by_rank(7, "Death Magic", 3).activation(ms(4_000));
    let foe = || {
        let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
        foe.fighter(unarmed().energy(50)).skill(slow.clone())
    };
    // A copy keeps its own time for casting
    let copies = |deeds: Vec<Deed>| {
        let copier = skill(1, SkillKind::Spell, Aim::Foe, deeds).activation(ms(250));
        let sim = start_with(foe(), with_ranks([copier]));
        let is_casting = || sim.world(|world| world.foes()[0].skill.is_some());
        for _ in 0..100 {
            if !is_casting() {
                wait(&sim, 100);
            }
        }
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        sim
    };
    let lasts = ms(20_000);
    let stopped = copies(vec![
        Deed::new(Does::Interrupt { only_spells: false }, To::Target),
        Deed::new(Does::CopyStopped(lasts), To::Target),
    ]);
    assert_eq!(first_skill(&stopped), 7);
    let used = Does::CopyInUse {
        range: 1_000.0,
        lasts,
    };
    let used = copies(vec![Deed::new(used, To::Own)]);
    assert_eq!(first_skill(&used), 7);
    use_skill(&used, 1);
    wait(&used, 5_000);
    assert_eq!(hurt(&used, Who::Foe), [90.0]);
}

/// Tengu's Mimicry.
#[test]
fn a_shout_can_be_repeated_by_those_who_hear_it() {
    // "Watch Yourself!" is a shout for the game
    let shout = |id| {
        let harm = Deed::new(Does::LoseHealth(20), To::Own);
        skill(id, SkillKind::Shout, Aim::Own, [harm])
    };
    let hears = Stay::new(LONG).gives(Gives::RepeatsHeard);
    let lost = |id| {
        let foe = idle(900.0).fighter(unarmed().always(SkillId(2500), hears.clone()));
        let sim = start_with(foe, with_ranks([shout(id)]));
        use_skill(&sim, 1);
        wait(&sim, 500);
        ((1.0 - sim.world(|world| world.foes()[0].health)) * 1_000.0).round()
    };
    assert_eq!(lost(348), 20.0);
    // And a signet is not
    assert_eq!(lost(1), 0.0);
}

/// In hard mode: https://wiki.guildwars.com/wiki/Hard_mode
#[test]
fn only_long_skills_can_take_a_part_of_their_time() {
    let ready_after = |activation| {
        let fighter = unarmed().long_casts_in(ms(2_000), 0.5);
        let spell = at_foe(1, damage(10)).activation(ms(activation));
        let sim = start_with(idle(900.0), player([spell]).fighter(fighter));
        use_skill(&sim, 1);
        let mut waited = 0;
        while hurt(&sim, Who::Foe).is_empty() && waited < 5_000 {
            wait(&sim, 100);
            waited += 100;
        }
        waited
    };
    assert!((1_900..=2_200).contains(&ready_after(4_000)));
    assert!((1_800..=2_000).contains(&ready_after(1_800)));
}

/// A minion that hits for 10.
fn servant() -> Minion {
    let fighter = Fighter::new(20).weapon((10, 10), DamageKind::Physical, ms(1_000));
    Minion::new(fighter.armor(60), 400, 144.0)
}

fn everybody(sim: &Sim, wanted: Who) -> Vec<Agent> {
    let all = sim.world(|world| world.fighting()).into_iter();
    all.filter(|(who, ..)| *who == wanted)
        .map(|(_, _, agent, _)| agent.clone())
        .collect()
}

/// https://wiki.guildwars.com/wiki/Verata%27s_Gaze: first it loses its master, and a second time it belongs to whoever does it.
#[test]
fn a_minion_without_a_master_is_against_everybody_until_somebody_takes_it() {
    let raises = for_self(1, Does::Spawn(servant())).recharge(LONG);
    let foe = |x| Foe::at(x, 0.0).health(1_000).reach(1_000.0);
    let necromancer = foe(300.0).fighter(unarmed().energy(50)).skill(raises);
    let gaze = Does::FreeOrTakeOver { heals: 60 };
    let gaze = skill(
        2,
        SkillKind::Spell,
        Aim::FoeMinion,
        [Deed::new(gaze, To::Target)],
    );
    let sim = start(
        [necromancer, foe(350.0).fighter(unarmed())],
        [gaze.recharge(ms(0))],
    );
    let mut minion = None;
    for _ in 0..100 {
        wait(&sim, 100);
        minion = everybody(&sim, Who::MinionOfFoe).first().map(|it| it.id);
        if minion.is_some() {
            break;
        }
    }
    let minion = minion.unwrap();
    assert!(hurt(&sim, Who::Foe).is_empty());
    let gaze = || {
        send(
            &sim,
            Command::UseSkill {
                slot: SkillSlot::new(1).unwrap(),
                target: Some(minion),
            },
        );
        wait(&sim, 1_000);
    };
    gaze();
    wait(&sim, 6_000);
    // It hits those who raised it now
    assert!(!hurt(&sim, Who::Foe).is_empty());
    gaze();
    assert_eq!(everybody(&sim, Who::Minion)[0].id, minion);
    let before = hurt(&sim, Who::Party).len();
    wait(&sim, 5_000);
    assert_eq!(hurt(&sim, Who::Party).len(), before);
}

/// Malign Intervention, by its page: a masterless minion when the target dies. It fights those of its maker's foes too, and takes no
/// place of a minion that its maker controls, of which there can be two without a rank of Death Magic.
#[test]
fn a_minion_that_never_had_a_master_fights_everybody_and_counts_for_nobody() {
    let own = || for_self(1, Does::Spawn(servant())).recharge(ms(0));
    let free = Deed::new(Does::Spawn(servant().free()), To::Holder);
    let hex = at_foe(3, Does::Leaves(Stay::new(LONG).on(When::Dies, free)));
    let sim = start(
        [rooted(300.0), rooted(350.0)],
        [own(), hex, at_foe(4, damage(2_000))],
    );
    for slot in [1, 1, 2] {
        use_skill(&sim, slot);
        wait(&sim, 2_000);
    }
    let of_party = everybody(&sim, Who::Minion).len();
    assert_eq!((of_party, everybody(&sim, Who::MinionOfFoe).len()), (2, 0));
    use_skill(&sim, 3);
    wait(&sim, 1_000);
    assert_eq!(everybody(&sim, Who::MinionOfFoe).len(), 1);
    assert_eq!(everybody(&sim, Who::Minion).len(), 2);
    let by_free = everybody(&sim, Who::MinionOfFoe)[0].id;
    wait(&sim, 5_000);
    let log = sim.log().into_iter();
    let hit: Vec<_> = log
        .filter(|it| matches!(it.what, Happened::Attacks { by, .. } if by == by_free))
        .collect();
    assert!(!hit.is_empty());
}

/// https://wiki.guildwars.com/wiki/Target: only Malign Intervention cannot be used on them.
#[test]
fn malign_intervention_needs_a_target_of_flesh() {
    let lost = |id, foe: Foe| foes_lose([foe], vec![at_foe(id, damage(10))]);
    assert_eq!(lost(122, idle(900.0)), [10.0]);
    assert_eq!(lost(122, idle(900.0).no_corpse()), [0.0; 0]);
    assert_eq!(lost(121, idle(900.0).no_corpse()), [10.0]);
}

/// https://wiki.guildwars.com/wiki/Minion: "Minions are not fleshy, except Flesh Golems", which leave corpses.
#[test]
fn only_a_minion_that_leaves_a_corpse_can_bleed() {
    let bleeds = |corpses: u32| {
        let raises = for_self(1, Does::Spawn(servant().corpses(corpses))).recharge(LONG);
        let foe = Foe::at(300.0, 0.0).health(1_000).reach(1_000.0);
        let wound = Stay::condition(Condition::Bleeding, ms(20_000));
        let sim = start(
            [foe.fighter(unarmed().energy(50)).skill(raises)],
            [at_foe(2, Does::Leaves(wound))],
        );
        while everybody(&sim, Who::MinionOfFoe).is_empty() {
            wait(&sim, 100);
        }
        let target = Some(everybody(&sim, Who::MinionOfFoe)[0].id);
        let slot = SkillSlot::new(1).unwrap();
        send(&sim, Command::UseSkill { slot, target });
        wait(&sim, 1_500);
        everybody(&sim, Who::MinionOfFoe)[0].effects & Agent::EFFECT_BLEEDING != 0
    };
    assert_eq!((bleeds(0), bleeds(1)), (false, true));
}

/// https://wiki.guildwars.com/wiki/Minion: two without a rank of Death Magic, and that is checked for each new one.
#[test]
fn whoever_takes_a_minion_keeps_only_as_many_as_it_can_control() {
    let raises = |id| for_self(id, Does::Spawn(servant())).recharge(LONG);
    let necromancer = Foe::at(250.0, 0.0).health(1_000).reach(1_000.0);
    let fighter = unarmed().energy(50);
    let necromancer = necromancer
        .fighter(fighter)
        .skill(raises(1))
        .notices(5_000.0);
    let near = To::FoesNear {
        range: 1_000.0,
        most: None,
    };
    let takes = Deed::new(Does::TakeOver, near).against([Against::Minion]);
    let takes = skill(2, SkillKind::Spell, Aim::Own, [takes]);
    let own = [raises(3), raises(4)];
    let sim = start([necromancer], own.into_iter().chain([takes]));
    for slot in [1, 2] {
        use_skill(&sim, slot);
        wait(&sim, 3_000);
    }
    wait(&sim, 3_000);
    let of_foe = everybody(&sim, Who::MinionOfFoe);
    let ours = everybody(&sim, Who::Minion);
    assert_eq!((of_foe.len(), ours.len()), (1, 2));
    use_skill(&sim, 3);
    wait(&sim, 2_000);
    let left: Vec<_> = everybody(&sim, Who::Minion)
        .iter()
        .map(|it| it.id)
        .collect();
    assert_eq!(left.len(), 2);
    assert!(left.contains(&of_foe[0].id) && left.contains(&ours[1].id));
}

/// Verata's Aura: at its end, whoever was taken fights everybody.
#[test]
fn minions_that_were_taken_get_free_at_the_end() {
    let raises = for_self(1, Does::Spawn(servant())).recharge(LONG);
    let necromancer = Foe::at(250.0, 0.0).health(1_000).reach(1_000.0);
    let necromancer = necromancer.fighter(unarmed().energy(50)).skill(raises);
    let near = To::FoesNear {
        range: 1_000.0,
        most: None,
    };
    let aura = Stay::new(ms(4_000)).on(When::Ends, Deed::new(Does::FreeMinions, To::Own));
    let deeds = [
        Deed::new(Does::TakeOver, near).against([Against::Minion]),
        Deed::new(Does::Leaves(aura), To::Own),
    ];
    let aura = skill(2, SkillKind::Enchantment, Aim::Own, deeds);
    let sim = start([necromancer], [aura]);
    wait(&sim, 8_000);
    assert_eq!(everybody(&sim, Who::MinionOfFoe).len(), 1);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    assert_eq!(everybody(&sim, Who::Minion).len(), 1);
    wait(&sim, 5_000);
    assert_eq!(everybody(&sim, Who::MinionOfFoe).len(), 1);
}

/// https://wiki.guildwars.com/wiki/Call_to_the_Torment: below half of its health, once, and only if it lives 5 seconds longer.
#[test]
fn a_foe_can_make_a_duplicate_of_itself() {
    let kneels = Stay::new(ms(5_000)).on(When::Ends, Deed::new(Does::Duplicate, To::Own));
    let call = for_self(9, Does::Leaves(kneels))
        .activation(ms(0))
        .recharge(ms(0));
    let foes_after = |points| {
        let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
        let foe = foe.fighter(unarmed().energy(50)).skill(call.clone());
        let harm = [at_foe(1, damage(600)), at_foe(2, damage(points))];
        let sim = start([foe], harm);
        wait(&sim, 6_000);
        assert_eq!(sim.world(|world| world.foes().len()), 1);
        use_skill(&sim, 1);
        wait_until_begun(&sim, 9);
        use_skill(&sim, 2);
        wait(&sim, 7_000);
        let mut health: Vec<_> = everybody(&sim, Who::Foe)
            .iter()
            .map(|it| (it.health * 10.0).round())
            .collect();
        health.sort_by(f32::total_cmp);
        health
    };
    assert_eq!(foes_after(100), [3.0, 10.0]);
    assert_eq!(foes_after(900), []);
}

/// Metamorphosis: https://wiki.guildwars.com/wiki/Metamorphosis
#[test]
fn a_foe_can_become_another_one_even_when_it_is_dead_by_then() {
    let becomes = Deed::new(Does::BecomeOther, To::Own);
    let changes = for_self(9, Does::Later(ms(3_000), vec![becomes]));
    for is_killed in [false, true] {
        let foe = |health| Foe::at(900.0, 0.0).health(health).reach(1_000.0);
        let grown = foe(777).model(ModelId(5)).fighter(unarmed());
        let young = foe(1_000).fighter(unarmed().energy(50));
        let young = young.skill(changes.clone().recharge(LONG)).other(grown);
        let sim = start([young], [at_foe(1, damage(2_000))]);
        wait_until_begun(&sim, 9);
        wait(&sim, 1_000);
        if is_killed {
            use_skill(&sim, 1);
        }
        wait(&sim, 4_000);
        let there = everybody(&sim, Who::Foe);
        assert_eq!(there.len(), 1);
        assert_eq!(there[0].model, ModelId(5));
    }
}

/// Reform Carvings and Elemental Shift: other skills and all the energy. With little health only the form for that.
#[test]
fn a_foe_can_change_its_form() {
    let shift = |id| for_self(id, Does::ChangeForm).recharge(LONG);
    let foe = Foe::at(900.0, 0.0).health(1_000).reach(1_000.0);
    let foe = foe
        .fighter(unarmed().energy(50))
        .skill(shift(20))
        .form(FormFor::Any, vec![at_foe(21, damage(11)), shift(20)])
        .form(FormFor::Wounded, vec![at_foe(22, damage(22))]);
    let sim = start([foe], [at_foe(1, damage(700))]);
    wait(&sim, 15_000);
    let taken = hurt(&sim, Who::Party);
    assert!(taken.contains(&11.0) && !taken.contains(&22.0), "{taken:?}");
    use_skill(&sim, 1);
    wait(&sim, 70_000);
    assert!(hurt(&sim, Who::Party).contains(&22.0));
}

/// https://wiki.guildwars.com/wiki/Spectral_Agony, with fewer numbers.
#[test]
fn infused_armor_makes_some_things_weaker() {
    let loses = |points| {
        let each = Deed::new(Does::LoseHealth(points), To::Holder);
        Stay::new(ms(2_500)).on(When::EachSecond, each)
    };
    let agony = Does::LeavesByInfusion(vec![loses(81), loses(42), loses(29)]);
    let lost = |fighter: Fighter| {
        let sim = start([idle(900.0).fighter(fighter)], [at_foe(1, agony.clone())]);
        use_skill(&sim, 1);
        wait(&sim, 4_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(lost(unarmed()), [81.0, 81.0]);
    assert_eq!(lost(unarmed().infused(1)), [42.0, 42.0]);
}

/// https://wiki.guildwars.com/wiki/Scorpion_Wire
#[test]
fn something_can_wait_until_two_are_far_apart() {
    let steps = Stay::new(LONG)
        .on(When::Apart(1_200), Deed::new(Does::StepToTarget, To::Own))
        .on(
            When::Apart(1_200),
            Deed::new(Does::KnockDown(ms(2_000)), To::Holder),
        )
        .counted(1, When::Apart(1_200));
    let wire = skill(
        1,
        SkillKind::Hex,
        Aim::Foe,
        [Deed::new(Does::Leaves(steps), To::Target)],
    );
    let sim = start([idle(900.0).reach(1_000.0)], [wire]);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    let x = || sim.world(|world| world.player().unwrap().position.x);
    assert_eq!(x(), 0.0);
    sim.world(|world| world.put_player(Position::new(-350.0, 0.0)));
    wait(&sim, 500);
    assert!((750.0..900.0).contains(&x()), "{}", x());
    assert!(sim.world(|world| world.foes()[0].is_knocked_down()));
}

/// https://wiki.guildwars.com/wiki/Kournan_Siege: 14 against armor 60, although the text says 40.
#[test]
fn siege_fire_counts_as_from_level_0() {
    let siege = Does::SiegeDamage(40, DamageKind::Fire);
    let lost = foes_lose([idle(900.0)], vec![at_foe(1, siege)]);
    assert_eq!(lost.iter().map(|it| it.round()).collect::<Vec<_>>(), [14.0]);
}

/// https://wiki.guildwars.com/wiki/Minion: those of a dead necromancer turn against the other foes too.
#[test]
fn minions_of_a_dead_foe_fight_the_other_foes() {
    let raises = for_self(9, Does::Spawn(servant())).recharge(LONG);
    let foe = |x| Foe::at(x, 0.0).health(1_000).reach(1_000.0);
    let necromancer = foe(900.0).fighter(unarmed().energy(50)).skill(raises);
    let sim = start(
        [necromancer, foe(850.0).fighter(unarmed())],
        [at_foe(1, damage(2_000))],
    );
    wait_until_begun(&sim, 9);
    wait(&sim, 300);
    assert!(hurt(&sim, Who::Foe).is_empty());
    use_skill(&sim, 1);
    wait(&sim, 8_000);
    let hits = hurt(&sim, Who::Foe);
    assert!(hits.contains(&10.0), "{hits:?}");
}

/// https://wiki.guildwars.com/wiki/Devourer_Siege: not on somebody near.
#[test]
fn a_foe_keeps_a_skill_that_does_not_work_nearby() {
    let hits = |x| {
        let siege = at_foe(9, damage(50)).not_nearer(250.0);
        let sim = start([caster(siege)], []);
        sim.world(|world| world.put_player(Position::new(x, 0.0)));
        wait(&sim, 10_000);
        hurt(&sim, Who::Party).contains(&50.0)
    };
    assert!(hits(300.0));
    assert!(!hits(800.0));
}

/// https://wiki.guildwars.com/wiki/Weapons_of_Three_Forges: each ally gets one of them by itself.
#[test]
fn one_of_several_things_is_chosen_for_each_alone() {
    let armor = |points| Stay::new(LONG).gives(Gives::Health(points));
    let does = Does::LeavesOneOf(vec![armor(1), armor(100)]);
    let deeds = [
        Deed::new(does.clone(), To::Own),
        Deed::new(does, To::AlliesAround(1_000.0)),
    ];
    let forges = skill(9, SkillKind::Weapon, Aim::Own, deeds).recharge(LONG);
    let foe = |x| Foe::at(x, 0.0).health(1_000).reach(1_000.0);
    let mates = (0..8).map(|it| foe(800.0 + 20.0 * it as f32).fighter(unarmed()));
    let user = foe(780.0).fighter(unarmed().energy(50)).skill(forges);
    let sim = start(std::iter::once(user).chain(mates), []);
    wait_until_begun(&sim, 9);
    wait(&sim, 1_000);
    let all = everybody(&sim, Who::Foe);
    let most: Vec<_> = all.iter().map(|it| it.max_health).collect();
    assert!(most.contains(&1_001) && most.contains(&1_100), "{most:?}");
    assert!(!most.contains(&1_000));
}

/// An attack with daggers that takes so many points.
fn dagger_attack(id: u32, points: u32, combo: u8, needed: u32) -> SimSkill {
    let deeds = [Deed::new(Does::StrikeHarder(points), To::Target)];
    let attack = skill(id, SkillKind::Attack, Aim::Foe, deeds);
    attack.energy(5).recharge(ms(20_000)).combo(combo, needed)
}

/// https://wiki.guildwars.com/wiki/Dagger_attack and https://wiki.guildwars.com/wiki/Dual_attack
#[test]
fn dagger_attacks_work_only_in_their_order() {
    let skills = || {
        vec![
            dagger_attack(1, 1, 1, 0),
            dagger_attack(2, 20, 2, 2),
            dagger_attack(3, 300, 3, 4),
        ]
    };
    let lost = |order: &[u8], waits| {
        let sim = start([idle(100.0)], skills());
        for slot in order {
            use_skill(&sim, *slot);
            wait(&sim, waits);
        }
        let energy = sim.world(|world| world.player().unwrap().energy);
        let bar = sim.skillbar(Member::Player);
        let is_ready = bar.unwrap().slots[2].recharged;
        let hits = hurt(&sim, Who::Foe).into_iter();
        (
            hits.filter(|it| *it > 0.0).collect::<Vec<_>>(),
            energy,
            is_ready,
        )
    };
    // A dual attack hits twice
    let (hits, _, is_ready) = lost(&[1, 2, 3], 1_500);
    assert_eq!(hits, [1.0, 20.0, 300.0, 300.0]);
    assert!(!is_ready);
    // It does nothing then, and can be used again at once
    let (hits, energy, is_ready) = lost(&[1, 3], 1_500);
    assert_eq!(hits, [1.0]);
    assert!(is_ready && energy < 0.99, "{energy}");
    // The first one was too long ago
    assert_eq!(lost(&[1, 2], 16_000).0, [1.0]);
}

/// The second hit of a dual attack comes 330 ms after the first, and not any more if whoever attacks has died until then.
#[test]
fn the_other_dagger_follows_a_moment_later() {
    let sim = start(
        [idle(100.0)],
        [dagger_attack(1, 1, 2, 0), dagger_attack(2, 300, 3, 4)],
    );
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    use_skill(&sim, 2);
    let hits = || {
        hurt(&sim, Who::Foe)
            .iter()
            .filter(|it| **it == 300.0)
            .count()
    };
    let mut waited = 0;
    while hits() == 0 && waited < 3_000 {
        wait(&sim, 10);
        waited += 10;
    }
    assert_eq!(hits(), 1);
    wait(&sim, 250);
    assert_eq!(hits(), 1);
    wait(&sim, 150);
    assert_eq!(hits(), 2);
}

/// https://wiki.guildwars.com/wiki/Healer's_Boon: it makes what a spell heals more, but not what an enchantment heals later.
#[test]
fn a_healer_makes_only_what_it_heals_itself_more() {
    let more = || for_self(1, stays(Gives::HealsPercent(50)));
    let hurts = || for_self(2, Does::LoseHealth(300));
    let gained = |heals: SimSkill| {
        let sim = start([idle(100.0)], [more(), hurts(), heals]);
        for slot in [1, 2] {
            use_skill(&sim, slot);
            wait(&sim, 1_000);
        }
        let before = health(&sim);
        use_skill(&sim, 3);
        wait(&sim, 1_500);
        (health(&sim) - before).round()
    };
    let heal = || Does::Heal(40);
    assert_eq!(gained(for_self(3, heal())), 60.0);
    let later = Stay::new(ms(500)).on(When::Ends, Deed::new(heal(), To::Holder));
    assert_eq!(gained(for_self(3, Does::Leaves(later))), 40.0);
}

/// Foes keep to the order too. They can begin anew before the last one of it.
#[test]
fn foes_use_dagger_attacks_in_their_order() {
    let foe = Foe::at(300.0, 0.0).health(1_000).reach(1_000.0);
    let foe = foe
        .fighter(unarmed().energy(50))
        .skill(dagger_attack(3, 300, 3, 4).recharge(ms(3_000)))
        .skill(dagger_attack(2, 20, 2, 2).recharge(ms(3_000)))
        .skill(dagger_attack(1, 1, 1, 0).recharge(ms(0)));
    let sim = start([foe], []);
    wait(&sim, 60_000);
    let log = sim.log().into_iter();
    let used = log.filter_map(|entry| match entry.what {
        Happened::SkillBegun { skill, .. } => Some(skill.0),
        _ => None,
    });
    let used: Vec<_> = used.collect();
    assert_eq!(used[0], 1);
    for two in used.windows(2) {
        assert!(two[1] == 1 || two[1] == two[0] + 1, "{used:?}");
    }
    assert!(used.contains(&3), "{used:?}");
}

/// https://wiki.guildwars.com/wiki/Falling_Spider
#[test]
fn some_attacks_miss_whoever_stands() {
    let falls = Deed::new(Does::KnockDown(ms(4_000)), To::Target);
    let falls = skill(1, SkillKind::Spell, Aim::Foe, [falls]);
    let spider = dagger_attack(2, 20, 2, 0).needs_knock_down();
    let hits = |order: &[u8]| {
        let sim = start([idle(100.0)], [falls.clone(), spider.clone()]);
        for slot in order {
            use_skill(&sim, *slot);
            wait(&sim, 1_200);
        }
        hurt(&sim, Who::Foe).contains(&20.0)
    };
    assert!(hits(&[1, 2]));
    assert!(!hits(&[2]));
}

fn attack(id: u32, deeds: impl IntoIterator<Item = Deed>) -> SimSkill {
    skill(id, SkillKind::Attack, Aim::Foe, deeds)
}

fn harder(points: u32) -> Deed {
    Deed::new(Does::StrikeHarder(points), To::Target)
}

/// https://wiki.guildwars.com/wiki/Expose_Defenses and https://wiki.guildwars.com/wiki/Asuran_Scan
#[test]
fn a_mark_can_make_the_attacks_of_its_maker_sure() {
    let lost = |of_foe: Gives, never_misses| {
        let always = Stay::new(LONG).gives(of_foe);
        let foe = idle(100.0).fighter(unarmed().always(SkillId(9), always));
        let sure = stays(Gives::SureHitByMaker { never_misses });
        foes_lose([foe], vec![at_foe(1, sure), attack(2, [harder(20)])])
    };
    assert_eq!(lost(Gives::Block(100), false), [20.0]);
    let blinds = |never_misses| {
        let sure = stays(Gives::SureHitByMaker { never_misses });
        let blind = for_self(3, stays(Gives::Miss(100)));
        foes_lose(
            [idle(100.0)],
            vec![blind, at_foe(1, sure), attack(2, [harder(20)])],
        )
    };
    assert_eq!(blinds(false), []);
    assert_eq!(blinds(true), [20.0]);
}

/// https://wiki.guildwars.com/wiki/Triple_Shot_(Luxon)
#[test]
fn an_attack_can_hit_three_times() {
    let thrice = Deed::new(Does::Thrice, To::Target);
    let hits = foes_lose([idle(100.0)], vec![attack(1, [harder(20), thrice])]);
    assert_eq!(hits, [20.0; 3]);
}

/// https://wiki.guildwars.com/wiki/Dual_Shot: the foe blocks one arrow, and the other one is not stopped by that.
#[test]
fn each_of_several_arrows_can_be_blocked_by_itself() {
    let once = Stay::new(LONG).gives(Gives::Block(100));
    let once = at_foe(1, Does::Leaves(once.counted(1, When::Blocks)));
    let twice = Deed::new(Does::Twice, To::Target);
    let sim = start([idle(100.0)], [once, attack(2, [harder(20), twice])]);
    // At once, before an attack with the weapon is blocked instead
    use_skill(&sim, 1);
    wait(&sim, 300);
    use_skill(&sim, 2);
    wait(&sim, 3_000);
    assert_eq!(hurt(&sim, Who::Foe), [20.0]);
}

/// How often each attack of the player hits, whose weapon has this chance to strike twice, with that much more by a skill.
fn hits_for_each_attack(by_weapon: u32, more: u32) -> f32 {
    let fighter = unarmed().weapon((10, 10), DamageKind::Physical, ms(1_000));
    let own = for_self(1, stays(Gives::DaggersStrikeTwice(more)));
    let player = Character::new().health(500).energy(100).skill(own);
    let player = player.fighter(fighter.strikes_twice(by_weapon));
    let sim = start_with(idle(100.0).health(100_000), player);
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    let foe = sim.world(|world| world.foes()[0].id);
    send(&sim, Command::Attack(foe));
    wait(&sim, 30_000);
    let me = sim.world(|world| world.player().unwrap().id);
    let log = sim.log();
    let is_mine = |it: &&Entry| matches!(it.what, Happened::Attacks { by, .. } if by == me);
    hurt(&sim, Who::Foe).len() as f32 / log.iter().filter(is_mine).count() as f32
}

/// https://wiki.guildwars.com/wiki/Shout: "they can be used during the activation of another skill". In recordings attacks landed as often
/// as others if somebody used one meanwhile.
#[test]
fn an_attack_goes_on_during_a_shout() {
    let first_hit = |shouts: bool| {
        let shout = skill(1, SkillKind::Shout, Aim::Own, []);
        let shout = shout.activation(ms(0)).recharge(LONG);
        let player = Character::new().health(500).energy(100).skill(shout);
        let weapon = unarmed().weapon((10, 10), DamageKind::Physical, ms(2_000));
        let sim = start_with(idle(100.0).health(100_000), player.fighter(weapon));
        wait(&sim, 1_000);
        let foe = sim.world(|world| world.foes()[0].id);
        send(&sim, Command::Attack(foe));
        let has_begun = |it: &Entry| matches!(it.what, Happened::Attacks { .. });
        while !sim.log().iter().any(has_begun) {
            wait(&sim, 10);
        }
        wait(&sim, 100);
        if shouts {
            use_skill(&sim, 1);
        }
        wait(&sim, 5_000);
        let log = sim.log();
        let has_shouted = |it: &Entry| matches!(it.what, Happened::SkillUsed { .. });
        assert_eq!(log.iter().any(has_shouted), shouts);
        let at = |which: fn(&Entry) -> bool| log.iter().find(|it| which(it)).unwrap().at;
        at(|it| matches!(it.what, Happened::Hurt { .. }))
            - at(|it| matches!(it.what, Happened::Attacks { .. }))
    };
    assert_eq!(first_hit(true), first_hit(false));
}

/// The same page. Here one at a foe in range, and one at a foe that is too far away, for which the player has to walk.
#[test]
fn the_player_can_shout_at_a_foe_in_range_while_casting() {
    let used = |x: f32| {
        let spell = skill(1, SkillKind::Spell, Aim::Own, []).activation(ms(2_000));
        let hurts = Deed::new(Does::Damage(30, None), To::Target);
        let shout = skill(2, SkillKind::Shout, Aim::Foe, [hurts]).range(1_000.0);
        let shout = shout.activation(ms(0)).aftercast(ms(0)).recharge(LONG);
        let player = Character::new().health(500).energy(100);
        let sim = start_with(idle(x), player.skill(spell).skill(shout));
        use_skill(&sim, 1);
        wait(&sim, 500);
        use_skill(&sim, 2);
        wait(&sim, 500);
        let shouted = hurt(&sim, Who::Foe);
        wait(&sim, 2_000);
        let log = sim.log().into_iter();
        let used = log.filter_map(|entry| match entry.what {
            Happened::SkillUsed { skill, .. } => Some(skill.0),
            _ => None,
        });
        (shouted, used.collect::<Vec<_>>())
    };
    assert_eq!(used(900.0), (vec![30.0], vec![2, 1]));
    assert_eq!(used(3_000.0).0, Vec::<f32>::new());
}

/// https://wiki.guildwars.com/wiki/Activation_time: flash enchantments "cannot be activated while activating other skills"
#[test]
fn a_flash_enchantment_waits_for_the_end_of_another_skill_but_a_stance_does_not() {
    for (kind, wanted) in [
        (SkillKind::Enchantment, [1, 2]),
        (SkillKind::Stance, [2, 1]),
        // The page says nothing about skills without a type, such as Intensity
        (SkillKind::Other, [2, 1]),
    ] {
        let spell = skill(1, SkillKind::Spell, Aim::Own, []).activation(ms(2_000));
        let instant = skill(2, kind, Aim::Own, [Deed::new(Does::Heal(1), To::Own)]);
        let instant = instant.activation(ms(0)).aftercast(ms(0));
        let player = Character::new().health(500).energy(100);
        let player = player.skill(spell).skill(instant);
        let sim = start_with(idle(900.0), player);
        use_skill(&sim, 1);
        wait(&sim, 500);
        use_skill(&sim, 2);
        wait(&sim, 5_000);
        let log = sim.log().into_iter();
        let used = log.filter_map(|entry| match entry.what {
            Happened::SkillUsed { skill, .. } => Some(skill.0),
            _ => None,
        });
        assert_eq!(used.collect::<Vec<_>>(), wanted, "{kind:?}");
    }
}

/// https://wiki.guildwars.com/wiki/Locust's_Fury: 50% more, so 50% become 100%, and nothing without daggers.
#[test]
fn a_skill_adds_to_the_chance_of_daggers_to_strike_twice() {
    let sure = hits_for_each_attack(50, 50);
    assert!((1.9..=2.0).contains(&sure), "{sure}");
    let without_daggers = hits_for_each_attack(0, 50);
    assert!(without_daggers <= 1.0, "{without_daggers}");
}

/// https://wiki.guildwars.com/wiki/Flashing_Blades. In recordings most of what it hurt were spirits.
#[test]
fn a_spirit_can_be_hurt_by_whoever_blocks_it() {
    let spirit = Spirit::new(10, LONG).attacks(damage(5));
    let hurts = Stay::new(LONG)
        .gives(Gives::Block(100))
        .on(When::Blocks, Deed::new(damage(11), To::Target));
    let foe = Foe::at(900.0, 0.0).health(1_000).fighter(unarmed());
    let foe = foe.fighter(unarmed().always(SkillId(9), hurts));
    let sim = start(
        [foe],
        [for_self(1, Does::Summon(spirit)), at_foe(2, damage(1))],
    );
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    use_skill(&sim, 2);
    wait(&sim, 8_000);
    let hurt = hurt(&sim, Who::Spirit);
    assert!(hurt.contains(&11.0), "{hurt:?}");
}

/// https://wiki.guildwars.com/wiki/Protector's_Defense: only those next to whoever has it, and itself.
#[test]
fn somebody_can_make_those_next_to_it_block() {
    let around = Stay::new(LONG).gives(Gives::BlockAround {
        percent: 100,
        range: 166.0,
    });
    let hits = |x: f32| {
        let protector = rooted(1_000.0).fighter(unarmed().always(SkillId(9), around.clone()));
        foes_lose([rooted(x), protector], vec![attack(1, [harder(20)])])
    };
    assert_eq!(hits(900.0), []);
    assert_eq!(hits(700.0), [20.0]);
}

/// https://wiki.guildwars.com/wiki/Shadow_Form: "Health degeneration, life stealing, and health loss are not damage"
#[test]
fn the_damage_of_somebody_can_have_a_limit() {
    let own = || for_self(1, stays(Gives::DealsAtMost(21)));
    let lost = |does| foes_lose([idle(900.0)], vec![own(), at_foe(2, does)]);
    assert_eq!(lost(damage(90)), [21.0]);
    assert_eq!(lost(damage(15)), [15.0]);
    assert_eq!(lost(Does::LoseHealth(90)), [90.0]);
}

/// https://wiki.guildwars.com/wiki/Focused_Shot: "all your other attack skills are disabled"
#[test]
fn an_attack_can_disable_all_others_but_not_itself() {
    let disable = Does::Disable(Which::OthersOf(SkillKind::Attack), LONG);
    let shot = attack(1, [harder(1), Deed::new(disable, To::Own)]).recharge(ms(0));
    let skills = [shot, attack(2, [harder(1)]), at_foe(3, damage(1))];
    let sim = start([idle(100.0)], skills);
    use_skill(&sim, 1);
    wait(&sim, 3_000);
    let slots = sim.skillbar(Member::Player).unwrap().slots;
    let ready: Vec<_> = slots[..3].iter().map(|it| it.recharged).collect();
    assert_eq!(ready, [true, false, true]);
}

/// https://wiki.guildwars.com/wiki/Savage_Shot: more damage if the action was a spell, "even if spell interruption is prevented".
#[test]
fn an_attack_can_be_harder_only_against_a_spell() {
    let lost = |kind| {
        let slow = Deed::new(damage(1), To::Target);
        let slow = skill(9, kind, Aim::Foe, [slow]).activation(ms(20_000));
        let firm = Stay::new(LONG).gives(Gives::Immune(Immune::Interrupt));
        let foe = caster(slow).fighter(unarmed().energy(50).always(SkillId(8), firm));
        let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let more = harder(25).against([Against::CastingSpell]);
        let sim = start([foe], [attack(1, [stops, more])]);
        wait_until_begun(&sim, 9);
        use_skill(&sim, 1);
        wait(&sim, 3_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(lost(SkillKind::Spell), [25.0]);
    assert_eq!(lost(SkillKind::Signet), []);
}

/// https://wiki.guildwars.com/wiki/Defensive_Stance: a strike of adrenaline "for each melee attack skill you have".
#[test]
fn something_can_go_by_the_melee_attacks_that_somebody_has() {
    let hurts = Deed::new(damage(0), To::Target).for_each(
        Each::Points(10),
        Per::OtherSkill(Which::MeleeAttacks),
        None,
    );
    // Sever Artery, Gash and Power Shot
    let attacks = [382, 384, 394].map(|id| {
        let real = SimSkill::real(SkillId(id), 0, Effect::Nothing).unwrap();
        real.does(SkillKind::Attack, Aim::Foe, [harder(1)])
    });
    let first = skill(1, SkillKind::Spell, Aim::Foe, [hurts]);
    let skills = std::iter::once(first).chain(attacks);
    let sim = start([idle(900.0)], skills);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    assert_eq!(hurt(&sim, Who::Foe), [20.0]);
}

/// https://wiki.guildwars.com/wiki/Farmer%27s_Scythe: ready at once only if it hit more than one foe.
#[test]
fn an_attack_can_be_ready_again_after_several_hits() {
    let is_ready = |others: &[f32]| {
        let ready = Deed::new(Does::Recharge(Which::This, 100), To::Own);
        let deeds = [
            Deed::new(Does::StrikeAll(166.0), To::Own),
            ready.only_if(OnlyIf::StruckSeveral),
        ];
        let foes = std::iter::once(100.0).chain(others.iter().copied());
        let sim = start(foes.map(idle), [attack(1, deeds).recharge(LONG)]);
        use_skill(&sim, 1);
        wait(&sim, 3_000);
        sim.skillbar(Member::Player).unwrap().slots[0].recharged
    };
    assert!(is_ready(&[120.0]));
    assert!(!is_ready(&[]));
}

/// https://wiki.guildwars.com/wiki/Rending_Sweep: "If an enchantment was lost, you remove an enchantment from each foe you hit."
/// https://wiki.guildwars.com/wiki/Wounding_Strike says it of a condition. Here it is damage, which is easier to see.
#[test]
fn an_enchantment_given_up_for_a_scythe_attack_counts_for_all_who_are_hit() {
    let foes_lose = |slots: &[u8]| {
        let stays = Deed::new(stays(Gives::HealthPips(1.0)), To::Own);
        let own = skill(1, SkillKind::Enchantment, Aim::Own, [stays]);
        let gives_up = Deed::new(Does::RemoveKind(SkillKind::Enchantment, 1), To::Own);
        let hurts = Deed::new(damage(40), To::Target).only_if(OnlyIf::Removed);
        let map = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let map = map.foe(idle(100.0)).foe(idle(120.0));
        let character = player([own, attack(2, [gives_up, hurts])]);
        let character = character.fighter(unarmed().strikes_more(2));
        let sim = Scenario::new(map).player(character).start();
        for slot in slots {
            use_skill(&sim, *slot);
            wait(&sim, 1_500);
        }
        hurt(&sim, Who::Foe)
    };
    assert_eq!(foes_lose(&[1, 2]), [40.0, 40.0]);
    assert_eq!(foes_lose(&[2]), []);
}

/// https://wiki.guildwars.com/wiki/Calculated_Risk: the damage goes to whoever attacks, and at most so much.
#[test]
fn an_attack_can_hit_its_own_user() {
    let gives = Gives::HitsItself {
        percent: 100,
        most: 30,
    };
    let own = for_self(1, stays(gives));
    let sim = start([idle(100.0)], [own, attack(2, [harder(80)])]);
    for slot in [1, 2] {
        use_skill(&sim, slot);
        wait(&sim, 1_500);
    }
    assert_eq!(hurt(&sim, Who::Party), [30.0]);
    assert_eq!(hurt(&sim, Who::Foe), []);
}

/// https://wiki.guildwars.com/wiki/Arcane_Thievery: whoever loses the spell cannot use it as long as the other one has it.
#[test]
fn a_spell_can_be_stolen_for_a_while() {
    let steals = at_foe(1, Does::StealSpell(ms(20_000)));
    let foe = caster(at_foe(9, damage(7)).recharge(ms(1_000))).skill(at_foe_shout(8));
    let sim = start([foe], [steals]);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    assert_eq!(first_skill(&sim), 9);
    let before = hurt(&sim, Who::Party).len();
    wait(&sim, 15_000);
    assert_eq!(hurt(&sim, Who::Party).len(), before);
    // It does not use a skill at once each time
    wait(&sim, 40_000);
    assert_eq!(first_skill(&sim), 1);
    assert!(hurt(&sim, Who::Party).len() > before);
}

/// Not a spell, so nobody steals it.
fn at_foe_shout(id: u32) -> SimSkill {
    let nothing = [Deed::new(damage(0), To::Target)];
    skill(id, SkillKind::Shout, Aim::Foe, nothing).recharge(LONG)
}

/// https://wiki.guildwars.com/wiki/Inspired_Enchantment: it becomes the enchantment that it has removed.
#[test]
fn a_removed_enchantment_can_be_used_by_its_remover() {
    let enchants = skill(
        9,
        SkillKind::Enchantment,
        Aim::Own,
        [Deed::new(stays(Gives::Armor(1)), To::Own)],
    );
    let deeds = [
        Deed::new(Does::RemoveKind(SkillKind::Enchantment, 1), To::Target),
        Deed::new(Does::CopyRemoved(ms(20_000)), To::Own).only_if(OnlyIf::Removed),
    ];
    let removes = skill(1, SkillKind::Spell, Aim::Foe, deeds);
    let sim = start([caster(enchants.recharge(LONG))], [removes]);
    wait_until_begun(&sim, 9);
    wait(&sim, 1_000);
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    assert_eq!(first_skill(&sim), 9);
    wait(&sim, 20_000);
    assert_eq!(first_skill(&sim), 1);
}

/// https://wiki.guildwars.com/wiki/Mirrored_Stance
#[test]
fn the_stance_of_a_foe_can_be_shared() {
    let health = |kind| {
        let stance = Deed::new(stays(Gives::Health(100)), To::Own);
        let foe = caster(skill(9, kind, Aim::Own, [stance]).recharge(ms(5_000)));
        let shares = Deed::new(Does::ShareStance, To::Target);
        let hex = Stay::new(LONG).on(When::Did(Which::Kind(SkillKind::Stance)), shares);
        let sim = start([foe], [at_foe(1, Does::Leaves(hex))]);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        wait(&sim, 12_000);
        sim.world(|world| world.player().unwrap().max_health)
    };
    assert_eq!(health(SkillKind::Stance), 600);
    assert_eq!(health(SkillKind::Other), 500);
}

/// https://wiki.guildwars.com/wiki/Shield_of_Saint_Viktor
#[test]
fn a_shield_takes_off_damage_until_it_is_used_up() {
    let shield = stays(Gives::Absorbs(100));
    let skills = vec![
        at_foe(1, shield),
        at_foe(2, damage(80)),
        at_foe(3, damage(50)),
        at_foe(4, damage(50)),
    ];
    assert_eq!(foes_lose([idle(900.0)], skills), [30.0, 50.0]);
}

/// https://wiki.guildwars.com/wiki/%22Save_Yourselves!%22
#[test]
fn a_shout_can_be_for_all_others_of_the_party() {
    let shout = Deed::new(stays(Gives::Health(100)), To::Others(1_000.0));
    let shout = skill(1, SkillKind::Shout, Aim::Own, [shout]);
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let sim = Scenario::new(field.foe(idle(900.0)))
        .player(player([shout]))
        .hero(HeroId(1), player([]))
        .start();
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    let most = sim.world(|world| {
        (
            world.player().unwrap().max_health,
            world.heroes()[0].max_health,
        )
    });
    assert_eq!(most, (500, 600));
}

/// https://wiki.guildwars.com/wiki/%22By_Ural%27s_Hammer!%22: all dead allies come back at full health, and die at the end.
#[test]
fn the_dead_can_come_back_for_only_a_while() {
    let dies = Deed::new(Does::Destroy, To::Holder);
    let back = Does::ReviveWith {
        health: 100,
        energy: 100,
        stay: Stay::new(ms(5_000)).on(When::Ends, dies),
    };
    let shout = Deed::new(back, To::Dead(1_000.0));
    let shout = skill(1, SkillKind::Shout, Aim::Own, [shout]);
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let sim = Scenario::new(field.foe(idle(900.0)))
        .player(player([shout]))
        .hero(HeroId(1), player([]))
        .start();
    let hero = sim.world(|world| world.heroes()[0].id);
    sim.world(|world| world.kill(hero));
    let health = || sim.world(|world| world.heroes()[0].health);
    use_skill(&sim, 1);
    wait(&sim, 3_000);
    assert!(health() > 0.99);
    wait(&sim, 4_000);
    assert!(health() <= 0.0);
}

/// https://wiki.guildwars.com/wiki/Angelic_Protection: what is above the limit within a second is healed.
#[test]
fn damage_above_a_limit_can_be_healed_each_second() {
    let health = |points| {
        let heals = Deed::new(Does::Heal(0), To::Holder);
        let heals = heals.for_each(Each::Points(1), Per::HurtAbove(120), None);
        let stay = Stay::new(LONG).on(When::EachSecond, heals);
        let sim = start(
            [idle(900.0)],
            [at_foe(1, Does::Leaves(stay)), at_foe(2, damage(points))],
        );
        for slot in [1, 2] {
            use_skill(&sim, slot);
            wait(&sim, 2_500);
        }
        sim.world(|world| world.foes()[0].health)
    };
    assert!((health(300) - 0.88).abs() < 0.002);
    assert!((health(100) - 0.9).abs() < 0.002);
}

/// https://wiki.guildwars.com/wiki/Ebon_Battle_Standard_of_Wisdom
#[test]
fn a_ward_can_halve_the_recharge_of_spells() {
    let is_ready = |kind| {
        let half = for_self(1, stays(Gives::HalfRecharge(Which::Spells, 100)));
        let other = skill(2, kind, Aim::Foe, [Deed::new(damage(1), To::Target)]);
        let sim = start([idle(900.0)], [half, other.recharge(ms(10_000))]);
        use_skill(&sim, 1);
        wait(&sim, 1_500);
        use_skill(&sim, 2);
        wait(&sim, 7_000);
        sim.skillbar(Member::Player).unwrap().slots[1].recharged
    };
    assert!(is_ready(SkillKind::Spell));
    assert!(!is_ready(SkillKind::Signet));
}

/// https://wiki.guildwars.com/wiki/Well_of_Ruin: 66% of the health without a corpse.
#[test]
fn a_well_can_be_paid_with_health_instead_of_a_corpse() {
    let left = |has_corpse| {
        let kills = at_foe(1, damage(if has_corpse { 2_000 } else { 0 }));
        let well = for_self(2, damage(0)).needs_corpse().without_corpse(66);
        let sim = start([idle(200.0), idle(900.0)], [kills, well]);
        for slot in [1, 2] {
            use_skill(&sim, slot);
            wait(&sim, 1_500);
        }
        sim.world(|world| world.player().unwrap().health)
    };
    assert!(left(true) > 0.99);
    assert!((left(false) - 0.34).abs() < 0.02);
}

/// https://wiki.guildwars.com/wiki/Natural_Healing: half the time without an enchantment.
#[test]
fn a_skill_can_be_faster_while_something_is_so_with_its_user() {
    let is_done = |kind| {
        let first = Deed::new(stays(Gives::Armor(0)), To::Own);
        let first = skill(1, kind, Aim::Own, [first]);
        let slow = at_foe(2, damage(9)).activation(ms(4_000));
        let slow = slow.faster_while(While::NotEnchanted, 50);
        let sim = start([idle(900.0)], [first, slow]);
        use_skill(&sim, 1);
        wait(&sim, 1_500);
        use_skill(&sim, 2);
        wait(&sim, 3_000);
        !hurt(&sim, Who::Foe).is_empty()
    };
    assert!(is_done(SkillKind::Other));
    assert!(!is_done(SkillKind::Enchantment));
}

/// https://wiki.guildwars.com/wiki/Holy_damage: that of skills ignores armor, and minions take twice as much. 40 more armor than 60
/// halves other damage.
#[test]
fn armor_does_not_protect_from_holy_damage_of_skills() {
    let lost = |kind| {
        let foe = idle(900.0).fighter(unarmed().armor(100));
        foes_lose([foe], vec![at_foe(1, Does::Damage(100, Some(kind)))])
    };
    assert_eq!(lost(DamageKind::Fire), [50.0]);
    assert_eq!(lost(DamageKind::Holy), [100.0]);

    let raises = for_self(
        1,
        Does::Spawn(Minion::new(unarmed().armor(100), 400, 144.0)),
    );
    let necromancer = Foe::at(300.0, 0.0).health(1_000).reach(1_000.0);
    let necromancer = necromancer.fighter(unarmed().energy(50));
    let harm = Deed::new(Does::Damage(50, Some(DamageKind::Holy)), To::Target);
    let harm = skill(2, SkillKind::Spell, Aim::FoeMinion, [harm]);
    let sim = start([necromancer.skill(raises.recharge(LONG))], [harm]);
    let mut minion = None;
    for _ in 0..100 {
        wait(&sim, 100);
        minion = everybody(&sim, Who::MinionOfFoe).first().map(|it| it.id);
        if minion.is_some() {
            break;
        }
    }
    let slot = SkillSlot::new(1).unwrap();
    let target = Some(minion.unwrap());
    send(&sim, Command::UseSkill { slot, target });
    wait(&sim, 2_000);
    let lost = hurt(&sim, Who::MinionOfFoe);
    assert!(lost.contains(&100.0), "{lost:?}");
}

/// https://wiki.guildwars.com/wiki/Stone_Striker: other elements become earth, and holy damage stays what it is.
#[test]
fn all_damage_can_become_that_of_one_element() {
    let lost = |kind| {
        let foe = idle(900.0).fighter(unarmed().armor_against(DamageKind::Earth, 100));
        let own = for_self(1, stays(Gives::AllDamageAs(DamageKind::Earth)));
        let harm = at_foe(2, Does::Damage(100, Some(kind)));
        foes_lose([foe], vec![own, harm])
    };
    // 40 more armor halves it
    assert_eq!(lost(DamageKind::Fire), [50.0]);
    assert_eq!(lost(DamageKind::Holy), [100.0]);
}

/// https://wiki.guildwars.com/wiki/Pestilence: only those who suffer already get the conditions of the dead one.
#[test]
fn conditions_can_go_from_the_dead_to_other_sick_ones() {
    let poisoned = |second: Does| {
        let spreads = Deed::new(Does::SpreadToSick(300.0), To::Holder);
        let spirit =
            Spirit::new(8, LONG).zone(ZoneFor::All, Stay::new(LONG).on(When::Dies, spreads));
        let around = To::FoesAround {
            range: 300.0,
            with_target: false,
            most: None,
        };
        let second = [Deed::new(second, around)];
        let skills = vec![
            for_self(1, Does::Summon(spirit)),
            skill(2, SkillKind::Spell, Aim::Foe, second),
            at_foe(3, poison(30_000)),
            at_foe(4, damage(5_000)),
        ];
        let sim = start([rooted(900.0), rooted(1_000.0)], skills);
        for slot in 1..=4 {
            use_skill(&sim, slot);
            wait(&sim, 1_500);
        }
        let health =
            || sim.world(|world| world.foes().iter().map(|it| it.health).fold(0.0, f32::max));
        let before = health();
        wait(&sim, 5_000);
        health() < before
    };
    let weak = Does::Leaves(Stay::condition(Condition::Weakness, LONG));
    assert!(poisoned(weak));
    assert!(!poisoned(damage(0)));
}

/// https://wiki.guildwars.com/wiki/Order_of_the_Vampire: not for those with another enchantment of that profession.
#[test]
fn something_can_be_only_for_those_without_a_similar_one() {
    let lost = |other: SkillKind| {
        let which = Which::Kind(SkillKind::Enchantment);
        let steals = Deed::new(Does::LoseHealth(9), To::Target);
        let steals = steals.only_if(OnlyIf::HolderHasNoOther(which));
        let order = Stay::new(LONG).on(When::HitsPhysically, steals);
        let own = |id, kind, does| skill(id, kind, Aim::Own, [Deed::new(does, To::Own)]);
        let skills = vec![
            own(1, other, stays(Gives::Armor(0))),
            own(2, SkillKind::Enchantment, Does::Leaves(order)),
            attack(3, [harder(20)]),
        ];
        foes_lose([idle(100.0)], skills).contains(&9.0)
    };
    assert!(lost(SkillKind::Other));
    assert!(!lost(SkillKind::Enchantment));
}

/// https://wiki.guildwars.com/wiki/Intensity: only spells with damage of an element count.
#[test]
fn damage_of_an_element_can_reach_others_too() {
    let hits = |kind| {
        let around = To::FoesAround {
            range: 300.0,
            with_target: false,
            most: None,
        };
        let more = Deed::new(damage(0), around);
        let more = more.for_each(Each::Percent(50), Per::DamageDealt, None);
        let stay = Stay::new(LONG)
            .on(When::DealsElement, more)
            .counted(1, When::DealsElement);
        let harm = |id| at_foe(id, Does::Damage(100, Some(kind)));
        let skills = vec![for_self(1, Does::Leaves(stay)), harm(2), harm(3)];
        foes_lose([idle(900.0), idle(1_000.0)], skills)
    };
    let mut fire = hits(DamageKind::Fire);
    fire.sort_by(f32::total_cmp);
    assert_eq!(fire, [50.0, 100.0, 100.0]);
    assert_eq!(hits(DamageKind::Holy), [100.0, 100.0]);
}

/// https://wiki.guildwars.com/wiki/Scourge_Enchantment
#[test]
fn whoever_enchants_somebody_can_be_hurt_for_it() {
    let hurts = Deed::new(damage(13), To::Target);
    let hex = Stay::new(LONG).on(When::GetsEnchantment, hurts);
    let enchants = Deed::new(stays(Gives::Armor(0)), To::Own);
    let enchants = skill(9, SkillKind::Enchantment, Aim::Own, [enchants]);
    let foe = caster(enchants.recharge(ms(5_000)));
    let sim = start([foe], [at_foe(1, Does::Leaves(hex))]);
    use_skill(&sim, 1);
    wait(&sim, 12_000);
    assert!(hurt(&sim, Who::Foe).contains(&13.0));
}

/// https://wiki.guildwars.com/wiki/Drunk: a minute for each point of alcohol, and 5 at most.
#[test]
fn alcohol_wears_off_after_a_while() {
    let is_drunk = |points, seconds: u64| {
        let ale = Stuff::new(ModelId(910)).alcohol(points);
        let harm = Deed::new(damage(9), To::Target).only_if(OnlyIf::Own(While::Drunk));
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(idle(900.0));
        let sim = Scenario::new(field)
            .player(player([skill(1, SkillKind::Other, Aim::Foe, [harm])]))
            .carries(ale)
            .start();
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        let bag = session.bag(BagIndex::new(1).unwrap()).unwrap().unwrap();
        send(&sim, Command::UseItem(bag.items[0].1.id));
        wait(&sim, seconds * 1_000);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        !hurt(&sim, Who::Foe).is_empty()
    };
    assert!(is_drunk(1, 50));
    assert!(!is_drunk(1, 70));
    assert!(is_drunk(9, 290));
    assert!(!is_drunk(9, 310));
}

/// https://wiki.guildwars.com/wiki/Volfen_Blessing: other skills, armor and health for a while. The own skills come back after it,
/// and only then the blessing recharges.
#[test]
fn a_form_has_its_own_skills_and_ends_by_itself_or_by_its_totem() {
    let bar = |sim: &Sim| {
        let slots = sim.skillbar(Member::Player).unwrap().slots;
        slots.map(|it| (it.skill.map_or(0, |id| id.0), it.recharged))
    };
    let totem = for_self(12, Does::LeaveForm).recharge(ms(3_000));
    let form = Does::TakeForm {
        skills: vec![at_foe(11, damage(33)), totem],
        loses_effects: true,
        fists: None,
    };
    let in_form = Gives::InForm {
        armor: Some(80),
        health: Some(700),
    };
    let stay = Stay::new(ms(20_000)).gives(in_form);
    let blessing = [form, Does::Leaves(stay)].map(|does| Deed::new(does, To::Own));
    let blessing = skill(3, SkillKind::Other, Aim::Own, blessing).recharge(ms(60_000));
    let start = || {
        let own = [
            for_self(1, stays(Gives::Health(50))),
            at_foe(2, damage(1)),
            blessing.clone(),
        ];
        let sim = start([idle(900.0)], own);
        for slot in [1, 3] {
            use_skill(&sim, slot);
            wait(&sim, 1_500);
        }
        sim
    };
    let most = |sim: &Sim| sim.world(|world| world.player().unwrap().max_health);

    let sim = start();
    // All effects are lost, and the health is just that of the form
    assert_eq!(most(&sim), 700);
    assert_eq!(bar(&sim)[..3], [(11, true), (12, false), (0, true)]);
    // A bot looks up what is on the bar
    assert_eq!(sim.skill(SkillId(11)).unwrap().id, SkillId(11));
    use_skill(&sim, 1);
    wait(&sim, 1_000);
    assert_eq!(hurt(&sim, Who::Foe), [33.0]);
    wait(&sim, 20_000);
    assert_eq!(most(&sim), 500);
    assert_eq!(bar(&sim)[..3], [(1, true), (2, true), (3, false)]);

    let sim = start();
    wait(&sim, 3_000);
    use_skill(&sim, 2);
    wait(&sim, 1_000);
    assert_eq!(bar(&sim)[..3], [(1, true), (2, true), (3, false)]);
}

/// What comes at the end of a lost effect stays, even if it would bring itself back again and again.
#[test]
fn losing_all_effects_comes_to_an_end() {
    let again = Stay::new(LONG).on(When::Ends, Deed::new(stays(Gives::Health(50)), To::Holder));
    let form = Does::TakeForm {
        skills: Vec::new(),
        loses_effects: true,
        fists: None,
    };
    let sim = start(
        [idle(900.0)],
        [for_self(1, Does::Leaves(again)), for_self(2, form)],
    );
    for slot in [1, 2] {
        use_skill(&sim, slot);
        wait(&sim, 1_500);
    }
    let most = sim.world(|world| world.player().unwrap().max_health);
    assert_eq!(most, 550);
}

/// https://wiki.guildwars.com/wiki/Heart_of_the_Norn: only while the title is shown, and only where the Norn live.
#[test]
fn a_title_works_as_long_as_it_is_shown_and_only_in_its_region() {
    let title = TitleId(41);
    let here = Position::new(0.0, 0.0);
    let exit = Position::new(-600.0, 0.0);
    let stay = Stay::new(LONG).gives(Gives::Health(100));
    let field = Map::explorable(MapId(1), here).foe(idle(900.0));
    let field = field.title_gives(title, SkillId(2373), stay);
    let sim = Scenario::new(field.exit(exit, MapId(2), here))
        .map(Map::explorable(MapId(2), here))
        .player(player([]))
        .start();
    let most_after = |shown| {
        send(&sim, Command::ShowTitle(shown));
        wait(&sim, 500);
        sim.world(|world| world.player().unwrap().max_health)
    };
    assert_eq!(most_after(None), 500);
    assert_eq!(most_after(Some(TitleId(20))), 500);
    assert_eq!(most_after(Some(title)), 600);
    send(&sim, Command::Move(exit));
    wait(&sim, 20_000);
    assert_eq!(sim.world(|world| world.left_behind().len()), 1);
    assert_eq!(most_after(Some(title)), 500);
}

/// https://wiki.guildwars.com/wiki/Splinter_Shot_(monster_skill): two more foes near the target.
#[test]
fn an_attack_can_hit_others_near_the_target() {
    let more = Does::StrikeMore {
        most: 2,
        range: NEARBY,
    };
    let shot = attack(1, [harder(20), Deed::new(more, To::Target)]);
    let foes = [100.0, 150.0, 200.0, 250.0, 900.0].map(idle);
    assert_eq!(foes_lose(foes, vec![shot]).len(), 3);
}

/// https://wiki.guildwars.com/wiki/Ice_Fort: over with the first step.
#[test]
fn something_can_end_when_its_holder_moves() {
    let most = |steps: bool| {
        let stay = Stay::new(LONG).gives(Gives::Health(100));
        let fort = for_self(1, Does::Leaves(stay.counted(1, When::Moves)));
        let sim = start([idle(900.0)], [fort]);
        use_skill(&sim, 1);
        wait(&sim, 1_500);
        if steps {
            send(&sim, Command::Move(Position::new(300.0, 300.0)));
        }
        wait(&sim, 1_000);
        sim.world(|world| world.player().unwrap().max_health)
    };
    assert_eq!(most(false), 600);
    assert_eq!(most(true), 500);
}

/// https://wiki.guildwars.com/wiki/Lightbringer: more damage to demons and less from them.
#[test]
fn something_can_count_only_against_one_kind_of_creature() {
    let lost = |creature: &str| {
        let foe = idle(900.0).fighter(unarmed().creature(creature));
        let own = for_self(1, stays(Gives::DealsPercentAgainst("Demon", 25)));
        foes_lose([foe], vec![own, at_foe(2, damage(100))])
    };
    assert_eq!(lost("Demon"), [125.0]);
    assert_eq!(lost("Charr"), [100.0]);
    let taken = |creature: &str| {
        let foe = caster(at_foe(9, damage(50)).recharge(LONG));
        let foe = foe.fighter(unarmed().energy(50).creature(creature));
        let own = for_self(1, stays(Gives::LessFromCreature("Demon", 8)));
        let sim = start([foe], [own]);
        use_skill(&sim, 1);
        wait(&sim, 15_000);
        hurt(&sim, Who::Party)
    };
    assert!(taken("Demon").contains(&42.0));
    assert!(taken("Charr").contains(&50.0));
}

#[test]
fn foes_give_what_burns_around_its_holder_to_one_who_stands_next_to_somebody() {
    // https://wiki.guildwars.com/wiki/Double_Dragon: on an ally, and foes adjacent to that one take damage each second for 8 s
    let around = To::FoesAroundHolder {
        range: 156.0,
        with_holder: false,
    };
    let burns = Stay::new(ms(8_000)).on(When::EachSecond, Deed::new(damage(7), around));
    let dragon = skill(
        1,
        SkillKind::Enchantment,
        Aim::Ally,
        [Deed::new(Does::Leaves(burns), To::Target)],
    );
    let archer = Foe::at(900.0, 100.0)
        .health(1_000)
        .reach(1_000.0)
        .fighter(unarmed());
    let warrior = Foe::at(700.0, 0.0).health(1_000).fighter(unarmed());
    let sim = start([caster(dragon.recharge(LONG)), archer, warrior], []);
    wait_until_begun(&sim, 1);
    wait(&sim, 12_000);

    let hits = hurt(&sim, Who::Party).len();
    assert!((7..=8).contains(&hits), "the player was hit {hits} times");
}

/// https://wiki.guildwars.com/wiki/Disable: a disabled skill that already recharges is ready when the longer of the two times is over.
#[test]
fn being_disabled_does_not_add_to_the_recharge() {
    let ready_after = |disabled: u64| {
        let recharges = at_foe(1, damage(10)).recharge(ms(20_000));
        let disables = for_self(2, Does::Disable(Which::Spells, ms(disabled)));
        let sim = start_with(idle(900.0), with_ranks([recharges, disables]));
        use_skill(&sim, 1);
        wait(&sim, 2_000);
        use_skill(&sim, 2);
        let is_ready = || sim.skillbar(Member::Player).unwrap().slots[0].recharged;
        (0..60).find(|_| {
            wait(&sim, 1_000);
            is_ready()
        })
    };
    // 2 of the 20 seconds are over
    assert!((17..=19).contains(&ready_after(10_000).unwrap()));
    assert!((29..=31).contains(&ready_after(30_000).unwrap()));
}

/// Such as the damage of Spear of Light against attacking foes: a foe also attacks while it uses an attack skill.
#[test]
fn an_attack_skill_is_an_attack() {
    let hits = |kind| {
        let slow = skill(1, kind, Aim::Foe, [Deed::new(damage(0), To::Target)])
            .activation(ms(20_000))
            .recharge(LONG);
        let harm = Deed::new(damage(50), To::Target).against([Against::Attacking]);
        let harms = skill(2, SkillKind::Spell, Aim::Foe, [harm]);
        let sim = start([caster(slow)], [harms]);
        wait_until_begun(&sim, 1);
        // A swing from before is over by then
        wait(&sim, 4_000);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        hurt(&sim, Who::Foe).len()
    };
    assert_eq!(hits(SkillKind::Attack), 1);
    assert_eq!(hits(SkillKind::Spell), 0);
}

fn health(sim: &Sim) -> f32 {
    (sim.world(|world| world.player().unwrap().health) * 500.0).round()
}

/// The player uses these, one every 1.2 seconds. Too short a time to get health back by itself.
fn use_all(foes: impl IntoIterator<Item = Foe>, skills: Vec<SimSkill>) -> Sim {
    let count = skills.len() as u8;
    let sim = start(foes, skills);
    for slot in 1..=count {
        use_skill(&sim, slot);
        wait(&sim, 1_200);
    }
    sim
}

fn spirits(sim: &Sim) -> Vec<f32> {
    let all = sim.world(|world| world.fighting()).into_iter();
    all.filter(|(who, ..)| *who == Who::Spirit)
        .map(|(_, _, _, health)| health.round())
        .collect()
}

/// https://wiki.guildwars.com/wiki/End_effect: an item is dropped "deliberately or due to the ending of a skill's duration", and a
/// new one drops the first.
#[test]
fn ashes_are_dropped_when_their_time_is_over_or_when_others_come() {
    let ashes = |id, points, lasts| {
        let foes = To::FoesNear {
            range: 1_000.0,
            most: None,
        };
        let stay = Stay::new(lasts).on(When::Dropped, Deed::new(damage(points), foes));
        let takes = Deed::new(Does::Leaves(stay), To::Own);
        skill(id, SkillKind::Item, Aim::Own, [takes])
    };
    let lost = |skills| foes_lose([idle(900.0)], skills);
    assert_eq!(lost(vec![ashes(1, 11, LONG)]), []);
    assert_eq!(lost(vec![ashes(1, 11, ms(1_000))]), [11.0]);
    assert_eq!(lost(vec![ashes(1, 11, LONG), ashes(2, 7, LONG)]), [11.0]);
}

/// https://wiki.guildwars.com/wiki/Rejuvenation: each second, only those who are hurt, and the spirit pays as much for each.
#[test]
fn a_spirit_can_heal_the_party_with_its_own_health() {
    let left = |lost| {
        let spirit = Spirit::new(10, LONG).heals_party(10);
        let skills = vec![
            for_self(1, Does::LoseHealth(lost)),
            for_self(2, Does::Summon(spirit)),
        ];
        let sim = use_all([idle(900.0)], skills);
        wait(&sim, 3_000);
        (health(&sim), spirits(&sim)[0], hurt(&sim, Who::Spirit))
    };
    let (unhurt, whole, paid) = left(0);
    assert_eq!((unhurt, paid), (500.0, vec![]));
    // 25 are gone after three times, and it goes on for nobody then. The game tells each payment like a hit
    assert_eq!(left(25), (500.0, whole - 30.0, vec![10.0; 3]));
}

/// https://wiki.guildwars.com/wiki/Agony: each second, all foes in earshot, and the spirit pays as much for each of them.
#[test]
fn a_spirit_can_hurt_foes_near_it_with_its_own_health() {
    let spirit = || for_self(1, Does::Summon(Spirit::new(10, LONG).hurts_foes(9)));
    let after = |foes: Vec<Foe>| {
        let sim = use_all(foes, vec![spirit()]);
        wait(&sim, 2_000);
        (hurt(&sim, Who::Foe), hurt(&sim, Who::Spirit))
    };
    // The third one is too far away. Earshot is 1,012
    let (foes, paid) = after(vec![rooted(500.0), rooted(700.0), rooted(1_400.0)]);
    assert!(foes.len() >= 4 && foes.len() % 2 == 0, "{foes:?}");
    assert!(foes.iter().all(|&lost| lost == 9.0), "{foes:?}");
    assert_eq!(paid, foes);
    // It lives as long as it has health for it: 200 at level 10 are 23 times 9
    let sim = use_all([rooted(500.0)], vec![spirit()]);
    wait(&sim, 30_000);
    assert_eq!(hurt(&sim, Who::Foe).len(), 23);
    assert_eq!(spirits(&sim), []);
}

/// https://wiki.guildwars.com/wiki/Hex_Eater_Signet: "The affected party members are picked from first to last in the party window",
/// and "the total number of hexes removed is 2...4...5".
#[test]
fn hexes_can_be_removed_from_the_first_ones_of_the_party() {
    let hurts = Deed::new(Does::LoseHealth(100), To::Holder);
    let hex = Does::Leaves(Stay::new(LONG).on(When::Every(4), hurts));
    let all = |id, kind, does| skill(id, kind, Aim::Own, [Deed::new(does, To::Party(5_000.0))]);
    let hurt_after = |most| {
        let (range, removes) = (5_000.0, Does::RemoveHex);
        let removes = Deed::new(removes, To::HexedOfParty { range, most });
        let skills = [
            all(1, SkillKind::Hex, hex.clone()),
            skill(2, SkillKind::Signet, Aim::Own, [removes]),
        ];
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0)).foe(idle(900.0));
        let party = Scenario::new(field).player(player(skills));
        let party = party
            .hero(HeroId(1), player([]))
            .hero(HeroId(2), player([]));
        let sim = party.start();
        use_skill(&sim, 1);
        wait(&sim, 1_200);
        use_skill(&sim, 2);
        wait(&sim, 4_000);
        let is_whole = |unit: &Agent| unit.health > 0.9;
        sim.world(|world| world.heroes().iter().map(is_whole).collect::<Vec<_>>())
    };
    assert_eq!(hurt_after(0), [false, false]);
    assert_eq!(hurt_after(1), [false, false]);
    assert_eq!(hurt_after(2), [true, false]);
    assert_eq!(hurt_after(3), [true, true]);
}

/// The bots use all skills with a foe as target, also those for themselves.
#[test]
fn nobody_walks_to_the_target_for_a_skill_for_oneself() {
    let sim = use_all([idle(3_000.0)], vec![for_self(1, Does::LoseHealth(20))]);
    assert_eq!(hurt(&sim, Who::Party), [20.0]);
    let at = sim.world(|world| world.player().unwrap().position);
    assert_eq!(at, Position::new(0.0, 0.0));
}

/// https://wiki.guildwars.com/wiki/Life: for each second that the spirit lived.
#[test]
fn the_death_of_a_spirit_can_count_the_seconds_that_it_lived() {
    let after = |second: Does| {
        let hurts =
            Deed::new(damage(0), foes_near()).for_each(Each::Points(10), Per::SecondAlive, None);
        let spirit = Spirit::new(10, ms(6_000)).when_dies(hurts);
        let destroys = skill(
            2,
            SkillKind::Other,
            Aim::Own,
            [Deed::new(second, To::NearestSpirit)],
        );
        let sim = use_all(
            [idle(900.0)],
            vec![for_self(1, Does::Summon(spirit)), destroys],
        );
        wait(&sim, 6_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(after(damage(0)), [60.0]);
    assert_eq!(after(Does::Destroy), [10.0]);
}

fn foes_near() -> To {
    To::FoesNear {
        range: 1_000.0,
        most: None,
    }
}

/// The wiki does not say whom Unholy Feast leaves out if there are more than it can hit. Recorded ones hit those with the lowest
/// numbers, which is the party before its spirits and minions, however near they stood.
#[test]
fn a_skill_for_a_few_foes_takes_those_who_came_to_the_map_first() {
    let hit = |to: To| {
        let foes = [300.0, 200.0, 100.0].map(idle);
        let feast = skill(1, SkillKind::Spell, Aim::Own, [Deed::new(damage(10), to)]);
        let sim = use_all(foes, vec![feast]);
        let ids: Vec<_> = sim.world(|world| world.foes().iter().map(|it| it.id).collect());
        let hit = sim.log().into_iter().filter_map(|it| match it.what {
            Happened::Hurt { target, .. } => ids.iter().position(|id| *id == target),
            _ => None,
        });
        let mut hit: Vec<_> = hit.collect();
        hit.sort_unstable();
        hit
    };
    let range = 1_000.0;
    let most = Some(2);
    assert_eq!(hit(To::FoesNear { range, most }), [0, 1]);
    let most = None;
    assert_eq!(hit(To::FoesNear { range, most }), [0, 1, 2]);
    assert_eq!(hit(To::NearestFoe(range)), [2]);
}

/// https://wiki.guildwars.com/wiki/Spirit_Transfer: 5 for each point that the spirit has really lost, and nothing without one.
#[test]
fn healing_can_go_by_the_health_that_a_spirit_lost() {
    let healed = |spirits: u32| {
        let drain = Deed::new(Does::LoseHealth(20), To::NearestAnySpirit);
        let heals =
            Deed::new(Does::Heal(0), To::Own).for_each(Each::Points(5), Per::HealthLost, None);
        let mut skills = vec![for_self(1, Does::LoseHealth(300))];
        if spirits > 0 {
            skills.push(for_self(2, Does::Summon(Spirit::new(10, LONG))));
        }
        skills.push(skill(3, SkillKind::Spell, Aim::Own, [drain, heals]));
        let sim = use_all([idle(900.0)], skills);
        // In recordings the game told none of 540 such losses
        assert!(hurt(&sim, Who::Spirit).is_empty());
        health(&sim) - 200.0
    };
    assert_eq!(healed(1), 100.0);
    assert_eq!(healed(0), 0.0);
}

/// https://wiki.guildwars.com/wiki/Spirit_Bond: by what the hit would do without protection, and before it.
#[test]
fn healing_can_come_before_a_hit_that_protection_makes_small() {
    let bond = Stay::new(LONG)
        .gives(Gives::LessPoints(60))
        .on(When::WouldTake(50), Deed::new(Does::Heal(30), To::Holder));
    let after = |points| {
        let skills = vec![
            for_self(1, damage(80)),
            for_self(2, Does::Leaves(bond.clone())),
            for_self(3, damage(points)),
        ];
        health(&use_all([idle(900.0)], skills))
    };
    assert_eq!(after(50), 420.0);
    assert_eq!(after(100), 410.0);
}

/// https://wiki.guildwars.com/wiki/Vengeful_Weapon: the health is there before the damage, so it can save a life.
#[test]
fn stealing_before_a_hit_can_save_a_life() {
    let is_alive = |when| {
        let hits = at_foe(1, damage(480)).activation(ms(4_000)).recharge(LONG);
        let weapon = on_self(when, Does::StealHealth(51), To::Target);
        let sim = start(
            [caster(hits)],
            [for_self(2, Does::LoseHealth(30)), for_self(3, weapon)],
        );
        use_skill(&sim, 1);
        wait(&sim, 1_200);
        use_skill(&sim, 2);
        wait_until_begun(&sim, 1);
        wait(&sim, 5_000);
        !sim.world(|world| world.player().unwrap().is_dead())
    };
    assert!(is_alive(When::WouldLoseToFoe));
    assert!(!is_alive(When::Hurt));
}

/// https://wiki.guildwars.com/wiki/Life_stealing: from somebody with 20 health there is not more to get than that, and the one
/// point that kills it.
#[test]
fn nobody_steals_more_health_than_there_is() {
    let after = |health_of_foe| {
        let skills = vec![
            for_self(1, Does::LoseHealth(200)),
            at_foe(2, Does::StealHealth(100)),
        ];
        health(&use_all([idle(900.0).health(health_of_foe)], skills))
    };
    assert_eq!(after(1_000), 400.0);
    assert_eq!(after(20), 321.0);
}

/// https://wiki.guildwars.com/wiki/Spirit: they cannot be healed, but Summon Spirits gives them health.
#[test]
fn spirits_gain_health_but_cannot_be_healed() {
    let gets = |does| {
        let of_spirits = |id, does| {
            skill(
                id,
                SkillKind::Other,
                Aim::Own,
                [Deed::new(does, To::Spirits(1_000.0))],
            )
        };
        let spirit = for_self(1, Does::Summon(Spirit::new(10, LONG)));
        let sim = use_all(
            [idle(900.0)],
            vec![spirit, of_spirits(2, Does::LoseHealth(50))],
        );
        let before = spirits(&sim)[0];
        let spirit = for_self(1, Does::Summon(Spirit::new(10, LONG)));
        let skills = vec![
            spirit,
            of_spirits(2, Does::LoseHealth(50)),
            of_spirits(3, does),
        ];
        spirits(&use_all([idle(900.0)], skills))[0] - before
    };
    assert_eq!(gets(Does::Heal(30)), 0.0);
    assert_eq!(gets(Does::GainHealth(30)), 30.0);
}

/// https://wiki.guildwars.com/wiki/Spirit: they "are affected by chant and shout skills unless they specifically state that 'Does not
/// affect Spirits.'"
#[test]
fn shouts_for_all_allies_reach_spirits_but_other_skills_do_not() {
    let after = |kind| {
        let spirit = for_self(1, Does::Summon(Spirit::new(10, LONG)));
        let wound = Deed::new(Does::LoseHealth(50), To::Spirits(1_000.0));
        let wound = skill(2, SkillKind::Other, Aim::Own, [wound]);
        let gains = Deed::new(Does::GainHealth(30), To::Allies(1_000.0));
        let gains = skill(3, kind, Aim::Own, [gains]);
        spirits(&use_all([idle(900.0)], vec![spirit, wound, gains]))[0]
    };
    assert_eq!(after(SkillKind::Shout) - after(SkillKind::Spell), 30.0);
}

/// Recorded heals of foes were less by one point for each half of its health that a foe had lost to the party beyond the first whole.
#[test]
fn heals_give_less_to_a_foe_that_has_lost_much_already() {
    let heals = for_self(9, Does::Heal(600)).recharge(ms(1_000));
    let sim = start([caster(heals)], [at_foe(1, damage(650)).recharge(ms(500))]);
    let healed = || {
        let log = sim.log().into_iter();
        let points = log.filter_map(|it| match it.what {
            Happened::Healed { points, .. } => Some(points.round()),
            _ => None,
        });
        points.collect::<Vec<_>>()
    };
    // It has lost 0.65, 1.3, 1.95 and 2.6 times its health
    for count in 1..=4 {
        use_skill(&sim, 1);
        // Foes do not always use it at once
        let is_healed = (0..60).any(|_| {
            wait(&sim, 1_000);
            healed().len() == count
        });
        assert!(is_healed, "{:?} {:?}", healed(), hurt(&sim, Who::Foe));
    }
    assert_eq!(healed(), [600.0, 600.0, 599.0, 597.0]);
}

/// Reverse Hex: a hit that is kept off completely uses it up too.
#[test]
fn a_protection_is_used_up_by_the_hit_that_it_keeps_off() {
    let stay = Stay::new(LONG).gives(Gives::LessPoints(40));
    let once = at_foe(1, Does::Leaves(stay.counted(1, When::Lessened)));
    let skills = vec![once, at_foe(2, damage(30)), at_foe(3, damage(35))];
    assert_eq!(foes_lose([idle(900.0)], skills), [35.0]);
}

/// Spirit Burn and others: "any spirit" may be one of the foes.
#[test]
fn a_spirit_of_a_foe_is_near_too() {
    let lost = |skill_of_foe| {
        let burn = Deed::new(damage(40), To::Target).only_if(OnlyIf::SpiritNear);
        let burn = skill(2, SkillKind::Spell, Aim::Foe, [burn]);
        let sim = start([caster(skill_of_foe)], [burn]);
        wait_until_begun(&sim, 1);
        wait(&sim, 1_500);
        use_skill(&sim, 1);
        wait(&sim, 1_000);
        hurt(&sim, Who::Foe)
    };
    let spirit = Does::Summon(Spirit::new(1, LONG));
    assert_eq!(lost(for_self(1, spirit).recharge(LONG)), [40.0]);
    assert_eq!(lost(at_foe(1, damage(0)).recharge(LONG)), []);
}

/// https://wiki.guildwars.com/wiki/Wanderlust: it pays for a foe that falls, not for one that lies already.
#[test]
fn a_spirit_pays_only_for_a_foe_that_falls() {
    let falls = Deed::new(Does::KnockDown(LONG), To::Target).against([Against::Standing]);
    let pays = Deed::new(Does::LoseHealth(0), To::Own);
    let pays = pays.for_each(Each::Points(50), Per::KnockedDown, None);
    let left = |deeds| {
        let spirit = Spirit::new(10, LONG).attacks(Does::All(deeds));
        // Spirits attack only those who fight
        let skills = vec![for_self(1, Does::Summon(spirit)), at_foe(2, damage(1))];
        let sim = use_all([idle(900.0)], skills);
        wait(&sim, 9_000);
        spirits(&sim)[0]
    };
    assert_eq!(left(vec![falls.clone()]) - left(vec![falls, pays]), 50.0);
}

/// https://wiki.guildwars.com/wiki/Displacement: it pays also for an attack that something else has blocked.
#[test]
fn a_spirit_pays_for_a_block_that_was_not_its_own() {
    let left = |costs, seed| {
        let guard = Guard::Block { percent: 0, costs };
        let spirit = Spirit::new(10, LONG).guards(guard);
        let quick = unarmed().weapon((0, 0), DamageKind::Physical, ms(500));
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let field = field.foe(Foe::at(100.0, 0.0).health(1_000).fighter(quick));
        let own = player([
            for_self(1, Does::Summon(spirit)),
            for_self(2, stays(Gives::Block(100))),
        ]);
        let sim = Scenario::new(field).player(own).seed(seed).start();
        use_skill(&sim, 1);
        wait(&sim, 1_200);
        use_skill(&sim, 2);
        wait(&sim, 12_000);
        spirits(&sim)
    };
    // The foe can also attack the spirit all the time, and then nothing is blocked. It does so in about every second run
    let gone = |costs| (0..10).filter(|&seed| left(costs, seed).is_empty()).count();
    assert_eq!(gone(0), 0);
    assert!(gone(60) >= 2, "it paid nothing");
}

/// https://wiki.guildwars.com/wiki/Spirit and https://wiki.guildwars.com/wiki/Summon_Spirits: a second one further away than spirit
/// range leaves the first alone, but when both are called, only one is left.
#[test]
fn spirits_of_one_type_can_stand_far_apart_until_they_are_called() {
    let count = |far: f32| {
        let spirit = Does::Summon(Spirit::new(10, LONG));
        let sim = start(
            [idle(-3_000.0)],
            [
                for_self(1, spirit).recharge(ms(0)),
                for_self(2, Does::CallSpirits),
            ],
        );
        // The only foe is too far away to be a target
        let use_it = |slot| {
            let slot = SkillSlot::new(slot).unwrap();
            send(&sim, Command::UseSkill { slot, target: None });
        };
        use_it(1);
        wait(&sim, 1_200);
        send(&sim, Command::Move(Position::new(far, 0.0)));
        wait(&sim, 12_000);
        use_it(1);
        wait(&sim, 1_200);
        let before = spirits(&sim).len();
        use_it(2);
        wait(&sim, 1_200);
        (before, spirits(&sim).len())
    };
    assert_eq!(count(1_000.0), (1, 1));
    assert_eq!(count(3_000.0), (2, 1));
}

/// All recorded spirits stood 72 from the player after Summon Spirits, 31 degrees from one to the next, so skills that hit an area get
/// all or none of them more often than when they stand all around.
#[test]
fn called_spirits_stand_close_together_beside_the_caller() {
    let mut firsts = Vec::new();
    for seed in 0..4 {
        let spirits = Spirit::new(10, LONG).count(5);
        let skills = [
            for_self(1, Does::Summon(spirits)),
            for_self(2, Does::CallSpirits),
        ];
        let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
        let scenario = Scenario::new(field.foe(idle(-3_000.0))).player(player(skills));
        let sim = scenario.seed(seed).start();
        for slot in [1, 2] {
            let slot = SkillSlot::new(slot).unwrap();
            send(&sim, Command::UseSkill { slot, target: None });
            wait(&sim, 1_200);
        }
        let all = sim.world(|world| world.fighting());
        let places = all.iter().filter(|(who, ..)| *who == Who::Spirit);
        let places: Vec<_> = places.map(|(_, _, agent, _)| agent.position).collect();
        let player = sim.world(|world| world.player().unwrap().position);
        assert_eq!(places.len(), 5);
        for place in &places {
            assert!((place.distance_to(player) - 72.0).abs() < 1.0, "{place:?}");
        }
        let pairs = (0..5).flat_map(|one| (0..one).map(move |other| (one, other)));
        let mut apart: Vec<_> = pairs
            .map(|(one, other)| places[one].distance_to(places[other]))
            .collect();
        apart.sort_by(f32::total_cmp);
        // One to four steps of 31.4 degrees on that circle
        let expected = [39, 39, 39, 39, 75, 75, 75, 106, 106, 128];
        for (apart, expected) in apart.into_iter().zip(expected) {
            assert!((apart - expected as f32).abs() < 1.0, "{apart}");
        }
        firsts.push(places[0]);
    }
    assert!(firsts.iter().any(|it| it.distance_to(firsts[0]) > 10.0));
}

/// Defiant Was Xinrae: who dies drops the ashes, and what they do then happens once.
#[test]
fn whoever_dies_drops_the_ashes() {
    let stay = Stay::new(LONG).on(When::Dropped, Deed::new(damage(11), foes_near()));
    let takes = Deed::new(Does::Leaves(stay), To::Own);
    let ashes = skill(1, SkillKind::Item, Aim::Own, [takes]);
    let sim = use_all(
        [idle(900.0)],
        vec![ashes, for_self(2, Does::LoseHealth(1_000))],
    );
    assert_eq!(hurt(&sim, Who::Foe), [11.0]);
}

/// "using a new Stance will replace the previous one", and "the original stance ends just before the new stance takes effect"
/// https://wiki.guildwars.com/wiki/Stance. The same goes for glyphs and weapon spells, but renewing one is no end:
/// https://wiki.guildwars.com/wiki/Effect
#[test]
fn what_takes_the_place_of_another_one_ends_it() {
    let lost = |kind, second: u32, lasts: Duration| {
        let ends = Stay::new(LONG).on(When::Ends, Deed::new(damage(30), foes_near()));
        let first = skill(
            1,
            kind,
            Aim::Own,
            [Deed::new(Does::Leaves(ends.clone()), To::Own)],
        );
        let other = match second {
            1 => ends,
            _ => Stay::new(lasts).gives(Gives::Armor(10)),
        };
        let other = Deed::new(Does::Leaves(other), To::Own);
        let mut other = skill(second, kind, Aim::Own, [other]);
        if second == 1 {
            other = other.recharge(ms(0));
        }
        let sim = use_all([idle(900.0)], vec![first, other]);
        hurt(&sim, Who::Foe)
    };
    for kind in [SkillKind::Stance, SkillKind::Glyph, SkillKind::Weapon] {
        assert_eq!(lost(kind, 2, LONG), [30.0], "{kind:?}");
        assert!(lost(kind, 1, LONG).is_empty(), "{kind:?}");
    }
    // Two enchantments stay beside each other
    assert!(lost(SkillKind::Enchantment, 2, LONG).is_empty());
}

/// "If the current attribute rank would lower the values, the enchantment will continue at the higher values until the original
/// enchantment expires." https://wiki.guildwars.com/wiki/Enchantment_spell
#[test]
fn a_weaker_enchantment_does_not_take_the_place_of_a_stronger_one() {
    let lost = |first: (u64, i32), second: (u64, i32)| {
        let armor = |(seconds, points): (u64, i32)| {
            let stay = Stay::new(Duration::from_secs(seconds)).gives(Gives::Armor(points));
            let deed = Deed::new(Does::Leaves(stay), To::Own);
            skill(1, SkillKind::Enchantment, Aim::Own, [deed])
        };
        let fire = Does::Damage(100, Some(DamageKind::Fire));
        let fire = at_foe(3, fire).activation(ms(4_000)).recharge(LONG);
        let sim = start([caster(fire)], [armor(first), armor(second)]);
        for slot in [1, 2] {
            use_skill(&sim, slot);
            wait(&sim, 1_100);
        }
        wait(&sim, 9_000);
        hurt(&sim, Who::Party)
    };
    // 40 more armor halves it
    assert_eq!(lost((60, 40), (50, 0)), [50.0]);
    assert_eq!(lost((50, 0), (60, 40)), [50.0]);
}

/// "a trap always lasts for 90 seconds, and will automatically trigger themselves once that time has passed", and nothing says that
/// somebody has only one of a kind. https://wiki.guildwars.com/wiki/Trap
#[test]
fn traps_go_off_when_their_time_is_over() {
    let near = To::FoesAround {
        range: 2_000.0,
        with_target: true,
        most: None,
    };
    let trap = Does::Lay(vec![Deed::new(damage(50), near)]);
    let trap = skill(1, SkillKind::Trap, Aim::Own, [Deed::new(trap, To::Own)]).recharge(ms(0));
    let sim = start([idle(900.0)], [trap]);
    for _ in 0..2 {
        use_skill(&sim, 1);
        wait(&sim, 2_000);
    }
    wait(&sim, 84_000);
    assert!(hurt(&sim, Who::Foe).is_empty());
    wait(&sim, 5_000);
    assert_eq!(hurt(&sim, Who::Foe), [50.0, 50.0]);
}

/// Recorded: Double Dragon hits 1, 2, 3, 4, 5 and 6 seconds after it was cast, whenever that was.
#[test]
fn what_works_each_second_counts_from_its_own_begin() {
    let each = Deed::new(damage(7), To::Holder);
    let every_other = Deed::new(damage(9), To::Holder);
    let hex = Stay::new(ms(4_000))
        .on(When::EachSecond, each)
        .on(When::Every(2), every_other);
    let hex = at_foe(1, Does::Leaves(hex)).activation(ms(370));
    let sim = start([idle(900.0)], [hex]);
    wait(&sim, 640);
    use_skill(&sim, 1);
    wait(&sim, 8_000);
    let log = sim.log();
    let done = |it: &&Entry| matches!(it.what, Happened::SkillUsed { .. });
    let since = log.iter().find(done).unwrap().at;
    let hits = |wanted: f32| -> Vec<Duration> {
        let hits = log.iter().filter(
            |it| matches!(it.what, Happened::Hurt { points, .. } if points.round() == wanted),
        );
        hits.map(|it| it.at - since).collect()
    };
    assert_eq!(hits(7.0), [1_000, 2_000, 3_000, 4_000].map(ms));
    assert_eq!(hits(9.0), [2_000, 4_000].map(ms));
}

/// "If you cast this skill while you're not otherwise overcast [...] this skill will give you only 4 energy and 23 health", because a
/// third of a point is gone by then. https://wiki.guildwars.com/wiki/Second_Wind
#[test]
fn a_part_of_a_point_of_overcast_counts_too() {
    let each = |does, points| {
        Deed::new(does, To::Own).for_each(Each::Points(points), Per::OwnOvercast, None)
    };
    let deeds = [each(Does::GainEnergy(0), 1), each(Does::GainHealth(0), 5)];
    let second_wind = SimSkill::real(SkillId(1088), 0, Effect::Nothing).unwrap();
    let second_wind = second_wind.does(SkillKind::Spell, Aim::Own, deeds);
    let sim = start([idle(900.0)], [second_wind]);
    use_skill(&sim, 1);
    wait(&sim, 2_000);
    let log = sim.log().into_iter();
    let healed = log.filter_map(|it| match it.what {
        Happened::Healed { points, .. } => Some(points),
        _ => None,
    });
    assert_eq!(healed.collect::<Vec<_>>(), [23.0]);
}

/// https://wiki.guildwars.com/wiki/Glyph: it ends with the last spell that it is for, and then the game does not show it any more.
#[test]
fn an_effect_that_is_used_up_is_not_shown_any_more() {
    let glyph = Stay::new(LONG)
        .gives(Gives::Cheaper(Which::Spells, 5))
        .counted(2, When::Uses(Which::Spells));
    let skills = [
        for_self(1, Does::Leaves(glyph)),
        at_foe(2, damage(1)).recharge(ms(0)),
    ];
    let sim = start([idle(800.0)], skills);
    let shown = || {
        let effects = sim.effects(Member::Player).unwrap();
        effects.iter().map(|it| it.skill.0).collect::<Vec<_>>()
    };
    use_skill(&sim, 1);
    wait(&sim, 1_500);
    assert_eq!(shown(), [1]);
    for left in [vec![1], vec![]] {
        use_skill(&sim, 2);
        wait(&sim, 2_500);
        assert_eq!(shown(), left);
    }
}

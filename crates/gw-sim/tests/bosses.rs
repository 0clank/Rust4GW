//! Rules that only skills of Shiro Tagachi, Kuunavang and Zhu Hanuku need. All numbers are worked out by hand from the pages of their
//! skills on <https://wiki.guildwars.com>, or come from the recordings of Imperial Sanctum, Unwaking Waters and Boreas Seabed.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(600);
const BESIDE: f32 = 100.0;
const WEAPON: f32 = 10.0;

/// Each of its attacks takes 10 from somebody with this armor, and none is critical.
fn fighter() -> Fighter {
    Fighter::new(20)
        .weapon((10, 10), DamageKind::Physical, ms(1_750))
        .armor(60)
}

/// Its attacks hit, but take nothing.
fn unarmed() -> Fighter {
    fighter().weapon((0, 0), DamageKind::Physical, ms(1_750))
}

fn skill(id: u32, kind: SkillKind, aim: Aim, deeds: impl IntoIterator<Item = Deed>) -> SimSkill {
    SimSkill::new(id, Effect::Nothing)
        .range(1_200.0)
        .activation(ms(0))
        .aftercast(ms(0))
        .recharge(LONG)
        .energy(0)
        .does(kind, aim, deeds)
}

fn for_self(id: u32, kind: SkillKind, stay: Stay) -> SimSkill {
    skill(id, kind, Aim::Own, [leaves(stay, To::Own)])
}

fn leaves(stay: Stay, to: To) -> Deed {
    Deed::new(Does::Leaves(stay), to)
}

fn damage(points: u32) -> Does {
    Does::Damage(points, None)
}

/// It hurts the target.
fn bolt(id: u32, points: u32) -> SimSkill {
    let deed = Deed::new(damage(points), To::Target);
    skill(id, SkillKind::Spell, Aim::Foe, [deed]).recharge(ms(0))
}

fn player(fighter: Fighter, skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let character = Character::new().health(10_000).energy(100).reach(144.0);
    let character = character.fighter(fighter.energy_pips(0.0));
    skills.into_iter().fold(character, Character::skill)
}

/// From then on the target blocks that part of all attacks.
fn blocks(id: u32, percent: u32) -> SimSkill {
    let stay = Stay::new(LONG).gives(Gives::Block(percent));
    skill(id, SkillKind::Spell, Aim::Foe, [leaves(stay, To::Target)])
}

/// It does nothing by itself.
fn idle(x: f32) -> Foe {
    Foe::at(x, 0.0)
        .health(10_000)
        .notices(0.0)
        .moves(Moves::Never)
        .fighter(unarmed())
}

/// It fights the party from where it stands, as far as it reaches.
fn fighting(x: f32, reach: f32, skills: impl IntoIterator<Item = SimSkill>) -> Foe {
    let foe = Foe::at(x, 0.0)
        .health(10_000)
        .reach(reach)
        .moves(Moves::Never)
        .fighter(unarmed().energy(50));
    skills.into_iter().fold(foe, Foe::skill)
}

fn start(foes: impl IntoIterator<Item = Foe>, player: Character) -> Sim {
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    let field = foes.into_iter().fold(field, Map::foe);
    Scenario::new(field).player(player).start()
}

fn send(sim: &Sim, command: Command) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(command).unwrap();
}

fn use_on(sim: &Sim, slot: u8, foe: usize) {
    let slot = SkillSlot::new(slot).unwrap();
    let target = Some(sim.world(|world| world.foes()[foe].id));
    send(sim, Command::UseSkill { slot, target });
}

fn attack(sim: &Sim, foe: usize) {
    let target = sim.world(|world| world.foes()[foe].id);
    send(sim, Command::Attack(target));
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

/// What was taken from one of the foes, in order.
fn taken_from(sim: &Sim, foe: usize) -> Vec<f32> {
    let id = sim.world(|world| world.foes()[foe].id);
    taken(sim, |target, _| target == id)
}

fn taken_from_player(sim: &Sim) -> Vec<f32> {
    taken(sim, |_, who| who == Who::Party)
}

fn taken(sim: &Sim, is_it: impl Fn(AgentId, Who) -> bool) -> Vec<f32> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Hurt {
            who,
            points,
            target,
            ..
        } if points > 0.0 && is_it(target, who) => Some(points.round()),
        _ => None,
    })
    .collect()
}

fn begun(sim: &Sim, wanted: u32) -> Vec<Duration> {
    let log = sim.log().into_iter();
    log.filter(
        |it| matches!(it.what, Happened::SkillBegun { skill, .. } if skill == SkillId(wanted)),
    )
    .map(|it| it.at)
    .collect()
}

/// https://wiki.guildwars.com/wiki/Battle_Scars: "The highest damage refers to the highest damage packet he takes while in this stance"
#[test]
fn a_stance_can_steal_as_much_as_the_hardest_hit_since_it_began() {
    let steals = Deed::new(Does::StealHealth(0), To::Target);
    let steals = steals.for_each(Each::Points(1), Per::HardestHit, None);
    let scars = Stay::new(LONG).on(When::Hits, steals);
    let scars = for_self(9, SkillKind::Stance, scars).at_health(0..99);
    let foe = fighting(BESIDE, 144.0, [scars]);
    let sim = start(
        [foe],
        player(fighter(), [bolt(1, 300), bolt(2, 83), bolt(3, 40)]),
    );
    // This one comes before the stance, so it does not count
    use_on(&sim, 1, 0);
    wait(&sim, 3_000);
    assert_eq!(begun(&sim, 9).len(), 1);
    let before = taken_from_player(&sim);
    assert!(before.iter().all(|&it| it <= WEAPON), "{before:?}");
    use_on(&sim, 2, 0);
    wait(&sim, 300);
    use_on(&sim, 3, 0);
    wait(&sim, 4_000);
    let stolen = taken_from_player(&sim).split_off(before.len());
    assert!(stolen.len() >= 2, "{stolen:?}");
    assert!(stolen.iter().all(|&it| it == 83.0), "{stolen:?}");
}

/// https://wiki.guildwars.com/wiki/Impossible_Odds: he attacks twice and strikes those near him too. Recorded: the target four times
/// with each swing, twice at once and twice a third of a second later, and each of the others twice.
#[test]
fn attacks_can_strike_everybody_around_and_the_target_once_more() {
    let odds = Stay::new(LONG)
        .gives(Gives::StrikesAround(322.0))
        .gives(Gives::StrikeTwice(100));
    let odds = for_self(1, SkillKind::Other, odds);
    let foes = [idle(BESIDE), idle(-300.0), idle(-350.0)];
    let sim = start(foes, player(fighter(), [odds]));
    use_on(&sim, 1, 0);
    attack(&sim, 0);
    wait(&sim, 1_600);
    let hits = |foe| taken_from(&sim, foe).len();
    assert_eq!([hits(0), hits(1), hits(2)], [4, 2, 0]);
}

/// https://wiki.guildwars.com/wiki/Riposting_Shadows: "Shiro Shadow Steps to the next foe who attacks and attempts a return attack. If
/// this attack hits, Riposting Shadows is renewed."
#[test]
fn a_stance_can_step_to_whoever_attacks_and_strike_back() {
    let riposte = |lasts| {
        let renews = Deed::new(Does::Renew(lasts), To::Own);
        let stance = Stay::new(lasts)
            .on(When::Struck, Deed::new(Does::StepToTarget, To::Target))
            .on(
                When::Struck,
                Deed::new(Does::Strike(vec![renews]), To::Target),
            );
        for_self(1, SkillKind::Stance, stance)
    };
    // The player attacks too, but only the return attacks hit in the moment in which the foe does
    let at_once = |sim: &Sim| {
        let hits = |wanted| {
            let log = sim.log().into_iter();
            log.filter(move |it| matches!(it.what, Happened::Hurt { who, .. } if who == wanted))
                .map(|it| it.at)
        };
        let of_foe: Vec<_> = hits(Who::Party).collect();
        hits(Who::Foe).filter(|at| of_foe.contains(at)).count()
    };
    let blows = |percent: u32| {
        let skills = [riposte(ms(3_000)), blocks(2, percent)];
        let sim = start([fighting(900.0, 1_000.0, [])], player(fighter(), skills));
        use_on(&sim, 2, 0);
        wait(&sim, 100);
        use_on(&sim, 1, 0);
        wait(&sim, 20_000);
        let own = sim.world(|world| world.player().unwrap().position);
        (own.distance_to(Position::new(900.0, 0.0)), at_once(&sim))
    };
    // An attack every 1.75 s renews the 3 s each time. The first one lands after more than a second
    let (away, hits) = blows(0);
    assert!(away < 150.0, "{away}");
    assert!((9..=12).contains(&hits), "{hits}");
    // The step comes in any case
    let (away, hits) = blows(100);
    assert!(away < 150.0, "{away}");
    assert_eq!(hits, 0);
}

/// https://wiki.guildwars.com/wiki/Meditation_of_the_Reaper: "steals 20 Health from all foes for each second this skill was active".
/// Recorded: 40 after 1.1 s, so the one that has only begun counts.
#[test]
fn what_is_used_up_early_only_counts_the_seconds_until_then() {
    let steals = Deed::new(
        Does::StealHealth(0),
        To::FoesNear {
            range: 2_500.0,
            most: None,
        },
    );
    let steals = steals.for_each(Each::Points(20), Per::BegunSecondOn, None);
    let rest = Stay::new(ms(30_000))
        .gives(Gives::Absorbs(500))
        .gives(Gives::NoAttacks)
        .on(When::Ends, steals);
    let rest = for_self(9, SkillKind::Other, rest).at_health(0..75);
    let foe = fighting(500.0, 1_000.0, [rest]);
    let sim = start([foe], player(unarmed(), [bolt(1, 300), bolt(2, 3_000)]));
    use_on(&sim, 2, 0);
    let mut waited = 0;
    while begun(&sim, 9).is_empty() && waited < 100 {
        wait(&sim, 100);
        waited += 1;
    }
    wait(&sim, 1_900);
    use_on(&sim, 1, 0);
    wait(&sim, 400);
    assert_eq!(taken_from(&sim, 0), [3_000.0]);
    // 200 of these are left over, and that comes 2.3 s after the beginning
    use_on(&sim, 1, 0);
    wait(&sim, 300);
    assert_eq!(taken_from(&sim, 0), [3_000.0, 100.0]);
    assert_eq!(taken_from_player(&sim), [60.0]);
}

/// https://wiki.guildwars.com/wiki/Dark_Chain_Lightning: "hits each nearest foe in succession ... for 10% less damage each time".
/// Recorded: all were near the first one.
#[test]
fn lightning_goes_to_the_nearest_around_the_first_and_fades() {
    let chain = Does::PassOn {
        deeds: vec![Deed::new(damage(300), To::Target)],
        more: 9,
        range: 468.0,
        after: ms(500),
        goes: Goes::AroundFirst {
            fades: 30,
            first: None,
        },
        struck: Vec::new(),
    };
    let chain = Deed::new(chain, To::Target);
    let chain = skill(1, SkillKind::Spell, Aim::Foe, [chain]);
    // The one at 1,000 is 60 away from the one before it, but 500 from the first
    let foes = [idle(500.0), idle(940.0), idle(600.0), idle(1_000.0)];
    let sim = start(foes, player(unarmed(), [chain]));
    use_on(&sim, 1, 0);
    wait(&sim, 6_000);
    let hits: Vec<_> = (0..4).map(|foe| taken_from(&sim, foe)).collect();
    assert_eq!(hits, [vec![300.0], vec![240.0], vec![270.0], vec![]]);
}

/// https://wiki.guildwars.com/wiki/Jade_Fury: "All foes in the area take 50 damage, are knocked down, and then take an additional 150
/// damage". Recorded: the 150 fell on one after the other, every 0.5 s, and on each of them once.
#[test]
fn jade_fury_strikes_everybody_at_once_and_then_one_after_the_other() {
    let all = To::FoesNear {
        range: 1_400.0,
        most: None,
    };
    let blows = Does::InTurn {
        deeds: vec![Deed::new(damage(150), To::Target)],
        after: ms(2_000),
        every: ms(500),
    };
    let deeds = [Deed::new(damage(50), all), Deed::new(blows, all)];
    let fury = skill(1, SkillKind::Spell, Aim::Own, deeds);
    let foes = [idle(500.0), idle(900.0), idle(1_300.0), idle(1_500.0)];
    let sim = start(foes, player(unarmed(), [fury]));
    let second = |sim: &Sim| {
        (0..3)
            .filter(|&it| taken_from(sim, it) == [50.0, 150.0])
            .count()
    };
    use_on(&sim, 1, 0);
    wait(&sim, 1_900);
    for foe in 0..3 {
        assert_eq!(taken_from(&sim, foe), [50.0]);
    }
    for struck in 1..=3 {
        wait(&sim, if struck == 1 { 200 } else { 500 });
        assert_eq!(second(&sim), struck);
    }
    wait(&sim, 5_000);
    assert_eq!(second(&sim), 3);
    assert!(taken_from(&sim, 3).is_empty());
}

/// Recorded: Dark Chain Lightning did its damage, and nobody was struck with a weapon too.
#[test]
fn an_attack_without_the_weapon_only_does_what_it_says() {
    let hits = |change: fn(SimSkill) -> SimSkill, percent: u32| {
        let deed = Deed::new(damage(50), To::Target);
        let attack = skill(1, SkillKind::Attack, Aim::Foe, [deed]).range(144.0);
        let skills = [change(attack), blocks(2, percent)];
        let sim = start([idle(BESIDE)], player(fighter(), skills));
        use_on(&sim, 2, 0);
        wait(&sim, 100);
        use_on(&sim, 1, 0);
        wait(&sim, 1_500);
        taken_from(&sim, 0)
    };
    assert_eq!(hits(SimSkill::without_weapon, 0), [50.0]);
    assert_eq!(hits(SimSkill::without_weapon, 100), [50.0]);
    assert!(hits(|it| it, 100).is_empty());
}

/// https://wiki.guildwars.com/wiki/Impossible_Odds: "used by Shiro Tagachi when he is at approximately 40% health or below"
#[test]
fn a_foe_waits_with_a_skill_until_it_has_little_health() {
    let odds = for_self(9, SkillKind::Other, Stay::new(ms(1_000))).at_health(0..40);
    let foe = fighting(500.0, 1_000.0, [odds.recharge(ms(1_000))]);
    let sim = start([foe], player(unarmed(), [bolt(1, 5_900), bolt(2, 200)]));
    use_on(&sim, 1, 0);
    wait(&sim, 10_000);
    assert!(begun(&sim, 9).is_empty());
    use_on(&sim, 2, 0);
    wait(&sim, 10_000);
    assert!(!begun(&sim, 9).is_empty());
}

/// https://wiki.guildwars.com/wiki/Riposting_Shadows: "Shiro prefers Battle Scars", which would end the other stance and be ended by it.
#[test]
fn a_foe_does_not_use_a_skill_while_another_one_lasts() {
    let scars = for_self(8, SkillKind::Stance, Stay::new(ms(7_000))).recharge(ms(10_000));
    let riposte = for_self(9, SkillKind::Stance, Stay::new(ms(500))).recharge(ms(0));
    let riposte = riposte.not_during([SkillId(8)]);
    let sim = start(
        [fighting(500.0, 1_000.0, [scars, riposte])],
        player(unarmed(), []),
    );
    wait(&sim, 60_000);
    let (scars, ripostes) = (begun(&sim, 8), begun(&sim, 9));
    assert!(
        scars.len() >= 3 && ripostes.len() >= 3,
        "{scars:?} {ripostes:?}"
    );
    let is_during = |at: &Duration| scars.iter().any(|it| it <= at && *at < *it + ms(7_000));
    assert!(!ripostes.iter().any(is_during), "{scars:?} {ripostes:?}");
}

/// Recorded Dredge Gatherers used Archer's Signet every 9 to 11 s, although it lasts longer. With shouts and enchantments they waited for the end.
#[test]
fn foes_use_a_signet_for_themselves_again_while_it_lasts() {
    let uses = |kind: SkillKind| {
        let own = for_self(9, kind, Stay::new(ms(40_000))).recharge(ms(8_000));
        let sim = start([fighting(500.0, 1_000.0, [own])], player(unarmed(), []));
        wait(&sim, 39_000);
        begun(&sim, 9).len()
    };
    assert!(uses(SkillKind::Signet) >= 3);
    assert_eq!(uses(SkillKind::Enchantment), 1);
}

/// The page of each skill of Shiro: "the descriptions do not mention that this skill cannot be disabled". In hard mode, where skills of
/// foes recharge in two thirds of the time, he used Battle Scars again after no less than its 11 s.
#[test]
fn some_skills_recharge_in_their_own_time_whatever_happens() {
    let uses = |change: fn(SimSkill) -> SimSkill, part: f32, disables: bool| {
        let own = for_self(9, SkillKind::Other, Stay::new(ms(500))).recharge(ms(6_000));
        let foe = fighting(500.0, 1_000.0, [change(own)]);
        let foe = foe.fighter(unarmed().energy(50).recharges_in(part));
        let disables = Does::Disable(Which::All, ms(if disables { 40_000 } else { 0 }));
        let disables = Deed::new(disables, To::Target);
        let disables = skill(1, SkillKind::Spell, Aim::Foe, [disables]);
        let sim = start([foe], player(unarmed(), [disables]));
        wait(&sim, 3_000);
        use_on(&sim, 1, 0);
        wait(&sim, 30_000);
        let all = begun(&sim, 9);
        let between = all.windows(2).map(|two| two[1] - two[0]).min();
        (all.len(), between.unwrap_or_default())
    };
    assert_eq!(uses(|it| it, 1.0, true).0, 1);
    assert!(uses(|it| it, 0.5, false).1 < ms(6_000));
    for (part, disables) in [(1.0, true), (0.5, false)] {
        let (count, between) = uses(SimSkill::keeps_recharge, part, disables);
        assert!(count >= 3, "{count}");
        assert!(between >= ms(6_000), "{between:?}");
    }
}

/// https://wiki.guildwars.com/wiki/Corrupted_Dragon_Scales: "Create 6 creatures around target foe. Foes within their range ... suffer from
/// -10 Health degeneration". Kuunavang is far away herself.
#[test]
fn creatures_come_around_the_target_and_reach_as_far_as_they_do() {
    let lost = |change: fn(Spirit) -> Spirit| {
        let hurts = Stay::new(LONG).on(When::EachSecond, Deed::new(damage(7), To::Holder));
        let creature = Spirit::new(10, LONG).count(6).reaches(400.0);
        let creature = change(creature.zone(ZoneFor::Foes, hurts));
        let summon = Deed::new(Does::Summon(creature), To::Own);
        let come = Deed::new(Does::Later(ms(900), vec![summon]), To::Target);
        let summon = skill(9, SkillKind::Spell, Aim::Foe, [come]);
        let sim = start(
            [fighting(1_000.0, 1_000.0, [summon])],
            player(unarmed(), []),
        );
        wait(&sim, 10_000);
        assert_eq!(begun(&sim, 9).len(), 1);
        taken_from_player(&sim)
    };
    let around = lost(|it| it.around_target(300.0));
    // Six of them do no more than one
    assert!((5..=9).contains(&around.len()), "{around:?}");
    assert!(around.iter().all(|&it| it == 7.0));
    assert!(lost(|it| it).is_empty());
}

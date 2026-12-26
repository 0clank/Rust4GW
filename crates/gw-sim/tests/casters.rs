//! Rules behind skills of elementalists, mesmers and necromancers. All numbers are worked out by hand from the rules of the wiki.

#![allow(clippy::unwrap_used)]

use std::time::Duration;

use gw_core::*;
use gw_sim::fight::*;
use gw_sim::*;

const LONG: Duration = Duration::from_secs(60);
const FAR: f32 = 900.0;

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
    let deed = Deed::new(does, To::Target);
    skill(id, SkillKind::Spell, Aim::Foe, [deed])
}

fn hex(id: u32, stay: Stay) -> SimSkill {
    let deed = Deed::new(Does::Leaves(stay), To::Target);
    skill(id, SkillKind::Hex, Aim::Foe, [deed])
}

fn for_self(id: u32, does: Does) -> SimSkill {
    skill(id, SkillKind::Other, Aim::Own, [Deed::new(does, To::Own)])
}

fn damage(points: u32) -> Does {
    Does::Damage(points, None)
}

fn around(range: f32, with_target: bool) -> To {
    To::FoesAround {
        range,
        with_target,
        most: None,
    }
}

fn player(skills: impl IntoIterator<Item = SimSkill>) -> Character {
    let character = Character::new().health(500).energy(100).reach(1_000.0);
    let character = character.fighter(unarmed().energy_pips(0.0));
    skills.into_iter().fold(character, Character::skill)
}

/// It does nothing by itself.
fn idle(x: f32) -> Foe {
    Foe::at(x, 0.0)
        .health(1_000)
        .notices(0.0)
        .moves(Moves::Never)
        .fighter(unarmed())
}

/// It uses its skill on the party from where it stands.
fn caster(skill: SimSkill) -> Foe {
    Foe::at(FAR, 0.0)
        .health(1_000)
        .reach(1_000.0)
        .fighter(unarmed().energy(50))
        .skill(skill)
}

fn scenario(foes: impl IntoIterator<Item = Foe>, player: Character) -> Scenario {
    let field = Map::explorable(MapId(1), Position::new(0.0, 0.0));
    Scenario::new(foes.into_iter().fold(field, Map::foe)).player(player)
}

fn start(foes: impl IntoIterator<Item = Foe>, skills: impl IntoIterator<Item = SimSkill>) -> Sim {
    scenario(foes, player(skills)).start()
}

fn send(sim: &Sim, command: Command) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.send(command).unwrap();
}

/// On one of the foes.
fn use_on(sim: &Sim, slot: u8, foe: usize) {
    let slot = SkillSlot::new(slot).unwrap();
    let target = Some(sim.world(|world| world.foes()[foe].id));
    send(sim, Command::UseSkill { slot, target });
}

fn wait(sim: &Sim, milliseconds: u64) {
    let session = Session::new(sim, Control::new(), 1, |_| {});
    session.sleep(ms(milliseconds)).unwrap();
}

/// Until a foe has begun this skill.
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

/// What each hit took, and when.
fn hits(sim: &Sim, wanted: Who) -> Vec<(f32, Duration, AgentId)> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Hurt {
            who,
            points,
            target,
            ..
        } if who == wanted && points > 0.0 => Some((points.round(), entry.at, target)),
        _ => None,
    })
    .collect()
}

fn hurt(sim: &Sim, wanted: Who) -> Vec<f32> {
    hits(sim, wanted).into_iter().map(|it| it.0).collect()
}

fn health(sim: &Sim) -> f32 {
    sim.world(|world| world.player().unwrap().health) * 500.0
}

fn energy(sim: &Sim) -> f32 {
    sim.world(|world| world.player().unwrap().energy) * 100.0
}

/// https://wiki.guildwars.com/wiki/Shatterstone: "The additional damage will occur if the target dies before the hex expires"
#[test]
fn a_hex_does_what_it_does_at_its_end_when_its_holder_dies_too() {
    let bursts = Deed::new(damage(85), around(240.0, true));
    let stone = hex(1, Stay::new(LONG).on(When::Ends, bursts));
    let foes = [idle(FAR).health(100), idle(1_000.0)];
    let sim = start(foes, [stone, at_foe(2, damage(150))]);
    use_on(&sim, 1, 0);
    wait(&sim, 1_500);
    use_on(&sim, 2, 0);
    wait(&sim, 1_000);
    assert_eq!(hurt(&sim, Who::Foe), [100.0, 85.0]);
}

/// https://wiki.guildwars.com/wiki/Rising_Bile: "Re-casting Rising Bile has no effect. It will still expire after the initial 20
/// seconds"
#[test]
fn some_hexes_do_not_begin_anew() {
    let ends_after = |change: fn(Stay) -> Stay| {
        let bile = Stay::new(ms(5_000)).on(When::Ends, Deed::new(damage(10), To::Holder));
        let sim = start([idle(FAR)], [hex(1, change(bile)).recharge(ms(0))]);
        use_on(&sim, 1, 0);
        wait(&sim, 3_000);
        use_on(&sim, 1, 0);
        wait(&sim, 3_000);
        hurt(&sim, Who::Foe)
    };
    assert_eq!(ends_after(Stay::never_anew), [10.0]);
    assert!(ends_after(|stay| stay).is_empty());
}

/// https://wiki.guildwars.com/wiki/Parasitic_Bond: "you will gain two packets of healing. One for when theirs would have normally
/// ended, and one when yours ends". Everything else that a hex does is there only once.
#[test]
fn the_same_hex_of_two_allies_ends_twice() {
    let bond = Stay::new(ms(5_000))
        .on(When::Ends, Deed::new(damage(10), To::Holder))
        .on(When::EachSecond, Deed::new(damage(1), To::Holder));
    let bond = hex(1, bond).recharge(LONG);
    let sim = scenario([idle(FAR)], player([bond.clone()]))
        .hero(HeroId(1), player([bond]))
        .start();
    use_on(&sim, 1, 0);
    wait(&sim, 2_500);
    let target = Some(sim.world(|world| world.foes()[0].id));
    let slot = SkillSlot::new(1).unwrap();
    send(
        &sim,
        Command::UseHeroSkill {
            hero: HeroIndex::new(1).unwrap(),
            slot,
            target,
        },
    );
    wait(&sim, 9_000);
    let all = hits(&sim, Who::Foe);
    let ends: Vec<_> = all.iter().filter(|it| it.0 == 10.0).collect();
    assert_eq!(ends.len(), 2, "{all:?}");
    let seconds: Vec<_> = all.iter().filter(|it| it.0 == 1.0).map(|it| it.1).collect();
    assert!(
        seconds.windows(2).all(|two| two[1] - two[0] >= ms(900)),
        "{seconds:?}"
    );
}

/// https://wiki.guildwars.com/wiki/Death has Life Siphon in its list of "hexes that are automatically removed when the caster dies".
/// The pages of the other two say: "Unlike other hexes that affect the caster, this one doesn't end if the caster dies".
#[test]
fn some_hexes_end_with_their_maker() {
    const LIFE_SIPHON: u32 = 109;
    const ARCANE_CONUNDRUM: u32 = 36;
    const RENEWING_SURGE: u32 = 1478;
    let goes_on = |id: u32| {
        let stay = Stay::new(LONG)
            .on(When::EachSecond, Deed::new(damage(7), To::Holder))
            .on(When::Ends, Deed::new(Does::GainEnergy(1), To::Own));
        let foe = caster(hex(id, stay).recharge(LONG)).health(100);
        let sim = start([foe], [at_foe(1, damage(200))]);
        wait_until_begun(&sim, id);
        wait(&sim, 2_000);
        assert!(!hurt(&sim, Who::Party).is_empty());
        use_on(&sim, 1, 0);
        wait(&sim, 1_500);
        let before = hurt(&sim, Who::Party).len();
        wait(&sim, 4_000);
        hurt(&sim, Who::Party).len() > before
    };
    assert!(!goes_on(LIFE_SIPHON));
    assert!(goes_on(ARCANE_CONUNDRUM));
    assert!(goes_on(RENEWING_SURGE));
}

/// https://wiki.guildwars.com/wiki/Life_Siphon: "Multiple copies on different foes have cumulative health regeneration effect", and
/// they end with the foe.
#[test]
fn a_hex_can_give_its_maker_health_for_each_foe_that_has_it() {
    let gains = |hexed: usize, kills: bool| {
        let siphon = hex(1, Stay::new(LONG).gives(Gives::MakerPips(3.0))).recharge(ms(0));
        let foes = [idle(FAR).health(100), idle(800.0).health(100)];
        let wound = for_self(2, Does::LoseHealth(300));
        let sim = start(foes, [siphon, wound, at_foe(3, damage(200))]);
        for foe in 0..hexed {
            use_on(&sim, 1, foe);
            wait(&sim, 1_200);
        }
        if kills {
            use_on(&sim, 3, 0);
            wait(&sim, 1_200);
        }
        use_on(&sim, 2, 0);
        wait(&sim, 500);
        let before = health(&sim);
        // Nobody recovers by itself so soon after a wound
        wait(&sim, 2_000);
        (health(&sim) - before).round()
    };
    // An arrow is 2 points per second
    assert_eq!(gains(0, false), 0.0);
    assert_eq!(gains(1, false), 12.0);
    assert_eq!(gains(2, false), 24.0);
    assert_eq!(gains(2, true), 12.0);
}

/// https://wiki.guildwars.com/wiki/Deathly_Swarm: the second foe is near the first one and the third near the second one, a second
/// later each. Nobody is struck twice, and there is no fourth one.
#[test]
fn a_swarm_goes_from_one_foe_to_the_next() {
    let swarm = |more| Does::PassOn {
        deeds: vec![Deed::new(damage(78), To::Target)],
        more,
        range: 322.0,
        after: ms(1_000),
        goes: Goes::FromOneToNext,
        struck: Vec::new(),
    };
    let struck = |places: &[f32], more| {
        let foes: Vec<_> = places.iter().map(|x| idle(*x)).collect();
        let sim = start(foes, [at_foe(1, swarm(more))]);
        use_on(&sim, 1, 0);
        wait(&sim, 6_000);
        let ids: Vec<_> = sim.world(|world| world.foes().iter().map(|it| it.id).collect());
        let all = hits(&sim, Who::Foe);
        let first = all[0].1;
        let one = |(_, at, id): &(f32, Duration, AgentId)| {
            let place = ids.iter().position(|it| it == id).unwrap();
            (place, (*at - first).as_millis())
        };
        all.iter().map(one).collect::<Vec<_>>()
    };
    let chain = [500.0, 800.0, 1_100.0, 1_400.0];
    let times = struck(&chain, 2);
    assert_eq!(times.iter().map(|it| it.0).collect::<Vec<_>>(), [0, 1, 2]);
    assert!((950..=1_100).contains(&times[1].1), "{times:?}");
    assert!((1_950..=2_200).contains(&times[2].1), "{times:?}");
    assert_eq!(struck(&[500.0, 900.0], 2).len(), 1);
    // Recorded ones went to whoever came to the map first of those in reach, not to the nearest: 54 of 57
    let near: Vec<_> = struck(&[500.0, 800.0, 600.0, 550.0], 2);
    assert_eq!(near.iter().map(|it| it.0).collect::<Vec<_>>(), [0, 1, 2]);
}

fn slow_spell(kind: SkillKind) -> SimSkill {
    let slow = Deed::new(damage(100), To::Target);
    let slow = skill(9, kind, Aim::Foe, [slow]);
    slow.activation(ms(4_000)).recharge(LONG)
}

/// What the foes lose by a skill that arrives while the first one uses its own, and by what the first one had on before.
fn against_user(kind: SkillKind, gets: Vec<Stay>, deeds: Vec<Deed>) -> Vec<f32> {
    let leaves = |stay| Deed::new(Does::Leaves(stay), To::Target);
    let hexes = skill(1, SkillKind::Hex, Aim::Foe, gets.into_iter().map(leaves));
    let arrives = skill(2, SkillKind::Spell, Aim::Foe, deeds);
    let foes = [caster(slow_spell(kind)), idle(1_000.0)];
    let sim = start(foes, [hexes, arrives]);
    use_on(&sim, 1, 0);
    wait_until_begun(&sim, 9);
    use_on(&sim, 2, 0);
    // The first skill has its aftercast, and the player begins an attack before the second one
    wait(&sim, 2_000);
    hurt(&sim, Who::Foe)
}

fn immune() -> Stay {
    Stay::new(LONG).gives(Gives::Immune(Immune::Interrupt))
}

/// https://wiki.guildwars.com/wiki/Cry_of_Frustration: it "occurs even if the interrupt on the initial target was prevented"
#[test]
fn others_are_hurt_when_the_target_was_using_a_skill() {
    let cry = || {
        let stops = Deed::new(Does::Interrupt { only_spells: false }, To::Target);
        let hurts = Deed::new(damage(47), around(322.0, false));
        vec![stops, hurts.only_if(OnlyIf::UsedSkill)]
    };
    assert_eq!(against_user(SkillKind::Spell, vec![], cry()), [47.0]);
    let kept_off = against_user(SkillKind::Spell, vec![immune()], cry());
    assert_eq!(kept_off, [47.0]);
    let sim = start(
        [idle(FAR), idle(1_000.0)],
        [skill(1, SkillKind::Spell, Aim::Foe, cry())],
    );
    use_on(&sim, 1, 0);
    wait(&sim, 1_000);
    assert!(hurt(&sim, Who::Foe).is_empty());
}

/// https://wiki.guildwars.com/wiki/Power_Spike is only for spells, and https://wiki.guildwars.com/wiki/Signet_of_Disruption for all
/// skills of those with a hex. Both do damage "even if interruption is prevented".
#[test]
fn damage_can_go_by_the_kind_of_skill_that_the_target_was_using() {
    let spike = |kind, gets| {
        let stops = Deed::new(Does::Interrupt { only_spells: true }, To::Target);
        let hurts = Deed::new(damage(102), To::Target).against([Against::CastingSpell]);
        let of_hexed = Deed::new(damage(43), To::Target).against([Against::HexedCasting]);
        against_user(kind, gets, vec![stops, hurts, of_hexed])
    };
    assert_eq!(spike(SkillKind::Spell, vec![]), [102.0]);
    assert!(spike(SkillKind::Signet, vec![]).is_empty());
    assert_eq!(spike(SkillKind::Signet, vec![Stay::new(LONG)]), [43.0]);
    assert_eq!(spike(SkillKind::Spell, vec![immune()]), [102.0, 43.0]);
}

/// https://wiki.guildwars.com/wiki/Frustration: twice as much for a skill as for an attack, and "even if an effect prevents
/// interruption"
#[test]
fn a_hex_can_wait_for_an_interrupt_of_a_skill_or_an_attack() {
    let frustration = || {
        Stay::new(LONG)
            .on(When::AttackInterrupted, Deed::new(damage(41), To::Holder))
            .on(When::SkillInterrupted, Deed::new(damage(82), To::Holder))
    };
    let stops = |only_spells| vec![Deed::new(Does::Interrupt { only_spells }, To::Target)];
    let lost = |kind, gets, only_spells| against_user(kind, gets, stops(only_spells));
    assert_eq!(lost(SkillKind::Spell, vec![frustration()], true), [82.0]);
    let protected = frustration().gives(Gives::Immune(Immune::Interrupt));
    assert_eq!(lost(SkillKind::Spell, vec![protected], true), [82.0]);
    // That one goes on
    assert!(lost(SkillKind::Signet, vec![frustration()], true).is_empty());

    // Its attacks begin every 1.75 s, and the interrupts come often enough to meet one before it lands
    let foe = Foe::at(FAR, 0.0).health(1_000).reach(1_000.0);
    let stop = at_foe(2, Does::Interrupt { only_spells: false }).recharge(ms(0));
    let sim = start([foe.fighter(unarmed())], [hex(1, frustration()), stop]);
    use_on(&sim, 1, 0);
    wait(&sim, 1_500);
    for _ in 0..10 {
        use_on(&sim, 2, 0);
        wait(&sim, 1_300);
    }
    let all = hurt(&sim, Who::Foe);
    assert!(
        !all.is_empty() && all.iter().all(|it| *it == 41.0),
        "{all:?}"
    );
}

/// https://wiki.guildwars.com/wiki/Wandering_Eye: "Skills which prevent interruptions [...] will not prevent their target from being
/// interrupted"
#[test]
fn some_interrupts_cannot_be_kept_off() {
    let lands = |does: Does| {
        let eye = immune().on(When::Attacks, Deed::new(does, To::Holder));
        let armed = unarmed().weapon((20, 20), DamageKind::Physical, ms(1_750));
        let foe = Foe::at(FAR, 0.0)
            .health(1_000)
            .reach(1_000.0)
            .fighter(armed);
        let sim = start([foe], [hex(1, eye)]);
        use_on(&sim, 1, 0);
        wait(&sim, 2_500);
        let before = hurt(&sim, Who::Party).len();
        wait(&sim, 10_000);
        hurt(&sim, Who::Party).len() > before
    };
    assert!(!lands(Does::InterruptSurely));
    assert!(lands(Does::Interrupt { only_spells: false }));
}

/// https://wiki.guildwars.com/wiki/Waste_Not,_Want_Not: "If target foe is not casting a spell or attacking"
#[test]
fn whoever_uses_a_signet_neither_attacks_nor_casts() {
    let is_idle = |kind| {
        let hurts = Deed::new(damage(12), To::Target).against([Against::Idle]);
        !against_user(kind, vec![], vec![hurts]).is_empty()
    };
    assert!(is_idle(SkillKind::Signet));
    assert!(!is_idle(SkillKind::Spell));
    assert!(!is_idle(SkillKind::Attack));
}

/// https://wiki.guildwars.com/wiki/Stolen_Speed: "Spells targeting these foes that are cast by you or your allies take 50% less time"
#[test]
fn spells_on_somebody_can_be_faster() {
    let hits_after = |kind, foe| {
        let gives = Stay::new(LONG).gives(Gives::FasterSpellsOnIt(50));
        let hurts = Deed::new(damage(30), To::Target);
        let hurts = skill(2, kind, Aim::Foe, [hurts]).activation(ms(2_000));
        let sim = start([idle(FAR), idle(800.0)], [hex(1, gives), hurts]);
        use_on(&sim, 1, 0);
        wait(&sim, 1_500);
        use_on(&sim, 2, foe);
        wait(&sim, 1_500);
        !hurt(&sim, Who::Foe).is_empty()
    };
    assert!(hits_after(SkillKind::Spell, 0));
    assert!(!hits_after(SkillKind::Spell, 1));
    assert!(!hits_after(SkillKind::Signet, 0));
}

/// https://wiki.guildwars.com/wiki/Mind_Burn: "This skill checks the energy condition independently for each target hit"
#[test]
fn energy_is_compared_with_each_foe_that_is_hit() {
    let burns = Deed::new(damage(51), around(166.0, true)).against([Against::LessEnergy]);
    let foe = |x, energy| idle(x).fighter(unarmed().energy(energy));
    let foes = [foe(FAR, 200), foe(950.0, 20), foe(850.0, 30)];
    let sim = start(foes, [skill(1, SkillKind::Spell, Aim::Foe, [burns])]);
    use_on(&sim, 1, 0);
    wait(&sim, 1_000);
    assert_eq!(hurt(&sim, Who::Foe), [51.0, 51.0]);
}

/// https://wiki.guildwars.com/wiki/Air_Attunement: 1 and "30% of the base Energy cost", and "a 5 energy spell returns 3 energy instead
/// of 2.5 energy, and a 15 energy spell returns 6 energy instead of 5.5 energy"
#[test]
fn an_attunement_goes_by_the_usual_cost_and_is_rounded() {
    let costs = |points, cheaper| {
        let gain = Deed::new(Does::GainEnergy(0), To::Own);
        let part = gain.for_each(Each::Rounded(30), Per::BaseCost, None);
        let when = When::Uses(Which::Spells);
        let stay = Stay::new(LONG)
            .gives(Gives::Cheaper(Which::Spells, cheaper))
            .on(when, Deed::new(Does::GainEnergy(1), To::Own))
            .on(when, part);
        let skills = [
            for_self(1, Does::Leaves(stay)),
            at_foe(2, damage(1)).energy(points),
            at_foe(3, damage(1)).energy(20),
        ];
        let sim = start([idle(FAR)], skills);
        // With all its energy it could gain none
        use_on(&sim, 3, 0);
        wait(&sim, 1_500);
        use_on(&sim, 1, 0);
        wait(&sim, 1_500);
        let before = energy(&sim);
        use_on(&sim, 2, 0);
        wait(&sim, 1_500);
        (before - energy(&sim)).round()
    };
    assert_eq!(costs(5, 0), 5.0 - 3.0);
    assert_eq!(costs(15, 0), 15.0 - 6.0);
    assert_eq!(costs(15, 5), 10.0 - 6.0);
}

/// https://wiki.guildwars.com/wiki/Blood_of_the_Master: "heals all allied minions", and "You sacrifice an additional 2% maximum Health
/// per minion healed in this way"
#[test]
fn minions_of_allies_are_healed_too_and_each_costs_health() {
    let servant = || {
        let fighter = Fighter::new(20).weapon((0, 0), DamageKind::Physical, ms(1_000));
        Does::Spawn(Minion::new(fighter, 400, 144.0))
    };
    let price = Deed::new(Does::Sacrifice(0), To::Own);
    let deeds = [
        Deed::new(Does::HealUndead(100), To::Own),
        price.for_each(Each::Points(2), Per::AlliedMinion, None),
    ];
    let blood = skill(2, SkillKind::Spell, Aim::Own, deeds);
    let wound = for_self(4, Does::LoseHealth(100));
    let raises = |id| for_self(id, servant()).recharge(LONG);
    let sim = scenario([idle(FAR)], player([raises(1), blood, wound]))
        .hero(HeroId(1), player([raises(3)]))
        .start();
    use_on(&sim, 1, 0);
    let slot = SkillSlot::new(1).unwrap();
    let target = Some(sim.world(|world| world.foes()[0].id));
    send(
        &sim,
        Command::UseHeroSkill {
            hero: HeroIndex::new(1).unwrap(),
            slot,
            target,
        },
    );
    wait(&sim, 20_000);
    // Nobody recovers by itself so soon after a wound
    use_on(&sim, 3, 0);
    wait(&sim, 1_100);
    let of_minions = || {
        let all = sim.world(|world| world.fighting()).into_iter();
        all.filter(|(who, ..)| *who == Who::Minion)
            .map(|(_, _, agent, _)| agent.health)
            .collect::<Vec<_>>()
    };
    let (before, own) = (of_minions(), health(&sim));
    assert_eq!(before.len(), 2);
    assert!(before.iter().all(|it| *it < 0.95), "{before:?}");
    use_on(&sim, 2, 0);
    wait(&sim, 600);
    let after = of_minions();
    assert!(
        before.iter().zip(&after).all(|(old, new)| new > old),
        "{before:?} {after:?}"
    );
    // Two of them, so 4% of 500
    assert_eq!((own - health(&sim)).round(), 20.0);
}

/// https://wiki.guildwars.com/wiki/Blood_Bond: "spirits will gain health when attacking foes hexed with this spell"
#[test]
fn a_spirit_gets_what_a_hex_gives_those_who_hit_the_foe() {
    let spirit = Spirit::new(10, LONG).attacks(damage(5));
    let hurts = Deed::new(damage(17), To::Target);
    let bond = Stay::new(LONG).on(When::HitBySpirit, hurts);
    let foe = Foe::at(FAR, 0.0).health(1_000).reach(1_000.0);
    let summons = Deed::new(Does::Summon(spirit), To::Own);
    let summons = skill(2, SkillKind::Ritual, Aim::Own, [summons]);
    let sim = start([foe.fighter(unarmed())], [hex(1, bond), summons]);
    use_on(&sim, 1, 0);
    wait(&sim, 1_500);
    use_on(&sim, 2, 0);
    wait(&sim, 15_000);
    let of_spirit = hurt(&sim, Who::Spirit);
    assert!(of_spirit.contains(&17.0), "{of_spirit:?}");
}

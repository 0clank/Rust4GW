//! Fights by rules. The rules are those of the wiki, the skills those of the game.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use common::*;
use gw_core::*;
use gw_engine::tactics::{BuildRules, RuleBook, SkillRule};
use gw_engine::*;
use gw_sim::fight;
use gw_sim::*;
use serde_json::{Value, json};

const JAGGED_STRIKE: u32 = 782;
const FOX_FANGS: u32 = 780;
const DEATH_BLOSSOM: u32 = 775;
const MOEBIUS_STRIKE: u32 = 781;
const FALLING_SPIDER: u32 = 778;
const BLACK_SPIDER_STRIKE: u32 = 1636;
const GOLDEN_LOTUS_STRIKE: u32 = 1026;
const CRITICAL_EYE: u32 = 1018;
const DISRUPTING_DAGGER: u32 = 571;
const SIGNET_OF_MALICE: u32 = 1036;
const RESURRECTION_SIGNET: u32 = 2;
const HEALING_SIGNET: u32 = 1;
const URSAN_STRIKE: u32 = 2375;
const TOTEM_OF_MAN: u32 = 2389;
const STONE_DAGGERS: u32 = 172;
const BLIND: SkillId = SkillId(479);
// GWA2_ID.au3: region Attributes
const ENERGY_STORAGE: u32 = 12;
const EXPERTISE: u32 = 23;
const MYSTICISM: u32 = 44;

fn rule(rule: Value) -> SkillRule {
    let rule: SkillRule = serde_json::from_value(rule).unwrap();
    rule.check().unwrap();
    rule
}

fn rules(rules: Value) -> HashMap<SkillId, SkillRule> {
    let rules = rules.as_object().unwrap().clone().into_iter();
    let ids = rules.map(|(name, text)| {
        let id = gw_data::skills::by_name(&name).next().unwrap();
        (id, rule(text))
    });
    ids.collect()
}

/// Leads, off-hands and duals with the priorities of `common.json`.
fn daggers() -> Value {
    let blind = json!({"self": "blind"});
    json!({
        "Jagged Strike": {"type": "lead", "priority": 50, "waits_for_combo": 3, "forbids": blind},
        "Fox Fangs": {
            "type": "off_hand", "priority": 60, "requires": {"combo": "lead"}, "forbids": blind, "unblockable": true
        },
        "Death Blossom": {"type": "dual", "priority": 70, "requires": {"combo": "off_hand"}, "forbids": blind},
        "Moebius Strike": {"type": "off_hand", "priority": 60, "requires": {"combo": "dual"}, "forbids": blind},
    })
}

fn with(mut all: Value, name: &str, rule: Value) -> Value {
    all[name] = rule;
    all
}

fn by(rules_of_class: Value) -> FightOptions {
    let book = RuleBook::new(HashMap::new(), rules(rules_of_class), Vec::new());
    FightOptions {
        rules: Some(Arc::new(book)),
        ..FightOptions::default()
    }
}

fn lead(id: u32, seconds: u64) -> SimSkill {
    SimSkill::damage(id, 10)
        .strike(Strike::Lead, None)
        .recharge(ms(seconds * 1_000))
}

fn off_hand(id: u32, needs: Option<Strike>, seconds: u64) -> SimSkill {
    SimSkill::damage(id, 20)
        .strike(Strike::OffHand, needs)
        .recharge(ms(seconds * 1_000))
}

fn dual(id: u32, seconds: u64) -> SimSkill {
    SimSkill::damage(id, 30)
        .strike(Strike::Dual, Some(Strike::OffHand))
        .recharge(ms(seconds * 1_000))
}

/// Dual first, so that using them from 1 to 8 would be wrong.
fn assassin() -> Character {
    Character::new()
        .energy(1_000)
        .skill(dual(DEATH_BLOSSOM, 2))
        .skill(off_hand(FOX_FANGS, Some(Strike::Lead), 3))
        .skill(lead(JAGGED_STRIKE, 1))
}

/// Lives long enough to see what the player does.
fn dummy(x: f32) -> Foe {
    Foe::at(x, 0.0).health(100_000).damage(0)
}

fn fight_for(sim: &Sim, options: &FightOptions, seconds: u64) -> Play {
    let options = FightOptions {
        timeout: ms(seconds * 1_000),
        ..options.clone()
    };
    let play = Play::new();
    let ended = kill_foes(&play.session(sim), &options, None);
    assert_eq!(ended, Ok(Ended::TimeLimit));
    play
}

/// The skills that the player has used, in order.
fn used(sim: &Sim) -> Vec<u32> {
    let me = player(sim).id;
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::SkillUsed { by, skill, .. } if by == me => Some(skill.0),
        _ => None,
    })
    .collect()
}

fn times(sim: &Sim, id: u32) -> usize {
    used(sim).iter().filter(|used| **used == id).count()
}

#[test]
fn each_attack_follows_the_combo_point_on_the_foe() {
    let sim = scenario(field().foe(dummy(300.0)))
        .player(assassin())
        .start();
    fight_for(&sim, &by(daggers()), 15);
    let used = used(&sim);
    let chain = [JAGGED_STRIKE, FOX_FANGS, DEATH_BLOSSOM];
    assert!(used.len() >= 6, "{used:?}");
    assert_eq!(used[..6], [chain, chain].concat(), "{used:?}");
}

#[test]
fn a_foe_that_already_has_a_lead_on_it_gets_the_off_hand_first() {
    let sim = scenario(field().foe(dummy(300.0)))
        .player(assassin())
        .start();
    sim.world(|world| {
        let foe = world.foes()[0].id;
        world.change(foe, |foe| foe.last_strike = Some(Strike::Lead));
    });
    fight_for(&sim, &by(daggers()), 5);
    assert_eq!(used(&sim)[..2], [FOX_FANGS, DEATH_BLOSSOM]);
}

#[test]
fn moebius_strike_goes_on_after_a_dual() {
    let player = Character::new()
        .energy(1_000)
        .skill(lead(JAGGED_STRIKE, 1))
        .skill(off_hand(FOX_FANGS, Some(Strike::Lead), 60))
        .skill(dual(DEATH_BLOSSOM, 1))
        .skill(off_hand(MOEBIUS_STRIKE, Some(Strike::Dual), 1));
    let sim = scenario(field().foe(dummy(300.0))).player(player).start();
    fight_for(&sim, &by(daggers()), 14);
    let expected = [
        JAGGED_STRIKE,
        FOX_FANGS,
        DEATH_BLOSSOM,
        MOEBIUS_STRIKE,
        DEATH_BLOSSOM,
        MOEBIUS_STRIKE,
    ];
    assert_eq!(used(&sim)[..6], expected);
}

#[test]
fn a_blind_player_attacks_with_no_skill_but_uses_others_and_goes_on_afterwards() {
    let player = assassin().skill(
        SimSkill::new(SIGNET_OF_MALICE, Effect::Nothing)
            .energy(0)
            .recharge(ms(60_000)),
    );
    let sim = scenario(field().foe(dummy(300.0))).player(player).start();
    sim.world(|world| world.give_effect(BLIND, ms(8_000)));
    let signet = json!({"type": "signet", "requires": {"self": "blind"}});
    let options = by(with(daggers(), "Signet of Malice", signet));
    fight_for(&sim, &options, 14);
    assert_eq!(used(&sim)[..2], [SIGNET_OF_MALICE, JAGGED_STRIKE]);
    let first_attack = when(
        &sim,
        |what| matches!(what, Happened::SkillUsed { skill, .. } if skill.0 == JAGGED_STRIKE),
    );
    assert!(first_attack.unwrap() >= ms(8_000));
}

#[test]
fn a_blocked_lead_gives_no_combo_point_and_the_off_hand_waits() {
    let sim = scenario(field().foe(dummy(300.0).blocks()))
        .player(assassin())
        .start();
    let play = fight_for(&sim, &by(daggers()), 10);
    assert!(times(&sim, JAGGED_STRIKE) >= 2);
    assert_eq!(times(&sim, FOX_FANGS) + times(&sim, DEATH_BLOSSOM), 0);
    assert!(play.has_message("Jagged Strike did not land"));
}

#[test]
fn what_cannot_be_blocked_is_preferred_on_a_foe_that_blocks() {
    let player = Character::new()
        .energy(1_000)
        .skill(lead(JAGGED_STRIKE, 1))
        .skill(lead(GOLDEN_LOTUS_STRIKE, 1));
    let sim = scenario(field().foe(dummy(300.0).blocks()))
        .player(player)
        .start();
    let sure = json!({"type": "lead", "priority": 40, "unblockable": true});
    let options = by(with(daggers(), "Golden Lotus Strike", sure));
    fight_for(&sim, &options, 6);
    assert_eq!(used(&sim)[..2], [JAGGED_STRIKE, GOLDEN_LOTUS_STRIKE]);
}

#[test]
fn a_lead_does_not_replace_the_combo_point_that_a_dual_needs_soon() {
    // After the off-hand the dual needs 2 more seconds, and the lead is ready at once
    let player = |seconds| {
        Character::new()
            .energy(1_000)
            .skill(dual(DEATH_BLOSSOM, seconds))
            .skill(off_hand(BLACK_SPIDER_STRIKE, None, 1))
            .skill(lead(JAGGED_STRIKE, 0))
    };
    let spider = json!({"type": "off_hand", "priority": 60});
    let options = by(with(daggers(), "Black Spider Strike", spider));
    let leads_after = |seconds| {
        let sim = scenario(field().foe(dummy(300.0)))
            .player(player(seconds))
            .start();
        fight_for(&sim, &options, 12);
        times(&sim, JAGGED_STRIKE)
    };
    assert_eq!(leads_after(4), 0);
    // With such a long wait nothing is held back
    assert!(leads_after(60) > 0);
}

#[test]
fn skills_wait_for_what_they_need_on_the_foe() {
    let player = || {
        Character::new()
            .energy(1_000)
            .skill(off_hand(FALLING_SPIDER, None, 1))
            .skill(off_hand(BLACK_SPIDER_STRIKE, None, 1))
    };
    let options = by(json!({
        "Falling Spider": {"type": "off_hand", "requires": {"target": "knocked_down"}},
        "Black Spider Strike": {"type": "off_hand", "requires": {"target": "hexed"}},
    }));
    let fight = |state: u32, effects: u32| {
        let sim = scenario(field().foe(dummy(300.0))).player(player()).start();
        sim.world(|world| {
            let foe = world.foes()[0].id;
            world.change(foe, |foe| {
                foe.model_state = state;
                foe.effects = effects;
            });
        });
        fight_for(&sim, &options, 4);
        (
            times(&sim, FALLING_SPIDER) > 0,
            times(&sim, BLACK_SPIDER_STRIKE) > 0,
        )
    };
    // Utils-Agents.au3: GetIsKnocked and GetHasHex
    assert_eq!(fight(0, 0), (false, false));
    assert_eq!(fight(0x450, 0), (true, false));
    assert_eq!(fight(0, 0x800), (false, true));
}

#[test]
fn an_effect_on_the_player_is_only_renewed_when_it_ends() {
    let eye = SimSkill::new(CRITICAL_EYE, Effect::Nothing)
        .activation(ms(0))
        .aftercast(ms(0))
        .recharge(ms(1_000))
        .lasts(ms(10_000));
    let sim = scenario(field().foe(dummy(300.0)))
        .player(Character::new().energy(1_000).skill(eye))
        .start();
    let eye = json!({"type": "skill", "target": "self", "keep_up": true});
    fight_for(&sim, &by(json!({"Critical Eye": eye})), 15);
    assert_eq!(times(&sim, CRITICAL_EYE), 2);
}

#[test]
fn the_next_spell_begins_when_the_aftercast_is_over() {
    // The game shows the movement of casting until the end of the aftercast, which is 0.75 s
    let spell = |id| {
        SimSkill::damage(id, 10)
            .activation(ms(1_000))
            .recharge(ms(60_000))
            .poses(ms(2_000))
    };
    let sim = scenario(field().foe(dummy(300.0)))
        .player(
            Character::new()
                .energy(1_000)
                .skill(spell(FLARE))
                .skill(spell(STONE_DAGGERS)),
        )
        .start();
    let options = by(json!({
        "Flare": {"type": "spell", "priority": 60},
        "Stone Daggers": {"type": "spell"},
    }));
    fight_for(&sim, &options, 6);
    let first = when(
        &sim,
        |what| matches!(what, Happened::SkillUsed { skill, .. } if skill.0 == FLARE),
    );
    let second = when(
        &sim,
        |what| matches!(what, Happened::SkillBegun { skill, .. } if skill.0 == STONE_DAGGERS),
    );
    let pause = second.unwrap() - first.unwrap();
    assert!(ms(750) <= pause && pause <= ms(800), "{pause:?}");
}

#[test]
fn an_interrupt_goes_to_the_foe_that_uses_a_skill() {
    let dagger = SimSkill::damage(DISRUPTING_DAGGER, 5).activation(ms(250));
    let caster = dummy(500.0).uses(SkillId(HEALING_SIGNET));
    let sim = scenario(field().foe(dummy(100.0)).foe(caster))
        .player(Character::new().energy(1_000).skill(dagger))
        .start();
    let caster = sim.world(|world| world.foes()[1].id);
    let rule = json!({"type": "spell", "target": "any_foe", "requires": {"target": "casting"}});
    fight_for(&sim, &by(json!({"Disrupting Dagger": rule})), 5);
    let targets = |command: &Command| match command {
        Command::UseSkill { target, .. } => *target,
        _ => None,
    };
    let commands = sim.commands();
    let targets: Vec<_> = commands
        .iter()
        .filter_map(|(_, one)| targets(one))
        .collect();
    assert!(!targets.is_empty() && targets.iter().all(|target| *target == caster));
}

#[test]
fn a_dead_hero_is_revived_in_the_fight() {
    let signet = SimSkill::revive(RESURRECTION_SIGNET).energy(0);
    let sim = scenario(field().foe(dummy(300.0)))
        .player(assassin().skill(signet))
        .hero(HeroId(1), Character::new())
        .start();
    let hero = sim.party().unwrap().heroes[0].agent.unwrap();
    sim.world(|world| world.kill(hero));
    let signet = json!({"type": "signet", "target": "dead_ally", "priority": 90});
    fight_for(
        &sim,
        &by(with(daggers(), "Resurrection Signet", signet)),
        12,
    );
    assert_eq!(times(&sim, RESURRECTION_SIGNET), 1);
    assert!(!sim.agent(hero).unwrap().unwrap().is_dead());
}

#[test]
fn a_skill_without_energy_is_left_out_until_there_is_enough() {
    let player = Character::new()
        .energy(20)
        .skill(lead(JAGGED_STRIKE, 0).energy(15));
    let sim = scenario(field().foe(dummy(300.0))).player(player).start();
    fight_for(&sim, &by(daggers()), 15);
    assert!(times(&sim, JAGGED_STRIKE) >= 1);
    assert_eq!(refusals(&sim, "there is not enough energy"), 0);
}

#[test]
fn a_skill_without_a_rule_is_used_when_nothing_else_is_ready() {
    let other = SimSkill::damage(100, 5).recharge(ms(1_000));
    let sim = scenario(field().foe(dummy(300.0)))
        .player(
            Character::new()
                .energy(1_000)
                .skill(other)
                .skill(lead(JAGGED_STRIKE, 5)),
        )
        .start();
    fight_for(&sim, &by(daggers()), 10);
    assert_eq!(used(&sim)[..2], [JAGGED_STRIKE, 100]);
}

#[test]
fn a_bar_without_rules_is_used_from_1_to_8_as_before() {
    let skill = |id| SimSkill::damage(id, 10).recharge(ms(500));
    let player = Character::new()
        .energy(1_000)
        .skill(skill(101))
        .skill(skill(102));
    let sim = scenario(field().foe(Foe::at(300.0, 0.0)))
        .player(player)
        .start();
    let ended = kill_foes(&session(&sim), &by(daggers()), None);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(used_slots(&sim)[..3], [1, 2, 1]);
}

/// Ursan Blessing puts skills on the bar that belong to no profession. The last one ends the form.
#[test]
fn the_bar_of_a_form_is_used_by_its_rules() {
    let of_form = json!({
        "Ursan Strike": {"type": "skill", "priority": 60},
        "Totem of Man": {"type": "skill", "use": false},
    });
    let player = Character::new()
        .energy(1_000)
        .skill(SimSkill::damage(URSAN_STRIKE, 10).recharge(ms(3_000)))
        .skill(SimSkill::damage(TOTEM_OF_MAN, 0).recharge(ms(3_000)));
    let sim = scenario(field().foe(dummy(100.0))).player(player).start();
    let options = FightOptions {
        rules: Some(Arc::new(RuleBook::new(
            rules(of_form),
            rules(daggers()),
            Vec::new(),
        ))),
        ..FightOptions::default()
    };
    fight_for(&sim, &options, 15);
    assert!(times(&sim, URSAN_STRIKE) >= 3, "{:?}", used(&sim));
    assert_eq!(times(&sim, TOTEM_OF_MAN), 0);
}

#[test]
fn a_build_changes_rules_only_for_its_own_bar() {
    let build = BuildRules {
        name: "Two leads".into(),
        needs: vec![vec![SkillId(GOLDEN_LOTUS_STRIKE)]],
        rules: rules(json!({"Jagged Strike": {"type": "lead", "priority": 10}})),
    };
    let all = with(
        daggers(),
        "Golden Lotus Strike",
        json!({"type": "lead", "priority": 40}),
    );
    let options = |builds| FightOptions {
        rules: Some(Arc::new(RuleBook::new(
            HashMap::new(),
            rules(all.clone()),
            builds,
        ))),
        ..FightOptions::default()
    };
    let first = |builds| {
        let player = Character::new()
            .energy(1_000)
            .skill(lead(JAGGED_STRIKE, 1))
            .skill(lead(GOLDEN_LOTUS_STRIKE, 1));
        let sim = scenario(field().foe(dummy(300.0))).player(player).start();
        fight_for(&sim, &options(builds), 3);
        used(&sim)[0]
    };
    assert_eq!(first(Vec::new()), JAGGED_STRIKE);
    assert_eq!(first(vec![build]), GOLDEN_LOTUS_STRIKE);
}

#[test]
fn a_lost_command_is_noticed_and_the_skill_used_later() {
    let sim = scenario(field().foe(dummy(300.0)))
        .player(assassin())
        .start();
    sim.world(|world| {
        world.lose_next_of(1, |command| matches!(command, Command::UseSkill { .. }));
    });
    let play = fight_for(&sim, &by(daggers()), 15);
    assert!(play.has_message("Jagged Strike did not work"));
    assert_eq!(used(&sim)[..2], [JAGGED_STRIKE, FOX_FANGS]);
}

#[test]
fn stop_ends_a_fight_by_rules_soon() {
    let play = Play::new();
    let control = play.control.clone();
    let sim = scenario(field().foe(dummy(300.0)))
        .player(assassin())
        .at(ms(5_000), move |_| control.stop())
        .start();
    let ended = kill_foes(&play.session(&sim), &by(daggers()), None);
    assert_eq!(ended, Err(Error::Stopped));
    assert!(sim.now() < ms(5_200));
}

#[test]
fn rules_that_make_no_sense_are_found() {
    let wrong = |text: Value| {
        serde_json::from_value::<SkillRule>(text)
            .map_err(|error| error.to_string())
            .and_then(|rule| rule.check())
            .unwrap_err()
    };
    let crippled = wrong(json!({"type": "dual", "requires": {"target": "crippled"}}));
    assert!(crippled.contains("cannot be seen on others"), "{crippled}");
    let name = wrong(json!({"type": "dual", "free_with": "Way of the Emtpy Palm"}));
    assert!(name.contains("Emtpy"), "{name}");
    let field = wrong(json!({"type": "dual", "require": {}}));
    assert!(field.contains("require"), "{field}");
    let state = wrong(json!({"type": "dual", "requires": {"target": ["hexed", "tired"]}}));
    assert!(state.contains("tired"), "{state}");
    wrong(json!({"type": "lead", "target": "ally"}));
    wrong(json!({"type": "lead", "target": "any_foe"}));
    wrong(json!({"type": "weapon_spell", "drop_when": {"foes_near_self": 1}}));
}

const ORISON: u32 = 281;
const HEAL_PARTY: u32 = 287;
const SMITE: u32 = 240;
const PROTECTIVE_SPIRIT: u32 = 245;
const SPLINTER_WEAPON: u32 = 792;
const BONE_FIEND: u32 = 84;
const PAINFUL_BOND: u32 = 1237;
const BLOODSONG: u32 = 1253;
const SPIRIT_LIGHT: u32 = 915;
const KAOLAI: u32 = 1219;
const GLAIVE: u32 = 1732;
const LINGWAH: u32 = 1223;

fn monk() -> Value {
    json!({
        "Orison of Healing": {
            "type": "spell", "target": "ally", "priority": 84, "requires": {"target_health_below": 0.8}
        },
        "Heal Party": {
            "type": "spell", "target": "self", "priority": 86, "requires": {"allies": {"count": 3, "health_below": 0.7}}
        },
        "Smite": {"type": "spell", "priority": 48},
        "Protective Spirit": {
            "type": "enchantment", "target": "ally", "priority": 88,
            "requires": {"target_health_below": 0.7}, "again_after": 18
        },
    })
}

fn heal(id: u32, points: u32) -> SimSkill {
    SimSkill::heal(id, points)
        .activation(ms(250))
        .aftercast(ms(0))
        .recharge(ms(1_000))
}

fn smite() -> SimSkill {
    SimSkill::damage(SMITE, 5).recharge(ms(1_000))
}

fn hero(place: usize, sim: &Sim) -> AgentId {
    sim.party().unwrap().heroes[place].agent.unwrap()
}

fn set_health(sim: &Sim, id: AgentId, health: f32) {
    sim.world(|world| world.set_health(id, health));
}

/// The skills of the player, and on whom.
fn used_on(sim: &Sim) -> Vec<(u32, AgentId)> {
    let me = player(sim).id;
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::SkillUsed { by, skill, target } if by == me => Some((skill.0, target)),
        _ => None,
    })
    .collect()
}

fn party_of(healer: Character, foe: Foe) -> Sim {
    let idle = || Character::new().damage(0).health(1_000);
    scenario(field().foe(foe))
        .player(healer.energy(1_000).health(1_000))
        .hero(HeroId(1), idle())
        .hero(HeroId(2), idle())
        .start()
}

#[test]
fn the_one_with_the_lowest_health_is_healed_and_nobody_who_needs_none() {
    let healer = Character::new().skill(smite()).skill(heal(ORISON, 600));
    let sim = party_of(healer, dummy(500.0));
    let (first, second) = (hero(0, &sim), hero(1, &sim));
    set_health(&sim, first, 0.6);
    set_health(&sim, second, 0.3);
    fight_for(&sim, &by(monk()), 10);
    let healed: Vec<_> = used_on(&sim)
        .into_iter()
        .filter(|(skill, _)| *skill == ORISON)
        .map(|(_, target)| target)
        .collect();
    // Each one once: they are above 80 % then
    assert_eq!(healed, [second, first]);
    assert_eq!(used(&sim)[0], ORISON);
    assert!(times(&sim, SMITE) > 0);
}

#[test]
fn a_heal_for_the_party_waits_until_enough_are_hurt() {
    let party_heals = |hurt: usize| {
        let healer = Character::new().skill(heal(HEAL_PARTY, 0));
        let sim = party_of(healer, dummy(500.0));
        let everybody = [player(&sim).id, hero(0, &sim), hero(1, &sim)];
        for id in &everybody[..hurt] {
            set_health(&sim, *id, 0.5);
        }
        fight_for(&sim, &by(monk()), 2);
        times(&sim, HEAL_PARTY)
    };
    assert_eq!(party_heals(2), 0);
    assert!(party_heals(3) > 0);
}

#[test]
fn protection_that_cannot_be_seen_is_not_given_twice() {
    let healer = Character::new().skill(heal(PROTECTIVE_SPIRIT, 0));
    let sim = party_of(healer, dummy(500.0));
    let (first, second) = (hero(0, &sim), hero(1, &sim));
    set_health(&sim, first, 0.4);
    set_health(&sim, second, 0.5);
    fight_for(&sim, &by(monk()), 12);
    let expected = [(PROTECTIVE_SPIRIT, first), (PROTECTIVE_SPIRIT, second)];
    assert_eq!(used_on(&sim), expected);
}

#[test]
fn the_party_is_healed_after_the_fight_without_waiting_for_more() {
    // The foe dies first
    let smite = json!({"type": "spell", "priority": 99});
    let options = by(with(monk(), "Smite", smite));
    let end = |health: f32| {
        let healer = Character::new()
            .skill(SimSkill::damage(SMITE, 500))
            .skill(heal(ORISON, 300));
        let sim = party_of(healer, Foe::at(500.0, 0.0).damage(0).health(100));
        set_health(&sim, hero(0, &sim), health);
        let ended = kill_foes(&session(&sim), &options, None);
        assert_eq!(ended, Ok(Ended::Done));
        assert_eq!(used(&sim)[0], SMITE);
        (times(&sim, ORISON), sim.now())
    };
    let (heals, _) = end(0.3);
    assert_eq!(heals, 2);
    let (heals, took) = end(1.0);
    assert_eq!(heals, 0);
    assert!(took < ms(10_000), "{took:?}");
}

#[test]
fn helping_after_a_fight_ends_even_if_it_does_not_help() {
    let healer = Character::new()
        .skill(SimSkill::damage(SMITE, 500))
        .skill(heal(ORISON, 0));
    let sim = party_of(healer, Foe::at(500.0, 0.0).damage(0).health(100));
    set_health(&sim, hero(0, &sim), 0.3);
    let ended = kill_foes(&session(&sim), &by(monk()), None);
    assert_eq!(ended, Ok(Ended::Done));
    assert!(sim.now() < ms(60_000));
}

#[test]
fn weapon_spells_go_to_the_ally_next_to_the_foe() {
    let healer = Character::new().skill(heal(SPLINTER_WEAPON, 0));
    let sim = party_of(healer, dummy(900.0));
    let front = hero(1, &sim);
    sim.world(|world| world.put(front, at(850.0, 0.0)));
    let splinter = json!({"Splinter Weapon": {"type": "weapon_spell", "again_after": 20}});
    fight_for(&sim, &by(splinter), 3);
    assert_eq!(used_on(&sim)[0], (SPLINTER_WEAPON, front));
}

#[test]
fn minions_need_a_corpse() {
    let animate = json!({"Animate Bone Fiend": {"type": "spell", "target": "self", "requires": {"corpses_near": 1}}});
    let animated = |has_corpse: bool| {
        let skill = heal(BONE_FIEND, 0);
        let map = field().foe(dummy(300.0)).foe(dummy(400.0));
        let sim = scenario(map)
            .player(Character::new().energy(1_000).skill(skill))
            .start();
        if has_corpse {
            sim.world(|world| world.kill(world.foes()[1].id));
        }
        fight_for(&sim, &by(animate.clone()), 3);
        times(&sim, BONE_FIEND) > 0
    };
    assert_eq!((animated(false), animated(true)), (false, true));
}

const PUTRID_EXPLOSION: u32 = 95;
const BARRAGE: u32 = 395;
const INSPIRATIONAL_SPEECH: u32 = 2207;

#[test]
fn a_corpse_explodes_only_where_foes_stand() {
    let explode =
        json!({"Putrid Explosion": {"type": "spell", "requires": {"foes_near_corpse": 2}}});
    // The living foes run to the player
    let explodes = |corpse: f32| {
        let map = field()
            .foe(dummy(150.0))
            .foe(dummy(corpse))
            .foe(dummy(180.0));
        let player = Character::new()
            .energy(1_000)
            .skill(SimSkill::damage(PUTRID_EXPLOSION, 1));
        let sim = scenario(map).player(player).start();
        sim.world(|world| world.kill(world.foes()[1].id));
        fight_for(&sim, &by(explode.clone()), 3);
        times(&sim, PUTRID_EXPLOSION) > 0
    };
    assert_eq!((explodes(100.0), explodes(900.0)), (true, false));
}

#[test]
fn an_attack_on_several_goes_to_where_most_foes_stand() {
    let map = field()
        .foe(dummy(300.0))
        .foe(dummy(900.0))
        .foe(dummy(950.0));
    let sim = scenario(map)
        .player(
            Character::new()
                .energy(1_000)
                .skill(SimSkill::damage(BARRAGE, 10)),
        )
        .start();
    let group: Vec<_> = sim.world(|world| world.foes()[1..].iter().map(|foe| foe.id).collect());
    let barrage = json!({"Barrage": {"type": "attack", "target": "most_grouped_foe"}});
    fight_for(&sim, &by(barrage), 4);
    assert!(group.contains(&used_on(&sim)[0].1));
}

#[test]
fn of_several_foes_the_preferred_one_is_taken() {
    let map = field()
        .foe(dummy(300.0))
        .foe(dummy(800.0))
        .foe(dummy(850.0));
    let sim = scenario(map)
        .player(
            Character::new()
                .energy(1_000)
                .skill(SimSkill::damage(SMITE, 1)),
        )
        .start();
    let attacked = sim.world(|world| world.foes()[0].id);
    let smite = json!({"Smite": {
        "type": "spell", "target": "any_foe", "prefer_when": {"foes_near_target": 2}, "prefer_by": 5,
    }});
    fight_for(&sim, &by(smite), 3);
    assert_ne!(used_on(&sim)[0].1, attacked);
}

#[test]
fn a_shout_for_fighters_goes_to_one_and_is_kept_for_the_fight() {
    let shout = heal(INSPIRATIONAL_SPEECH, 0).recharge(ms(500));
    let healer = Character::new()
        .energy(1_000)
        .skill(shout)
        .skill(SimSkill::damage(SMITE, 500));
    let foe = Foe::at(500.0, 0.0).damage(0).health(100);
    let sim = scenario(field().foe(foe))
        .player(healer)
        .hero(
            HeroId(1),
            Character::new()
                .damage(0)
                .professions(Profession::Monk, None),
        )
        .hero(
            HeroId(2),
            Character::new()
                .damage(0)
                .professions(Profession::Warrior, None),
        )
        .start();
    let warrior = hero(1, &sim);
    let rules = json!({
        "Inspirational Speech": {
            "type": "skill", "target": "other_ally", "priority": 90, "requires": {"target": "martial"},
            "again_after": 2,
        },
        "Smite": {"type": "spell", "priority": 50},
    });
    let ended = kill_foes(&session(&sim), &by(rules), None);
    assert_eq!(ended, Ok(Ended::Done));
    let used_on = used_on(&sim);
    assert_eq!(used_on[0], (INSPIRATIONAL_SPEECH, warrior));
    // It helps nobody once the foe is dead
    assert_eq!(times(&sim, INSPIRATIONAL_SPEECH), 1, "{used_on:?}");
}

#[test]
fn a_skill_that_needs_spirits_is_used_once_one_stands_there_and_fights() {
    let bond = json!({
        "Painful Bond": {"type": "hex", "requires": {"spirits_near": 1}},
        "Bloodsong": {"type": "spirit", "use": false},
    });
    let bonded = |has_spirit: bool| {
        let player = Character::new()
            .energy(1_000)
            .skill(SimSkill::damage(PAINFUL_BOND, 0))
            .skill(SimSkill::new(BLOODSONG, Effect::Nothing).summons(KIND_OF_BLOODSONG));
        let sim = scenario(field().foe(dummy(300.0))).player(player).start();
        let session = Play::new().session(&sim);
        if has_spirit {
            farm::use_skill(&session, SkillSlot::new(2).unwrap(), None, Some(ms(3_000))).unwrap();
        }
        fight_for(&sim, &by(bond.clone()), 3);
        times(&sim, PAINFUL_BOND) > 0
    };
    assert_eq!((bonded(false), bonded(true)), (false, true));
}

const SUMMON_SPIRITS: u32 = 2051;
// Counted in recordings, see gw-data: spirits.rs
const KIND_OF_BLOODSONG: u32 = 4278;
const KIND_OF_UNION: ModelId = ModelId(4275);
const CHANNELED_STRIKE: u32 = 1225;

fn caller() -> Character {
    let ready_soon = |skill: SimSkill| skill.aftercast(ms(0)).recharge(ms(2_000));
    Character::new()
        .energy(1_000)
        .skill(ready_soon(
            SimSkill::new(BLOODSONG, Effect::Nothing).summons(KIND_OF_BLOODSONG),
        ))
        .skill(ready_soon(SimSkill::new(SUMMON_SPIRITS, Effect::Nothing)))
}

fn calling() -> Value {
    json!({
        "Bloodsong": {"type": "spirit", "priority": 70},
        "Summon Spirits": {
            "type": "spell", "target": "self", "priority": 80,
            "requires_any": [
                {"own_spirits": {"count": 1, "out_of_reach": true}},
                {"own_spirits": {"count": 1, "health_below": 0.5}},
            ],
        },
    })
}

/// Fights for 12 seconds. After 6, something happens to the spirit of the player.
fn fight_with_spirit(happens: fn(&mut World, AgentId)) -> Vec<u32> {
    fight_with_spirit_against(dummy(300.0), &calling(), happens)
}

fn fight_with_spirit_against(
    foe: Foe,
    rules: &Value,
    happens: fn(&mut World, AgentId),
) -> Vec<u32> {
    let start = |spirit: Option<AgentId>| {
        let scenario = scenario(field().foe(foe.clone())).player(caller());
        let scenario = scenario.at(ms(6_000), move |world| {
            if let Some(spirit) = spirit {
                happens(world, spirit);
            }
        });
        let sim = scenario.start();
        fight_for(&sim, &by(rules.clone()), 12);
        sim
    };
    // The same fight without it shows which number the spirit gets
    let agents = start(None).agents().unwrap();
    let is_spirit = |agent: &&Agent| agent.allegiance == Allegiance::Spirit;
    let spirit = agents.iter().find(is_spirit).unwrap().id;
    used(&start(Some(spirit)))
}

#[test]
fn a_spirit_is_only_made_again_when_it_is_dead_or_nearly() {
    assert_eq!(fight_with_spirit(|_, _| {}), [BLOODSONG]);
    let after_death = fight_with_spirit(|world, spirit| world.kill(spirit));
    assert_eq!(after_death, [BLOODSONG, BLOODSONG]);
}

/// In 15 recordings it was taken for one of the player, who then made its own ones again and called them, as soon as the other one had
/// died or stood too far away.
#[test]
fn a_spirit_of_a_hero_that_appears_at_the_same_time_is_not_one_of_the_player() {
    let fights = |happens: fn(&mut World, AgentId)| {
        let ritual = SimSkill::new(BLOODSONG, Effect::Nothing).summons(KIND_OF_BLOODSONG);
        let player = Character::new()
            .energy(1_000)
            .skill(ritual.activation(ms(1_000)).recharge(ms(2_000)))
            .skill(SimSkill::new(SUMMON_SPIRITS, Effect::Nothing).recharge(ms(2_000)));
        let sim = scenario(field().foe(dummy(300.0)))
            .player(player)
            .at(ms(600), move |world| {
                let at = world.player().unwrap().position;
                let spirit = world.add_spirit(at, KIND_OF_UNION);
                world.after(ms(3_000), move |world| happens(world, spirit));
            })
            .start();
        fight_for(&sim, &by(calling()), 12);
        used(&sim)
    };
    assert_eq!(fights(World::kill), [BLOODSONG]);
    let goes_away = |world: &mut World, spirit| world.put(spirit, at(-2_000.0, 0.0));
    assert_eq!(fights(goes_away), [BLOODSONG]);
}

/// https://wiki.guildwars.com/wiki/Soul_Twisting: a ritual is ready again at once, so that it never shows that it recharges.
#[test]
fn a_ritual_that_is_ready_again_at_once_has_worked_if_its_spirit_is_there() {
    use gw_sim::fight::{Aim, Deed, Does, Fighter, SkillKind, To, Which};
    let ready = Deed::new(Does::Recharge(Which::This, 100), To::Own);
    let ritual = SimSkill::new(BLOODSONG, Effect::Nothing)
        .does(SkillKind::Ritual, Aim::Own, [ready])
        .summons(KIND_OF_BLOODSONG)
        .recharge(ms(30_000));
    let player = Character::new().energy(1_000).fighter(Fighter::new(20));
    let sim = scenario(field().foe(dummy(300.0)))
        .player(player.skill(ritual))
        .start();
    let rules = json!({"Bloodsong": {"type": "spirit", "priority": 70}});
    let play = fight_for(&sim, &by(rules), 12);
    assert!(!play.has_message("did not work"));
    assert_eq!(used(&sim), [BLOODSONG]);
}

#[test]
fn spirits_left_behind_are_called_and_not_made_again() {
    let used = fight_with_spirit(|world, spirit| world.put(spirit, at(-2_000.0, 0.0)));
    assert_eq!(used[..2], [BLOODSONG, SUMMON_SPIRITS]);
    // Not even while the skill that calls them recharges
    assert!(!used[2..].contains(&BLOODSONG), "{used:?}");
}

#[test]
fn spirits_left_behind_are_made_again_if_nothing_calls_them() {
    let rules = json!({
        "Bloodsong": {"type": "spirit", "priority": 70},
        "Summon Spirits": {"type": "spell", "use": false},
    });
    let used = fight_with_spirit_against(dummy(300.0), &rules, |world, spirit| {
        world.put(spirit, at(-2_000.0, 0.0));
    });
    assert_eq!(used[..2], [BLOODSONG, BLOODSONG]);
}

#[test]
fn spirits_out_of_range_of_the_call_are_made_again() {
    let used = fight_with_spirit(|world, spirit| world.put(spirit, at(-5_200.0, 0.0)));
    assert_eq!(used, [BLOODSONG, BLOODSONG]);
}

/// Kills a foe, and then walks so far. Another foe may stand there, which does not notice the player.
fn walk_from_spirit(distance: f32, foe: Option<f32>) -> Vec<u32> {
    let ground = Ground::drawn(&["#".repeat(80).as_str(); 5]);
    let map = Map::explorable(FIELD, at(500.0, 500.0))
        .ground(ground)
        .foe(Foe::at(900.0, 500.0).damage(0).health(200));
    let sim = scenario(map).player(caller()).start();
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    walker.set_rules(by(calling()).rules);
    assert_eq!(walker.wait(&session, ms(3_000)), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    if let Some(x) = foe {
        sim.world(|world| world.add_foe(Foe::at(x, 500.0).notices(0.0)));
    }
    let to = at(500.0 + distance, 500.0);
    let went = walker.go_to(&session, to, &GoOptions::default());
    assert_eq!(went, Ok(Ended::Done));
    used(&sim)
}

#[test]
fn spirits_are_called_on_the_way_before_they_are_out_of_range() {
    assert_eq!(walk_from_spirit(3_500.0, None), [BLOODSONG]);
    let far = walk_from_spirit(6_500.0, None);
    assert_eq!(far[..2], [BLOODSONG, SUMMON_SPIRITS]);
}

/// Recorded: spirits were called 1,000 before the place of the next fight, and there again, after new ones had been put beside them.
#[test]
fn shortly_before_a_fight_spirits_are_not_called_on_the_way() {
    let called = walk_from_spirit(4_400.0, None);
    assert_eq!(called, [BLOODSONG, SUMMON_SPIRITS]);
    assert_eq!(walk_from_spirit(4_400.0, Some(6_900.0)), [BLOODSONG]);
}

#[test]
fn spirits_next_to_the_player_are_not_called() {
    // Too far away from the foe, but calling them would change nothing
    let used = fight_with_spirit_against(dummy(1_200.0), &calling(), |world, spirit| {
        world.put(spirit, at(-150.0, 0.0));
    });
    assert_eq!(used, [BLOODSONG]);
}

/// https://wiki.guildwars.com/wiki/Attack_spirit: "attacks at longbow range", which is 1,498. It was called from 1,248 on.
#[test]
fn spirits_that_still_reach_a_foe_are_not_called() {
    let used = fight_with_spirit_against(dummy(1_000.0), &calling(), |world, spirit| {
        world.put(spirit, at(-450.0, 0.0));
    });
    assert_eq!(used, [BLOODSONG]);
    // Too far away from the one that the player fights, but it has another one there
    let used = fight_with_spirit(|world, spirit| {
        world.add_foe(dummy(-2_500.0));
        world.put(spirit, at(-2_000.0, 0.0));
    });
    assert_eq!(used, [BLOODSONG]);
}

#[test]
fn hurt_spirits_are_healed() {
    let used = fight_with_spirit(|world, spirit| world.set_health(spirit, 0.45));
    assert_eq!(used[..2], [BLOODSONG, SUMMON_SPIRITS]);
}

#[test]
fn spirits_of_others_are_not_those_of_the_player() {
    let hero = Character::new()
        .energy(1_000)
        .skill(SimSkill::new(BLOODSONG, Effect::Nothing).summons(KIND_OF_BLOODSONG));
    let sim = scenario(field().foe(dummy(300.0)))
        .player(caller())
        .hero(HeroId(1), hero)
        .start();
    let slot = SkillSlot::new(1).unwrap();
    let hero = HeroIndex::new(1).unwrap();
    let session = Play::new().session(&sim);
    let target = Some(player(&sim).id);
    session
        .send(Command::UseHeroSkill { hero, slot, target })
        .unwrap();
    session.sleep(ms(3_000)).unwrap();
    let spirits = sim.agents().unwrap().into_iter();
    let spirits = spirits.filter(|agent| agent.allegiance == Allegiance::Spirit);
    assert_eq!(spirits.count(), 1);
    fight_for(&sim, &by(calling()), 5);
    assert_eq!(used(&sim), [BLOODSONG]);
}

fn strike(seconds: u64) -> Character {
    let strike = SimSkill::damage(CHANNELED_STRIKE, 1).activation(ms(seconds * 1_000));
    Character::new().energy(1_000).damage(0).skill(strike)
}

#[test]
fn a_slow_spell_goes_to_a_foe_that_lives_long_enough() {
    let targets = |rule: Value| {
        let map = field().foe(dummy(300.0)).foe(dummy(500.0));
        let sim = scenario(map).player(strike(2)).start();
        let foes = sim.world(|world| world.foes());
        set_health(&sim, foes[0].id, 0.2);
        fight_for(&sim, &by(json!({"Channeled Strike": rule})), 4);
        let is_first = |id: AgentId| id == foes[0].id;
        used_on(&sim)
            .into_iter()
            .map(|(_, id)| is_first(id))
            .collect::<Vec<_>>()
    };
    assert!(!targets(json!({"type": "spell"}))[0]);
    // Whoever writes a health into the rule has decided it
    let finisher = json!({"type": "spell", "requires": {"target_health_below": 0.5}});
    assert!(targets(finisher)[0]);
}

#[test]
fn a_spell_that_was_cast_faster_than_the_game_says_is_quick_enough_for_a_dying_foe() {
    // Such as with Fast Casting. From the third second on, the only foe is about to die
    let uses = |part: f32| {
        let strike = SimSkill::damage(CHANNELED_STRIKE, 1)
            .activation(ms(2_000))
            .recharge(ms(500));
        let me = gw_sim::fight::Fighter::new(20).casts_in(part);
        let player = Character::new().energy(1_000).fighter(me).skill(strike);
        let sim = scenario(field().foe(dummy(300.0)))
            .player(player)
            .at(ms(3_000), |world| {
                let foe = world.foes()[0].id;
                world.set_health(foe, 0.25);
            })
            .start();
        let foe = sim.world(|world| world.foes())[0].id;
        set_health(&sim, foe, 0.35);
        fight_for(
            &sim,
            &by(json!({"Channeled Strike": {"type": "spell"}})),
            12,
        );
        times(&sim, CHANNELED_STRIKE)
    };
    assert!(uses(1.0) <= 2);
    assert!(uses(0.5) >= 4);
}

#[test]
fn a_spell_that_stops_because_its_target_died_is_not_waited_for() {
    let map = field().foe(dummy(300.0)).foe(dummy(500.0));
    let sim = scenario(map).player(strike(6)).start();
    let me = player(&sim).id;
    let foes = sim.world(|world| world.foes());
    let dies = foes[0].id;
    sim.world(|world| {
        world.after(ms(2_000), move |world| {
            world.kill(dies);
            world.change(me, |me| {
                me.skill = None;
                me.model_state = 0;
            });
        });
    });
    let play = fight_for(&sim, &by(json!({"Channeled Strike": {"type": "spell"}})), 5);
    assert!(!play.has_message("did not work"));
    let next = sim.commands().into_iter().find(|(_, command)| {
        matches!(command, Command::UseSkill { target: Some(id), .. } if *id == foes[1].id)
    });
    assert!(next.unwrap().0 < ms(4_000));
}

#[test]
fn a_hex_that_spreads_is_not_given_to_those_next_to_its_target() {
    let hexed = |spreads: bool| {
        let near = |y| Foe::at(400.0, y).health(100_000).damage(0);
        let map = field().foe(near(0.0)).foe(near(100.0)).foe(near(200.0));
        let bond = SimSkill::damage(PAINFUL_BOND, 0).recharge(ms(1_000));
        let sim = scenario(map)
            .player(Character::new().energy(1_000).skill(bond))
            .start();
        let mut rule = json!({"type": "hex", "target": "most_grouped_foe", "again_after": 60});
        if spreads {
            rule["spreads"] = json!("nearby");
        }
        fight_for(&sim, &by(json!({"Painful Bond": rule})), 12);
        times(&sim, PAINFUL_BOND)
    };
    assert_eq!((hexed(true), hexed(false)), (1, 3));
}

#[test]
fn spells_reach_as_far_as_in_the_game() {
    // Further than SPELLCAST, but within the reach of the spells in recordings
    let map = field().foe(dummy(300.0)).foe(dummy(1_200.0));
    let sim = scenario(map).player(strike(1)).start();
    let far = sim.world(|world| world.foes()[1].id);
    let rule =
        json!({"type": "spell", "target": "any_foe", "requires": {"target_farther_than": 900}});
    fight_for(&sim, &by(json!({"Channeled Strike": rule})), 4);
    assert_eq!(used_on(&sim)[0], (CHANNELED_STRIKE, far));
}

#[test]
fn one_of_several_conditions_is_enough() {
    let used_on_foe = |effects: u32| {
        let sim = scenario(field().foe(dummy(300.0)))
            .player(strike(1))
            .start();
        sim.world(|world| {
            let foe = world.foes()[0].id;
            world.change(foe, |foe| foe.effects = effects);
        });
        let rule = json!({"type": "spell", "requires_any": [{"target": "hexed"}, {"target": "enchanted"}]});
        fight_for(&sim, &by(json!({"Channeled Strike": rule})), 3);
        times(&sim, CHANNELED_STRIKE) > 0
    };
    assert!(used_on_foe(Agent::EFFECT_HEX));
    assert!(used_on_foe(Agent::EFFECT_ENCHANTED));
    assert!(!used_on_foe(Agent::EFFECT_CONDITION));
}

#[test]
fn whoever_holds_ashes_heals_but_does_not_attack() {
    let healer = || {
        Character::new()
            .skill(heal(KAOLAI, 0))
            .skill(heal(SPIRIT_LIGHT, 0))
    };
    let rules = json!({
        "Protective Was Kaolai": {"type": "item_spell", "forbids": {"self": "holding"}},
        "Spirit Light": {"type": "spell", "target": "ally", "requires": {"target_health_below": 0.7}},
    });
    let attacks = |weapon: u32| {
        let sim = party_of(healer(), dummy(500.0));
        set_health(&sim, hero(0, &sim), 0.3);
        let me = player(&sim).id;
        sim.world(|world| world.change(me, |me| me.weapon_type = weapon));
        fight_for(&sim, &by(rules.clone()), 3);
        assert!(times(&sim, SPIRIT_LIGHT) > 0);
        assert_eq!(times(&sim, KAOLAI) > 0, weapon != 0);
        count(&sim, |command| matches!(command, Command::Attack(_)))
    };
    assert_eq!(attacks(0), 0);
    assert!(attacks(1) > 0);
}

/// Takes the ashes of a spirit for a minute. Dropping them does `does` to `to`.
fn ashes(id: u32, does: fight::Does, to: fight::To) -> SimSkill {
    use gw_sim::fight::{Aim, Deed, Does, SkillKind, Stay, To, When};
    let stay = Stay::new(ms(60_000)).on(When::Dropped, Deed::new(does, to));
    let takes = Deed::new(Does::Leaves(stay), To::Own);
    SimSkill::new(id, Effect::Nothing)
        .does(SkillKind::Item, Aim::Own, [takes])
        .activation(ms(500))
        .recharge(ms(5_000))
}

fn healing_ashes() -> SimSkill {
    ashes(KAOLAI, fight::Does::Heal(500), fight::To::Party(5_000.0))
}

fn drops_for_the_hurt() -> Value {
    json!({
        "Protective Was Kaolai": {
            "type": "item_spell", "forbids": {"self": "holding"}, "drop_when": {"allies": {"count": 1, "health_below": 0.7}}
        },
    })
}

fn when_dropped(sim: &Sim) -> Vec<Duration> {
    let is_drop = |what: &Happened| matches!(what, Happened::Received { command, .. } if *command == Command::DropBundle);
    let log = sim.log().into_iter().filter(|entry| is_drop(&entry.what));
    log.map(|entry| entry.at).collect()
}

/// https://wiki.guildwars.com/wiki/Protective_Was_Kaolai: "When you drop her ashes, all party members are healed"
#[test]
fn ashes_that_heal_are_dropped_once_somebody_is_hurt_and_taken_again() {
    let fight = |lost: u32| {
        let healer = Character::new().fighter(fight::Fighter::new(20));
        let sim = party_of(healer.skill(healing_ashes()), dummy(500.0));
        let hurt = hero(0, &sim);
        sim.world(|world| {
            world.lose_next_of(lost, |command| *command == Command::DropBundle);
            world.after(ms(8_000), move |world| world.set_health(hurt, 0.3));
        });
        let begin = sim.now();
        fight_for(&sim, &by(drops_for_the_hurt()), 14);
        assert!(sim.agent(hurt).unwrap().unwrap().health > 0.7);
        assert_eq!(times(&sim, KAOLAI), 2);
        let dropped = when_dropped(&sim).into_iter();
        dropped.map(|at| (at - begin).as_secs()).collect::<Vec<_>>()
    };
    assert_eq!(fight(0), [8]);
    // It is tried again, but not at once
    assert_eq!(fight(1), [8, 10]);
}

#[test]
fn ashes_that_heal_are_dropped_after_a_fight_too() {
    let healer = Character::new()
        .fighter(fight::Fighter::new(20))
        .skill(healing_ashes())
        .skill(SimSkill::damage(SMITE, 500).activation(ms(1_000)));
    let sim = party_of(healer, Foe::at(500.0, 0.0).damage(0).health(100));
    let (session, slot) = (session(&sim), SkillSlot::new(1).unwrap());
    let take = Command::UseSkill { slot, target: None };
    session.send(take).unwrap();
    session.sleep(ms(2_000)).unwrap();
    // The foe dies soon after that
    let hurt = hero(0, &sim);
    sim.world(|world| world.after(ms(500), move |world| world.set_health(hurt, 0.3)));
    let rules = with(drops_for_the_hurt(), "Smite", json!({"type": "spell"}));
    let ended = kill_foes(&session, &by(rules), None);
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(when_dropped(&sim).len(), 1);
    // To take them again costs energy, and nobody needs it
    assert_eq!(used(&sim), [KAOLAI, SMITE]);
}

/// https://wiki.guildwars.com/wiki/Destructive_Was_Glaive gives something while it is held too, so it is only dropped when it can be taken
/// again at once. The user: "it should not drop and not go close to the enemy"
#[test]
fn ashes_that_hurt_foes_are_dropped_when_one_has_come_and_the_player_stays_away() {
    let fight = |is_used: bool| {
        let hurts = fight::Does::Damage(20, Some(fight::DamageKind::Lightning));
        let player = [SHOCKWAVE, AFTERSHOCK]
            .map(|id| SimSkill::new(id, Effect::Nothing))
            .into_iter()
            .fold(Character::new().energy(1_000), Character::skill)
            .fighter(fight::Fighter::new(20))
            .skill(ashes(GLAIVE, hurts, fight::To::Target));
        // The foe comes after 7 s, when the spell is ready again
        let sim = scenario(field().foe(dummy(900.0).moves(Moves::Never)))
            .player(player)
            .at(ms(7_000), |world| {
                let foe = world.foes()[0].id;
                world.put(foe, at(100.0, 0.0));
            })
            .start();
        let around = json!({"type": "spell", "target": "self", "requires": {"foes_near_self": 1}});
        let drop_when = json!({"ready": "Destructive Was Glaive", "foes_near_self": 1});
        let rules = json!({
            "Destructive Was Glaive": {
                "type": "item_spell", "priority": 90, "use": is_used, "forbids": {"self": "holding"}, "drop_when": drop_when
            },
            "Shockwave": around, "Aftershock": around,
        });
        fight_for(&sim, &by(rules), 20);
        let dropped = when_dropped(&sim).into_iter();
        let dropped: Vec<_> = dropped.map(|at| at.as_secs()).collect();
        (
            dropped,
            crate::player(&sim).position.distance_to(at(0.0, 0.0)),
        )
    };
    // Each time after the 5 s that it recharges
    let (dropped, way) = fight(true);
    assert_eq!(way, 0.0);
    assert_eq!(dropped[0], 7);
    assert_eq!(dropped.len(), 3, "{dropped:?}");
    assert!(
        dropped.windows(2).all(|pair| pair[1] - pair[0] >= 5),
        "{dropped:?}"
    );
    // Without the ashes, both spells that hit around it make it go to the foe
    let (dropped, way) = fight(false);
    assert!(dropped.is_empty());
    assert!(way > 200.0, "{way}");
}

/// https://wiki.guildwars.com/wiki/Anguished_Was_Lingwah recharges all hexes of a ritualist when it is dropped.
#[test]
fn ashes_that_recharge_hexes_are_dropped_when_enough_of_them_recharge() {
    let fight = |count: usize| {
        let hex = |id: u32| SimSkill::new(id, Effect::Nothing).recharge(ms(60_000));
        let nothing = fight::Does::Heal(0);
        let player = Character::new()
            .energy(1_000)
            .fighter(fight::Fighter::new(20))
            .skill(ashes(LINGWAH, nothing, fight::To::Own))
            .skill(hex(PAINFUL_BOND));
        let sim = scenario(field().foe(dummy(300.0))).player(player).start();
        let drop_when =
            json!({"recharging": {"count": count, "skills": ["Painful Bond", "Lamentation"]}});
        let rules = json!({
            "Anguished Was Lingwah": {
                "type": "item_spell", "priority": 90, "forbids": {"self": "holding"}, "drop_when": drop_when
            },
            "Painful Bond": {"type": "hex"},
        });
        fight_for(&sim, &by(rules), 4);
        assert_eq!(used(&sim), [LINGWAH, PAINFUL_BOND]);
        when_dropped(&sim).len()
    };
    assert_eq!(fight(1), 1);
    assert_eq!(fight(2), 0);
}

fn signet() -> SimSkill {
    SimSkill::revive(RESURRECTION_SIGNET).energy(0)
}

fn reviving() -> FightOptions {
    let rule = json!({"type": "signet", "target": "dead_ally", "priority": 90});
    by(json!({"Resurrection Signet": rule}))
}

fn was_revived(sim: &Sim, id: AgentId) -> bool {
    when(sim, |what| *what == Happened::Revived(id)).is_some()
}

#[test]
fn the_player_goes_back_to_the_dead_and_then_goes_on() {
    let sim = scenario(field())
        .player(Character::new().skill(signet()))
        .hero(HeroId(1), Character::new())
        .start();
    let hero = hero(0, &sim);
    sim.world(|world| {
        world.put(hero, at(-2_000.0, 0.0));
        world.kill(hero);
    });
    let ended = walk_and_fight(&session(&sim), at(4_000.0, 0.0), &reviving());
    assert_eq!(ended, Ok(Ended::Done));
    assert!(was_revived(&sim, hero));
    assert!(player(&sim).position.x > 3_500.0);
}

#[test]
fn a_hero_gets_the_time_to_revive_another_one() {
    // The player has no skill for it, and the dead one is too far away for the hero until the player goes there
    let sim = scenario(field())
        .hero(HeroId(25), healer())
        .hero(HeroId(24), Character::new())
        .start();
    let dead = hero(1, &sim);
    sim.world(|world| {
        world.put(dead, at(-2_300.0, 0.0));
        world.kill(dead);
    });
    let ended = walk_and_fight(&session(&sim), at(1_500.0, 0.0), &by(monk()));
    assert_eq!(ended, Ok(Ended::Done));
    assert!(was_revived(&sim, dead));
}

#[test]
fn nobody_waits_for_the_dead_if_nobody_can_revive_them() {
    let time = |hero_dies: bool| {
        let sim = scenario(field()).hero(HeroId(1), Character::new()).start();
        if hero_dies {
            let hero = hero(0, &sim);
            sim.world(|world| world.kill(hero));
        }
        let ended = walk_and_fight(&session(&sim), at(3_000.0, 0.0), &reviving());
        assert_eq!(ended, Ok(Ended::Done));
        sim.now()
    };
    assert_eq!(time(true), time(false));
}

#[test]
fn the_dead_are_given_up_once_if_reviving_them_fails() {
    let sim = scenario(field())
        .player(Character::new().skill(signet()))
        .hero(HeroId(1), Character::new())
        .start();
    let hero = hero(0, &sim);
    sim.world(|world| {
        world.kill(hero);
        world.lose_next_of(1_000, |command| matches!(command, Command::UseSkill { .. }));
    });
    let play = Play::new();
    let ended = walk_and_fight(&play.session(&sim), at(3_000.0, 0.0), &reviving());
    assert_eq!(ended, Ok(Ended::Done));
    assert_eq!(play.messages_with("Going on without the dead").len(), 1);
    assert!(sim.now() < ms(70_000), "{:?}", sim.now());
}

#[test]
fn auto_vanquish_heals_and_revives_after_its_fights() {
    let smite = json!({"type": "spell", "priority": 99});
    let mut rules = with(monk(), "Smite", smite);
    rules["Resurrection Signet"] = json!({"type": "signet", "target": "dead_ally", "priority": 90});
    let healer = Character::new()
        .energy(1_000)
        .skill(SimSkill::damage(SMITE, 500))
        .skill(heal(ORISON, 300))
        .skill(signet());
    let ground = Ground::drawn(&["###############"; 5]);
    let foe = Foe::at(2_900.0, 500.0).damage(0).health(100);
    let map = Map::explorable(FIELD, at(2_500.0, 500.0))
        .ground(ground)
        .foe(foe);
    let sim = scenario(map)
        .player(healer)
        .hero(HeroId(1), Character::new().damage(0))
        .hero(HeroId(2), Character::new().damage(0))
        .start();
    let (hurt, dead) = (hero(0, &sim), hero(1, &sim));
    set_health(&sim, hurt, 0.3);
    sim.world(|world| {
        world.put(dead, at(700.0, 500.0));
        world.kill(dead);
    });
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    walker.set_rules(by(rules).rules);
    assert_eq!(walker.wait(&session, ms(3_000)), Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 0);
    assert!(times(&sim, ORISON) > 0);
    assert!(was_revived(&sim, dead));
}

/// Times that the player uses a stance on itself, with one foe so far away.
fn uses_on_itself(rule: Value, foe: Foe, change: fn(&mut World)) -> usize {
    let eye = SimSkill::new(CRITICAL_EYE, Effect::Nothing).activation(ms(0));
    let sim = scenario(field().foe(foe))
        .player(
            Character::new()
                .energy(1_000)
                .reach(range::LONGBOW)
                .skill(eye),
        )
        .start();
    sim.world(change);
    fight_for(&sim, &by(json!({"Critical Eye": rule})), 2);
    times(&sim, CRITICAL_EYE)
}

#[test]
fn what_a_skill_for_the_player_needs_of_its_target_is_about_the_foe() {
    let farther =
        json!({"type": "skill", "target": "self", "requires": {"target_farther_than": 100}});
    assert!(uses_on_itself(farther, dummy(1_000.0), |_| {}) > 0);
    let poisoned = json!({"type": "skill", "target": "self", "forbids": {"target": "poisoned"}});
    let poison = |world: &mut World| {
        let foe = world.foes()[0].id;
        world.change(foe, |foe| foe.effects = Agent::EFFECT_POISONED);
    };
    assert_eq!(uses_on_itself(poisoned.clone(), dummy(100.0), poison), 0);
    assert!(uses_on_itself(poisoned, dummy(100.0), |_| {}) > 0);
}

#[test]
fn whoever_shoots_from_afar_counts_as_attacking() {
    let rule = json!({
        "type": "skill", "target": "self", "requires_any": [{"foes_near_self": 1}, {"self": "attacking"}],
    });
    let uses = |reach| {
        let eye = SimSkill::new(CRITICAL_EYE, Effect::Nothing).activation(ms(0));
        let player = Character::new().energy(1_000).reach(reach).skill(eye);
        let sim = scenario(field().foe(dummy(1_200.0))).player(player).start();
        fight_for(&sim, &by(json!({"Critical Eye": rule})), 2);
        times(&sim, CRITICAL_EYE)
    };
    assert!(uses(range::LONGBOW) > 0);
    // Still on its way there after 2 seconds
    assert_eq!(uses(range::ADJACENT), 0);
}

#[test]
fn an_interrupt_for_spells_is_kept_from_other_skills() {
    let interrupts = |used_by_foe: u32| {
        let dagger = SimSkill::damage(DISRUPTING_DAGGER, 5).activation(ms(250));
        let sim = scenario(field().foe(dummy(300.0)))
            .player(Character::new().energy(1_000).skill(dagger))
            .start();
        sim.world(|world| {
            let foe = world.foes()[0].id;
            world.change(foe, |foe| foe.skill = Some(SkillId(used_by_foe)));
        });
        let rules = json!({
            "Disrupting Dagger": {"type": "spell", "requires": {"target": "casting_spell"}},
            "Smite": {"type": "spell"},
            "Healing Signet": {"type": "signet", "target": "self"},
        });
        fight_for(&sim, &by(rules), 2);
        times(&sim, DISRUPTING_DAGGER) > 0
    };
    assert!(interrupts(SMITE));
    assert!(!interrupts(HEALING_SIGNET));
    // Nothing is known about it, so it may be a spell
    assert!(interrupts(RESURRECTION_SIGNET));
}

#[test]
fn a_lasting_hex_goes_to_a_foe_that_lives_long_enough() {
    let first_target_is_dying = |again_after: u32, is_boss: bool| {
        let bond = SimSkill::damage(PAINFUL_BOND, 0);
        let sim = scenario(field().foe(dummy(300.0)).foe(dummy(500.0)))
            .player(Character::new().energy(1_000).damage(0).skill(bond))
            .start();
        let dying = sim.world(|world| world.foes()[0].id);
        set_health(&sim, dying, 0.2);
        if is_boss {
            sim.world(|world| world.change(dying, |foe| foe.type_map |= Agent::TYPE_BOSS));
        }
        let rule = json!({"type": "hex", "again_after": again_after});
        fight_for(&sim, &by(json!({"Painful Bond": rule})), 3);
        used_on(&sim)[0].1 == dying
    };
    assert!(!first_target_is_dying(20, false));
    assert!(first_target_is_dying(3, false));
    // A boss has enough left
    assert!(first_target_is_dying(20, true));
}

#[test]
fn a_weapon_spell_does_not_end_another_one() {
    const NIGHTMARE_WEAPON: u32 = 795;
    let quick = |id: u32| heal(id, 0).recharge(ms(500));
    let healer = Character::new()
        .skill(quick(SPLINTER_WEAPON))
        .skill(quick(NIGHTMARE_WEAPON));
    let sim = party_of(healer, dummy(300.0));
    let rule = json!({"type": "weapon_spell", "again_after": 60});
    let rules = json!({"Splinter Weapon": rule, "Nightmare Weapon": rule});
    fight_for(&sim, &by(rules), 20);
    let mut allies: Vec<_> = used_on(&sim).into_iter().map(|(_, ally)| ally).collect();
    allies.sort();
    let all = allies.len();
    allies.dedup();
    assert_eq!((all, allies.len()), (3, 3));
}

#[test]
fn spirits_that_reach_far_are_of_use_from_afar() {
    let rules = with(
        calling(),
        "Bloodsong",
        json!({"type": "spirit", "priority": 70, "spirit_reach": "spirit"}),
    );
    let used = fight_with_spirit_against(dummy(300.0), &rules, |world, spirit| {
        world.put(spirit, at(-2_000.0, 0.0));
    });
    assert_eq!(used, [BLOODSONG]);
}

#[test]
fn a_stance_that_saves_the_player_ends_another_one() {
    const FRENZY: u32 = 346;
    const SHIELD_STANCE: u32 = 378;
    let stance = |id: u32| {
        SimSkill::new(id, Effect::Nothing)
            .activation(ms(0))
            .recharge(ms(1_000))
            .lasts(ms(60_000))
    };
    let used_at = |health: f32| {
        let player = Character::new().energy(1_000).health(1_000);
        let player = player.skill(stance(FRENZY)).skill(stance(SHIELD_STANCE));
        let sim = scenario(field().foe(dummy(100.0))).player(player).start();
        let me = common::player(&sim).id;
        sim.world(|world| {
            world.after(ms(2_000), move |world| {
                world.set_health(me, health);
            })
        });
        let rules = json!({
            "Frenzy": {"type": "stance", "priority": 70},
            "Shield Stance": {"type": "stance", "priority": 60, "requires": {"self_health_below": 0.6}},
        });
        fight_for(&sim, &by(rules), 5);
        used(&sim)
    };
    assert_eq!(used_at(1.0), [FRENZY]);
    assert_eq!(used_at(0.4)[..2], [FRENZY, SHIELD_STANCE]);
}

const ASSASSINS_PROMISE: u32 = 1035;
const FINISH_HIM: u32 = 2353;
const GLYPH: u32 = 200;
const FLARE: u32 = 194;
const INVOCATION: u32 = 189;
const FIRE_ATTUNEMENT: u32 = 184;
const SHOCKWAVE: u32 = 937;
const AFTERSHOCK: u32 = 174;

/// When the player has used the skill for the first time.
fn first_use(sim: &Sim, id: u32) -> Option<std::time::Duration> {
    let me = player(sim).id;
    let is_it = |what: &Happened| match what {
        Happened::SkillUsed { by, skill, .. } => *by == me && skill.0 == id,
        _ => false,
    };
    let entry = sim.log().into_iter().find(|entry| is_it(&entry.what))?;
    Some(entry.at)
}

#[test]
fn a_skill_for_the_death_of_a_foe_comes_early_but_not_before_the_party_hurts_it() {
    // The foe loses a tenth of its health in each second, from the fifth one on
    let used_at = |is_hurt: bool| {
        let promise = SimSkill::damage(ASSASSINS_PROMISE, 0)
            .activation(ms(250))
            .recharge(ms(60_000));
        let mut scenario = scenario(field().foe(dummy(300.0)))
            .player(Character::new().energy(1_000).damage(0).skill(promise));
        for second in 0..if is_hurt { 9 } else { 0 } {
            scenario = scenario.at(ms(5_000 + second * 1_000), move |world| {
                let foe = world.foes()[0].id;
                world.set_health(foe, 0.9 - 0.1 * second as f32);
            });
        }
        let sim = scenario.start();
        let hex = json!({"type": "hex", "requires": {"target_dies_within": 5}});
        fight_for(&sim, &by(json!({"Assassin's Promise": hex})), 14);
        first_use(&sim, ASSASSINS_PROMISE)
    };
    // After three seconds of it 0.3 + 1.5 * 0.14 is lost in 4.5 seconds, so the 0.5 that is left after five lasts for 4.4 seconds
    let used = used_at(true).unwrap();
    assert!(used > ms(8_000) && used < ms(10_500), "{used:?}");
    assert_eq!(used_at(false), None);
}

/// A shout that is only for a foe with little health, and a spell that takes four seconds.
fn shouting(lost: u32) -> (Sim, Play) {
    let shout = SimSkill::new(FINISH_HIM, Effect::Nothing)
        .does(gw_sim::fight::SkillKind::Shout, gw_sim::fight::Aim::Foe, [])
        .activation(ms(0))
        .aftercast(ms(0))
        .recharge(ms(10_000));
    let spell = SimSkill::damage(CHANNELED_STRIKE, 1)
        .activation(ms(4_000))
        .recharge(ms(60_000));
    let player = Character::new().energy(1_000).damage(0);
    let sim = scenario(field().foe(dummy(300.0)))
        .player(player.skill(spell).skill(shout))
        .at(ms(1_500), |world| {
            let foe = world.foes()[0].id;
            world.set_health(foe, 0.45);
        })
        .start();
    let slot = SkillSlot::new(2).unwrap();
    sim.world(|world| {
        world.lose_next_of(
            lost,
            move |command| matches!(command, Command::UseSkill { slot: it, .. } if *it == slot),
        );
    });
    let rules = json!({
        "Channeled Strike": {"type": "spell"},
        "\"Finish Him!\"": {"type": "shout", "requires": {"target_health_below": 0.5}},
    });
    let play = fight_for(&sim, &by(rules), 9);
    (sim, play)
}

#[test]
fn a_shout_does_not_wait_for_the_end_of_a_spell() {
    let (sim, _) = shouting(0);
    assert_eq!(used(&sim), [FINISH_HIM, CHANNELED_STRIKE]);
    assert!(first_use(&sim, FINISH_HIM).unwrap() < ms(2_500));
}

#[test]
fn a_lost_shout_is_noticed_and_used_later() {
    let (sim, play) = shouting(1);
    assert!(play.has_message("\"Finish Him!\" did not work"));
    assert_eq!(times(&sim, FINISH_HIM), 1);
}

/// A glyph, and two spells for 5 and 25 energy.
fn with_glyph(cheap: i32, has_costly: bool) -> Vec<u32> {
    let slow = |skill: SimSkill| skill.activation(ms(500)).recharge(ms(60_000));
    let glyph = slow(SimSkill::new(GLYPH, Effect::Nothing)).lasts(ms(15_000));
    let mut player = Character::new()
        .energy(1_000)
        .damage(0)
        .skill(slow(SimSkill::damage(FLARE, 1)).energy(5))
        .skill(glyph.energy(5));
    if has_costly {
        player = player.skill(slow(SimSkill::damage(INVOCATION, 1)).energy(25));
    }
    let sim = scenario(field().foe(dummy(300.0))).player(player).start();
    let rules = json!({
        "Glyph of Lesser Energy": {"type": "glyph", "priority": 80, "primes": {"next": "spell", "energy": 10}},
        "Flare": {"type": "spell", "priority": cheap},
        "Rodgort's Invocation": {"type": "spell", "priority": 60},
    });
    fight_for(&sim, &by(rules), 8);
    used(&sim)
}

#[test]
fn a_glyph_is_for_a_spell_that_is_worth_it() {
    // The cheap one does not use it up, also if it would come first without the glyph
    assert_eq!(with_glyph(50, true), [GLYPH, INVOCATION, FLARE]);
    assert_eq!(with_glyph(50, false), [FLARE]);
}

#[test]
fn a_spell_that_matters_more_does_not_wait_for_a_glyph() {
    assert_eq!(with_glyph(110, true), [FLARE, GLYPH, INVOCATION]);
}

/// When somebody with these ranks uses a skill that the game lists with so much energy, but that costs less, with 7 points at the start.
/// 4 come in 3 s.
fn first_time(id: u32, skill: SimSkill, rule: Value, ranks: &[(u32, u32)]) -> Duration {
    let player = Character::new().professions(Profession::Ranger, None);
    let player = player.energy(30).damage(0);
    let player = ranks.iter().fold(player, |player, (id, rank)| {
        player.attribute(AttributeId(*id), *rank)
    });
    let sim = scenario(field().foe(dummy(100.0)))
        .player(player.skill(skill))
        .start();
    sim.world(|world| world.set_energy(7.0));
    let name = gw_data::skills::info(SkillId(id)).unwrap().name;
    fight_for(&sim, &by(json!({name: rule})), 8);
    first_use(&sim, id).unwrap()
}

#[test]
fn expertise_makes_attacks_cheaper_than_the_game_says() {
    // https://wiki.guildwars.com/wiki/Expertise: with 10 ranks 60% of 10
    let attack = || lead(JAGGED_STRIKE, 60).energy(6).listed_energy(10);
    let rule = || json!({"type": "lead"});
    assert!(first_time(JAGGED_STRIKE, attack(), rule(), &[(EXPERTISE, 10)]) < ms(2_000));
    assert!(first_time(JAGGED_STRIKE, attack(), rule(), &[(MYSTICISM, 10)]) > ms(2_250));
    // Not those of others that are no attacks
    let spell = SimSkill::damage(FLARE, 1).energy(6).listed_energy(10);
    let rule = json!({"type": "spell"});
    assert!(first_time(FLARE, spell, rule, &[(EXPERTISE, 10)]) > ms(2_250));
}

/// What somebody with 20 points of energy uses first if a spell for 25 is there, one for 5 and something that makes spells cheaper.
fn with_cheaper(cheaper: Value, storage: u32) -> Vec<u32> {
    let slow = |skill: SimSkill| skill.activation(ms(500)).recharge(ms(60_000));
    let glyph = slow(SimSkill::new(GLYPH, Effect::Nothing)).lasts(ms(15_000));
    let costly = slow(SimSkill::damage(INVOCATION, 1));
    let player = Character::new()
        .professions(Profession::Elementalist, None)
        .attribute(AttributeId(ENERGY_STORAGE), storage)
        .energy(30)
        .damage(0)
        .skill(slow(SimSkill::damage(FLARE, 1)).energy(5))
        .skill(costly.energy(0).listed_energy(25))
        .skill(glyph.energy(5));
    let sim = scenario(field().foe(dummy(300.0))).player(player).start();
    sim.world(|world| world.set_energy(20.0));
    let rules = json!({
        "Glyph of Lesser Energy": {
            "type": "glyph", "priority": 80, "primes": {"next": "spell", "energy": 10}, "cheaper": cheaper,
        },
        "Flare": {"type": "spell", "priority": 50},
        "Rodgort's Invocation": {"type": "spell", "priority": 60},
    });
    fight_for(&sim, &by(rules), 4);
    used(&sim)
}

#[test]
fn a_glyph_is_used_if_it_makes_the_costly_spell_cheap_enough() {
    // 15 are left after the glyph, and the spell costs 25 - 10 at rank 0 and 25 - 18 at rank 15
    let by_rank = json!({"of": "spell", "energy": [9, 18], "attribute": "Energy Storage"});
    assert_eq!(with_cheaper(by_rank.clone(), 15)[..2], [GLYPH, INVOCATION]);
    assert_eq!(with_cheaper(by_rank, 0)[0], FLARE);
    let half = json!({"of": ["hex", "spell"], "percent": [50, 50]});
    assert_eq!(with_cheaper(half, 0)[..2], [GLYPH, INVOCATION]);
    let not_below = json!({"of": "spell", "energy": [25, 25], "at_least": 20});
    assert_eq!(with_cheaper(not_below, 0)[0], FLARE);
    let of_others = json!({"of": "signet", "energy": [25, 25]});
    assert_eq!(with_cheaper(of_others, 0)[0], FLARE);
}

/// Walks to where a foe is near, but too far away for a fight. An enchantment costs 10 of 100 points of energy, and so many are left
/// before.
fn on_the_way(rule: Value, energy: f32) -> usize {
    let ground = Ground::drawn(&["#".repeat(80).as_str(); 5]);
    let map = Map::explorable(FIELD, at(500.0, 500.0))
        .ground(ground)
        .foe(dummy(4_500.0));
    let enchantment = SimSkill::new(FIRE_ATTUNEMENT, Effect::Nothing)
        .energy(10)
        .lasts(ms(60_000));
    let sim = scenario(map)
        .player(Character::new().energy(100).skill(enchantment))
        .start();
    sim.world(|world| world.set_energy(energy));
    let session = session(&sim);
    let mut walker = Walker::start(&session).unwrap();
    walker.set_rules(by(json!({"Fire Attunement": rule})).rules);
    let near = walker.go_to(&session, at(2_400.0, 500.0), &GoOptions::default());
    assert_eq!(near, Ok(Ended::Done));
    assert_eq!(living_foes(&sim), 1);
    times(&sim, FIRE_ATTUNEMENT)
}

#[test]
fn an_enchantment_that_lasts_is_cast_before_the_fight_if_enough_energy_is_left() {
    let lasting = json!({"type": "enchantment"});
    assert_eq!(on_the_way(lasting.clone(), 100.0), 1);
    assert_eq!(on_the_way(lasting, 40.0), 0);
    let kept = json!({"type": "enchantment", "before_fight": "no"});
    assert_eq!(on_the_way(kept, 100.0), 0);
}

#[test]
fn what_is_only_for_the_way_is_not_used_in_a_fight() {
    let enchantment = SimSkill::new(FIRE_ATTUNEMENT, Effect::Nothing).lasts(ms(60_000));
    let sim = scenario(field().foe(dummy(300.0)))
        .player(Character::new().energy(1_000).skill(enchantment))
        .start();
    let rule = json!({"type": "enchantment", "before_fight": "only"});
    fight_for(&sim, &by(json!({"Fire Attunement": rule})), 5);
    assert_eq!(times(&sim, FIRE_ATTUNEMENT), 0);
}

#[test]
fn a_caster_whose_spells_hit_around_it_walks_up_to_the_foe() {
    let around = json!({"type": "spell", "target": "self", "requires": {"foes_near_self": 1}});
    let used = |rules: Value| {
        let staff = Character::new().energy(1_000).damage(0);
        let player = [SHOCKWAVE, AFTERSHOCK].map(|id| SimSkill::new(id, Effect::Nothing));
        let player = player.into_iter().fold(staff, Character::skill);
        // It shoots, so it stays where it is
        let archer = dummy(1_000.0).reach(range::LONGBOW).speed(0.0);
        let sim = scenario(field().foe(archer))
            .player(player.reach(range::LONGBOW))
            .start();
        fight_for(&sim, &by(rules), 10);
        times(&sim, SHOCKWAVE)
    };
    assert!(used(json!({"Shockwave": around, "Aftershock": around})) > 0);
    // One alone is not worth it
    assert_eq!(used(json!({"Shockwave": around})), 0);
}

#[test]
fn whoever_fights_with_a_weapon_gets_a_weapon_spell_whatever_the_profession() {
    let used = |has_attack: bool| {
        let mut player = Character::new()
            .professions(Profession::Ritualist, None)
            .energy(1_000)
            .skill(heal(SPLINTER_WEAPON, 0));
        if has_attack {
            player = player.skill(lead(JAGGED_STRIKE, 1));
        }
        let sim = scenario(field().foe(dummy(300.0))).player(player).start();
        let rule =
            json!({"type": "weapon_spell", "requires": {"target": "martial"}, "priority": 90});
        let rules = with(daggers(), "Splinter Weapon", rule);
        fight_for(&sim, &by(rules), 3);
        times(&sim, SPLINTER_WEAPON)
    };
    assert!(used(true) > 0);
    assert_eq!(used(false), 0);
}

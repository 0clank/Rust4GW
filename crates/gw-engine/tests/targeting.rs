//! Whom the player attacks, and when it turns to somebody else.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::*;
use gw_core::*;
use gw_engine::tactics::{RuleBook, SkillRule};
use gw_engine::*;
use gw_sim::*;
use serde_json::json;

const JAGGED_STRIKE: u32 = 782;
const DAGGERS: u32 = 8;
/// Recorded: it heals 54 points in a second.
const HEALER: ModelId = ModelId(4244);

/// Lives long enough to see what the player does, and notices the party only from close by. Nobody has recorded its kind.
fn dummy(x: f32, y: f32) -> Foe {
    let foe = Foe::at(x, y).health(100_000).damage(0).notices(100.0);
    foe.model(ModelId(60_000)).profession(Profession::Warrior)
}

fn shooter() -> Character {
    Character::new()
        .energy(1_000)
        .skill(SimSkill::damage(100, 10))
}

/// With rules, so that the player can change its mind in the middle of a fight.
fn by_rules() -> FightOptions {
    let rule: SkillRule = serde_json::from_value(json!({"type": "lead", "priority": 50})).unwrap();
    let rules = HashMap::from([(SkillId(JAGGED_STRIKE), rule)]);
    let book = RuleBook::new(HashMap::new(), rules, Vec::new());
    FightOptions {
        timeout: ms(6_000),
        rules: Some(Arc::new(book)),
        ..FightOptions::default()
    }
}

/// The targets one after the other, by their places in the list of foes.
fn targets(sim: &Sim) -> Vec<usize> {
    let foes: Vec<_> = sim.world(|world| world.foes().iter().map(|foe| foe.id).collect());
    let commands = sim.commands().into_iter();
    let chosen = commands.filter_map(|(_, command)| match command {
        Command::ChangeTarget(id) => foes.iter().position(|foe| *foe == id),
        _ => None,
    });
    let mut chosen: Vec<_> = chosen.collect();
    chosen.dedup();
    chosen
}

fn first_target(player: Character, foes: impl IntoIterator<Item = Foe>) -> usize {
    let map = foes.into_iter().fold(field(), Map::foe);
    let sim = scenario(map).player(player).start();
    let options = FightOptions {
        timeout: ms(3_000),
        ..FightOptions::default()
    };
    assert_eq!(
        kill_foes(&session(&sim), &options, None),
        Ok(Ended::TimeLimit)
    );
    targets(&sim)[0]
}

#[test]
fn of_equal_foes_the_nearest_is_attacked() {
    let foes = [dummy(900.0, 0.0), dummy(-600.0, 0.0), dummy(0.0, 650.0)];
    assert_eq!(first_target(shooter(), foes), 1);
}

#[test]
fn a_healer_is_attacked_before_nearer_fighters() {
    let healer = || dummy(900.0, 0.0).profession(Profession::Monk);
    let fighters = || [dummy(-500.0, 0.0), dummy(0.0, 600.0)];
    let [one, other] = fighters();
    assert_eq!(first_target(shooter(), [one, other, healer()]), 2);
    // But not if somebody would have to walk for it first
    let [one, other] = fighters();
    let far = dummy(1_450.0, 0.0).profession(Profession::Monk);
    assert_eq!(first_target(shooter(), [one, other, far]), 0);
}

#[test]
fn a_foe_with_others_around_it_is_attacked_before_a_nearer_one() {
    // The second one of those in a row has one on both sides within 252, the others only on one side
    let foes = || [(-500.0, 0.0), (700.0, 200.0), (700.0, 0.0), (700.0, -200.0)];
    let foes = || foes().map(|(x, y)| dummy(x, y));
    assert_eq!(first_target(shooter(), foes()), 2);
}

/// The way costs somebody with daggers more than the crowd is worth.
#[test]
fn whoever_fights_by_hand_takes_the_one_that_is_close() {
    let foes = || [dummy(200.0, 0.0), dummy(-900.0, 0.0), dummy(-900.0, 200.0)];
    let weapon = |kind| SimSkill::damage(100, 10).weapon(kind);
    let by_hand = Character::new().energy(1_000).skill(weapon(DAGGERS));
    assert_eq!(first_target(by_hand, foes()), 0);
    assert_eq!(first_target(shooter(), foes()), 1);
}

#[test]
fn a_foe_that_does_not_fight_yet_waits_until_those_who_do_are_dead() {
    let peaceful = || dummy(-900.0, 0.0).profession(Profession::Monk);
    let fights = || dummy(900.0, 0.0).notices(1_200.0);
    let others = || [fights(), peaceful()];
    let sim = scenario(others().into_iter().fold(field(), Map::foe))
        .player(shooter())
        .start();
    let session = session(&sim);
    session.sleep(ms(1_000)).unwrap();
    let options = FightOptions {
        timeout: ms(3_000),
        ..FightOptions::default()
    };
    assert_eq!(kill_foes(&session, &options, None), Ok(Ended::TimeLimit));
    assert_eq!(targets(&sim), [0]);
    // If none fights, the healer comes first
    assert_eq!(first_target(shooter(), [dummy(900.0, 0.0), peaceful()]), 1);
}

/// It comes into reach after about 3 s.
fn with_a_healer_that_comes_later() -> Scenario {
    let player = Character::new().energy(1_000);
    let player = player.skill(SimSkill::damage(JAGGED_STRIKE, 10).recharge(ms(1_000)));
    let healer = dummy(2_400.0, 0.0).profession(Profession::Monk);
    let map = field()
        .foe(dummy(300.0, 0.0))
        .foe(dummy(0.0, 400.0))
        .foe(healer.model(HEALER).notices(3_000.0).speed(300.0));
    scenario(map).player(player)
}

#[test]
fn turns_to_a_healer_that_comes_into_reach() {
    let sim = with_a_healer_that_comes_later().start();
    assert_eq!(
        kill_foes(&session(&sim), &by_rules(), None),
        Ok(Ended::TimeLimit)
    );
    assert_eq!(targets(&sim), [0, 2]);
    // The heroes go along with what the player attacks, and are told once
    let healer = sim.world(|world| world.foes()[2].id);
    assert!(count(&sim, |c| *c == Command::Attack(healer)) > 0);
    assert_eq!(count(&sim, |c| *c == Command::CallTarget(healer)), 1);
}

/// With the ashes of an item spell in the hands it cannot attack, and would only walk up to the foe.
#[test]
fn whoever_holds_ashes_turns_to_another_foe_without_attacking_it() {
    let sim = with_a_healer_that_comes_later().start();
    sim.world(|world| {
        let me = world.player().unwrap().id;
        world.change(me, |me| me.weapon_type = 0);
    });
    let rule = json!({"type": "item_spell", "use": false});
    let rule: SkillRule = serde_json::from_value(rule).unwrap();
    let rules = HashMap::from([(SkillId(JAGGED_STRIKE), rule)]);
    let options = FightOptions {
        rules: Some(Arc::new(RuleBook::new(HashMap::new(), rules, Vec::new()))),
        ..by_rules()
    };
    let ended = kill_foes(&session(&sim), &options, None);
    assert_eq!(ended, Ok(Ended::TimeLimit));
    assert_eq!(targets(&sim), [0, 2]);
    assert_eq!(count(&sim, |c| matches!(c, Command::Attack(_))), 0);
}

#[test]
fn a_target_that_the_user_has_chosen_is_kept() {
    let control = Control::new();
    let (take, release) = (control.clone(), control.clone());
    let sim = with_a_healer_that_comes_later()
        .at(ms(500), move |_| take.take_over())
        .at(ms(2_000), move |_| release.release())
        .start();
    let of_user = sim.world(|world| world.foes()[1].id);
    let session = Session::new(&sim, control, 1, |event| {
        if event == Event::Waiting {
            Game::send(&sim, &Command::ChangeTarget(of_user)).unwrap();
        }
    });
    assert_eq!(kill_foes(&session, &by_rules(), None), Ok(Ended::TimeLimit));
    assert_eq!(targets(&sim), [0, 1]);
}

/// The player is at (500, 500). From y = 600 to 800 there is a wall, open only at its end, 7,000 further on.
fn walled() -> Map {
    let mut lines = vec!["#".repeat(40); 30];
    lines[26] = format!("{}##", ".".repeat(38));
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    Map::explorable(FIELD, at(500.0, 500.0)).ground(Ground::drawn(&lines))
}

/// Goes past the wall, to the right.
fn goes_on(sim: &Sim) {
    let session = session(sim);
    let mut walker = Walker::start(&session).unwrap();
    let options = GoOptions {
        timeout: ms(20_000),
        ..GoOptions::default()
    };
    let to = at(3_500.0, 500.0);
    assert!(walker.go_to(&session, to, &options).is_ok());
}

/// In Tahnnakai Temple the game led the player to such a foe, 9,000 around the wall and through another group.
#[test]
fn a_foe_behind_a_wall_is_left_alone_until_it_fights() {
    let behind = dummy(500.0, 1_500.0).moves(Moves::Never);
    let sim = scenario(walled().foe(behind)).player(shooter()).start();
    goes_on(&sim);
    assert_eq!(targets(&sim), Vec::<usize>::new());
    assert!(player(&sim).position.distance_to(at(3_500.0, 500.0)) < 300.0);
}

#[test]
fn of_foes_who_fight_the_one_behind_a_wall_is_not_attacked_first() {
    let fights = |x, y| dummy(x, y).moves(Moves::Never).notices(1_500.0);
    let healer = fights(500.0, 1_200.0).model(HEALER);
    let map = walled().foe(healer.profession(Profession::Monk));
    let map = map.foe(fights(1_500.0, 500.0));
    let sim = scenario(map).player(shooter()).start();
    goes_on(&sim);
    assert_eq!(targets(&sim).first(), Some(&1));
}

/// The player goes near a foe that has not noticed the party yet. Another one comes meanwhile.
#[test]
fn whoever_attacks_the_player_on_its_way_to_a_foe_is_attacked_at_once() {
    let map = walled()
        .foe(dummy(500.0, 1_900.0).moves(Moves::Never))
        .foe(dummy(2_300.0, 500.0).notices(2_500.0).speed(300.0));
    let player = Character::new().energy(1_000);
    let player = player.skill(SimSkill::damage(JAGGED_STRIKE, 10).recharge(ms(1_000)));
    let sim = scenario(map).player(player).start();
    assert_eq!(
        kill_foes(&session(&sim), &by_rules(), None),
        Ok(Ended::TimeLimit)
    );
    assert_eq!(targets(&sim), [0, 1]);
}

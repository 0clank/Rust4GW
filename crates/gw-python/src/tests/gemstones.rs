//! The gemstone farms of bots/farms, as in `farms`. The areas behind the Gate of Anguish have the map ID of that outpost, only
//! the citadel has its own.

use std::time::Duration;

use super::farms::*;
use super::*;

const GATE_OF_ANGUISH: MapId = MapId(474);
const CITADEL: MapId = MapId(445);

fn a(primary: Profession) -> Character {
    Character::new()
        .professions(primary, None)
        .health(3_000)
        .energy(100)
}

fn is_in_outpost(sim: &Sim) -> bool {
    let map = sim.map().unwrap();
    map.id == GATE_OF_ANGUISH && map.instance == Instance::Outpost
}

fn stop_at(name: &str, scenario: Scenario, moment: Duration) {
    let control = Control::new();
    let button = control.clone();
    let sim = scenario.at(moment, move |_| button.stop()).start();
    let run = play_with(&bot(name), &sim, control);
    assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
    let late = now(&sim) - moment;
    assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");
}

// Gemstones

const ZHELLIX: ModelId = ModelId(5272);

/// The first NPC of the citadel: its agent comes after the player and 7 heroes.
fn zhellix(world: &World) -> Option<AgentId> {
    Some(AgentId(world.player()?.id.0 + 8))
}

/// A wave every 15 seconds once the player is in the citadel, and then Zhellix walks on.
fn send_waves(world: &mut World, left: u32) {
    let is_there = world
        .log()
        .iter()
        .any(|entry| entry.what == Happened::Arrived(CITADEL));
    let mut left = left;
    if is_there {
        if left == 0 {
            if let Some(id) = zhellix(world) {
                world.put(id, at(-3_600., -2_500.));
            }
            return;
        }
        left -= 1;
        for number in 0..4 {
            let foe = Foe::at(-3_400. + 60. * number as f32, -4_700.);
            world.add_foe(foe.health(200).damage(1).drops(Stuff::gold(5)));
        }
    }
    world.after(ms(15_000), move |world| send_waves(world, left));
}

fn citadel_of(player: Profession) -> Scenario {
    let entrance = Npc::at(6_081., -13_314.).answer(DialogId(0x84), |world: &mut World| {
        world.change_map(CITADEL)
    });
    let gate = Map::outpost(GATE_OF_ANGUISH, at(6_500., -14_500.)).npc(entrance);
    let citadel = Map::explorable(CITADEL, at(-3_400., -6_800.))
        .npc(Npc::at(-3_600., -5_000.).model(ZHELLIX));
    // GWA2_ID.au3: Razah, Gwen, Xandra, Master of Whispers, Dunkoro, Olias, Norgu
    [
        (15, Profession::Mesmer),
        (24, Profession::Mesmer),
        (25, Profession::Ritualist),
        (4, Profession::Necromancer),
        (7, Profession::Monk),
        (14, Profession::Necromancer),
        (1, Profession::Mesmer),
    ]
    .into_iter()
    .fold(Scenario::new(gate).map(citadel), |all, (id, primary)| {
        all.available(HeroId(id), a(primary).damage(60).reach(1_000.))
    })
    .player(a(player).damage(60).reach(1_000.))
}

fn citadel(waves: u32) -> Scenario {
    citadel_of(Profession::Elementalist).at(ms(0), move |world| send_waves(world, waves))
}

#[test]
fn gemstones_defends_zhellix_until_he_goes_on() {
    let sim = play_farm("gemstones", citadel(19));
    assert!(is_in_outpost(&sim));
    assert_eq!(is_dead(&sim), 19 * 4);
    assert_eq!(sim.world(|world| world.gold().carried), 19 * 4 * 5);

    // Every hero has a place of its own. FanFlagHeroes(250): 260 away, or that far to two sides, or further behind
    let flags = sim
        .commands()
        .into_iter()
        .filter_map(|(_, sent)| match sent {
            Command::FlagHero { at: Some(at), .. } => Some(at),
            _ => None,
        });
    let far: Vec<_> = flags
        .map(|flag| flag.distance_to(at(-3_432., -5_564.)))
        .collect();
    assert_eq!(far.len(), 7);
    // The player stands up to 100 away from the spot
    assert!(far.iter().all(|far| (150. ..650.).contains(far)), "{far:?}");
}

#[test]
fn gemstones_is_lost_when_zhellix_dies() {
    let kill = |world: &mut World| {
        if let Some(id) = zhellix(world) {
            world.kill(id);
        }
    };
    let sim = citadel(19).at(ms(150_000), kill).start();
    let run = play_on(&bot("gemstones"), &sim);
    assert!(run.error().contains("Zhellix died"), "{run:?}");
    assert!(now(&sim) < ms(180_000), "{:?}", now(&sim));
    assert!(is_in_outpost(&sim));
}

#[test]
fn gemstones_fails_when_he_does_not_let_the_party_in_or_no_foes_come() {
    let sim = citadel(1).start();
    sim.world(|world| {
        world.lose_next_of(u32::MAX, |command| matches!(command, Command::Dialog(_)));
    });
    let run = play_on(&bot("gemstones"), &sim);
    assert!(run.error().contains("the mission did not begin"), "{run:?}");

    let sim = citadel_of(Profession::Elementalist).start();
    let run = play_on(&bot("gemstones"), &sim);
    assert!(run.error().contains("no foes came"), "{run:?}");
    assert!(now(&sim) < ms(200_000), "{:?}", now(&sim));
    assert!(is_in_outpost(&sim));
}

#[test]
fn gemstones_goes_on_without_the_player_but_not_without_the_party() {
    let died = ms(100_000);
    let sim = play_farm("gemstones", citadel(5).at(died, World::kill_player));
    // The player too
    assert_eq!(is_dead(&sim), 5 * 4 + 1);

    let sim = citadel(5).at(died, World::kill_party).start();
    let run = play_on(&bot("gemstones"), &sim);
    assert!(run.error().contains("so did all heroes"), "{run:?}");
    assert!(now(&sim) < died + ms(30_000), "{:?}", now(&sim));
    assert!(is_in_outpost(&sim));
}

#[test]
fn gemstones_calls_an_ally_again_and_again() {
    // GWA2_ID_Items.au3: ID_LEGIONNAIRE_SUMMONING_CRYSTAL, GWA2_ID_Skills.au3: ID_SUMMONING_SICKNESS
    let stone = Stuff::new(ModelId(37810)).stack(9);
    let stone = stone.effect(SkillId(2886), ms(60_000));
    let sim = citadel(10).carries(stone).start();
    let allowed = Allowed {
        summoning_stone: true,
        ..Allowed::default()
    };
    let run = play_allowing(&bot("gemstones"), allowed, &sim);
    assert_eq!(run.result, Ok(()));
    let left = sim.world(|world| world.carried(ModelId(37810)));
    // 10 waves in 150 seconds
    assert!((5..=6).contains(&left), "{left}");
}

#[test]
fn gemstones_stops_at_once() {
    let length = now(&play_farm("gemstones", citadel(3)));
    for part in 1..12 {
        stop_at("gemstones", citadel(3), length * part / 12);
    }
}

#[test]
fn gemstones_can_be_played_with_the_own_party_and_any_profession() {
    let heroes = [2, 3, 6, 8, 9, 10, 11];
    let start = || {
        let scenario = citadel_of(Profession::Warrior).at(ms(0), |world| send_waves(world, 2));
        let hero = || a(Profession::Warrior).damage(60).reach(1_000.);
        let scenario = heroes
            .iter()
            .fold(scenario, |all, id| all.hero(HeroId(*id), hero()));
        scenario.start()
    };
    let sim = start();
    let variant = Some("Hard mode, own party, only Grail of Might");
    let run = play_variant(&bot("gemstones"), variant, &sim, Control::new());
    assert_eq!(run.result, Ok(()));
    assert!(sim.party().unwrap().hard_mode);
    let kept: Vec<_> = sim
        .party()
        .unwrap()
        .heroes
        .iter()
        .map(|hero| hero.hero.0)
        .collect();
    assert_eq!(kept, heroes);
}

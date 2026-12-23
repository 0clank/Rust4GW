//! The gemstone farms of bots/farms, as in `farms`. The areas behind the Gate of Anguish have the map ID of that outpost, only
//! the citadel has its own.

use std::time::Duration;

use super::farms::*;
use super::*;

const GATE_OF_ANGUISH: MapId = MapId(474);
const CITADEL: MapId = MapId(445);
// GWA2_ID.au3: ID_LIGHTBRINGER_TITLE
const LIGHTBRINGER: TitleId = TitleId(0x14);
const BLESSING: u32 = 0x85;

// GWA2_ID_Skills.au3
const DEATHS_CHARGE: u32 = 952;
const OBSIDIAN_FLESH: u32 = 218;
const METEOR_SHOWER: u32 = 192;
const SHADOW_FORM: u32 = 826;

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

/// The outpost with one exit, and the area behind it with the same map ID.
fn behind_the_gate(exit: Position, arrive: Position, fill: impl FnOnce(Map) -> Map) -> Scenario {
    let gate = Map::outpost(GATE_OF_ANGUISH, at(6_500., -14_500.));
    Scenario::new(gate.exit(exit, GATE_OF_ANGUISH, arrive))
        .map(fill(Map::explorable(GATE_OF_ANGUISH, arrive)))
        .knows(
            SimSkill::damage(DEATHS_CHARGE, 1)
                .jumps()
                .recharge(ms(30_000)),
        )
        .knows(upkept(SHADOW_FORM, 21, 15))
        .knows(upkept(OBSIDIAN_FLESH, 24, 20))
}

/// Presses stop and kills the player at many moments, once each. Gives how many deaths ended a run.
fn interrupt(name: &str, scenario: impl Fn() -> Scenario) -> usize {
    let length = now(&play_farm(name, scenario()));
    let mut deaths = 0;
    for part in 1..10 {
        let moment = length * part / 10;
        stop_at(name, scenario(), moment);

        let sim = scenario().at(moment, World::kill_player).start();
        let run = play_on(&bot(name), &sim);
        if let Err(error) = &run.result {
            deaths += 1;
            assert!(error.to_string().contains("the player died"), "{error}");
            let late = now(&sim) - moment;
            assert!(late < ms(60_000), "{late:?} after dying at {moment:?}");
        }
        assert!(is_in_outpost(&sim), "after dying at {moment:?}");
    }
    deaths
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

// Gemstone Torment

const TORMENT: &str = "gemstone_torment";
const RAVENHEART_GLOOM: Position = at_(16_034., 1_244.);
const CURSE_OF_DARKNESS: ModelId = ModelId(5244);

const fn at_(x: f32, y: f32) -> Position {
    Position::new(x, y)
}

/// The first group south of where the player waits, others in the west that are nearer, and the second group.
fn gloom_with(first: u32, curses: u32) -> Scenario {
    let foe = |x, y| Foe::at(x, y).damage(1).drops(Stuff::gold(10));
    let player = a(Profession::Elementalist);
    behind_the_gate(at_(6_700., -21_250.), RAVENHEART_GLOOM, |map| {
        map.npc(Npc::at(16_457., 1_801.))
            .group(first, foe(10_800., 8_450.))
            .group(3, foe(9_300., 11_000.))
            .group(curses, foe(16_500., 16_000.).model(CURSE_OF_DARKNESS))
            .chest(at(11_300., 13_500.), CHEST, [Stuff::gold(500)])
    })
    .player(player)
    .carries(Stuff::lockpicks(1))
    .knows(
        SimSkill::damage(METEOR_SHOWER, 1_000)
            .around(range::AREA)
            .recharge(ms(30_000)),
    )
}

fn gloom() -> Scenario {
    gloom_with(6, 6)
}

#[test]
fn torment_kills_two_groups_and_leaves_the_others_alone() {
    let sim = play_farm(TORMENT, gloom());
    assert!(is_in_outpost(&sim));
    assert_eq!(is_dead(&sim), 12);
    // With the chest on the way
    assert_eq!(sim.world(|world| world.gold().carried), 12 * 10 + 500);
    assert_eq!(answered(&sim, BLESSING), 1);
    for skill in [DEATHS_CHARGE, METEOR_SHOWER] {
        assert_eq!(when_used(&sim, skill).len(), 2, "{skill}");
    }
    // Never without Obsidian Flesh, which lasts 24 seconds here
    let flesh = when_used(&sim, OBSIDIAN_FLESH);
    assert_eq!(flesh.len(), 3);
    for jump in when_used(&sim, DEATHS_CHARGE) {
        let is_on = |at: &Duration| *at < jump && jump - *at < ms(10_000);
        assert!(flesh.iter().any(is_on), "{jump:?} {flesh:?}");
    }
    // Staff at the start of the run and again on the ways, and the focus for each fight
    let sets = sim
        .commands()
        .into_iter()
        .filter_map(|(_, sent)| match sent {
            Command::ChangeWeaponSet(set) => Some(set.number()),
            _ => None,
        });
    assert_eq!(sets.collect::<Vec<_>>(), [2, 2, 1, 2, 1]);
}

#[test]
fn torment_leaves_out_the_blessing_with_50000_points() {
    let sim = play_farm(TORMENT, gloom().title(LIGHTBRINGER, 50_000));
    assert_eq!(answered(&sim, BLESSING), 0);
}

#[test]
fn torment_fails_when_a_group_is_not_there() {
    let sim = gloom_with(6, 0).start();
    let run = play_on(&bot(TORMENT), &sim);
    assert!(run.error().contains("there are no foes"), "{run:?}");
    assert!(is_in_outpost(&sim));
}

#[test]
fn an_exit_to_another_area_is_noticed() {
    // Ravenheart Gloom is not the only area behind the gate
    let sim = behind_the_gate(at_(6_700., -21_250.), at_(-364., -10_445.), |map| map)
        .player(a(Profession::Elementalist))
        .start();
    let run = play_on(&bot(TORMENT), &sim);
    let error = run.error();
    assert!(
        error.contains("did not lead to Ravenheart Gloom"),
        "{error}"
    );
    assert!(is_in_outpost(&sim));
}

#[test]
fn torment_does_not_begin_with_another_profession() {
    let sim = gloom().player(a(Profession::Monk)).start();
    let run = play_on(&bot(TORMENT), &sim);
    assert!(matches!(run.result, Err(Error::Refused(_))), "{run:?}");
    assert_eq!(sim.commands(), []);
}

#[test]
fn torment_ends_well_when_it_is_interrupted() {
    let deaths = interrupt(TORMENT, gloom);
    assert!(deaths >= 6, "{deaths}");
}

/// Does this as soon as the player is at a point, and then the same with the next one.
fn at_points(world: &mut World, points: &'static [Position], then: fn(&mut World)) {
    let Some((next, rest)) = points.split_first() else {
        return;
    };
    let me = world.player();
    let is_there = me.is_some_and(|me| me.position.distance_to(*next) < 150.);
    if is_there {
        then(world);
    }
    let points = if is_there { rest } else { points };
    world.after(ms(200), move |world| at_points(world, points, then));
}

// Gemstone Stygian

const STYGIAN: &str = "gemstone_stygian";
const STYGIAN_VEIL: Position = at_(-364., -10_445.);
// GWA2_ID_Quests.au3: ID_QUEST_BREACHING_THE_STYGIAN_VEIL
const BREACHING: QuestId = QuestId(742);
const WASTRELS_DEMISE: u32 = 1335;
const CHANNELING: u32 = 38;
const DUST_TRAP: u32 = 457;
const EDGE_OF_EXTINCTION: u32 = 464;
const MARK_OF_PAIN: u32 = 150;
const EBON_STANDARD: u32 = 2233;

/// The stygians run past while the player hides, and stop on the other side.
fn stygians_come(world: &mut World) {
    // Closer to where a ranger lays traps, so that all of them notice the player there
    let is_ranger = world.player().and_then(|me| me.primary) == Some(Profession::Ranger);
    let middle = if is_ranger {
        at(7_700., -10_200.)
    } else {
        at(7_600., -9_050.)
    };
    for number in 0..5 {
        let place = middle.towards(number as f32, 100.);
        let foe = Foe::at(place.x, place.y).damage(1).notices(1_300.);
        world.add_foe(foe.drops(Stuff::gold(10)));
    }
}

fn veil_of(primary: Profession, places: &'static [Position]) -> Scenario {
    let giver = Npc::at(7_188., -9_108.).answer(DialogId(0x82_E601), |world: &mut World| {
        world.take_quest(BREACHING);
    });
    behind_the_gate(at_(-1_100., -20_000.), STYGIAN_VEIL, |map| {
        map.npc(giver).npc(Npc::at(7_309., -8_902.))
    })
    .player(a(primary))
    .available(HeroId(5), a(Profession::Ranger))
    .knows(
        SimSkill::damage(WASTRELS_DEMISE, 1_000)
            .hexes()
            .recharge(ms(4_000)),
    )
    .knows(
        SimSkill::damage(MARK_OF_PAIN, 1)
            .hexes()
            .recharge(ms(20_000)),
    )
    // Used last, when they have come close: it stands for the traps, which the simulated game does not have
    .knows(SimSkill::damage(EBON_STANDARD, 1_000).around(range::LONGBOW))
    .at(ms(0), move |world| at_points(world, places, stygians_come))
}

const HIDING_SPOT: Position = at_(10_871., -7_842.);
const TANK_SPOTS: &[Position] = &[HIDING_SPOT, HIDING_SPOT];
const TRAPPER_SPOTS: &[Position] = &[HIDING_SPOT, at_(9_900., -5_200.)];

fn veil() -> Scenario {
    veil_of(Profession::Mesmer, TANK_SPOTS)
}

/// The second ones come while it waits for the hero.
fn veil_with_traps() -> Scenario {
    veil_of(Profession::Ranger, TRAPPER_SPOTS)
}

#[test]
fn stygians_follow_a_mesmer_or_an_assassin_and_are_killed() {
    for primary in [Profession::Mesmer, Profession::Assassin] {
        let sim = play_farm(STYGIAN, veil_of(primary, TANK_SPOTS));
        assert!(is_in_outpost(&sim));
        assert_eq!(is_dead(&sim), 10);
        assert_eq!(sim.world(|world| world.gold().carried), 100);
        assert_eq!(answered(&sim, BLESSING), 1);
        assert_eq!(when_used(&sim, WASTRELS_DEMISE).len(), 10);
        // Shadow Form comes first in each fight
        let form = when_used(&sim, SHADOW_FORM);
        assert!(form[0] < when_used(&sim, WASTRELS_DEMISE)[0]);
        assert!(form[0] < when_used(&sim, CHANNELING)[0]);
    }
}

#[test]
fn stygians_are_killed_by_a_ranger_with_traps_and_a_hero() {
    let sim = play_farm(STYGIAN, veil_with_traps());
    assert!(is_in_outpost(&sim));
    assert_eq!(is_dead(&sim), 10);
    assert_eq!(sim.world(|world| world.gold().carried), 100);
    assert_eq!(when_used(&sim, EDGE_OF_EXTINCTION).len(), 2);
    let marks = when_used(&sim, MARK_OF_PAIN);
    assert_eq!(marks.len(), 2);
    // About 70 seconds for the traps before each fight
    for mark in marks {
        let traps = when_used(&sim, DUST_TRAP);
        let recent = traps
            .iter()
            .filter(|at| **at < mark && mark - **at < ms(90_000));
        assert!(recent.count() >= 6, "{traps:?} {mark:?}");
    }
}

#[test]
fn stygian_fails_when_no_foes_come() {
    for primary in [Profession::Mesmer, Profession::Ranger] {
        let sim = veil_of(primary, &[]).start();
        let run = play_on(&bot(STYGIAN), &sim);
        assert!(run.error().contains("no stygians"), "{run:?}");
        assert!(is_in_outpost(&sim));
    }
}

#[test]
fn stygian_fails_when_the_quest_is_there_already_or_not_given() {
    let sim = veil()
        .at(ms(0), |world| world.take_quest(BREACHING))
        .start();
    let run = play_on(&bot(STYGIAN), &sim);
    assert!(run.error().contains("in the log already"), "{run:?}");

    let sim = veil().start();
    sim.world(|world| {
        world.lose_next_of(u32::MAX, |command| {
            *command == Command::Dialog(DialogId(0x82_E601))
        });
    });
    let run = play_on(&bot(STYGIAN), &sim);
    assert!(run.result.is_err());
    assert!(is_in_outpost(&sim));
}

#[test]
fn stygian_ends_well_when_it_is_interrupted() {
    assert!(interrupt(STYGIAN, veil) >= 6);
    assert!(interrupt(STYGIAN, veil_with_traps) >= 6);
}

// Gemstone Margonite

const MARGONITE: &str = "gemstone_margonite";
const TORC_QUA: Position = at_(-18_575., -8_833.);
// GWA2_ID_Quests.au3: ID_QUEST_THE_CITY_OF_TORC_QA
const THE_CITY: QuestId = QuestId(751);
const ANCESTORS_VISAGE: u32 = 1054;
const SYMPATHETIC_VISAGE: u32 = 34;
const BLESSED_SIGNET: u32 = 297;
const MARGONITES: u32 = 8;

/// The energy that the Margonites lose is not simulated, so the visages hurt them here. For a ranger they die some time after
/// the hero has used Edge of Extinction, which is for the fight only.
fn city_of(primary: Profession, count: u32) -> Scenario {
    let giver = Npc::at(-17_710., -8_811.).answer(DialogId(0x82_EF01), |world: &mut World| {
        world.take_quest(THE_CITY);
    });
    // GWA2_ID.au3: ID_MARGONITE_ANUR_KI
    let foe = Foe::at(-12_700., -12_100.)
        .model(ModelId(5220))
        .damage(1)
        .notices(1_300.)
        .drops(Stuff::gold(10));
    let visage = |id| {
        SimSkill::damage(id, 200)
            .around(range::AREA)
            .lasts(ms(9_000))
            .recharge(ms(10_000))
    };
    behind_the_gate(at_(11_250., -11_350.), TORC_QUA, |map| {
        let map = map.npc(giver).npc(Npc::at(-17_623., -9_670.));
        if count == 0 {
            map
        } else {
            map.group(count, foe)
        }
    })
    .player(a(primary))
    .available(HeroId(3), a(Profession::Monk))
    // I Am Unstoppable, Shroud of Distress, Great Dwarf Armor, Way of Perfection
    .knows(upkept(2356, 16, 20))
    .knows(upkept(1031, 30, 45))
    .knows(upkept(2220, 20, 25))
    .knows(upkept(1028, 60, 30))
    .knows(visage(ANCESTORS_VISAGE))
    .knows(visage(SYMPATHETIC_VISAGE))
    .at(ms(0), move |world| {
        if primary == Profession::Ranger {
            end_fight_of_ranger(world);
        }
    })
}

fn end_fight_of_ranger(world: &mut World) {
    let is_fight = world.log().iter().any(
        |entry| matches!(entry.what, Happened::SkillUsed { skill, .. } if skill.0 == EDGE_OF_EXTINCTION),
    );
    if is_fight {
        for foe in world.foes() {
            world.kill(foe.id);
        }
    }
    world.after(ms(5_000), end_fight_of_ranger);
}

fn city() -> Scenario {
    city_of(Profession::Assassin, MARGONITES)
}

#[test]
fn margonites_are_gathered_and_killed_by_all_four_professions() {
    for primary in [
        Profession::Assassin,
        Profession::Mesmer,
        Profession::Elementalist,
        Profession::Ranger,
    ] {
        let sim = play_farm(MARGONITE, city_of(primary, MARGONITES));
        assert!(is_in_outpost(&sim));
        assert_eq!(is_dead(&sim), MARGONITES as usize, "{primary:?}");
        let gold = sim.world(|world| world.gold().carried);
        assert_eq!(gold, MARGONITES * 10, "{primary:?}");
        assert_eq!(answered(&sim, BLESSING), 1);
        // CastBondsMargoniteFarm: after each of the four bonds, and at the end
        assert_eq!(when_used(&sim, BLESSED_SIGNET).len(), 5, "{primary:?}");
        assert_eq!(when_used(&sim, EDGE_OF_EXTINCTION).len(), 1, "{primary:?}");

        let uses = |id| !when_used(&sim, id).is_empty();
        let visages = [uses(ANCESTORS_VISAGE), uses(SYMPATHETIC_VISAGE)];
        let (expected, armor) = match primary {
            Profession::Ranger => ([false, false], SHADOW_FORM),
            Profession::Mesmer => ([true, false], SHADOW_FORM),
            Profession::Elementalist => ([true, true], OBSIDIAN_FLESH),
            _ => ([true, true], SHADOW_FORM),
        };
        assert_eq!(visages, expected, "{primary:?}");
        // It lasts 21 seconds here, and has to be on all the time from the first Margonites to the end
        let armor = when_used(&sim, armor);
        assert!(armor.len() >= 5, "{primary:?} {armor:?}");
        let lasts = |pair: &[Duration]| pair[1] - pair[0] < ms(25_000);
        assert!(armor.windows(2).all(lasts), "{primary:?} {armor:?}");
    }
}

#[test]
fn margonite_fails_when_nobody_has_followed() {
    let sim = city_of(Profession::Mesmer, 0).start();
    let run = play_on(&bot(MARGONITE), &sim);
    assert!(run.error().contains("no Margonites"), "{run:?}");
    assert!(is_in_outpost(&sim));
}

#[test]
fn margonite_fails_when_the_monk_dies_on_the_way() {
    // While the player waits for the group far away
    let kill = |world: &mut World| {
        if let Some(monk) = world.heroes().first() {
            world.kill(monk.id);
        }
    };
    let sim = city().at(ms(150_000), kill).start();
    let run = play_on(&bot(MARGONITE), &sim);
    assert!(run.error().contains("the monk hero died"), "{run:?}");
    assert!(is_in_outpost(&sim));
}

#[test]
fn margonite_does_not_begin_without_its_hero() {
    let sim = Scenario::new(Map::outpost(GATE_OF_ANGUISH, at(6_500., -14_500.)))
        .player(a(Profession::Mesmer))
        .start();
    let run = play_on(&bot(MARGONITE), &sim);
    let error = run.error();
    assert!(error.contains("only works with its own heroes"), "{error}");
}

#[test]
fn margonite_ends_well_when_it_is_interrupted() {
    let deaths = interrupt(MARGONITE, city);
    assert!(deaths >= 6, "{deaths}");
}

//! Fissure of Woe of bots/missions, as in `farms`. The way is as long as in the game, the foes on it are few.

use super::farms::*;
use super::froggy::{answers, visits, when_at};
use super::*;

const FOW: &str = "missions/fow";
const WITH_SCROLL: &str = "With a scroll";
// GWA2_ID_Maps.au3
const CHANTRY_OF_SECRETS: MapId = MapId(393);
const TEMPLE_OF_THE_AGES: MapId = MapId(138);
const FISSURE: MapId = MapId(34);
// GWA2_ID_Items.au3: ID_FOW_SCROLL. FoW.au3: ID_FOW_UNHOLY_TEXTS, SHARD_WOLF_MODELID
const SCROLL: ModelId = ModelId(22280);
const TEXTS: ModelId = ModelId(2619);
const WOLF: ModelId = ModelId(2835);
// GWA2_ID_Quests.au3
const DEFEND: u32 = 202;
const ARMY: u32 = 203;
const WAILING_LORD: u32 = 204;
const GRIFFONS: u32 = 205;
const SLAVES: u32 = 206;
const RESTORE: u32 = 207;
const HUNT: u32 = 208;
const FORGEMASTER: u32 = 209;
const STRENGTH: u32 = 211;
const COURAGE: u32 = 212;
const KHOBAY: u32 = 224;

/// What a test changes.
#[derive(Clone, Copy)]
struct Fissure {
    /// What the champion of Balthazar takes.
    fee: u32,
    has_champion: bool,
    champion_at: Position,
    lets_in: bool,
    /// A quest that nobody gives.
    without: Option<u32>,
    has_rastigan: bool,
    door_opens: bool,
}

const GOOD: Fissure = Fissure {
    fee: 0,
    has_champion: true,
    champion_at: Position::new(-9_900., 1_000.),
    lets_in: true,
    without: None,
    has_rastigan: true,
    door_opens: true,
};

pub fn take(quest: u32) -> u32 {
    0x80_0001 | quest << 8
}

pub fn reward(quest: u32) -> u32 {
    0x80_0007 | quest << 8
}

/// Gives a quest that is done after some time, or not by itself.
pub fn gives(npc: Npc, quest: u32, done_after: Option<u64>, without: Option<u32>) -> Npc {
    let id = QuestId(quest);
    npc.answer(DialogId(take(quest)), move |world| {
        if without == Some(quest) {
            return;
        }
        world.take_quest(id);
        if let Some(seconds) = done_after {
            world.after(ms(1_000 * seconds), move |world| world.finish_quest(id));
        }
    })
}

pub fn pays(npc: Npc, quest: u32) -> Npc {
    npc.answer(DialogId(reward(quest)), move |world| {
        world.end_quest(QuestId(quest));
    })
}

impl Fissure {
    fn champion(self, place: Position) -> Npc {
        Npc::at(place.x, place.y).answer(DialogId(0x86), move |world| {
            let mut gold = world.gold();
            gold.carried -= self.fee;
            world.set_gold(gold);
            if self.lets_in {
                world.change_map(FISSURE);
            }
        })
    }

    fn scenario(self) -> Scenario {
        let mut town = Map::outpost(CHANTRY_OF_SECRETS, at(-10_300., 700.));
        if self.has_champion {
            town = town.npc(self.champion(self.champion_at));
        }
        let other = Map::outpost(TEMPLE_OF_THE_AGES, at(-2_700., 18_000.))
            .npc(self.champion(at(-2_400., 18_750.)));
        let gives =
            |npc, quest, done_after: Option<u64>| gives(npc, quest, done_after, self.without);

        let mut rastigan = gives(Npc::at(-15_750., -1_700.), COURAGE, Some(0));
        rastigan = gives(pays(rastigan, COURAGE), WAILING_LORD, None);
        rastigan = pays(pays(rastigan, WAILING_LORD), GRIFFONS);
        let army = pays(gives(Npc::at(-7_400., 11_950.), ARMY, None), ARMY);
        let forge = gives(Npc::at(-7_450., 11_700.), FORGEMASTER, Some(150));
        let mut temple = pays(Npc::at(1_850., -200.), FORGEMASTER);
        temple = pays(gives(temple, DEFEND, Some(60)), DEFEND);
        temple = pays(gives(temple, RESTORE, Some(9)), RESTORE);
        temple = pays(gives(temple, KHOBAY, Some(9)), KHOBAY);
        let strength = pays(gives(Npc::at(150., -1_950.), STRENGTH, Some(9)), STRENGTH);
        let hunt = gives(Npc::at(3_000., -14_850.), HUNT, None);
        let slaves = pays(gives(Npc::at(12_050., 6_500.), SLAVES, Some(30)), SLAVES);
        let griffons = gives(Npc::at(-21_600., 15_050.), GRIFFONS, Some(30));

        let foe = |x, y| Foe::at(x, y).damage(1).health(200);
        let edge = |y| Edge {
            y,
            left: -30_000.,
            right: 30_000.,
        };
        let everywhere = Trapezoid {
            plane: 0,
            top: edge(30_000.),
            bottom: edge(-30_000.),
        };
        let mut map = Map::explorable(FISSURE, at(-21_000., 100.))
            .ground(Ground::drawn(&[""]).trapezoid(everywhere))
            .group(2, foe(-22_000., -2_000.))
            .group(2, foe(-1_800., 14_400.))
            .foe(foe(-13_440., -15_840.).model(WOLF))
            .group(2, foe(18_300., -14_000.))
            .foe(foe(20_800., 8_500.))
            .item(at(2_400., 14_650.), Stuff::new(TEXTS))
            .end_chest(at(-21_500., 15_600.), [Stuff::gold(100)])
            .end_chest(at(-15_650., -2_000.), [Stuff::gold(200)])
            .end_chest(at(1_585., -700.), [Stuff::gold(300)])
            .end_chest(at(1_900., 500.), [Stuff::gold(400)]);
        if self.has_rastigan {
            map = map.npc(rastigan);
        }
        if !self.door_opens {
            map = map.obstacle(at(-15_000., -2_000.), 300.);
        }
        for npc in [army, forge, temple, strength, hunt, slaves, griffons] {
            map = map.npc(npc);
        }
        let hero = Character::new().health(3_000).damage(1);
        let party = (0..3).fold(Scenario::new(town).map(other).map(map), |all, number| {
            all.hero(HeroId([24, 14, 25][number]), hero.clone())
        });
        let fighter = Character::new()
            .professions(Profession::Ranger, None)
            .health(5_000)
            .skill(SimSkill::damage(39, 200).recharge(ms(1_000)));
        party
            .player(fighter)
            .gold(Gold {
                carried: 5_000,
                stored: 0,
            })
            .at(ms(0), |world| {
                when_at(world, FISSURE, at(-21_500., 15_000.), |world| {
                    world.finish_quest(QuestId(WAILING_LORD));
                });
                wait_for_wolf(world);
            })
    }
}

fn wait_for_wolf(world: &mut World) {
    let is_wolf = |foe: &Agent| foe.model == WOLF && foe.is_dead();
    if world.foes().iter().any(is_wolf) {
        world.finish_quest(QuestId(HUNT));
    } else {
        world.after(ms(500), wait_for_wolf);
    }
}

/// Python keeps what it has imported, and the next test has files of its own.
pub fn forget(module: &str) -> String {
    format!("import sys\n\nsys.modules.pop('{module}', None)\n")
}

/// A bot that is entered at a statue or with a scroll, in a week that is one of the Pantheon, or is not.
pub fn in_week(name: &str, is_pantheon: bool) -> (Folder, PathBuf) {
    let folder = Folder::new();
    let source = bot(name);
    let read = |name: &str| fs::read_to_string(source.with_file_name(name)).unwrap();
    let today = "is_pantheon_week(datetime.now(timezone.utc))";
    let realm = read("realm.py");
    assert!(realm.contains(today));
    let answer = if is_pantheon { "True" } else { "False" };
    folder.write("realm.py", &realm.replace(today, answer));
    let stem = source.file_stem().unwrap().to_str().unwrap();
    for (file, imported) in [
        (format!("{stem}.py"), "realm"),
        (format!("{stem}_scroll.py"), stem),
    ] {
        folder.write(&file, &(forget(imported) + &read(&file)));
    }
    let file = format!("{stem}.json");
    let bot = folder.write(&file, &read(&file));
    (folder, bot)
}

fn run(scenario: Scenario) -> (Run, Sim) {
    run_with(scenario, Control::new())
}

fn run_with(scenario: Scenario, control: Control) -> (Run, Sim) {
    let (_folder, bot) = in_week(FOW, true);
    let sim = scenario.start();
    (play_with(&bot, &sim, control), sim)
}

pub fn gold(sim: &Sim) -> u32 {
    sim.world(|world| world.gold().carried)
}

#[test]
fn fow_does_all_quests_and_opens_the_chests() {
    let (run, sim) = run(GOOD.scenario());
    assert_eq!(run.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(run.messages(Level::Warning), [""; 0]);
    assert_eq!(
        visits(&sim),
        [CHANTRY_OF_SECRETS, FISSURE, CHANTRY_OF_SECRETS]
    );
    assert_eq!(is_dead(&sim), 8);
    // FoW.au3: the dialogs of TakeQuest and TakeQuestReward, in their order
    let expected = [
        0x85, 0x86, 0x80D401, 0x80D407, 0x80CC01, 0x80CB01, 0x80CB07, 0x80D101, 0x80D107, 0x80CA01,
        0x80CA07, 0x80CF03, 0x80CF01, 0x80E003, 0x80E001, 0x80D301, 0x80D001, 0x80CE01, 0x80CE07,
        0x80CD01, 0x80CC06, 0x80CC07, 0x80CD07, 0x80CF06, 0x80CF07, 0x80E006, 0x80E007, 0x80D307,
    ];
    assert_eq!(answers(&sim), expected);
    sim.world(|world| {
        // Nobody takes its reward in the original either
        assert_eq!(world.quests(), [QuestId(HUNT)]);
        assert_eq!(world.carried(TEXTS), 1);
        assert_eq!(world.gold().carried, 5_000 + 1_000);
    });
}

#[test]
fn fow_knows_the_pantheon_weeks() {
    let folder = Folder::new();
    let script = fs::read_to_string(bot(FOW).with_file_name("realm.py")).unwrap();
    folder.write("realm.py", &script);
    // Utils.au3: IsPantheonBonusWeek. One week from 2026-08-03 15:00 UTC, and again every nine weeks
    let script = "from datetime import datetime, timezone
import realm

def run(gw):
    for day in [(8, 3, 14), (8, 3, 15), (8, 10, 14), (8, 10, 15), (10, 5, 14), (10, 5, 15), (6, 1, 15), (6, 8, 15)]:
        print(realm.is_pantheon_week(datetime(2026, *day, tzinfo=timezone.utc)))
";
    let run = play_on(
        &folder.bot_with("", &(forget("realm") + script)),
        &scenario(field()).start(),
    );
    assert_eq!(run.result, Ok(()));
    let expected = [
        "False", "True", "True", "False", "False", "True", "True", "False",
    ];
    let said = run.messages(Level::Info);
    let said: Vec<_> = said
        .into_iter()
        .filter(|text| ["True", "False"].contains(text))
        .collect();
    assert_eq!(said, expected);
}

#[test]
fn fow_spends_nothing_when_it_refuses_to_start() {
    // Another week, a champion that does not come, no scroll
    let cases = [
        (false, true, None, "no Pantheon bonus week"),
        (true, false, None, "did not appear"),
        (false, true, Some(WITH_SCROLL), "no Passage Scroll"),
    ];
    for (is_pantheon, has_champion, variant, why) in cases {
        let (_folder, bot) = in_week(FOW, is_pantheon);
        let fissure = Fissure {
            has_champion,
            fee: 1_000,
            ..GOOD
        };
        let sim = fissure.scenario().start();
        let run = play_variant(&bot, variant, &sim, Control::new());
        let Err(Error::Refused(text)) = &run.result else {
            panic!("{why}: {:?}", run.result);
        };
        assert!(text.contains(why), "{text}");
        assert_eq!((gold(&sim), answers(&sim)), (5_000, vec![]));
        assert_eq!(map_of(&sim), CHANTRY_OF_SECRETS);
    }
}

#[test]
fn fow_kneels_until_the_champion_appears() {
    fn wait_for_kneeling(world: &mut World) {
        let is_kneeling = |entry: &Entry| {
            matches!(
                entry.what,
                Happened::Received {
                    command: Command::Kneel,
                    ..
                }
            )
        };
        if world.log().iter().any(is_kneeling) {
            // The first one after the player and three heroes
            let champion = AgentId(world.player().unwrap().id.0 + 4);
            world.put(champion, at(-9_900., 1_000.));
        } else {
            world.after(ms(200), wait_for_kneeling);
        }
    }
    let away = Fissure {
        champion_at: at(-5_000., 5_000.),
        ..GOOD
    };
    let (run, sim) = run(away.scenario().at(ms(0), wait_for_kneeling));
    assert_eq!(run.result, Ok(()));
    let commands = sim.commands().into_iter();
    let kneels = commands.filter(|(_, command)| *command == Command::Kneel);
    assert_eq!(kneels.count(), 1);
}

#[test]
fn fow_stops_repeating_if_the_entry_was_not_free() {
    let fissure = Fissure { fee: 1_000, ..GOOD };
    let (run, sim) = run(fissure.scenario());
    let refused = matches!(&run.result, Err(Error::Refused(text)) if text.contains("1 platinum"));
    assert!(refused, "{:?}", run.result);
    assert_eq!(gold(&sim), 4_000);
}

#[test]
fn fow_fails_when_the_champion_does_not_let_it_in() {
    let fissure = Fissure {
        lets_in: false,
        ..GOOD
    };
    let (run, sim) = run(fissure.scenario());
    let error = run.error();
    assert!(error.contains("could not enter"), "{error}");
    assert_eq!(gold(&sim), 5_000);
}

/// Goes in with a scroll, and stops in the Fissure.
#[test]
fn fow_uses_one_scroll_in_any_week_and_from_both_outposts() {
    fn wait_for_scroll(world: &mut World) {
        if world.carried(SCROLL) < 2 {
            world.change_map(FISSURE);
        } else {
            world.after(ms(100), wait_for_scroll);
        }
    }
    let both = "With a scroll, from the Temple of the Ages";
    for (variant, outpost) in [
        (WITH_SCROLL, CHANTRY_OF_SECRETS),
        (both, TEMPLE_OF_THE_AGES),
    ] {
        let control = Control::new();
        let button = control.clone();
        let scenario =
            GOOD.scenario()
                .carries(Stuff::new(SCROLL).stack(2))
                .at(ms(0), move |world| {
                    wait_for_scroll(world);
                    when_at(world, FISSURE, at(-21_000., 1_500.), move |_| button.stop());
                });
        let (_folder, bot) = in_week(FOW, false);
        let sim = scenario.start();
        let run = play_variant(&bot, Some(variant), &sim, control);
        assert_eq!(run.result, Err(Error::Stopped));
        assert_eq!(visits(&sim)[visits(&sim).len() - 2..], [outpost, FISSURE]);
        let left = sim.world(|world| world.carried(SCROLL));
        assert_eq!((left, gold(&sim), answers(&sim)), (1, 5_000, vec![]));
    }
}

#[test]
fn fow_does_not_use_a_second_scroll_when_the_first_leads_nowhere() {
    let sim = GOOD.scenario().carries(Stuff::new(SCROLL).stack(2)).start();
    let run = play_variant(&bot(FOW), Some(WITH_SCROLL), &sim, Control::new());
    let refused = matches!(&run.result, Err(Error::Refused(text)) if text.contains("did not lead"));
    assert!(refused, "{:?}", run.result);
    assert_eq!(sim.world(|world| world.carried(SCROLL)), 1);
}

#[test]
fn fow_enters_from_the_temple_of_the_ages_too() {
    let control = Control::new();
    let button = control.clone();
    let scenario = GOOD.scenario().at(ms(0), move |world| {
        when_at(world, FISSURE, at(-21_000., 1_500.), move |_| button.stop());
    });
    let (_folder, bot) = in_week(FOW, true);
    let sim = scenario.start();
    let run = play_variant(&bot, Some("From the Temple of the Ages"), &sim, control);
    assert_eq!(run.result, Err(Error::Stopped));
    assert_eq!(answers(&sim), [0x85, 0x86]);
    assert!(visits(&sim).ends_with(&[TEMPLE_OF_THE_AGES, FISSURE]));
}

#[test]
fn fow_uses_its_consumables_only_if_the_user_permits_them() {
    let names = [
        "HONEYCOMB",
        "SLICE_OF_PUMPKIN_PIE",
        "LEGIONNAIRE_SUMMONING_CRYSTAL",
    ];
    let models = names.map(|name| gw_data::ITEMS.id(name).unwrap());
    // Two honeycombs at the start, one pie and one stone in the first part
    for (is_allowed, expected) in [(true, [7, 8, 8]), (false, [9, 9, 9])] {
        let control = Control::new();
        let button = control.clone();
        // GWA2_ID_Skills.au3: PIE_INDUCED_ECSTASY, SUMMONING_SICKNESS
        let long = |model, effect| {
            Stuff::new(model)
                .stack(9)
                .effect(SkillId(effect), ms(1_800_000))
        };
        let scenario = GOOD
            .scenario()
            .carries(Stuff::new(models[0]).stack(9).raises_morale(5, true))
            .carries(long(models[1], 2649))
            .carries(long(models[2], 2886))
            .at(ms(0), move |world| {
                when_at(world, FISSURE, at(-22_000., -6_000.), move |_| {
                    button.stop();
                });
            });
        let (_folder, bot) = in_week(FOW, true);
        let sim = scenario.start();
        let allowed = Allowed {
            conset: is_allowed,
            summoning_stone: is_allowed,
            other: is_allowed,
            ..Allowed::default()
        };
        let run = play_choosing(&bot, None, allowed, &sim, control);
        assert_eq!(run.result, Err(Error::Stopped));
        let left = models.map(|model| sim.world(|world| world.carried(model)));
        assert_eq!(left, expected);
    }
}

#[test]
fn fow_is_over_after_a_wipe() {
    // On the way, while waiting for quests, and during the pull
    let places = [
        at(-19_000., -4_000.),
        at(1_850., -200.),
        at(12_000., 6_600.),
        at(-20_500., 14_200.),
    ];
    for place in places {
        let scenario = GOOD.scenario().at(ms(0), move |world| {
            when_at(world, FISSURE, place, World::kill_party);
        });
        let (run, sim) = run(scenario);
        let error = run.error();
        assert!(error.contains("the party was wiped"), "{place:?}: {error}");
        assert_eq!(map_of(&sim), CHANTRY_OF_SECRETS);
        assert_eq!(visits(&sim).len(), 3);
    }
}

#[test]
fn fow_goes_on_when_a_hero_revives_the_player() {
    // GWA2_ID_Skills.au3: ID_REBIRTH
    let healer = Character::new()
        .health(3_000)
        .damage(1)
        .skill(SimSkill::revive(306).recharge(ms(3_000)));
    let scenario = GOOD.scenario().hero(HeroId(4), healer).at(ms(0), |world| {
        for place in [at(-19_000., -4_000.), at(-20_500., 14_200.)] {
            when_at(world, FISSURE, place, World::kill_player);
        }
    });
    let (run, sim) = run(scenario);
    assert_eq!(run.result, Ok(()), "after {:?}", now(&sim));
    assert_eq!(is_dead(&sim), 8 + 2);
    assert_eq!(gold(&sim), 6_000);
}

#[test]
fn fow_knows_a_quest_that_is_taken_already() {
    let control = Control::new();
    let button = control.clone();
    let scenario = GOOD.scenario().at(ms(0), move |world| {
        world.take_quest(QuestId(WAILING_LORD));
        when_at(world, FISSURE, at(-9_500., -6_000.), move |_| button.stop());
    });
    let (run, sim) = run_with(scenario, control);
    assert_eq!(run.result, Err(Error::Stopped));
    assert_eq!(answers(&sim), [0x85, 0x86, take(COURAGE), reward(COURAGE)]);
}

#[test]
fn fow_names_the_quest_without_which_it_cannot_go_on() {
    let fissure = Fissure {
        without: Some(FORGEMASTER),
        ..GOOD
    };
    let (run, sim) = run(fissure.scenario());
    let error = run.error();
    let expected = "the quest The Eternal Forgemaster is not in the log";
    assert!(error.contains(expected), "{error}");
    assert_eq!(map_of(&sim), CHANTRY_OF_SECRETS);
}

#[test]
fn fow_goes_on_without_a_quest_that_is_not_needed() {
    let fissure = Fissure {
        without: Some(SLAVES),
        ..GOOD
    };
    let (run, sim) = run(fissure.scenario());
    assert_eq!(run.result, Ok(()));
    let warnings = run.messages(Level::Warning);
    let expected = "Could not take the quest Slaves Of Menzies";
    assert!(warnings[0].contains(expected), "{warnings:?}");
    assert_eq!(gold(&sim), 6_000);
}

#[test]
fn fow_names_the_npc_that_is_not_there() {
    let fissure = Fissure {
        has_rastigan: false,
        ..GOOD
    };
    let (run, _) = run(fissure.scenario());
    // His quest is the one that is missing in the end
    let error = run.error();
    assert!(
        error.contains("The Wailing Lord is not in the log"),
        "{error}"
    );
    let warnings = run.messages(Level::Warning);
    assert!(warnings[0].contains("there is no such NPC"), "{warnings:?}");
}

#[test]
fn fow_does_not_wait_for_ever_for_the_door() {
    let fissure = Fissure {
        door_opens: false,
        ..GOOD
    };
    let (run, sim) = run(fissure.scenario());
    let error = run.error();
    assert!(error.contains("door of the Tower of Courage"), "{error}");
    assert_eq!(map_of(&sim), CHANTRY_OF_SECRETS);
}

#[test]
fn fow_stops_at_once() {
    let (whole, sim) = run(GOOD.scenario());
    assert_eq!(whole.result, Ok(()));
    let length = now(&sim);
    for part in 1..8 {
        let moment = length * part / 8;
        let control = Control::new();
        let button = control.clone();
        let scenario = GOOD.scenario().at(moment, move |_| button.stop());
        let (run, sim) = run_with(scenario, control);
        assert_eq!(run.result, Err(Error::Stopped), "stop at {moment:?}");
        let late = now(&sim) - moment;
        assert!(late < ms(1_000), "went on for {late:?} after {moment:?}");
    }
}

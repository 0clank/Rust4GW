//! Plays campaigns on the simulated game: steps one after the other, with tries, checkpoints and progress.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::*;
use gw_api::travel::Districts;
use gw_core::*;
use gw_json::classes::Classes;
use gw_json::teams::Teams;
use gw_json::{
    Campaign, CampaignBot, CampaignChoices, Choices, JsonBot, ProgressFile, Story, Then, read_file,
};
use gw_sim::quest::{Part, Person, Reward, Task};
use gw_sim::*;

// GWA2_ID_Maps.au3: ID_CAVALON, ID_ASPENWOOD_GATE_LUXON, ID_MOUNT_QINKAI
const TOWN: MapId = MapId(193);
const GATE: MapId = MapId(389);
const FIELD: MapId = MapId(200);

const WHO: &str = "Test One";

/// Files of a campaign and the progress, in a folder of its own.
struct Folder(PathBuf);

impl Folder {
    /// Each step is a name and its actions.
    fn new(name: &str, steps: &[(&str, &[&str])]) -> Self {
        let folder = format!("gw-json-campaign-{name}-{}", std::process::id());
        let folder = Self(std::env::temp_dir().join(folder));
        let _ = std::fs::remove_dir_all(&folder.0);
        std::fs::create_dir_all(folder.0.join("campaign")).unwrap();
        for (name, actions) in steps {
            let text = format!(
                r#"{{"format": "BotsHub campaign step", "start": "ASPENWOOD_GATE_LUXON", "actions": [{}]}}"#,
                actions.join(", ")
            );
            std::fs::write(folder.step(name), text).unwrap();
        }
        folder
    }

    /// Another step of the same campaign, with these fields.
    fn and(self, name: &str, fields: &str) -> Self {
        let text = format!(r#"{{"format": "BotsHub campaign step", {fields}}}"#);
        std::fs::write(self.step(name), text).unwrap();
        self
    }

    /// A bot that begins at the gate, in a folder next to the campaign.
    fn and_bot(self, actions: &[&str]) -> Self {
        self.and_bot_with("", actions)
    }

    /// The same for a mission of the story.
    fn and_mission(self, actions: &[&str]) -> Self {
        let story = r#""story": {"campaign": "Eye of the North", "place": 1}, "#;
        self.and_bot_with(story, actions)
    }

    fn and_bot_with(self, fields: &str, actions: &[&str]) -> Self {
        let text = format!(
            r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Missions", "duration": 5,
                "start": "ASPENWOOD_GATE_LUXON", {fields}"actions": [{}]}}"#,
            actions.join(", ")
        );
        std::fs::write(self.0.join("mission.json"), text).unwrap();
        self
    }

    fn step(&self, name: &str) -> PathBuf {
        self.0.join(format!("campaign/{name}.json"))
    }

    fn progress(&self) -> ProgressFile {
        ProgressFile::new(self.0.join("conf/campaign_progress.ini"))
    }

    /// The file as the original would read it, one line after the other.
    fn progress_lines(&self) -> Vec<String> {
        let bytes = std::fs::read(self.progress().path()).unwrap();
        assert_eq!(bytes[..2], [0xFF, 0xFE]);
        let (units, _) = bytes[2..].as_chunks::<2>();
        let units: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
        let text = String::from_utf16(&units).unwrap();
        text.lines().map(str::to_owned).collect()
    }

    fn write_progress(&self, text: &str) {
        std::fs::create_dir_all(self.0.join("conf")).unwrap();
        std::fs::write(self.progress().path(), text).unwrap();
    }

    fn bot(&self) -> CampaignBot {
        self.bot_until(None)
    }

    fn bot_until(&self, last: Option<u32>) -> CampaignBot {
        self.bot_with(CampaignChoices {
            last,
            ..self.choices()
        })
    }

    fn bot_with(&self, choices: CampaignChoices) -> CampaignBot {
        let files = std::fs::read_dir(self.0.join("campaign")).unwrap();
        let mut campaigns = Campaign::all_of(files.map(|file| file.unwrap().path()));
        CampaignBot::new(campaigns.remove(0), choices, june()).unwrap()
    }

    fn choices(&self) -> CampaignChoices {
        CampaignChoices {
            user: Choices::new(Districts::Europe, Difficulty::Normal),
            character: WHO.into(),
            side: None,
            last: None,
            then: Then::default(),
            progress: self.progress(),
            local_time: || "2026-12-23 20:15".into(),
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const EXIT: &str = r#"{"do": "exit", "at": [2900, 500], "map": "MOUNT_QINKAI"}"#;
const BACK: &str = r#"{"do": "exit", "at": [2900, 500], "map": "CAVALON"}"#;
const ROUTE: &str = r#"{"do": "route", "points": [[1500, 500]]}"#;
/// What a step says that leaves everything to the bot next to the campaign.
const BY_BOT: &str = r#""bot": "../mission.json""#;

/// 15 by 5 squares.
fn ground() -> Ground {
    Ground::drawn(&["###############"; 5])
}

fn start() -> Position {
    at(500.0, 500.0)
}

fn town() -> Map {
    Map::outpost(TOWN, start()).ground(ground())
}

fn gate() -> Map {
    let gate = Map::outpost(GATE, start()).ground(ground());
    gate.exit(at(2_900.0, 500.0), FIELD, start())
}

/// Leads on to the town.
fn field() -> Map {
    let field = Map::explorable(FIELD, start()).ground(ground());
    field.exit(at(2_900.0, 500.0), TOWN, start())
}

fn scenario(field: Map) -> Scenario {
    let player = Character::new()
        .professions(Profession::Mesmer, None)
        .skill(SimSkill::damage(100, 150));
    Scenario::new(gate()).map(town()).map(field).player(player)
}

fn travels(sim: &Sim, to: MapId) -> usize {
    count(
        sim,
        |command| matches!(command, Command::Travel { map, .. } if *map == to),
    )
}

#[test]
fn plays_the_steps_in_order_and_notes_them_as_the_original_does() {
    let folder = Folder::new(
        "order",
        &[
            ("0002_EotN_All_Second", &[EXIT]),
            ("0001_EotN_All_First", &[EXIT, ROUTE]),
            ("0003_EotN_Warrior_Not for a Mesmer", &[ROUTE]),
        ],
    );
    let sim = scenario(field()).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(arrivals(&sim, FIELD).len(), 2);
    // RecordedBots.au3: CampaignPlay
    let expected = [
        "[Test One | EotN]",
        "profession=5",
        "checkpoint=",
        "0001_EotN_All_First.json=2026-12-23 20:15",
        "start=0",
        "0002_EotN_All_Second.json=2026-12-23 20:15",
    ];
    assert_eq!(folder.progress_lines(), expected);
}

#[test]
fn stops_after_the_step_that_the_user_chose() {
    let folder = Folder::new(
        "last",
        &[
            ("0001_EotN_All_First", &[ROUTE]),
            ("0002_EotN_Warrior_Not for a Mesmer", &[ROUTE]),
            ("0003_EotN_All_Third", &[EXIT]),
        ],
    );
    let start = || folder.progress().read(WHO, "EotN").unwrap().start();
    let sim = scenario(field()).start();
    assert_eq!(play(&folder.bot_until(Some(2)), &sim).result, Ok(()));
    assert_eq!((arrivals(&sim, FIELD).len(), start()), (0, 3));
    // It is behind already
    let played = play(&folder.bot_until(Some(2)), &sim);
    assert!(played.error().contains("comes before"));
    assert_eq!(start(), 3);
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!((arrivals(&sim, FIELD).len(), start()), (1, 0));
}

#[test]
fn a_cinematic_in_the_middle_of_a_step_is_skipped() {
    let folder = Folder::new("cinematic", &[("0001_EotN_All_First", &[EXIT, ROUTE])]);
    let sim = scenario(field()).start();
    sim.world(|world| {
        // While the player walks to the point
        world.after(ms(17_000), |world| world.play_cinematic(ms(60_000)));
    });
    let played = play(&folder.bot(), &sim);
    assert_eq!(played.result, Ok(()));
    assert!(count(&sim, |c| *c == Command::SkipCinematic) > 0);
    assert!(played.took < ms(45_000), "{:?}", played.took);
}

#[test]
fn a_step_that_fails_three_times_is_the_one_to_go_on_with() {
    let nobody = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x84"]}"#;
    let folder = Folder::new(
        "fails",
        &[
            ("0001_EotN_All_First", &[ROUTE]),
            ("0002_EotN_All_Second", &[EXIT, nobody]),
        ],
    );
    let sim = scenario(field()).start();
    let played = play(&folder.bot(), &sim);
    let error = played.error();
    assert!(error.contains("0002 · Second"), "{error}");
    assert!(error.contains("action 2 (talk)"), "{error}");
    assert_eq!(arrivals(&sim, FIELD).len(), 3);
    assert_eq!(played.warnings_with("Starting the step over"), 2);
    let progress = folder.progress().read(WHO, "EotN").unwrap();
    assert_eq!(progress.start(), 2);
    assert!(progress.is_done(&folder.step("0001_EotN_All_First")));
    assert!(!progress.is_done(&folder.step("0002_EotN_All_Second")));
}

#[test]
fn goes_on_from_the_last_outpost_that_was_reached() {
    // At the first try, the way ends in the town
    let nobody = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x84"]}"#;
    let steps: [(&str, &[&str]); 1] = [("0001_EotN_All_First", &[EXIT, BACK, nobody])];
    let folder = Folder::new("checkpoint", &steps);
    let sim = scenario(field()).start();
    assert!(play(&folder.bot(), &sim).result.is_err());
    // The other tries begin in the town
    assert_eq!(arrivals(&sim, FIELD).len(), 1);
    let expected = "checkpoint=0001_EotN_All_First.json|2|193|3".to_owned();
    assert!(folder.progress_lines().contains(&expected));

    // Another day, with the NPC there
    let npc = Npc::at(1_500.0, 500.0).answer(DialogId(0x84), |_| {});
    let there = town().npc(npc);
    let sim = Scenario::new(gate())
        .map(there)
        .player(Character::new().professions(Profession::Mesmer, None))
        .start();
    let played = play(&folder.bot(), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [3]);
    assert_eq!(travels(&sim, TOWN), 1);
}

#[test]
fn a_file_of_the_original_tells_where_to_go_on() {
    let folder = Folder::new(
        "resume",
        &[
            ("0001_EotN_All_First", &[EXIT]),
            ("0002_EotN_All_Second", &[EXIT, BACK, ROUTE]),
        ],
    );
    folder.write_progress(
        "[Test One | EotN]\r\nstart=2\r\ncheckpoint=0002_EotN_All_Second.json|2|193|3\r\n",
    );
    let sim = scenario(field()).start();
    let played = play(&folder.bot(), &sim);
    assert_eq!(played.numbers(), [3]);
    assert_eq!(arrivals(&sim, FIELD), []);
}

#[test]
fn a_mission_that_leads_to_the_town_is_done_only_if_the_party_lived() {
    let wait = r#"{"do": "wait", "seconds": 60}"#;
    let end = r#"{"do": "wait_map", "map": "CAVALON"}"#;
    for (is_wiped, arrivals_there, by_bot) in [
        (false, 1, false),
        (true, 3, false),
        (false, 1, true),
        // It has more tries than a written step
        (true, 20, true),
    ] {
        let name = format!("mission-{is_wiped}-{by_bot}");
        let actions = [EXIT, wait, end];
        let folder = match by_bot {
            true => Folder::new(&name, &[])
                .and("0001_EotN_All_Mission", BY_BOT)
                .and_mission(&actions),
            false => Folder::new(&name, &[("0001_EotN_All_Mission", &actions)]),
        };
        let sim = scenario(field()).start();
        // As the game does it, each time
        for try_number in 0..20 {
            sim.world(|world| {
                world.after(ms(60_000 + 90_000 * try_number), move |world| {
                    if is_wiped {
                        world.kill_party();
                    }
                    world.after(ms(4_000), |world| world.change_map(TOWN));
                });
            });
        }
        let played = play(&folder.bot(), &sim);
        assert_eq!(played.result.is_err(), is_wiped);
        if is_wiped {
            assert!(played.error().contains("wiped"), "{}", played.error());
        }
        assert_eq!(arrivals(&sim, FIELD).len(), arrivals_there);
    }
}

/// Somebody who had to live is dead: the player lives, but nothing goes on there.
#[test]
fn a_lost_mission_is_begun_anew_from_its_outpost() {
    let here = r#"{"do": "route", "here": "MOUNT_QINKAI", "points": [[1500, 500]]}"#;
    let wait = r#"{"do": "wait", "seconds": 60}"#;
    let folder = Folder::new("lost-mission", &[])
        .and("0001_EotN_All_Mission", BY_BOT)
        .and_mission(&[EXIT, here, wait]);
    let sim = scenario(field()).start();
    sim.world(|world| world.after(ms(50_000), |world| world.defeat_party()));
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(arrivals(&sim, FIELD).len(), 2);
}

#[test]
fn a_talk_that_the_quest_needs_ends_the_campaign_when_nothing_works() {
    let talk = r#"{"do": "talk", "note": "Take it", "at": [1500, 500], "dialogs": ["0x833E01"]}"#;
    let folder = Folder::new("cancelled", &[("0001_EotN_All_First", &[EXIT, talk])]);
    let shop = DialogId(0x7F);
    let npc = Npc::at(1_500.0, 500.0)
        .answer(shop, |_| {})
        .text(shop, "What do you sell?");
    let sim = scenario(field().npc(npc)).start();
    let played = play(&folder.bot(), &sim);
    assert!(played.error().contains("no dialog worked: Take it"));
    // Starting over would lead to the same place
    assert_eq!(arrivals(&sim, FIELD).len(), 1);
    assert_eq!(played.warnings_with("What do you sell?"), 1);
}

/// Somebody whose place nobody has written down. Two others are nearer.
#[test]
fn a_talk_finds_somebody_by_name() {
    let quest = QuestId(0x33E);
    let answer = DialogId(0x83_3E01);
    let field = || {
        let other = |x| Npc::at(x, 500.0).name("Guardsman Chow");
        field().npc(other(700.0)).npc(other(900.0))
    };
    let talk = r#"{"do": "talk", "name": "mhenlo", "dialogs": ["0x833E01"]}"#;
    let folder = Folder::new("by-name", &[("0001_EotN_All_First", &[EXIT, talk])]);
    let mhenlo = Npc::at(2_000.0, 500.0).name("Brother Mhenlo");
    let mhenlo = mhenlo.answer(answer, move |world| world.take_quest(quest));
    let sim = scenario(field().npc(mhenlo)).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(sim.world(|world| world.quests()), [quest]);

    // Nobody else is asked instead
    let sim = scenario(field()).start();
    let played = play(&folder.bot(), &sim);
    assert!(
        played.error().contains("somebody called mhenlo"),
        "{}",
        played.error()
    );
}

/// The program was closed in the middle of a step, and it begins again from its start.
#[test]
fn quests_that_are_taken_and_rewards_that_were_had_do_not_stop_a_step_that_is_played_again() {
    // GWA2_ID_Quests.au3: ID_QUEST_JOURNEY_TO_THE_MASTER and ID_QUEST_THE_ROAD_LESS_TRAVELED
    let (first, second) = (QuestId(341), QuestId(342));
    let answer = |quest: QuestId, step| DialogId(0x80_0000 | quest.0 << 8 | step);
    let talk = r#"{"do": "talk", "at": [1000, 900], "dialogs": [{"reward": "JOURNEY_TO_THE_MASTER"}, {"take": "THE_ROAD_LESS_TRAVELED"}]}"#;
    let npc = || {
        Npc::at(1_000.0, 900.0)
            .answer(answer(first, 7), move |world| world.end_quest(first))
            .answer(answer(second, 1), move |world| world.take_quest(second))
    };
    // What is in the log, and how many answers are given
    for (log, answers) in [(vec![first], 2), (vec![QuestId(5)], 1), (vec![second], 0)] {
        let folder = Folder::new("again", &[("0001_Factions_All_First", &[EXIT, talk])]);
        let sim = scenario(field().npc(npc())).start();
        sim.world(|world| log.iter().for_each(|quest| world.take_quest(*quest)));
        assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
        let given = count(&sim, |command| matches!(command, Command::Dialog(_)));
        assert_eq!(given, answers);
        assert!(sim.world(|world| world.quests()).contains(&second));
    }
}

#[test]
fn a_wrong_dialog_is_replaced_by_the_quest_that_is_offered() {
    let talk = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x833E01"]}"#;
    let folder = Folder::new("replaced", &[("0001_EotN_All_First", &[EXIT, talk])]);
    let other = DialogId(0x83_4001);
    let npc = Npc::at(1_500.0, 500.0).answer(other, |world| world.take_quest(QuestId(0x340)));
    let sim = scenario(field().npc(npc)).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
}

#[test]
fn a_talk_that_was_had_already_does_not_stop_a_step_that_starts_over() {
    let talk = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x833E01"]}"#;
    let way = r#"{"do": "run", "points": [[1500, 900], [900, 900]]}"#;
    let folder = Folder::new("again", &[("0001_EotN_All_First", &[talk, EXIT, way])]);
    // The quest can be taken once. The log is empty again later, as after going on with it elsewhere
    let quest = QuestId(0x33E);
    let npc = Npc::at(1_500.0, 500.0).answer(DialogId(0x83_3E01), move |world| {
        if world.now() < ms(30_000) {
            world.take_quest(quest);
            world.after(ms(5_000), move |world| world.end_quest(quest));
        }
    });
    let gate = gate().npc(npc);
    let sim = Scenario::new(gate)
        .map(field())
        .player(Character::new().professions(Profession::Mesmer, None))
        .start();
    // The first try ends in the field
    sim.world(|world| {
        world.after(ms(18_000), |world| {
            world.kill_party();
            world.after(ms(3_000), |world| world.change_map(GATE));
        });
    });
    let played = play(&folder.bot(), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(arrivals(&sim, FIELD).len(), 2, "the first try has to fail");
}

#[test]
fn a_talk_about_two_quests_that_are_both_over_does_not_stop_a_step_that_starts_over() {
    // GWA2_ID_Quests.au3: ID_QUEST_JOURNEY_TO_THE_MASTER and ID_QUEST_THE_ROAD_LESS_TRAVELED
    let (earlier, quest) = (QuestId(341), QuestId(342));
    let person = |map, name: &str| Person {
        map,
        name: name.to_owned(),
    };
    let task = |id, from, to, place| Task {
        id,
        name: format!("Quest {}", id.0),
        from: Some(from),
        needs: vec![],
        teaches: vec![],
        parts: vec![],
        together: None,
        to: Some((to, vec![place])),
        gives: Reward::default(),
    };
    let (togo, pe_wan) = (|| person(GATE, "Togo"), || person(FIELD, "Pe Wan"));
    let (here, there) = (at(1_500.0, 500.0), at(1_000.0, 900.0));
    let first = r#"{"do": "talk", "at": [1500, 500], "dialogs": [{"reward": "JOURNEY_TO_THE_MASTER"}, {"take": "THE_ROAD_LESS_TRAVELED"}]}"#;
    let second =
        r#"{"do": "talk", "at": [1000, 900], "dialogs": [{"reward": "THE_ROAD_LESS_TRAVELED"}]}"#;
    let way = r#"{"do": "run", "points": [[2000, 900], [900, 100]]}"#;
    let folder = Folder::new(
        "both",
        &[("0001_Factions_All_First", &[first, EXIT, second, way])],
    );
    let sim = Scenario::new(gate().npc(Npc::at(here.x, here.y).name("Togo")))
        .map(field().npc(Npc::at(there.x, there.y).name("Pe Wan")))
        .player(Character::new().professions(Profession::Mesmer, None))
        .quest(task(earlier, togo(), togo(), (GATE, here)))
        .quest(task(quest, togo(), pe_wan(), (FIELD, there)))
        .start();
    sim.world(|world| {
        world.begin_quest(earlier);
        // An empty log says nothing
        world.take_quest(QuestId(5));
        // The first try ends behind the second talk
        world.after(ms(30_000), |world| {
            assert_eq!(world.quests(), [QuestId(5)]);
            world.kill_party();
            world.after(ms(3_000), |world| world.change_map(GATE));
        });
    });
    let played = play(&folder.bot(), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(arrivals(&sim, FIELD).len(), 2, "the first try has to fail");
}

#[test]
fn only_the_last_try_goes_back_to_the_outpost_from_the_field() {
    // The foes that are dead by then stay dead, but a party that always loses needs to begin anew
    let here = r#"{"do": "route", "points": [[1500, 500]], "here": "MOUNT_QINKAI"}"#;
    let nobody = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x84"]}"#;
    let folder = Folder::new("back", &[("0001_EotN_All_First", &[EXIT, here, nobody])]);
    let sim = scenario(field()).start();
    let played = play(&folder.bot(), &sim);
    assert!(played.error().contains("action 3 (talk)"));
    assert_eq!(played.numbers(), [1, 2, 3, 2, 3, 1, 2, 3]);
}

/// Somebody who had to live is dead, as Master Togo in the Shenzun Tunnels, and comes back with the next visit.
#[test]
fn a_quest_that_does_not_go_on_begins_anew_from_the_outpost() {
    // GWA2_ID_Quests.au3: ID_QUEST_JOURNEY_TO_THE_MASTER
    let quest = QuestId(341);
    let follow = r#"{"do": "quest", "quest": "JOURNEY_TO_THE_MASTER", "seconds": 1800, "here": "MOUNT_QINKAI"}"#;
    let folder = Folder::new("stuck", &[("0001_EotN_All_First", &[EXIT, follow])]);
    let silent = Npc::at(1_500.0, 600.0);
    let sim = scenario(field().npc(silent)).start();
    sim.world(|world| {
        world.take_quest(quest);
        world.mark_quest(quest, FIELD, at(1_500.0, 500.0));
    });
    let played = play(&folder.bot(), &sim);
    assert!(played.error().contains("does not go on"));
    assert_eq!(played.numbers(), [1, 2, 1, 2, 1, 2]);
}

#[test]
fn the_story_goes_on_without_a_side_step_that_fails() {
    let nobody = r#"{"do": "talk", "name": "Mhenlo", "dialogs": ["0x833E01"]}"#;
    let fields = |key: &str| {
        format!(r#"{key}"start": "ASPENWOOD_GATE_LUXON", "actions": [{EXIT}, {nobody}]"#)
    };
    for (name, key, goes_on) in [
        ("can-fail", r#""can_fail": true, "#, true),
        ("extra", r#""only_with": "quick_heroes", "#, true),
        ("story", "", false),
    ] {
        let folder = Folder::new(
            &format!("fails-{name}"),
            &[("0002_Factions_All_Next", &[EXIT])],
        )
        .and("0001_Factions_All_Side", &fields(key));
        let sim = scenario(field()).start();
        let played = play(&grows(&folder, |_| {}), &sim);
        assert_eq!(
            played.result.is_ok(),
            goes_on,
            "{name}: {:?}",
            played.result
        );
        let progress = folder.progress().read(WHO, "Factions").unwrap();
        let is_done = |step| progress.is_done(&folder.step(step));
        assert!(!is_done("0001_Factions_All_Side"), "{name}");
        assert_eq!(is_done("0002_Factions_All_Next"), goes_on, "{name}");
    }
}

#[test]
fn begins_with_the_action_for_the_area_where_the_player_is() {
    let here = r#"{"do": "route", "points": [[1500, 500]], "here": "MOUNT_QINKAI"}"#;
    let folder = Folder::new("here", &[("0001_EotN_All_First", &[EXIT, here, BACK])]);
    let sim = Scenario::new(field())
        .map(town())
        .player(Character::new().professions(Profession::Mesmer, None))
        .start();
    let played = play(&folder.bot(), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [2, 3]);
}

/// The marker of a quest leads through the gate that the step would open next.
#[test]
fn a_quest_that_has_led_to_the_next_map_already_is_gone_on_with_there() {
    // GWA2_ID_Quests.au3: ID_QUEST_JOURNEY_TO_THE_MASTER
    let quest = QuestId(341);
    let person = |map| Person {
        map,
        name: "Togo".to_owned(),
    };
    let task = Task {
        id: quest,
        name: "Journey to the Master".to_owned(),
        from: Some(person(GATE)),
        needs: vec![],
        teaches: vec![],
        parts: vec![(Part::Reach(TOWN), vec![(FIELD, at(2_900.0, 500.0))])],
        together: None,
        to: Some((person(TOWN), vec![(TOWN, at(1_000.0, 900.0))])),
        gives: Reward::default(),
    };
    let follow = r#"{"do": "quest", "quest": "JOURNEY_TO_THE_MASTER", "seconds": 300}"#;
    let folder = Folder::new(
        "gate",
        &[("0001_Factions_All_First", &[EXIT, follow, BACK, ROUTE])],
    );
    let sim = scenario(field()).quest(task).start();
    sim.world(|world| world.begin_quest(quest));
    let played = play(&folder.bot(), &sim);
    assert_eq!(
        (played.result.clone(), played.numbers()),
        (Ok(()), vec![1, 2, 4])
    );
}

/// The step before ended in the area where this one ends as well.
#[test]
fn a_step_whose_quests_are_not_taken_yet_begins_at_its_start() {
    // GWA2_ID_Quests.au3: ID_QUEST_JOURNEY_TO_THE_MASTER
    let quest = QuestId(341);
    let take =
        r#"{"do": "talk", "at": [1500, 500], "dialogs": [{"take": "JOURNEY_TO_THE_MASTER"}]}"#;
    let reward = r#"{"do": "talk", "at": [1000, 900], "dialogs": [{"reward": "JOURNEY_TO_THE_MASTER"}], "here": "MOUNT_QINKAI"}"#;
    let togo = Npc::at(1_500.0, 500.0)
        .answer(DialogId(0x80_0000 | quest.0 << 8 | 1), move |world| {
            world.take_quest(quest)
        });
    let pe_wan = Npc::at(1_000.0, 900.0)
        .answer(DialogId(0x80_0000 | quest.0 << 8 | 7), move |world| {
            world.end_quest(quest)
        });
    for (has, actions) in [(false, vec![1, 2, 3]), (true, vec![3])] {
        let folder = Folder::new(
            "begun",
            &[("0001_Factions_All_First", &[take, EXIT, reward])],
        );
        let sim = Scenario::new(field().npc(pe_wan.clone()))
            .map(gate().npc(togo.clone()))
            .map(town())
            .player(Character::new().professions(Profession::Mesmer, None))
            .start();
        sim.world(|world| {
            world.take_quest(QuestId(5));
            if has {
                world.take_quest(quest);
            }
        });
        let played = play(&folder.bot(), &sim);
        assert_eq!((played.result.clone(), played.numbers()), (Ok(()), actions));
    }
}

/// As for M.O.X. and "I Feel the Earth Move Under Cantha's Feet": the player was in the field already, but without its quest.
#[test]
fn a_step_that_only_takes_a_quest_begins_at_its_start_too() {
    let quest = QuestId(341);
    let take =
        r#"{"do": "talk", "at": [1500, 500], "dialogs": [{"take": "JOURNEY_TO_THE_MASTER"}]}"#;
    let on = r#"{"do": "route", "points": [[1500, 500]], "here": "MOUNT_QINKAI"}"#;
    for (has, actions) in [(false, vec![1, 2, 3]), (true, vec![3])] {
        let folder = Folder::new(
            "only-takes",
            &[("0001_Factions_All_First", &[take, EXIT, on])],
        );
        let togo = Npc::at(1_500.0, 500.0)
            .answer(DialogId(0x80_0000 | quest.0 << 8 | 1), move |world| {
                world.take_quest(quest)
            });
        let sim = Scenario::new(field())
            .map(gate().npc(togo))
            .map(town())
            .player(Character::new().professions(Profession::Mesmer, None))
            .start();
        sim.world(|world| {
            world.take_quest(QuestId(5));
            if has {
                world.take_quest(quest);
            }
        });
        let played = play(&folder.bot(), &sim);
        assert_eq!((played.result.clone(), played.numbers()), (Ok(()), actions));
    }
}

#[test]
fn an_action_disturbed_by_the_user_is_done_again() {
    // The second point is behind a wall that opens after a while
    let way = r#"{"do": "run", "points": [[1500, 300], [1500, 1700]]}"#;
    let folder = Folder::new("disturbed", &[("0001_EotN_All_First", &[EXIT, way])]);
    let (open, wall) = ("###############", "...............");
    let lines = [open, open, wall, wall, wall, wall, open, open, open];
    let field = Map::explorable(FIELD, start()).ground(Ground::drawn(&lines));
    let sim = scenario(field).start();
    let control = Control::new();
    let user = control.clone();
    sim.world(|world| {
        // While the player walks to the first point
        let (take, give) = (user.clone(), user);
        world.after(ms(16_500), move |world| {
            take.take_over();
            world.after(ms(5_000), move |_| give.release());
        });
        // After the first try, and in time for the second one
        world.after(ms(50_000), |world| {
            world.change_ground(Ground::drawn(&["###############"; 9]));
        });
    });
    let played = play_with(&folder.bot(), &sim, control);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.warnings_with("Starting the step over"), 0);
    assert_eq!(played.numbers(), [1, 2, 2]);
}

#[test]
fn a_bot_plays_its_part_of_the_campaign() {
    let folder = Folder::new("bot", &[])
        .and("0001_EotN_All_Mission", r#""bot": "../mission.json""#)
        .and(
            "0002_EotN_All_Quest",
            &format!(r#""start": "CAVALON", "actions": [{ROUTE}]"#),
        )
        .and_bot(&[EXIT, BACK]);
    let sim = scenario(field()).start();
    let mut choices = folder.choices();
    choices.user.mode = Difficulty::Hard;
    let played = play(&folder.bot_with(choices), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [1, 2, 1]);
    // The next step begins where the mission has led to
    assert_eq!(travels(&sim, TOWN) + travels(&sim, GATE), 0);
    // As all steps
    assert!(!sim.party().unwrap().hard_mode);
    let progress = folder.progress().read(WHO, "EotN").unwrap();
    assert!(progress.is_done(&folder.step("0001_EotN_All_Mission")));
    assert_eq!(progress.start(), 0);
}

/// Unwaking Waters has an outpost for each side, and one bot.
#[test]
fn a_step_can_begin_its_bot_in_another_outpost() {
    let folder = Folder::new("bot-elsewhere", &[])
        .and(
            "0001_EotN_All_Mission",
            r#""bot": "../mission.json", "start": "CAVALON""#,
        )
        .and_bot(&[ROUTE]);
    let sim = scenario(field()).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!((travels(&sim, TOWN), travels(&sim, GATE)), (1, 0));
}

/// A new character has 20 slots, and nothing may be sold without the user.
#[test]
fn a_mission_of_a_growing_character_does_not_wait_for_free_slots() {
    let folder = Folder::new("full-bags", &[])
        .and("0001_Factions_All_Mission", r#""bot": "../mission.json""#)
        .and_bot_with(r#""free_slots": 5, "#, &[ROUTE]);
    let sim = || {
        let all = scenario(field()).player(warrior(5, 20));
        all.bag(BagIndex::new(1).unwrap(), 3).start()
    };
    let refused = play(&folder.bot(), &sim()).result;
    assert!(matches!(refused, Err(Error::Refused(_))), "{refused:?}");
    folder.progress().clear(WHO, "Factions").unwrap();
    assert_eq!(play(&grows(&folder, |_| {}), &sim()).result, Ok(()));
}

#[test]
fn a_bot_in_a_campaign_that_fails_leaves_its_step_open() {
    let nobody = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x84"]}"#;
    let folder = Folder::new("bot-fails", &[])
        .and("0004_EotN_All_Mission", r#""bot": "../mission.json""#)
        .and_bot(&[EXIT, nobody]);
    let sim = scenario(field()).start();
    let played = play(&folder.bot(), &sim);
    let error = played.error();
    assert!(error.contains("0004 · Mission"), "{error}");
    assert_eq!(arrivals(&sim, FIELD).len(), 20);
    let progress = folder.progress().read(WHO, "EotN").unwrap();
    assert!(!progress.is_done(&folder.step("0004_EotN_All_Mission")));
}

/// In Nahpui Quarter the party is behind a portal by then, and there is no way back to the first goal. In Raisu Palace the two whom the
/// bot talks to before have gone ahead.
#[test]
fn a_mission_that_failed_begins_again_in_its_outpost() {
    let wait = r#"{"do": "mission", "here": "MOUNT_QINKAI",
        "goals": [{"name": "Nobody", "way": [[1500, 500]], "dead": [{"model": 999}]}]}"#;
    let before = r#"{"do": "route", "points": [[1000, 500]], "here": "MOUNT_QINKAI"}"#;
    for (name, actions) in [
        ("again", [EXIT, wait].as_slice()),
        ("again-before", &[EXIT, before, wait]),
    ] {
        let folder = Folder::new(&format!("mission-{name}"), &[])
            .and("0001_EotN_All_Mission", BY_BOT)
            .and_mission(actions);
        let sim = scenario(field()).start();
        let error = play(&folder.bot(), &sim).error();
        assert!(error.contains("took longer"), "{error}");
        // Each takes a bit more than 10 minutes, and after two hours no other one begins
        assert_eq!(arrivals(&sim, FIELD).len(), 12, "{name}");
    }
}

/// The bot says 5 minutes, and may take twice as long.
#[test]
fn a_growing_character_has_twice_the_time_for_a_mission() {
    let nobody = r#"{"do": "mission",
        "goals": [{"name": "Nobody", "way": [[1500, 500]], "dead": [{"model": 999}]}]}"#;
    let minutes = |name: &str, level| {
        let folder = Folder::new(name, &[]).and_mission(&[EXIT, nobody]);
        let file = read_file(&folder.0.join("mission.json"), june()).unwrap();
        let bot = JsonBot::new(&file, folder.choices().user).unwrap();
        let sim = scenario(field()).player(warrior(level, 20)).start();
        let began = sim.now();
        let _ = play(&bot, &sim);
        (sim.now() - began).as_secs() / 60
    };
    assert_eq!((minutes("grown", 20), minutes("growing", 10)), (10, 20));
}

/// Only there: a farm does not go for any quest that somebody offers.
#[test]
fn a_wrong_dialog_is_replaced_in_a_mission_of_the_story_too() {
    let talk = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x833E01"]}"#;
    for is_story in [true, false] {
        let folder = Folder::new(&format!("bot-replaced-{is_story}"), &[])
            .and("0001_EotN_All_Mission", BY_BOT);
        let folder = match is_story {
            true => folder.and_mission(&[EXIT, talk]),
            false => folder.and_bot(&[EXIT, talk]),
        };
        let other = DialogId(0x83_4001);
        let npc = Npc::at(1_500.0, 500.0).answer(other, |world| world.take_quest(QuestId(0x340)));
        let sim = scenario(field().npc(npc)).start();
        assert_eq!(play(&folder.bot(), &sim).result.is_ok(), is_story);
        let taken = sim.world(|world| world.quests());
        assert_eq!(taken.contains(&QuestId(0x340)), is_story);
    }
}

/// Between the levels of a dungeon, the way to the exit is not empty.
#[test]
fn a_mission_of_the_story_fights_on_its_way_out_of_a_map() {
    let folder = Folder::new("bot-way-out", &[])
        .and("0001_EotN_All_Mission", BY_BOT)
        .and_mission(&[EXIT, BACK]);
    let sim = scenario(field().foe(Foe::at(1_500.0, 500.0))).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(map_of(&sim), TOWN);
    let mut log = sim.log().into_iter();
    assert!(log.any(|entry| matches!(entry.what, Happened::Died(_))));
}

#[test]
fn a_mission_that_no_bot_plays_is_found_before_the_run() {
    let folder =
        Folder::new("planned", &[]).and("0001_EotN_All_Mission", r#""bot": "../mission.json""#);
    let planned = r#"{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Missions",
        "start": "CAVALON", "planned": true}"#;
    std::fs::write(folder.0.join("mission.json"), planned).unwrap();
    let campaign = Campaign::all_of([folder.step("0001_EotN_All_Mission")]).remove(0);
    let mistakes = CampaignBot::new(campaign, folder.choices(), june());
    let mistakes = mistakes.err().unwrap();
    assert!(mistakes[0].to_string().contains("nothing plays this"));
}

#[test]
fn quests_without_a_bot_are_left_to_the_user_and_the_next_start_goes_on_behind_them() {
    let folder = Folder::new(
        "by-hand",
        &[
            ("0001_EotN_All_First", &[ROUTE]),
            ("0003_EotN_Warrior_Not for a Mesmer", &[ROUTE]),
            ("0004_EotN_All_Fourth", &[EXIT]),
        ],
    )
    .and(
        "0002_EotN_All_Gap",
        r#""by_hand": ["The Hunt", "The Feast"]"#,
    );
    let sim = scenario(field()).start();
    let played = play(&folder.bot(), &sim);
    // Repeating the bot ends with this kind of error
    assert!(matches!(played.result, Err(Error::Refused(_))));
    let error = played.error();
    for part in ["The Hunt, The Feast", "0004 · Fourth"] {
        assert!(error.contains(part), "{error}");
    }
    assert_eq!(arrivals(&sim, FIELD), []);
    let progress = folder.progress().read(WHO, "EotN").unwrap();
    assert!(!progress.is_done(&folder.step("0002_EotN_All_Gap")));

    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(arrivals(&sim, FIELD).len(), 1);
}

#[test]
fn a_step_is_left_out_if_the_character_does_not_get_its_quest() {
    // Quests::MISSING_DAUGHTER, as in the other tests of talks
    let talk = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x833E01"]}"#;
    let quest = QuestId(0x33E);
    // Offered, taken before, and neither
    for (name, offers, has, enters) in [
        ("offered", true, false, 1),
        ("taken", false, true, 1),
        ("neither", false, false, 0),
    ] {
        let fields = format!(
            r#""start": "ASPENWOOD_GATE_LUXON", "optional": true, "actions": [{talk}, {EXIT}]"#
        );
        let folder = Folder::new(&format!("optional-{name}"), &[])
            .and("0001_EotN_All_Quest", &fields)
            .and(
                "0002_EotN_All_Next",
                &format!(r#""start": "ASPENWOOD_GATE_LUXON", "actions": [{ROUTE}]"#),
            );
        // What else it offers is not the quest of the step
        let other = DialogId(0x83_4001);
        let mut npc =
            Npc::at(1_500.0, 500.0).answer(other, |world| world.take_quest(QuestId(0x340)));
        if offers {
            npc = npc.answer(DialogId(0x83_3E01), move |world| world.take_quest(quest));
        }
        let sim = Scenario::new(gate().npc(npc))
            .map(field())
            .player(Character::new().professions(Profession::Mesmer, None))
            .start();
        if has {
            sim.world(|world| world.take_quest(quest));
        }
        let played = play(&folder.bot(), &sim);
        assert_eq!(played.result, Ok(()), "{name}");
        assert_eq!(arrivals(&sim, FIELD).len(), enters, "{name}");
        let progress = folder.progress().read(WHO, "EotN").unwrap();
        let is_done = progress.is_done(&folder.step("0001_EotN_All_Quest"));
        assert_eq!(is_done, enters == 1, "{name}");
        assert!(progress.is_done(&folder.step("0002_EotN_All_Next")));
    }
}

/// A blessing on the way does not count: it says nothing about the quest.
#[test]
fn an_optional_talk_does_not_decide_about_a_step() {
    let blessing = r#"{"do": "talk", "at": [600, 500], "dialogs": ["0x85"], "optional": true}"#;
    let talk = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x833E01"]}"#;
    let fields = format!(
        r#""start": "ASPENWOOD_GATE_LUXON", "optional": true, "actions": [{blessing}, {talk}, {EXIT}]"#
    );
    let folder = Folder::new("blessing", &[]).and("0001_EotN_All_Quest", &fields);
    let answer = DialogId(0x83_3E01);
    let npc = Npc::at(1_500.0, 500.0).answer(answer, |world| world.take_quest(QuestId(0x33E)));
    let sim = scenario(field()).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(arrivals(&sim, FIELD).len(), 0, "without the quest");
    let sim = Scenario::new(gate().npc(npc)).map(field());
    let player = Character::new().professions(Profession::Mesmer, None);
    let sim = sim.player(player).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(arrivals(&sim, FIELD).len(), 1, "with the quest");
}

#[test]
fn a_step_that_only_opens_an_outpost_is_left_out_when_it_is_open() {
    let fields = format!(
        r#""start": "ASPENWOOD_GATE_LUXON", "opens": "CAVALON", "actions": [{EXIT}, {BACK}]"#
    );
    let folder = Folder::new("opens", &[]).and("0001_EotN_All_Way", &fields);
    for (scenario, enters) in [(scenario(field()), 0), (scenario(field()).locked(TOWN), 1)] {
        let sim = scenario.start();
        let _ = std::fs::remove_dir_all(folder.0.join("conf"));
        assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
        assert_eq!(arrivals(&sim, FIELD).len(), enters);
    }
}

/// A side quest in a part of the world where the character has never been.
#[test]
fn an_optional_step_is_left_out_if_nobody_can_get_to_its_outpost() {
    let step = |optional| {
        format!(r#""start": "KAMADAN_JEWEL_OF_ISTAN_DEFAULT", {optional} "actions": [{ROUTE}]"#)
    };
    let kamadan = MapId(449);
    let sim = || scenario(field()).locked(kamadan).start();
    let folder = Folder::new("far", &[]).and("0001_EotN_All_Side", &step(r#""optional": true,"#));
    assert_eq!(play(&folder.bot(), &sim()).result, Ok(()));
    let folder = Folder::new("far-main", &[]).and("0001_EotN_All_Main", &step(""));
    assert!(play(&folder.bot(), &sim()).result.is_err());
}

#[test]
fn a_hero_that_a_quest_asks_for_comes_along() {
    // GWA2_ID_Heroes.au3
    let koss = HeroId(6);
    let fields =
        |needs: &str| format!(r#""start": "ASPENWOOD_GATE_LUXON", {needs} "actions": [{EXIT}]"#);
    let folder = Folder::new("needs", &[])
        .and("0001_EotN_All_Alone", &fields(""))
        .and("0002_EotN_All_With Koss", &fields(r#""needs": ["Koss"],"#));
    let hero = Character::new().professions(Profession::Warrior, None);
    let sim = scenario(field()).available(koss, hero).start();
    let heroes = |sim: &Sim| sim.party().unwrap().heroes.len();
    assert_eq!(play(&folder.bot_until(Some(1)), &sim).result, Ok(()));
    assert_eq!(heroes(&sim), 0);
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(heroes(&sim), 1);
}

#[test]
fn henchmen_take_the_places_that_heroes_leave_open() {
    let one = |profession| Character::new().professions(profession, None);
    let steps = Folder::new("henchmen", &[("0001_EotN_All_First", &[EXIT])]);
    let mission = Folder::new("henchmen-bot", &[])
        .and("0001_EotN_All_First", BY_BOT)
        .and_mission(&[EXIT]);
    // Nobody is a Ritualist here, who would come before both. A spellcaster needs somebody in front, and a warrior stands there itself
    for (folder, player, second) in [
        (&steps, Profession::Mesmer, Profession::Warrior),
        (&mission, Profession::Mesmer, Profession::Warrior),
        (&steps, Profession::Warrior, Profession::Elementalist),
    ] {
        let gate = gate()
            .party_limit(4)
            .henchman("Cynn", one(Profession::Elementalist))
            .henchman("Lukas", one(Profession::Warrior))
            .henchman("Mhenlo", one(Profession::Monk));
        let norgu = HeroId(1);
        let sim = Scenario::new(gate)
            .map(town())
            .map(field())
            .player(one(player))
            .hero(norgu, one(Profession::Mesmer))
            .start();
        assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
        let party = sim.party().unwrap();
        // The hero that was there already stays
        assert_eq!(party.heroes.len(), 1);
        let is_there = |one| party.henchmen.iter().any(|it| it.profession == Some(one));
        assert_eq!(party.henchmen.len(), 2);
        assert!(is_there(Profession::Monk) && is_there(second), "{player:?}");
    }
}

/// In Tahnnakai Temple such a party gets clearly further than with a warrior in the place of the second healer.
#[test]
fn a_second_healer_comes_along_with_many_heroes() {
    let one = |profession| Character::new().professions(profession, None);
    let gate = gate()
        .party_limit(8)
        .henchman("Lukas", one(Profession::Warrior))
        .henchman("Cynn", one(Profession::Elementalist))
        .henchman("Mhenlo", one(Profession::Monk))
        .henchman("Sister Tai", one(Profession::Monk));
    let mut sim = Scenario::new(gate)
        .map(town())
        .map(field())
        .player(one(Profession::Mesmer));
    for hero in 1..=4 {
        sim = sim.hero(HeroId(hero), one(Profession::Mesmer));
    }
    let sim = sim.start();
    let folder = Folder::new("healers", &[("0001_EotN_All_First", &[EXIT])]);
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    let henchmen = sim.party().unwrap().henchmen;
    let healers = henchmen.iter();
    let healers = healers.filter(|it| it.profession == Some(Profession::Monk));
    assert_eq!((henchmen.len(), healers.count()), (3, 2));
}

/// A written step has 3. Nobody is there to press start again, and a party with henchmen loses more often.
#[test]
fn a_mission_of_the_story_gets_twenty_tries_at_any_level() {
    let wait = r#"{"do": "wait", "seconds": 60}"#;
    let folder = Folder::new("tries", &[])
        .and("0001_EotN_All_Mission", BY_BOT)
        .and_mission(&[EXIT, wait]);
    for level in [8, 20] {
        let player = Character::new()
            .professions(Profession::Mesmer, None)
            .level(level);
        let sim = Scenario::new(gate()).map(town()).map(field());
        let sim = sim.player(player).start();
        for time in 1..1_000 {
            sim.world(|world| {
                // It means nothing in a town
                world.after(ms(time * 5_000), |world| world.defeat_party());
            });
        }
        let played = play(&folder.bot(), &sim);
        assert!(played.error().contains("lost"), "{}", played.error());
        assert_eq!(arrivals(&sim, FIELD).len(), 20);
    }
}

#[test]
fn stop_ends_the_campaign_and_keeps_the_place() {
    let folder = Folder::new(
        "stop",
        &[
            ("0001_EotN_All_First", &[EXIT, BACK, ROUTE]),
            (
                "0002_EotN_All_Second",
                &[r#"{"do": "wait", "seconds": 600}"#],
            ),
        ],
    );
    let sim = scenario(field()).start();
    let control = Control::new();
    let button = control.clone();
    sim.world(|world| world.after(ms(200_000), move |_| button.stop()));
    let played = play_with(&folder.bot(), &sim, control);
    assert_eq!(played.result, Err(Error::Stopped));
    let progress = folder.progress().read(WHO, "EotN").unwrap();
    assert_eq!(progress.start(), 2);
    assert!(sim.now() < ms(200_100));
}

#[test]
fn mistakes_in_the_files_are_all_found_before_the_run() {
    let folder = Folder::new(
        "mistakes",
        &[
            ("0001_EotN_All_First", &[r#"{"do": "rout"}"#]),
            ("0002_EotN_All_Second", &[r#"{"do": "wait"}"#]),
        ],
    );
    let files = ["0001_EotN_All_First", "0002_EotN_All_Second"].map(|name| folder.step(name));
    let campaign = Campaign::all_of(files).remove(0);
    let choices = CampaignChoices {
        user: Choices::new(Districts::Any, Difficulty::Normal),
        character: WHO.into(),
        side: None,
        last: None,
        then: Then::default(),
        progress: folder.progress(),
        local_time: String::new,
    };
    let mistakes = CampaignBot::new(campaign, choices, june()).err().unwrap();
    assert_eq!(mistakes.len(), 2, "{mistakes:?}");
}

#[test]
fn all_steps_of_the_original_are_there_and_can_be_played() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bots/campaign");
    let files = std::fs::read_dir(folder).unwrap();
    let campaigns = Campaign::all_of(files.map(|file| file.unwrap().path()));
    let names: Vec<_> = campaigns.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["EotN", "Factions", "Nightfall", "Prophecies"]);
    // The 29 of the original, and the way from Lion's Arch
    assert_eq!(campaigns[0].steps.len(), 30);
    for step in campaigns.iter().flat_map(|it| &it.steps) {
        assert_eq!(read_file(&step.path, june()).unwrap().not_built_yet(), []);
    }
}

#[test]
fn plays_the_actions_that_only_single_missions_have() {
    // Each of them finds its work done
    let actions = [
        EXIT,
        r#"{"do": "skill", "skills": [2397, 100]}"#,
        r#"{"do": "bear", "at": [600, 500]}"#,
        r#"{"do": "blast", "keeper": 1, "at": [1000, 500], "past": [900, 500]}"#,
        r#"{"do": "golem_bomb", "golem": 2, "item": 3, "charger": [1000, 500]}"#,
        r#"{"do": "keg_boss", "boss": 4, "keeper": 1, "at": [1000, 500]}"#,
    ];
    let by_step = Folder::new("special", &[("0001_EotN_All_First", &actions)]);
    let by_bot = Folder::new("special-bot", &[]).and("0001_EotN_All_First", BY_BOT);
    for folder in [by_step, by_bot.and_mission(&actions)] {
        let dead = |model| Foe::at(1_200.0, 700.0).model(ModelId(model)).notices(0.0);
        let field = field().foe(dead(2)).foe(dead(4));
        let sim = scenario(field).start();
        sim.world(|world| {
            // Once the player is in the field
            world.after(ms(30_000), |world| {
                for foe in world.foes() {
                    world.kill(foe.id);
                }
            });
        });
        let played = play(&folder.bot(), &sim);
        assert_eq!(played.result, Ok(()));
        assert_eq!(played.numbers(), [1, 2, 3, 4, 5, 6]);
    }
}

// GWA2_ID.au3: CHESTS_ARRAY
const CHEST: u32 = 8141;
const KEY: ModelId = ModelId(123);

#[test]
fn uses_what_stands_at_a_point_and_carries_things() {
    let actions = [
        EXIT,
        r#"{"do": "use", "note": "Lever", "at": [900, 900]}"#,
        r#"{"do": "loot", "model": 123, "seconds": 5}"#,
        r#"{"do": "drop"}"#,
        r#"{"do": "use", "note": "Nothing there", "at": [2500, 500], "optional": true}"#,
    ];
    let folder = Folder::new("use", &[("0001_EotN_All_First", &actions)]);
    let field = field()
        .chest(at(900.0, 900.0), CHEST, [])
        .item(at(1_500.0, 500.0), Stuff::new(KEY).bundle());
    let sim = scenario(field).start();
    let played = play(&folder.bot(), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(played.numbers(), [1, 2, 3, 4, 5]);
    assert_eq!(count(&sim, |c| matches!(c, Command::GoToObject(_))), 1);
    assert_eq!(count(&sim, |c| *c == Command::DropBundle), 1);
    let on_ground = sim.world(|world| world.items_on_ground());
    assert_eq!(on_ground[0].model, KEY);
}

#[test]
fn an_item_that_does_not_drop_fails_the_step_but_not_a_way() {
    let way = r#"{"do": "route", "points": [[1500, 500], [2100, 500]], "loot": 123}"#;
    let item = r#"{"do": "loot", "model": 123, "seconds": 5}"#;
    let folder = Folder::new("loot", &[("0001_EotN_All_First", &[EXIT, way, item])]);
    let field = field().item(at(2_100.0, 500.0), Stuff::new(KEY));
    let sim = scenario(field).start();
    let played = play(&folder.bot(), &sim);
    // The way has taken the only one, at each of the three tries
    assert_eq!(sim.world(|world| world.carried(KEY)), 3);
    assert!(played.error().contains("action 3 (loot)"));
    assert_eq!(played.warnings_with("action 2"), 0);
}

#[test]
fn a_way_takes_all_items_of_the_kind_that_a_quest_asks_for() {
    let way = r#"{"do": "route", "points": [[1500, 500], [2100, 500]], "loot": 123}"#;
    let folder = Folder::new("loot-all", &[("0001_EotN_All_First", &[EXIT, way])]);
    let fallen = |field: Map, x| field.item(at(x, 500.0), Stuff::new(KEY));
    let field = [2_000.0, 2_100.0, 2_200.0]
        .into_iter()
        .fold(field(), fallen);
    let sim = scenario(field).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(sim.world(|world| world.carried(KEY)), 3);
}

#[test]
fn steps_pick_up_what_foes_drop_and_leave_chests_closed() {
    let folder = Folder::new("drops", &[("0001_EotN_All_First", &[EXIT, ROUTE])]);
    let field = field()
        .foe(Foe::at(1_500.0, 500.0).drops(Stuff::gold(20)))
        .chest(at(1_500.0, 700.0), CHEST, [Stuff::gold(10)]);
    let sim = scenario(field).carries(Stuff::lockpicks(1)).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(sim.world(|world| world.gold().carried), 20);
}

#[test]
fn a_summoning_stone_is_used_once_in_each_area_if_the_user_permits_it() {
    let folder = Folder::new("stone", &[("0001_EotN_All_First", &[EXIT, ROUTE, BACK])]);
    // GWA2_ID_Items.au3 and GWA2_ID_Skills.au3
    let stones = Stuff::new(ModelId(30209))
        .stack(3)
        .effect(SkillId(2886), ms(1_000));
    for (is_allowed, left) in [(false, 3), (true, 2)] {
        std::fs::remove_dir_all(folder.0.join("conf")).ok();
        let sim = scenario(field()).carries(stones.clone()).start();
        let mut choices = folder.choices();
        choices.user.allowed.summoning_stone = is_allowed;
        assert_eq!(play(&folder.bot_with(choices), &sim).result, Ok(()));
        assert_eq!(sim.world(|world| world.carried(ModelId(30209))), left);
    }
}

/// Breaker Hollow, behind Mount Qinkai.
const HOLLOW: MapId = MapId(278);

/// From the gate over the field to the hollow, with the exits where `connections.txt` of `gw-data` has them.
fn on_the_way_to_the_hollow() -> Scenario {
    let around = |map: Map, middle: Position| {
        let edge = |y| Edge {
            y,
            left: middle.x - 6_000.0,
            right: middle.x + 6_000.0,
        };
        map.ground(Ground::drawn(&[]).trapezoid(Trapezoid {
            plane: 0,
            top: edge(middle.y + 3_000.0),
            bottom: edge(middle.y - 3_000.0),
        }))
    };
    let (out, behind) = (at(-5_478.0, 13_710.0), at(16_890.0, -2_126.0));
    let gate = Map::outpost(GATE, at(-4_000.0, 13_000.0)).exit(out, FIELD, at(12_000.0, -2_126.0));
    let field = Map::explorable(FIELD, at(12_000.0, -2_126.0)).exit(behind, HOLLOW, behind);
    let player = Character::new().professions(Profession::Mesmer, None);
    Scenario::new(around(gate, out))
        .player(player)
        .map(around(field, at(14_000.0, -2_126.0)))
        .map(around(Map::outpost(HOLLOW, behind), behind))
}

#[test]
fn walks_to_an_outpost_where_the_character_has_never_been() {
    let folder = Folder::new("locked", &[]).and(
        "0001_EotN_All_First",
        r#""start": "BREAKER_HOLLOW", "actions": [{"do": "wait", "seconds": 1}]"#,
    );
    let sim = on_the_way_to_the_hollow().locked(HOLLOW).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(sim.map().unwrap().id, HOLLOW);
    assert_eq!((arrivals(&sim, FIELD).len(), travels(&sim, HOLLOW)), (1, 0));

    let sim = on_the_way_to_the_hollow().start();
    let folder = Folder::new("unlocked", &[]).and(
        "0001_EotN_All_First",
        r#""start": "BREAKER_HOLLOW", "actions": [{"do": "wait", "seconds": 1}]"#,
    );
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!((arrivals(&sim, FIELD).len(), travels(&sim, HOLLOW)), (0, 1));
}

/// A lost party lies where it is until somebody travels.
#[test]
fn who_loses_on_the_way_to_an_outpost_sets_out_again_from_the_nearest_one() {
    let folder = Folder::new("lost-on-the-way", &[]).and(
        "0001_EotN_All_First",
        r#""start": "BREAKER_HOLLOW", "actions": [{"do": "wait", "seconds": 1}]"#,
    );
    let sim = on_the_way_to_the_hollow().locked(HOLLOW).start();
    sim.world(|world| {
        world.after(ms(18_000), |world| {
            world.defeat_party();
        });
    });
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(sim.map().unwrap().id, HOLLOW);
    assert_eq!((arrivals(&sim, FIELD).len(), travels(&sim, GATE)), (2, 1));
}

#[test]
fn walks_to_the_outpost_of_a_mission_too() {
    let bot = r#"{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Missions", "duration": 5,
        "start": "BREAKER_HOLLOW", "actions": [{"do": "wait", "seconds": 1}]}"#;
    let folder =
        Folder::new("locked-bot", &[]).and("0001_EotN_All_First", r#""bot": "../mission.json""#);
    std::fs::write(folder.0.join("mission.json"), bot).unwrap();
    let sim = on_the_way_to_the_hollow().locked(HOLLOW).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(sim.map().unwrap().id, HOLLOW);
    assert_eq!((arrivals(&sim, FIELD).len(), travels(&sim, HOLLOW)), (1, 0));
}

#[test]
fn kneels_where_a_quest_waits_for_it() {
    let folder = Folder::new(
        "kneel",
        &[("0001_EotN_All_First", &[EXIT, ROUTE, r#"{"do": "kneel"}"#])],
    );
    let sim = scenario(field()).start();
    assert_eq!(play(&folder.bot(), &sim).result, Ok(()));
    assert_eq!(count(&sim, |c| *c == Command::Kneel), 1);
}

// GWA2_ID_Quests.au3: 317 is Choose Your Secondary Profession of Factions
const CHOICE: QuestId = QuestId(317);
const CHOOSE: &str = r#"{"do": "second_profession", "at": [1500, 500], "quest": 317,
    "answers": {"assassin": "0x813D08", "ritualist": "0x813D0A"}}"#;
// GWA2_ID_Skills.au3: ID_SEVER_ARTERY, ID_GASH, ID_FINAL_THRUST, ID_SPLINTER_WEAPON, ID_HEALING_SIGNET
const SEVER_ARTERY: SkillId = SkillId(382);
const GASH: SkillId = SkillId(384);
const FINAL_THRUST: SkillId = SkillId(385);
const SPLINTER_WEAPON: SkillId = SkillId(792);
const HEALING_SIGNET: SkillId = SkillId(1);

fn warrior(level: u8, points: u32) -> Character {
    Character::new()
        .professions(Profession::Warrior, None)
        .level(level)
        .points(points)
}

/// Gives the quest to who chooses Ritualist, and ends it.
fn togo() -> Npc {
    Npc::at(1_500.0, 500.0)
        .answer(DialogId(0x813D0A), |world| {
            world.take_quest(CHOICE);
            world.choose_second_profession(Profession::Ritualist);
        })
        .answer(DialogId(0x813D07), |world| world.end_quest(CHOICE))
}

#[test]
fn the_second_profession_is_chosen_once_and_after_the_quests_of_its_headmaster() {
    let way = |x| format!(r#"{{"do": "route", "points": [[{x}, 500]]}}"#);
    let (own, second) = (way(700), way(900));
    let folder = Folder::new(
        "second-profession",
        &[
            ("0030_Factions_Warrior_Headmaster Zhan", &[&own]),
            ("0030_Factions_Assassin_Headmaster Lee", &[EXIT]),
            (
                "0030_Factions_Ritualist_Headmaster Quin",
                &[&second, &way(700)],
            ),
            ("0040_Factions_All_Choose", &[CHOOSE]),
        ],
    )
    .and("0038_Factions_All_Second", r#""as_second_class": 30"#);
    let sim = Scenario::new(gate().npc(togo()))
        .map(town())
        .map(field())
        .player(warrior(3, 10))
        .start();
    let played = play(&folder.bot(), &sim);
    assert_eq!(played.result, Ok(()));
    // One action of the first headmaster, two of the other, and the choice
    assert_eq!(played.numbers(), [1, 1, 2, 1]);
    let build = play_session(&sim).build(Member::Player).unwrap();
    assert_eq!(build.secondary, Some(Profession::Ritualist));
    assert_eq!(sim.world(|world| world.quests()), []);

    // Started again, it has nothing to do there
    folder.progress().clear(WHO, "Factions").unwrap();
    let answers = |sim: &Sim| count(sim, |command| matches!(command, Command::Dialog(_)));
    let before = answers(&sim);
    let played = play(&folder.bot(), &sim);
    assert_eq!(
        (played.result.clone(), played.numbers()),
        (Ok(()), vec![1, 1])
    );
    assert_eq!(answers(&sim), before);
}

/// Plays the campaign of a growing character, as far as the step behind this one.
fn grows(folder: &Folder, change: impl Fn(&mut Classes)) -> CampaignBot {
    let mut classes = Classes::default();
    change(&mut classes);
    let mut choices = folder.choices();
    choices.user.classes = Some(Arc::new(classes));
    folder.bot_with(choices)
}

// GWA2_ID_Heroes.au3
const GWEN: HeroId = HeroId(24);
const MERCENARY: HeroId = HeroId(28);

#[test]
fn steps_besides_the_story_are_for_who_wants_and_needs_them() {
    let fields =
        |key: &str| format!(r#"{key}, "start": "ASPENWOOD_GATE_LUXON", "actions": [{EXIT}]"#);
    let side: fn(&mut Classes) = |classes| classes.side_quests = true;
    let no_heroes: fn(&mut Classes) = |classes| classes.quick_heroes = false;
    let nothing: fn(&mut Classes) = |_| {};
    let quick = r#""only_with": "quick_heroes", "level": 10, "gives_heroes": ["Gwen"]"#;
    for (name, key, change, level, has_gwen, enters) in [
        (
            "rush",
            r#""only_with": "side_quests""#,
            nothing,
            20,
            false,
            0,
        ),
        ("side", r#""only_with": "side_quests""#, side, 1, false, 1),
        ("quick", quick, nothing, 10, false, 1),
        ("too-low", quick, nothing, 9, false, 0),
        ("has-them", quick, nothing, 10, true, 0),
        ("no-heroes", quick, no_heroes, 10, false, 0),
    ] {
        let folder = Folder::new(
            &format!("extra-{name}"),
            &[("0002_Factions_All_Next", &[ROUTE])],
        )
        .and("0001_Factions_All_Extra", &fields(key));
        // Without any hero, the game could also have none to tell yet
        let mut scenario = Scenario::new(gate())
            .map(field())
            .player(warrior(level, 10))
            .available(HeroId(6), warrior(20, 200));
        if has_gwen {
            scenario = scenario.available(GWEN, Character::new());
        }
        let sim = scenario.start();
        assert_eq!(play(&grows(&folder, change), &sim).result, Ok(()), "{name}");
        assert_eq!(arrivals(&sim, FIELD).len(), enters, "{name}");
        let progress = folder.progress().read(WHO, "Factions").unwrap();
        assert!(progress.is_done(&folder.step("0002_Factions_All_Next")));
    }
}

#[test]
fn a_part_of_another_campaign_is_played_with_its_own_progress_and_never_ends_the_story() {
    // Quests::MISSING_DAUGHTER, as in the other tests of talks
    let (quest, answer) = (QuestId(0x33E), DialogId(0x83_3E01));
    let talk = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x833E01"], "optional": true}"#;
    let first = format!(
        r#""start": "ASPENWOOD_GATE_LUXON", "opens": "CAVALON", "actions": [{talk}, {EXIT}, {BACK}]"#
    );
    let folder = Folder::new(
        "part",
        &[
            ("0002_Part_All_Second", &[EXIT]),
            ("0003_Part_All_Not for the story", &[ROUTE]),
            ("0012_Factions_All_Next", &[ROUTE]),
        ],
    )
    .and("0001_Part_All_First", &first)
    .and(
        "0011_Factions_All_Heroes",
        r#""of_campaign": {"name": "Part", "last": 2}"#,
    );
    let start = |campaign| folder.progress().read(WHO, campaign).unwrap().start();
    let sim = |gate: Map| {
        Scenario::new(gate)
            .map(town())
            .map(field())
            .locked(TOWN)
            .player(warrior(20, 200))
            .start()
    };
    // Nobody gives the quest
    let without = sim(gate());
    assert_eq!(play(&grows(&folder, |_| {}), &without).result, Ok(()));
    assert_eq!(arrivals(&without, FIELD).len(), 0);
    assert_eq!((start("Part"), start("Factions")), (0, 0));

    folder.progress().clear(WHO, "Factions").unwrap();
    let npc = Npc::at(1_500.0, 500.0).answer(answer, move |world| world.take_quest(quest));
    let with = sim(gate().npc(npc));
    assert_eq!(play(&grows(&folder, |_| {}), &with).result, Ok(()));
    assert_eq!(arrivals(&with, FIELD).len(), 2);
    assert_eq!((start("Part"), start("Factions")), (3, 0));
}

/// The campaign of the Eye of the North has one way there for each of the three continents.
#[test]
fn a_part_of_another_campaign_leaves_out_what_begins_where_the_character_has_never_been() {
    let elsewhere =
        format!(r#""start": "CAVALON", "level": 1, "optional": true, "actions": [{BACK}]"#);
    let folder = Folder::new(
        "part-elsewhere",
        &[
            ("0002_Part_All_From here", &[EXIT]),
            ("0012_Factions_All_Next", &[ROUTE]),
        ],
    )
    .and("0001_Part_All_From elsewhere", &elsewhere)
    .and(
        "0011_Factions_All_Heroes",
        r#""of_campaign": {"name": "Part", "last": 2}"#,
    );
    let sim = Scenario::new(gate())
        .map(town())
        .map(field())
        .locked(TOWN)
        .player(warrior(20, 200))
        .start();
    assert_eq!(play(&grows(&folder, |_| {}), &sim).result, Ok(()));
    assert_eq!(arrivals(&sim, FIELD).len(), 1);
}

/// The first part of the campaign ends here. Cavalon stands for its home.
const FIRST_PART: &str =
    r#""first_part": {"name": "To the town", "home": "CAVALON", "guests_begin": 2}"#;

fn walk(note: &str) -> String {
    format!(r#"{{"do": "route", "note": "{note}", "points": [[1500, 500]]}}"#)
}

/// A campaign of two parts, and another one that the user can choose.
fn two_parts(name: &str, other: &str) -> Folder {
    let fields = |key: &str, note| {
        format!(
            r#"{key} "start": "ASPENWOOD_GATE_LUXON", "actions": [{}]"#,
            walk(note)
        )
    };
    let (natives, guests) = (r#""only_for": "natives","#, r#""only_for": "guests","#);
    Folder::new(name, &[])
        .and("0001_Factions_All_Young", &fields("", "young"))
        .and("0002_Factions_All_By ship", &fields(guests, "by ship"))
        .and("0003_Factions_All_Gear", &fields("", "gear"))
        .and("0004_Factions_All_End", FIRST_PART)
        .and("0005_Factions_All_Native", &fields(natives, "native"))
        .and("0006_Factions_All_Last", &fields("", "last"))
        .and("0001_Other_All_Begin", &fields(other, "other"))
        .and("0002_Other_All_Goes on", &fields("", "other ends"))
}

fn then(folder: &Folder, stories: &[&str], rest: bool) -> CampaignBot {
    let files = std::fs::read_dir(folder.0.join("campaign")).unwrap();
    let all = Campaign::all_of(files.map(|file| file.unwrap().path()));
    let story = |name: &&str| Story {
        campaign: all.iter().find(|it| it.name == **name).unwrap().clone(),
        side: None,
        classes: None,
    };
    folder.bot_with(CampaignChoices {
        then: Then {
            stories: stories.iter().map(story).collect(),
            rest,
        },
        ..folder.choices()
    })
}

/// What was walked, in this order.
fn walked(played: &Played) -> Vec<&str> {
    let steps = played.steps.iter();
    steps.map(|(_, _, name)| name.as_str()).collect()
}

#[test]
fn what_the_user_has_chosen_is_played_after_the_first_part() {
    let first = ["young", "gear"];
    let (other, rest) = (["other", "other ends"], ["native", "last"]);
    for (name, stories, with_rest, expected) in [
        (
            "all",
            &["Other"][..],
            true,
            [&first[..], &other, &rest].concat(),
        ),
        ("story", &["Other"], false, [&first[..], &other].concat()),
        ("rest", &[], true, [&first[..], &rest].concat()),
        ("rush", &[], false, first.to_vec()),
    ] {
        let folder = two_parts(&format!("then-{name}"), "");
        let sim = scenario(field()).start();
        let played = play(&then(&folder, stories, with_rest), &sim);
        assert_eq!(played.result, Ok(()), "{name}");
        assert_eq!(walked(&played), expected, "{name}");

        // Another day the user wants all: nothing is played twice
        let again = play(&then(&folder, &["Other"], true), &sim);
        let left = match (stories.is_empty(), with_rest) {
            (false, false) => rest.to_vec(),
            (true, false) => [&other[..], &rest].concat(),
            // The whole campaign was complete and begins anew
            (_, true) => continue,
        };
        assert_eq!(walked(&again), left, "{name}");
    }
}

#[test]
fn a_story_that_fails_is_gone_on_with_before_the_rest() {
    let folder = two_parts("story-fails", "");
    let good = std::fs::read(folder.step("0002_Other_All_Goes on")).unwrap();
    let nobody = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x84"]}"#;
    let bad = format!(r#""start": "ASPENWOOD_GATE_LUXON", "actions": [{nobody}]"#);
    let folder = folder.and("0002_Other_All_Goes on", &bad);
    let sim = scenario(field()).start();
    let error = play(&then(&folder, &["Other"], true), &sim).error();
    assert!(error.contains("Other, step 0002"), "{error}");

    std::fs::write(folder.step("0002_Other_All_Goes on"), good).unwrap();
    let played = play(&then(&folder, &["Other"], true), &sim);
    assert_eq!(walked(&played), ["other ends", "native", "last"]);
}

#[test]
fn a_story_for_a_higher_level_waits_until_the_character_has_it() {
    let folder = two_parts("story-level", r#""level": 10,"#);
    let with_level = |level| scenario(field()).player(warrior(level, 0)).start();
    let sim = with_level(9);
    // The rest is not wanted, but there is no other way to get to the level
    let played = play(&then(&folder, &["Other"], false), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(walked(&played), ["young", "gear", "native", "last"]);
    assert_eq!(played.warnings_with("Other was not played"), 1);

    folder.progress().clear(WHO, "Factions").unwrap();
    let sim = with_level(10);
    let played = play(&then(&folder, &["Other"], false), &sim);
    assert_eq!(walked(&played), ["young", "gear", "other", "other ends"]);
}

#[test]
fn a_character_of_another_campaign_begins_where_it_gets_off_the_ship() {
    let folder = two_parts("guest", "");
    // It has been in Kaineng Center, but never in the home of this campaign
    // GWA2_ID_Maps.au3: ID_KAINENG_CENTER
    let sim = Scenario::new(gate())
        .map(town())
        .locked(TOWN)
        .done(Completion::Unlocked, MapId(194))
        .player(warrior(20, 200))
        .start();
    let played = play(&then(&folder, &[], true), &sim);
    assert_eq!(played.result, Ok(()));
    assert_eq!(walked(&played), ["by ship", "gear", "last"]);
}

#[test]
fn a_step_with_several_ways_takes_the_one_from_where_the_character_has_been() {
    let way = |start: &str, note| {
        let walk = walk(note);
        format!(r#"{{"start": "{start}", "optional": true, "actions": [{walk}]}}"#)
    };
    let (town_way, gate_way) = (way("CAVALON", "town"), way("ASPENWOOD_GATE_LUXON", "gate"));
    let ways = format!(r#""ways": [{town_way}, {gate_way}]"#);
    let folder = Folder::new("ways", &[]).and("0001_EotN_All_Ways", &ways);
    for (locked, expected) in [(None, "town"), (Some(TOWN), "gate")] {
        folder.progress().clear(WHO, "EotN").unwrap();
        let mut scenario = scenario(field());
        if let Some(outpost) = locked {
            scenario = scenario.locked(outpost);
        }
        let played = play(&folder.bot(), &scenario.start());
        assert_eq!(played.result, Ok(()));
        assert_eq!(walked(&played), [expected]);
    }
}

#[test]
fn a_bot_for_points_plays_until_the_character_has_enough_and_keeps_them() {
    // Stands for the foes of a whole map
    let priest = |gives: u32| {
        Npc::at(1_500.0, 500.0).answer(DialogId(0x85), move |world| {
            world.set_factions(Factions {
                luxon: (world.factions().luxon + gives).min(10_000),
                luxon_max: 10_000,
                ..Factions::default()
            });
        })
    };
    let talk = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x85"]}"#;
    let vanquish = r#""mode": "hard", "faction": "luxon", "gold": 150, "party": {"team": "keep"},"#;
    let folder = Folder::new("points", &[("0002_Factions_All_Next", &[ROUTE])])
        .and(
            "0001_Factions_Luxon_Points",
            &format!(r#"{BY_BOT}, "until_points": 10000"#),
        )
        .and_bot_with(vanquish, &[EXIT, talk, r#"{"do": "check_vanquished"}"#]);
    let bot = |side| {
        folder.bot_with(CampaignChoices {
            side: Some(side),
            ..folder.choices()
        })
    };
    let start = |gives| {
        scenario(field().npc(priest(gives)))
            .factions(Factions {
                luxon: 500,
                luxon_max: 10_000,
                ..Factions::default()
            })
            .gold(Gold {
                carried: 0,
                stored: 5_000,
            })
            .start()
    };
    let sim = start(4_000);
    assert_eq!(
        play(&bot(gw_json::format::Faction::Luxon), &sim).result,
        Ok(())
    );
    // 4,500, 8,500 and then all
    assert_eq!(arrivals(&sim, FIELD).len(), 3);
    assert_eq!(sim.factions().unwrap().luxon, 10_000);
    assert_eq!(sim.gold().unwrap().stored, 5_000);
    let hard = Command::SetDifficulty(Difficulty::Hard);
    assert_eq!(count(&sim, |c| *c == hard), 0);

    // Nothing comes in
    folder.progress().clear(WHO, "Factions").unwrap();
    let sim = start(0);
    let error = play(&bot(gw_json::format::Faction::Luxon), &sim).error();
    assert!(error.contains("500 of 10000"), "{error}");
    assert_eq!(arrivals(&sim, FIELD).len(), 3);
}

/// A simulated party of level 19 needs more than an hour for Ferndale, which is where a run ends, and began anew eight times.
#[test]
fn a_bot_for_points_ends_with_the_last_one_and_goes_on_with_those_of_a_lost_run() {
    let priest = Npc::at(1_500.0, 500.0).answer(DialogId(0x85), |world| {
        world.gain_points(Faction::Luxon, 4_000);
    });
    let talk = r#"{"do": "talk", "at": [1500, 500], "dialogs": ["0x85"]}"#;
    let fails =
        r#"{"do": "talk", "note": "Nobody", "at": [2000, 500], "model": 1, "dialogs": ["0x85"]}"#;
    let folder = Folder::new("points-lost", &[("0002_Factions_All_Next", &[ROUTE])])
        .and(
            "0001_Factions_Luxon_Points",
            &format!(r#"{BY_BOT}, "until_points": 10000"#),
        )
        .and_bot_with(r#""party": {"team": "keep"},"#, &[EXIT, talk, fails]);
    let bot = folder.bot_with(CampaignChoices {
        side: Some(gw_json::format::Faction::Luxon),
        ..folder.choices()
    });
    let level_19 = Character::new()
        .professions(Profession::Warrior, None)
        .level(19);
    let sim = scenario(field().npc(priest))
        .player(level_19)
        .factions(Factions {
            luxon_max: 10_000,
            ..Factions::default()
        })
        .start();
    let played = play(&bot, &sim);
    assert_eq!(played.result, Ok(()));
    // 4,000, 8,000 and then all, and nobody looks for the one who is not there
    assert_eq!(played.warnings_with("Nobody"), 2);
    assert_eq!(
        count(&sim, |c| matches!(c, Command::Dialog(DialogId(0x85)))),
        3
    );
}

#[test]
fn a_growing_character_takes_along_the_heroes_that_it_has() {
    let text = r#"{"team_4": {"hero_1": "Mercenary Hero 1", "hero_2": "Koss"}}"#;
    let folder = Folder::new("own-heroes", &[("0001_Factions_All_First", &[EXIT])]);
    let bot = |mercenaries, quick_heroes| {
        let mut choices = folder.choices();
        choices.user.teams = Teams::read(text).unwrap();
        let mut classes = Classes::default();
        (classes.mercenaries, classes.quick_heroes) = (mercenaries, quick_heroes);
        choices.user.classes = Some(Arc::new(classes));
        folder.bot_with(choices)
    };
    for (mercenaries, quick_heroes, expected) in [
        (true, true, vec![MERCENARY, GWEN]),
        (false, true, vec![GWEN]),
        (true, false, vec![MERCENARY]),
    ] {
        let sim = Scenario::new(gate().party_limit(4))
            .map(field())
            .player(warrior(20, 200))
            .available(MERCENARY, warrior(20, 200))
            .available(GWEN, warrior(20, 200))
            .start();
        assert_eq!(play(&bot(mercenaries, quick_heroes), &sim).result, Ok(()));
        let party = sim.party().unwrap();
        let heroes: Vec<_> = party.heroes.iter().map(|hero| hero.hero).collect();
        assert_eq!(heroes, expected);
        // The game would take its time to say that Koss does not come
        assert_eq!(count(&sim, |c| *c == Command::AddHero(HeroId(6))), 0);
    }
}

#[test]
fn after_eye_of_the_north_its_heroes_fill_the_party() {
    let folder = Folder::new("north", &[("0001_Factions_All_First", &[EXIT])]);
    let mut choices = folder.choices();
    choices.user.classes = Some(Arc::new(Classes::default()));
    let hero = |name| gw_data::heroes::by_name(name).unwrap().id;
    // Jora finds no place next to the seven others
    let expected = [
        "OGDEN",
        "GWEN",
        "VEKK",
        "LIVIA",
        "XANDRA",
        "PYRE_FIERCESHOT",
        "MOX",
    ]
    .map(hero);
    let mut start = Scenario::new(gate().party_limit(8))
        .map(field())
        .player(warrior(20, 200))
        .available(hero("JORA"), warrior(20, 200));
    for one in expected {
        let of = gw_data::heroes::by_id(one).unwrap().profession.unwrap();
        let level_20 = Character::new().professions(of, None).level(20);
        start = start.available(one, level_20);
    }
    let sim = start.start();
    assert_eq!(play(&folder.bot_with(choices), &sim).result, Ok(()));
    let party = sim.party().unwrap();
    let heroes: Vec<_> = party.heroes.iter().map(|hero| hero.hero).collect();
    assert_eq!(heroes, expected);
}

fn play_session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

#[test]
fn a_trainer_sells_what_the_build_needs_and_the_character_plays_it() {
    let learn = r#"{"do": "learn", "at": [1500, 500]}"#;
    let folder = Folder::new("learn", &[("0001_Factions_All_Learn", &[learn])]);
    let trainer = Npc::at(1_500.0, 500.0).teaches([FINAL_THRUST, GASH, SPLINTER_WEAPON]);
    // Two skills more cost 50 and 60, https://wiki.guildwars.com/wiki/Skill_trainer
    let start = |carried, points| {
        Scenario::new(gate().npc(trainer.clone()))
            .player(warrior(10, 45))
            .skill_book([SEVER_ARTERY, HEALING_SIGNET], points, points)
            .gold(Gold {
                carried,
                stored: 1_000,
            })
            .start()
    };
    let bot = |classes: Classes| {
        let mut choices = folder.choices();
        choices.user.classes = Some(Arc::new(classes));
        folder.bot_with(choices)
    };
    for (gold, points, learned, left) in [(500, 5, 2, 390), (100, 5, 1, 50), (500, 1, 1, 450)] {
        let sim = start(gold, points);
        assert_eq!(play(&bot(Classes::default()), &sim).result, Ok(()));
        let session = play_session(&sim);
        let build = session.build(Member::Player).unwrap();
        // Splinter Weapon is not for a warrior without a second profession
        let bar = [SEVER_ARTERY, GASH, FINAL_THRUST, HEALING_SIGNET];
        let bar: Vec<_> = bar
            .into_iter()
            .filter(|skill| learned == 2 || *skill != FINAL_THRUST)
            .collect();
        let has: Vec<_> = build.skills.into_iter().flatten().collect();
        assert_eq!(has, bar);
        // Swordsmanship, GWA2_ID.au3: ID_SWORDSMANSHIP
        assert!(build.rank(AttributeId(20)) >= 7, "{build:?}");
        // What is in the storage chest is not for skills
        assert_eq!(
            session.gold().unwrap(),
            Gold {
                carried: left,
                stored: 1_000
            }
        );
    }
    // The user does it
    let sim = start(500, 5);
    let mut classes = Classes::default();
    (classes.buys_skills, classes.makes_builds) = (false, false);
    assert_eq!(play(&bot(classes), &sim).result, Ok(()));
    let session = play_session(&sim);
    assert_eq!(session.gold().unwrap().carried, 500);
    let build = session.build(Member::Player).unwrap();
    assert_eq!(build.skills, [None; 8]);
}

#[test]
fn a_skill_that_a_quest_teaches_is_played_from_the_next_outpost_on() {
    let folder = Folder::new(
        "taught",
        &[("0001_Factions_All_First", &[EXIT, BACK, ROUTE])],
    );
    let sim = Scenario::new(gate())
        .map(town())
        .map(field())
        .player(warrior(10, 45))
        .skill_book([SEVER_ARTERY], 0, 0)
        .start();
    sim.world(|world| {
        world.after(ms(16_000), |world| world.learn(GASH));
    });
    assert_eq!(play(&grows(&folder, |_| {}), &sim).result, Ok(()));
    assert!(arrivals(&sim, FIELD)[0] < ms(16_000) && arrivals(&sim, TOWN)[0] > ms(16_000));
    let build = play_session(&sim).build(Member::Player).unwrap();
    assert!(build.skills.contains(&Some(GASH)), "{build:?}");
}

/// Shing Jea Monastery with its traders and two crafters, where they stand in the game.
fn monastery() -> Map {
    // GWA2_ID_Items.au3: ID_BOLT_OF_CLOTH, ID_IRON_INGOT
    let (cloth, iron) = (ModelId(925), ModelId(948));
    // The kinds and mods are those of recorded wares. 20 is swordsmanship, and 17 strength
    let armor = |model, kind, pieces| Craft {
        ware: Stuff::new(ModelId(model))
            .kind(kind)
            .mods(&[0, 35, 0xC8, 0xA3, 0, 0, 0, 0xC0]),
        gold: 20,
        materials: vec![(cloth, pieces)],
    };
    let weapon = |model, kind, mods: [u8; 8]| Craft {
        ware: Stuff::new(ModelId(model))
            .kind(kind)
            .mods(&[&mods[..], &[0, 0, 0, 0xC0]].concat()),
        gold: 100,
        materials: vec![(iron, 5)],
    };
    let sword = weapon(11_663, 27, [1, 20, 0x98, 0x27, 7, 9, 0xA8, 0xA7]);
    let shield = weapon(11_645, 24, [1, 17, 0x98, 0x27, 5, 7, 0xB8, 0xA7]);
    let set = [(1, 16, 1), (2, 7, 3), (3, 13, 1), (4, 19, 2), (5, 4, 1)];
    let set = set.map(|(model, kind, pieces)| armor(model, kind, pieces));
    let edge = |y| Edge {
        y,
        left: -12_000.0,
        right: -5_000.0,
    };
    let ground = Ground::drawn(&[]).trapezoid(Trapezoid {
        plane: 0,
        top: edge(13_500.0),
        bottom: edge(10_000.0),
    });
    // GWA2_ID_Maps.au3: ID_SHING_JEA_MONASTERY
    Map::outpost(MapId(242), at(-9_000.0, 11_500.0))
        .ground(ground)
        .npc(Npc::at(-10_614.0, 10_996.0).material_trader([(cloth, 100), (iron, 300)]))
        .npc(Npc::at(-10_582.0, 10_833.0).trader([]))
        .npc(Npc::at(-7_115.0, 12_636.0).crafter(set))
        .npc(Npc::at(-6_519.0, 12_335.0).crafter([sword, shield]))
}

#[test]
fn a_new_character_gets_armor_and_weapons_with_gold_from_the_storage_chest() {
    let folder = Folder::new("craft", &[]).and(
        "0001_Factions_All_Craft",
        r#""start": "SHING_JEA_MONASTERY_DEFAULT", "actions": [{"do": "craft"}]"#,
    );
    // Armor costs 5 times 20 and 100 for cloth, and the weapons twice 100 and 300 for iron
    for (armor, weapons, most, left, worn) in [
        (
            true,
            true,
            30_000,
            9_300,
            vec![1, 2, 3, 4, 5, 11_645, 11_663],
        ),
        (true, false, 30_000, 9_800, vec![1, 2, 3, 4, 5]),
        // For 140 there is the chest piece and the leggings
        (true, true, 140, 9_860, vec![2, 4]),
        (false, false, 30_000, 10_000, vec![]),
    ] {
        let mut player = warrior(3, 10);
        player = player
            .attribute(AttributeId(20), 2)
            .attribute(AttributeId(17), 1);
        let sim = Scenario::new(monastery())
            .player(player)
            .skill_book([SEVER_ARTERY, HEALING_SIGNET], 0, 0)
            .gold(Gold {
                carried: 50,
                stored: 10_000,
            })
            .start();
        let mut classes = Classes::default();
        (classes.crafts_armor, classes.crafts_weapons) = (armor, weapons);
        classes.gear_gold = most;
        let mut choices = folder.choices();
        choices.user.classes = Some(Arc::new(classes));
        assert_eq!(play(&folder.bot_with(choices), &sim).result, Ok(()));
        let session = play_session(&sim);
        let items = session.worn_items().unwrap();
        let mut models: Vec<_> = items.iter().map(|item| item.model.0).collect();
        models.sort_unstable();
        assert_eq!(models, worn);
        // Its own gold is for skills
        assert_eq!(
            session.gold().unwrap(),
            Gold {
                carried: 50,
                stored: left
            }
        );
    }
}

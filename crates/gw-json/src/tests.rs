//! Reads whole files, as the window and the player do.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gw_core::{
    Answer, DialogId, HeroId, HeroIndex, MapId, ModelId, Position, Profession, SkillSlot, range,
};
use gw_engine::{Defend, Guard, ItemFilter, MissionOpener};

use crate::format::*;
use crate::{File, Mistake, read_file, read_text};

/// 1 June 1970: no festival.
fn june() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(151 * 24 * 60 * 60)
}

/// 25 December 1970.
fn christmas() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(358 * 24 * 60 * 60)
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(text: &str) -> Result<File, Vec<Mistake>> {
    read_text(text, Path::new("test.json"), june())
}

/// Place and reason of every mistake, in the order of the file.
fn mistakes(text: &str) -> Vec<(String, String)> {
    let mistakes = read(text).expect_err("no mistake was found");
    let parts = mistakes.into_iter().map(|m| (m.place, m.reason));
    parts.collect()
}

/// A bot in which only `more` can be wrong.
fn bot(more: &str) -> String {
    format!(
        r#"{{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 20,
        "start": "CAVALON", {more}}}"#
    )
}

fn bot_with(field: &str) -> String {
    bot(&format!(r#""actions": [{{"do": "resign"}}], {field}"#))
}

fn bot_with_action(action: &str) -> String {
    bot(&format!(r#""actions": [{action}]"#))
}

fn step_with_action(action: &str) -> String {
    format!(
        r#"{{"format": "BotsHub campaign step", "version": 1, "start": 642, "actions": [{action}]}}"#
    )
}

fn read_bot(text: &str) -> Bot {
    match read(text).expect("the file is valid").content {
        Content::Bot(bot) => *bot,
        Content::Step(_) => panic!("this is a step"),
    }
}

fn written(step: Step) -> Written {
    match step.play {
        StepPlay::Written(written) => written,
        other => panic!("this has no actions: {other:?}"),
    }
}

fn read_action(text: &str) -> Action {
    let mut actions = match read(text).expect("the file is valid").content {
        Content::Step(step) => written(step).actions,
        Content::Bot(bot) => match bot.play {
            Play::Actions(actions) => actions,
            _ => panic!("this has no actions"),
        },
    };
    actions.remove(0)
}

/// The only mistake is at this place, and its reason has this text.
#[track_caller]
fn assert_mistake(text: &str, place: &str, reason: &str) {
    let found = mistakes(text);
    assert!(
        matches!(&found[..], [(p, r)] if p == place && r.contains(reason)),
        "expected {place}: {reason}\nfound {found:#?}"
    );
}

#[test]
fn reads_the_example_with_every_field() {
    let path = repository().join("docs/bot-example.json");
    let file = read_file(&path, june()).unwrap();
    let Content::Bot(bot) = file.content else {
        panic!("it is a bot");
    };
    assert_eq!(bot.max_duration, Duration::from_secs(40 * 60));
    assert_eq!(bot.mode, Mode::Hard);
    assert_eq!(bot.title, gw_data::TITLES.id("LIGHTBRINGER_TITLE"));
    // GWA2_ID_Items.au3: ID_ESSENCE_OF_CELERITY is 24859
    let celerity = ModelId(24859);
    assert!(
        bot.consumables
            .items
            .contains(&(celerity, Permission::Required))
    );

    let [morgahn, spirits, pyre, monk] = &bot.party.heroes[..] else {
        panic!("there are 4 heroes");
    };
    assert_eq!(morgahn.heroes[0].id, HeroId(11));
    assert_eq!(morgahn.disabled_skills.len(), 8);
    assert_eq!(spirits.heroes.len(), 2);
    assert_eq!(
        spirits.disabled_skills,
        [1, 5].map(|slot| SkillSlot::new(slot).unwrap())
    );
    assert_eq!(pyre.with, Some(Profession::Warrior));
    assert!(monk.heroes.is_empty());
    assert_eq!(monk.profession, Some(Profession::Monk));

    // The first variant changes the mode, the second an item inside of `use`, and nothing else
    let [normal, celerity_allowed] = &bot.variants[..] else {
        panic!("there are 2 variants");
    };
    assert_eq!(normal.bot.mode, Mode::Normal);
    assert_eq!(normal.bot.consumables, bot.consumables);
    let changed = &celerity_allowed.bot;
    assert_eq!(changed.mode, Mode::Hard);
    assert_eq!(changed.consumables.conset, Some(Permission::Allowed));
    assert_eq!(changed.consumables.items.len(), 2);
    assert!(
        changed
            .consumables
            .items
            .contains(&(celerity, Permission::Allowed))
    );

    let Play::Actions(actions) = &bot.play else {
        panic!("it has actions");
    };
    assert_eq!(actions.len(), 22);
    let leftovers = &actions[4];
    assert_eq!(leftovers.fight.range, 2512.0);
    assert!(leftovers.fight.chase && !leftovers.fight.chests);
    // Here `loot` is an item, not whether to pick up items
    assert!(matches!(
        &actions[5].kind,
        ActionKind::Route {
            loot: Some(ModelId(1234)),
            ..
        }
    ));
    assert!(actions[5].fight.loot);
}

#[test]
fn reads_the_examples_in_the_description_of_the_format() {
    let text = std::fs::read_to_string(repository().join("docs/bot-format.md")).unwrap();
    let blocks = text.split("```json").skip(1);
    let blocks = blocks.map(|block| block.split("```").next().unwrap());
    let bots: Vec<_> = blocks
        .filter(|block| block.contains("\"format\""))
        .collect();
    assert_eq!(bots.len(), 2);
    for bot in bots {
        assert_eq!(read(bot).err(), None);
    }
}

/// Those of the original.
#[test]
fn reads_all_campaign_steps() {
    let files = std::fs::read_dir(repository().join("bots/campaign")).unwrap();
    let mut files: Vec<_> = files.map(|file| file.unwrap().path()).collect();
    files.retain(|path| path.extension().is_some_and(|end| end == "json"));
    files.sort();
    assert!(files.len() > 29, "{} files", files.len());
    let found: Vec<_> = files
        .iter()
        .filter_map(|path| read_file(path, june()).err())
        .flatten()
        .map(|mistake| mistake.to_string())
        .collect();
    assert_eq!(found, [""; 0]);
}

#[test]
fn a_place_can_be_held_until_somebody_comes_and_a_bell_rung_twice() {
    let action = read_action(&step_with_action(
        r#"{"do": "hold", "at": [1, 2], "radius": 900, "seconds": 40, "until": {"model": 3129, "at": [3, 4]}}"#,
    ));
    let expected = ActionKind::Hold {
        at: Position::new(1.0, 2.0),
        radius: 900.0,
        timeout: Duration::from_secs(40),
        quiet: None,
        until: Some((ModelId(3129), Position::new(3.0, 4.0))),
    };
    assert_eq!(action.kind, expected);
    let action = read_action(&step_with_action(
        r#"{"do": "use", "at": [1, 2], "times": 2}"#,
    ));
    let expected = ActionKind::Use {
        at: Position::new(1.0, 2.0),
        run: false,
        times: 2,
    };
    assert_eq!(action.kind, expected);
}

#[test]
fn others_can_be_defended_with_heroes_at_flags() {
    let defend = |keys: &str| {
        let text = format!(r#"{{"do": "defend", "who": [{{"model": 3429}}], "at": [1, 2]{keys}}}"#);
        read_action(&bot_with_action(&text)).kind
    };
    let plain = Defend {
        who: vec![ModelId(3429)],
        at: Position::new(1.0, 2.0),
        radius: range::SPIRIT,
        guards: Vec::new(),
        hunt: Vec::new(),
        until: Vec::new(),
        limit: Duration::from_secs(3_600),
    };
    assert_eq!(defend(""), ActionKind::Defend(plain.clone()));
    let all = r#", "radius": 1800, "guards": [{"at": [3, 4], "heroes": [1, 5]}], "hunt": [{"model": 3619}], "until": [{"model": 3905}],
        "seconds": 90"#;
    let guard = Guard {
        at: Position::new(3.0, 4.0),
        heroes: [1, 5].map(|it| HeroIndex::new(it).unwrap()).to_vec(),
    };
    let expected = Defend {
        radius: 1_800.0,
        guards: vec![guard],
        hunt: vec![ModelId(3619)],
        until: vec![ModelId(3905)],
        limit: Duration::from_secs(90),
        ..plain
    };
    assert_eq!(defend(all), ActionKind::Defend(expected));
}

#[test]
fn a_goal_of_a_mission_can_pass_foes_and_guard_somebody() {
    let goal = |keys: &str| {
        let text =
            format!(r#"{{"do": "mission", "goals": [{{"name": "Go", "reach": [1, 2]{keys}}}]}}"#);
        match read_action(&bot_with_action(&text)).kind {
            ActionKind::Mission { mut goals, .. } => goals.remove(0),
            other => panic!("{other:?}"),
        }
    };
    let plain = goal("");
    assert_eq!((plain.passes_others, plain.guarded), (false, None));
    let both = goal(r#", "pass_others": true, "guard": {"model": 3129}"#);
    assert_eq!(
        (both.passes_others, both.guarded),
        (true, Some(ModelId(3129)))
    );
    assert!(!both.is_led);
    assert!(goal(r#", "guard": {"model": 3638, "leads": true}"#).is_led);
    assert!(plain.first.is_empty());
    let first = goal(r#", "first": [{"model": 4179}, {"model": 4177}]"#).first;
    assert_eq!(first, [ModelId(4179), ModelId(4177)]);
}

/// https://wiki.guildwars.com/wiki/Tahnnakai_Temple: freed souls open the doors
#[test]
fn a_goal_of_a_mission_can_tell_who_opens_the_door() {
    let opener = |key: &str| {
        let text =
            format!(r#"{{"do": "mission", "goals": [{{"name": "Go", "reach": [1, 2]{key}}}]}}"#);
        match read_action(&bot_with_action(&text)).kind {
            ActionKind::Mission { goals, .. } => goals[0].opener,
            other => panic!("{other:?}"),
        }
    };
    let kitah = |at| MissionOpener {
        model: ModelId(3258),
        at,
    };
    assert_eq!(opener(""), None);
    let without_place = opener(r#", "opener": {"model": 3258}"#);
    assert_eq!(without_place, Some(kitah(None)));
    let with_place = opener(r#", "opener": {"model": 3258, "at": [3, 4]}"#);
    assert_eq!(with_place, Some(kitah(Some(Position::new(3.0, 4.0)))));
}

/// https://wiki.guildwars.com/wiki/Arborstone: Danika only follows whoever carries the Urn of Saint Viktor.
/// https://wiki.guildwars.com/wiki/Zhu_Hanuku: the Spear of Archemorus hurts him most where it is put down
#[test]
fn a_goal_of_a_mission_can_name_what_the_player_carries() {
    let carries = |key: &str| {
        let text =
            format!(r#"{{"do": "mission", "goals": [{{"name": "Go", "reach": [1, 2]{key}}}]}}"#);
        match read_action(&bot_with_action(&text)).kind {
            ActionKind::Mission { goals, .. } => {
                (goals[0].carries, goals[0].waits, goals[0].strikes)
            }
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(carries(""), (None, None, None));
    assert_eq!(
        carries(r#", "carry": {"model": 6104}"#),
        (Some(ModelId(6104)), None, None)
    );
    assert_eq!(
        carries(r#", "carry": {"model": 6102, "waits": 0, "put_down_beside": {"model": 3148}}"#),
        (
            Some(ModelId(6102)),
            Some(Duration::ZERO),
            Some(ModelId(3148))
        )
    );
}

#[test]
fn a_step_has_the_defaults_of_the_original() {
    let action = read_action(&step_with_action(r#"{"do": "hold", "at": [1, 2]}"#));
    let expected = ActionKind::Hold {
        at: Position::new(1.0, 2.0),
        radius: 2500.0,
        timeout: Duration::from_secs(600),
        quiet: None,
        until: None,
    };
    assert_eq!(action.kind, expected);
    // AutoSweep.au3: AUTO_SWEEP_FIGHT_TIMEOUT_MS
    assert_eq!(action.fight.timeout, Duration::from_secs(180));

    let action = read_action(&step_with_action(
        r#"{"do": "follow", "model": 5, "until": [1, 2]}"#,
    ));
    let expected = ActionKind::Follow {
        model: ModelId(5),
        at: None,
        until: Position::new(1.0, 2.0),
        radius: 800.0,
        range: 240.0,
        timeout: Duration::from_secs(600),
    };
    assert_eq!(action.kind, expected);
}

#[test]
fn answers_are_texts_steps_of_quests_or_numbers() {
    let talk = r#"{"do": "talk", "model": 5, "dialogs": ["0x831801", 132, "I will help."], "expect": "cinematic"}"#;
    let expected = ActionKind::Talk {
        at: None,
        model: Some(ModelId(5)),
        name: None,
        dialogs: vec![
            DialogId(0x831801).into(),
            DialogId(0x84).into(),
            Answer::Text("I will help.".into()),
        ],
        expect: Some(Expect::Cinematic),
        skip_if_done: false,
    };
    assert_eq!(read_action(&step_with_action(talk)).kind, expected);

    // GWA2_ID_Quests.au3: 457. The kinds are from CampaignStory.au3: CampaignStoryQuestKind
    for (written, id) in [
        (r#"{"take": "MISSING_DAUGHTER"}"#, 0x81_C901),
        (r#"{"take": "missing daughter"}"#, 0x81_C901),
        (r#"{"ask": 457}"#, 0x81_C903),
        (r#"{"go_on": 457}"#, 0x81_C904),
        (r#"{"ask_again": 457}"#, 0x81_C905),
        (r#"{"ask_for_reward": 457}"#, 0x81_C906),
        (r#"{"reward": 457}"#, 0x81_C907),
    ] {
        let talk = format!(r#"{{"do": "talk", "model": 5, "dialogs": [{written}]}}"#);
        let ActionKind::Talk { dialogs, .. } = read_action(&step_with_action(&talk)).kind else {
            panic!("{written}");
        };
        assert_eq!(dialogs, [DialogId(id).into()], "{written}");
    }
    for (wrong, place, reason) in [
        (r#""84""#, "", "\"84\""),
        (r#"{"take": "NO_SUCH"}"#, ".take", "no quest"),
        // Two quests have this name
        (r#"{"take": "Into the Breach"}"#, ".take", "no quest"),
        (r#"{"give": 457}"#, ".give", "not a known field"),
        (r#"{"take": 457, "reward": 457}"#, "", "exactly one"),
    ] {
        let talk = format!(r#"{{"do": "talk", "model": 5, "dialogs": [{wrong}]}}"#);
        let place = format!("actions[0].dialogs[0]{place}");
        assert_mistake(&step_with_action(&talk), &place, reason);
    }
}

#[test]
fn a_town_is_the_version_that_is_open() {
    // 642 is the Eye of the North, and 821 its Wintersday version
    let text = step_with_action(r#"{"do": "travel", "map": 55}"#);
    let start = |now| match read_text(&text, Path::new(""), now).unwrap().content {
        Content::Step(step) => {
            let step = written(step);
            (step.start, step.actions[0].kind.clone())
        }
        Content::Bot(_) => panic!("it is a step"),
    };
    let travel = |map| ActionKind::Travel { map: MapId(map) };
    assert_eq!(start(june()), (MapId(642), travel(55)));
    assert_eq!(start(christmas()), (MapId(821), travel(809)));
}

#[test]
fn an_action_changes_the_defaults_of_the_file_and_those_change_the_ones_of_the_format() {
    let bot = read_bot(&bot(r#""fight": {"chase": true, "range": "earshot"},
        "actions": [{"do": "clear", "at": [0, 0], "range": 700, "loot": false}, {"do": "resign"}]"#));
    let file = Fight {
        range: 1012.0,
        timeout: Duration::from_secs(300),
        chase: true,
        call_target: true,
        flag_heroes: false,
        approach_first: false,
        lead_out: false,
        loot: true,
        chests: true,
    };
    assert_eq!(bot.fight, file);
    let Play::Actions(actions) = bot.play else {
        panic!("it has actions");
    };
    let own = Fight {
        range: 700.0,
        loot: false,
        ..file
    };
    assert_eq!(actions[0].fight, own);
    assert_eq!(actions[1].fight, file);
}

#[test]
fn a_mistake_names_file_line_place_and_reason() {
    let text = "{\n\"format\": \"BotsHub campaign step\",\n\"start\": 642,\n\"actions\": [\n\
        {\"do\": \"drop\"},\n{\"do\": \"exit\",\n\"map\": \"MOUNT_QUINKAI\"}\n]\n}";
    let found = read_text(text, Path::new("folder/step.json"), june()).unwrap_err();
    let found: Vec<_> = found.iter().map(ToString::to_string).collect();
    // The missing field has the line of its action
    let expected = [
        "folder/step.json:6: actions[1].at: is missing",
        "folder/step.json:7: actions[1].map: there is no map \"MOUNT_QUINKAI\"",
    ];
    assert_eq!(found, expected);
}

#[test]
fn a_file_that_is_not_json_names_the_line() {
    let found = read("{\n\"format\": \"BotsHub bot\"\n\"version\": 1}").unwrap_err();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, Some(3));
    assert!(found[0].reason.contains("not valid JSON"));
    assert_eq!(read("").unwrap_err().len(), 1);
}

#[test]
fn a_file_that_cannot_be_opened_is_a_mistake() {
    let path = repository().join("docs/no such bot.json");
    let found = read_file(&path, june()).unwrap_err();
    assert_eq!(
        (found.len(), &found[0].file, found[0].line),
        (1, &path, None)
    );
}

#[test]
fn some_editors_mark_the_start_of_a_file() {
    let text = format!("\u{feff}{}", step_with_action(r#"{"do": "drop"}"#));
    assert_eq!(read(&text).err(), None);
}

#[test]
fn finds_all_mistakes_at_once() {
    let text = r#"{
        "format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test",
        "duration": "long",
        "start": 9999,
        "strat": 1,
        "party": {"size": 0},
        "actions": [
            {"do": "exit", "at": [1], "map": 1.5, "nots": ""},
            {"do": "jump"},
            {"do": "wait"}
        ]
    }"#;
    let found = mistakes(text);
    let places: Vec<_> = found.iter().map(|(place, _)| &**place).collect();
    let expected = [
        "duration",
        "start",
        "strat",
        "party.size",
        "actions[0].at",
        "actions[0].map",
        "actions[0].nots",
        "actions[1].do",
        "actions[2].seconds",
    ];
    assert_eq!(places, expected);
}

#[test]
fn a_missing_field_is_a_mistake() {
    assert_mistake(
        &bot_with_action(r#"{"at": [0, 0]}"#),
        "actions[0].do",
        "is missing",
    );
    assert_mistake(
        &step_with_action(r#"{"do": "talk"}"#),
        "actions[0]",
        "`at`, `model`, `name` or `marker`",
    );
    assert_mistake(
        &bot_with(r#""party": {"team": "bot"}"#),
        "party.heroes",
        "is missing",
    );
    assert_mistake(
        &bot_with(r#""party": {"team": "bot", "heroes": [{"with": "monk"}]}"#),
        "party.heroes[0]",
        "`hero` or `profession`",
    );
    let found = mistakes(r#"{"format": "BotsHub bot"}"#);
    let places: Vec<_> = found.iter().map(|(place, _)| &**place).collect();
    let expected = ["version", "name", "category", "duration", "start", ""];
    assert_eq!(places, expected);
}

/// A bot that begins where the player stands, with nothing wrong but what is in `more`.
fn bot_from_here(more: &str, action: &str) -> String {
    let start = r#""start": "here", "party": {"team": "keep"}"#;
    let text = bot(&format!(
        r#""actions": [{{"do": "sweep"}}, {action}]{more}"#
    ));
    text.replace(r#""start": "CAVALON""#, start)
}

#[test]
fn a_bot_can_start_where_the_player_stands() {
    let explore = r#"{"do": "sweep", "hunt": false, "chests": false}"#;
    let bot = read_bot(&bot_from_here("", explore));
    assert_eq!(bot.start, None);
    let Play::Actions(actions) = bot.play else {
        panic!("it has no script");
    };
    let sweep = |hunt| ActionKind::Sweep {
        hunt,
        whole_map: false,
    };
    assert_eq!(actions[0].kind, sweep(true));
    assert_eq!(actions[1].kind, sweep(false));
    assert!(actions[0].fight.chests && !actions[1].fight.chests);
}

#[test]
fn a_script_can_start_where_the_player_stands() {
    let start = r#""start": "here", "party": {"team": "keep"}"#;
    let text = bot(r#""script": "follow.py""#).replace(r#""start": "CAVALON""#, start);
    let bot = read_bot(&text);
    assert_eq!(
        (bot.start, bot.play),
        (None, Play::Script("follow.py".into()))
    );
}

#[test]
fn what_needs_an_outpost_is_a_mistake_without_one() {
    let wait = r#"{"do": "wait", "seconds": 1}"#;
    for (field, place) in [
        (r#", "mode": "hard""#, "mode"),
        (r#", "faction": "luxon""#, "faction"),
        (r#", "gold": 150"#, "gold"),
    ] {
        assert_mistake(&bot_from_here(field, wait), place, "outpost");
    }
    let resign = r#"{"do": "resign"}"#;
    assert_mistake(&bot_from_here("", resign), "actions[1].do", "outpost");
    let text = bot_from_here("", wait).replace("keep", "user");
    assert_mistake(&text, "party.team", "\"keep\"");

    // A word that is not "here" is still the name of a map, and a start that was forgotten is still found
    let text = bot_from_here("", wait).replace(r#""here""#, r#""hier""#);
    assert_mistake(&text, "start", "there is no map");
    let text = bot_from_here("", wait).replace(r#""start": "here","#, "");
    assert_mistake(&text, "start", "is missing");
    // Not for campaign steps
    let step = step_with_action(r#"{"do": "wait", "seconds": 1}"#);
    assert_mistake(
        &step.replace("642", r#""here""#),
        "start",
        "there is no map",
    );
    let step = step_with_action(r#"{"do": "sweep"}"#);
    assert_mistake(&step, "actions[0].do", "not for this kind of file");
}

#[test]
fn an_unknown_field_is_a_mistake() {
    let action = r#"{"do": "clear", "at": [0, 0], "rang": 1500}"#;
    assert_mistake(&bot_with_action(action), "actions[0].rang", "range");
    assert_mistake(
        &bot_with(r#""fight": {"Chase": true}"#),
        "fight.Chase",
        "chase",
    );
    assert_mistake(
        &bot_with(r#""use": {"BIRTHDAY_CUPCAKE": "allowed"}"#),
        "use.BIRTHDAY_CUPCAKE",
        "items",
    );
}

#[test]
fn a_field_that_is_there_twice_is_a_mistake() {
    let action = r#"{"do": "wait", "seconds": 5, "seconds": 6}"#;
    assert_mistake(
        &bot_with_action(action),
        "actions[0].seconds",
        "more than once",
    );
}

#[test]
fn a_wrong_type_is_a_mistake() {
    assert_mistake(
        &bot_with(r#""fight": {"chase": "true"}"#),
        "fight.chase",
        "true or false",
    );
    assert_mistake(
        &bot_with(r#""fight": {"range": "far"}"#),
        "fight.range",
        "\"far\"",
    );
    assert_mistake(
        &bot_with(r#""free_slots": -1"#),
        "free_slots",
        "whole number",
    );
    assert_mistake(&bot_with(r#""description": null"#), "description", "a text");
    assert_mistake(&bot(r#""actions": {}"#), "actions", "a list");
    assert_mistake("[]", "", "an object");
    let wait = |seconds| bot_with_action(&format!(r#"{{"do": "wait", "seconds": {seconds}}}"#));
    // More than a time can hold must not crash either
    for seconds in ["0", "-5", "1e300", "\"5\""] {
        assert_mistake(&wait(seconds), "actions[0].seconds", "seconds above 0");
    }
}

#[test]
fn unknown_names_are_mistakes() {
    let items = r#""use": {"items": {"BIRTHDAY_CAKE": "allowed"}}"#;
    assert_mistake(&bot_with(items), "use.items.BIRTHDAY_CAKE", "no item");
    let heroes = r#""party": {"heroes": [{"hero": ["Xandra", "Xandro"]}]}"#;
    assert_mistake(
        &bot_with(heroes),
        "party.heroes[0].hero[1]",
        "no hero \"Xandro\"",
    );
    let map = r#"{"do": "travel", "map": "CAVALLON"}"#;
    assert_mistake(
        &bot_with_action(map),
        "actions[0].map",
        "no map \"CAVALLON\"",
    );
    assert_mistake(&bot_with(r#""title": "elf""#), "title", "\"norn\"");
    let player = r#""player": [{"profession": "paladin"}]"#;
    assert_mistake(&bot_with(player), "player[0].profession", "profession");
}

#[test]
fn a_title_is_named_without_its_ending() {
    let bot = read_bot(&bot_with(r#""title": "norn""#));
    assert_eq!(bot.title, gw_data::TITLES.id("NORN_TITLE"));
}

#[test]
fn a_bot_has_either_actions_or_a_script() {
    let both = r#""script": "test.py", "actions": [{"do": "resign"}]"#;
    assert_mistake(&bot(both), "", "both");
    assert_mistake(&bot(r#""mode": "hard""#), "", "none");
    assert_mistake(&bot(r#""actions": []"#), "actions", "empty");
}

#[test]
fn a_script_is_a_file_next_to_the_bot() {
    assert_mistake(&bot(r#""script": "../other.py""#), "script", "next to");
    // Nothing is there with this name
    let path = std::env::temp_dir().join(format!("gw-json-{}.json", std::process::id()));
    std::fs::write(&path, bot(r#""script": "gw-json-no-such-script.py""#)).unwrap();
    let found = read_file(&path, june());
    std::fs::remove_file(&path).unwrap();
    let found = found.unwrap_err();
    assert_eq!((found.len(), &*found[0].place), (1, "script"));
}

#[test]
fn a_build_has_to_fit_the_profession() {
    // Of the example: a build for a warrior
    let build = "OQMT844QZqe4ualIXsvgmcHUeAA";
    let player = |profession: &str, build: &str| {
        bot_with(&format!(
            r#""player": [{{"profession": "{profession}", "build": "{build}"}}]"#
        ))
    };
    assert_eq!(read(&player("warrior", build)).err(), None);
    let place = "player[0].build";
    assert_mistake(
        &player("monk", build),
        place,
        "for a warrior, but the character is a monk",
    );
    assert_mistake(&player("any", build), place, "for a warrior");
    assert_mistake(
        &player("warrior", &build[..20]),
        place,
        "its end is missing",
    );

    let hero = |hero: &str| {
        let hero = format!(r#"{{{hero}, "build": "{build}"}}"#);
        bot_with(&format!(r#""party": {{"heroes": [{hero}]}}"#))
    };
    let place = "party.heroes[0].build";
    // Koss is a warrior, and a mercenary hero can be anything
    assert_eq!(
        read(&hero(r#""hero": ["Koss", "Mercenary Hero 1"]"#)).err(),
        None
    );
    assert_mistake(
        &hero(r#""hero": ["Koss", "Xandra"]"#),
        place,
        "Xandra is a ritualist",
    );
    assert_mistake(&hero(r#""profession": "monk""#), place, "a monk");
}

#[test]
fn a_party_has_room_for_its_heroes() {
    let party = |size, heroes: &[&str]| {
        let heroes = heroes.join(", ");
        bot_with(&format!(
            r#""party": {{"size": {size}, "heroes": [{heroes}]}}"#
        ))
    };
    let koss = r#"{"hero": "Koss"}"#;
    let with_monk = r#"{"hero": "Xandra", "with": "monk"}"#;
    let with_warrior = r#"{"hero": "Livia", "with": "warrior"}"#;
    // Only one of the last two comes along
    assert_eq!(
        read(&party(3, &[koss, with_monk, with_warrior])).err(),
        None
    );
    assert_mistake(
        &party(3, &[koss, koss, with_monk]),
        "party.heroes",
        "3 heroes",
    );
    assert_mistake(&party(8, &[koss; 8]), "party.heroes", "8 heroes");
}

#[test]
fn slots_heroes_and_weapon_sets_have_limits() {
    let skill = r#"{"do": "hero_skill", "hero": 1, "slot": 9, "target": "player"}"#;
    assert_mistake(
        &bot_with_action(skill),
        "actions[0].slot",
        "from 1 to 8, not 9",
    );
    let flag = r#"{"do": "flag", "at": [0, 0], "heroes": [1, 8]}"#;
    assert_mistake(
        &bot_with_action(flag),
        "actions[0].heroes[1]",
        "from 1 to 7",
    );
    let weapon = r#"{"do": "weapon", "set": 0}"#;
    assert_mistake(&bot_with_action(weapon), "actions[0].set", "from 1 to 4");
    let heroes = r#""party": {"heroes": [{"hero": "Koss", "disabled_skills": [0]}]}"#;
    assert_mistake(
        &bot_with(heroes),
        "party.heroes[0].disabled_skills[0]",
        "from 1 to 8",
    );
}

#[test]
fn what_a_farm_does_at_a_moment_is_checked() {
    let is_right = |action| assert_eq!(read(&bot_with_action(action)).err(), None);
    is_right(r#"{"do": "hero_skill", "hero": 1, "slot": 1, "after": 0}"#);
    is_right(r#"{"do": "loot", "rounds": 8}"#);
    is_right(r#"{"do": "use_skill", "slot": 6, "foe_near": [-450, -14400], "force": true}"#);
    is_right(r#"{"do": "pull", "at": [0, 0], "range": "earshot"}"#);
    let is_wrong =
        |action: &str, place, part| assert_mistake(&bot_with_action(action), place, part);
    is_wrong(
        r#"{"do": "loot", "rounds": 0}"#,
        "actions[0].rounds",
        "from 1 to 20",
    );
    is_wrong(
        r#"{"do": "use_skill", "slot": 9}"#,
        "actions[0].slot",
        "from 1 to 8",
    );
    is_wrong(
        r#"{"do": "pull", "at": [0, 0]}"#,
        "actions[0].range",
        "missing",
    );
    is_wrong(
        r#"{"do": "leave_outpost", "way": [[0, 0]]}"#,
        "actions[0].map",
        "missing",
    );
    let step = step_with_action(r#"{"do": "pause", "seconds": 1}"#);
    assert_mistake(&step, "actions[0].do", "not for this kind of file");
}

#[test]
fn an_action_is_known_and_made_for_the_kind_of_file() {
    assert_mistake(
        &bot_with_action(r#"{"do": "claer"}"#),
        "actions[0].do",
        "clear",
    );
    let clear = r#"{"do": "clear", "at": [0, 0]}"#;
    assert_mistake(
        &step_with_action(clear),
        "actions[0].do",
        "not for this kind of file",
    );
    // Steps have no fields for fighting
    let route = r#"{"do": "route", "points": [[0, 0]], "chase": true}"#;
    assert_mistake(
        &step_with_action(route),
        "actions[0].chase",
        "not a known field",
    );
}

#[test]
fn a_format_that_is_unknown_or_newer_is_not_read() {
    let text =
        |format, version| format!(r#"{{"format": "{format}", "version": {version}, "new": 1}}"#);
    assert_mistake(&text("BotsHub recording", 1), "format", "BotsHub bot");
    assert_mistake(&text("BotsHub bot", 2), "version", "newer");
}

#[test]
fn a_variant_is_checked_like_the_bot() {
    let text = bot_with(
        r#""gold": "much", "variants": [
        {"name": "One", "mode": "easy"},
        {"fight": {"chase": 1}},
        {"name": "Three", "category": "Farms", "variants": []}]"#,
    );
    let found = mistakes(&text);
    let mut places: Vec<_> = found.iter().map(|(place, _)| &**place).collect();
    places.sort_unstable();
    // The gold is wrong in the bot, not in the variants
    let expected = [
        "gold",
        "variants[0].mode",
        "variants[1].fight.chase",
        "variants[1].name",
        "variants[2].category",
        "variants[2].variants",
    ];
    assert_eq!(places, expected);
}

/// What only Mount Qinkai needs.
const QINKAI: &str = r#""mode": "hard", "party": {"team": "keep"},
    "fight": {"chase": true, "loot": false, "chests": false},
    "actions": [
        {"do": "run", "points": [[0, 0]]},
        {"do": "exit", "at": [0, 0], "map": "MOUNT_QINKAI"},
        {"do": "blessing", "at": [0, 0], "faction": "luxon"},
        {"do": "clear", "at": [0, 0], "range": "spirit"},
        {"do": "check_vanquished"}"#;

fn not_built_yet(text: &str) -> Vec<(String, Option<usize>)> {
    let parts = read(text).expect("the file is valid").not_built_yet();
    parts
        .into_iter()
        .map(|part| (part.place, part.line))
        .collect()
}

#[test]
fn what_mount_qinkai_needs_can_be_played() {
    assert_eq!(not_built_yet(&bot(&format!("{QINKAI}]"))), []);
}

#[test]
fn names_what_cannot_be_played_yet() {
    for (play, place) in [
        (r#""script": "test.py""#, "script"),
        (r#""planned": true"#, "planned"),
    ] {
        assert_eq!(not_built_yet(&bot(play))[0].0, place);
    }
}

#[test]
fn a_mission_can_be_listed_before_a_bot_plays_it() {
    let listed = |play: &str| bot(play).replace(r#""duration": 20,"#, "");
    let planned = r#""story": {"campaign": "Factions", "place": 2}, "planned": true"#;
    let mission = read_bot(&listed(planned));
    let story = Story {
        campaign: StoryCampaign::Factions,
        place: 2,
    };
    assert_eq!(
        (mission.story, mission.play, mission.duration),
        (Some(story), Play::Planned, Duration::ZERO)
    );
    // What is played needs its duration all the same
    assert_mistake(
        &listed(r#""actions": [{"do": "wait", "seconds": 1}]"#),
        "duration",
        "is missing",
    );
}

#[test]
fn a_farm_says_what_it_gives_and_only_what_is_in_the_list() {
    let wait = r#""actions": [{"do": "wait", "seconds": 1}]"#;
    let farm = read_bot(&bot(&format!(r#""gives": ["loot", "nicholas"], {wait}"#)));
    assert_eq!(farm.gives, [Farmed::Loot, Farmed::Nicholas]);
    assert_eq!(read_bot(&bot(wait)).gives, []);
    for (gives, place, reason) in [
        (r#"["gold"]"#, "gives[0]", "\"loot\""),
        ("[]", "gives", "is empty"),
    ] {
        let text = bot(&format!(r#""gives": {gives}, {wait}"#));
        assert_mistake(&text, place, reason);
    }
}

#[test]
fn a_mission_is_either_played_or_only_listed() {
    let wait = r#""actions": [{"do": "wait", "seconds": 1}]"#;
    for (fields, place, reason) in [
        (format!(r#""planned": true, {wait}"#), "", "this has both"),
        (r#""planned": false"#.into(), "planned", "must be true"),
        (
            format!(r#""story": {{"campaign": "Cantha", "place": 1}}, {wait}"#),
            "story.campaign",
            "\"Factions\"",
        ),
    ] {
        assert_mistake(&bot(&fields), place, reason);
    }
}

#[test]
fn a_campaign_step_is_written_or_played_by_a_bot_or_by_the_user() {
    let step = |fields: &str| format!(r#"{{"format": "BotsHub campaign step", {fields}}}"#);
    let play = |fields: &str| match read(&step(fields)).unwrap().content {
        Content::Step(step) => step.play,
        Content::Bot(_) => panic!("this is a bot"),
    };
    let bot = "../missions/nightfall/chahbek_village.json";
    for (from, start) in [("", None), (r#", "start": 642"#, Some(MapId(642)))] {
        let by_bot = play(&format!(r#""bot": "{bot}"{from}"#));
        let bot = bot.into();
        assert_eq!(by_bot, StepPlay::Bot { bot, start });
    }
    let by_hand = play(r#""by_hand": ["Looking For Trouble", "To Zen Daijun"]"#);
    let quests = ["Looking For Trouble", "To Zen Daijun"].map(str::to_owned);
    assert_eq!(by_hand, StepPlay::ByHand(quests.into()));
    let actions = r#""start": 642, "actions": [{"do": "drop"}]"#;
    let StepPlay::Written(step_with_koss) = play(&format!(
        r#"{actions}, "optional": true, "needs": ["Koss"]"#
    )) else {
        panic!("it has actions");
    };
    assert!(step_with_koss.optional);
    assert_eq!(step_with_koss.needs[0].display_name, "Koss");

    let both = step(&format!(r#""bot": "{bot}", {actions}"#));
    assert_eq!(mistakes(&both).len(), 1, "actions");
    for (fields, place, reason) in [
        (r#""by_hand": []"#, "by_hand", "is empty"),
        (r#""bot": "C:\\chahbek.json""#, "bot", "from the folder"),
        (r#""bot": "chahbek""#, "bot", "from the folder"),
        (
            r#""bot": "chahbek.json", "needs": ["Koss"]"#,
            "needs",
            "is not a known field",
        ),
        (r#""start": 642"#, "actions", "is missing"),
    ] {
        assert_mistake(&step(fields), place, reason);
    }
}

#[test]
fn what_only_bots_have_is_a_mistake_in_a_campaign_step() {
    for (action, place) in [
        (
            r#"{"do": "exit", "at": [0, 0], "map": 55, "part": true}"#,
            "part",
        ),
        (
            r#"{"do": "wait_map", "map": 55, "mission": true}"#,
            "mission",
        ),
        (
            r#"{"do": "talk", "at": [0, 0], "dialogs": ["0x838201"], "skip_if_done": true}"#,
            "skip_if_done",
        ),
        (r#"{"do": "loot"}"#, "model"),
        (r#"{"do": "abandon", "quest": "MISSING_DAUGHTER"}"#, "do"),
        (
            r#"{"do": "buy", "material": "BONE", "amount": 10, "gold": 1}"#,
            "do",
        ),
    ] {
        assert_eq!(read(&bot_with_action(action)).err(), None, "{action}");
        let found = mistakes(&step_with_action(action));
        assert_eq!(found[0].0, format!("actions[0].{place}"), "{action}");
    }
}

#[test]
fn what_is_bought_has_limits_that_make_sense() {
    let buy = |fields: &str| bot_with_action(&format!(r#"{{"do": "buy", {fields}}}"#));
    // GWA2_ID_Items.au3: ID_BONE is 921
    let action = read_action(&buy(r#""material": "BONE", "amount": 2000, "gold": 40000"#));
    let expected = ActionKind::Buy {
        material: ModelId(921),
        amount: 2000,
        gold: 40_000,
    };
    assert_eq!(action.kind, expected);
    for (fields, place, reason) in [
        // It belongs to another trader
        (
            r#""material": "RUBY", "amount": 10, "gold": 1"#,
            "material",
            "no basic material \"RUBY\"",
        ),
        (
            r#""material": "BONE", "amount": 15, "gold": 1"#,
            "amount",
            "multiple of 10",
        ),
        (
            r#""material": "BONE", "amount": 10, "gold": 0"#,
            "gold",
            "from 1 to 1000000",
        ),
        (r#""material": "BONE", "amount": 10"#, "gold", "is missing"),
        (
            r#""material": "BONE", "amount": 10, "gold": 1, "optional": true"#,
            "optional",
            "spends gold",
        ),
    ] {
        assert_mistake(&buy(fields), &format!("actions[0].{place}"), reason);
    }
}

#[test]
fn only_what_the_quest_log_shows_can_be_left_out() {
    let talk = r#"{"do": "talk", "at": [0, 0], "dialogs": ["0x84"], "skip_if_done": true}"#;
    let place = "actions[0].skip_if_done";
    assert_mistake(&bot_with_action(talk), place, "takes a quest");
    let quest = r#"{"do": "abandon", "quest": "MISSING_SON"}"#;
    assert_mistake(&bot_with_action(quest), "actions[0].quest", "no quest");
    let wait = r#"{"do": "loot", "seconds": 5}"#;
    assert_mistake(&bot_with_action(wait), "actions[0].seconds", "`model`");
}

#[test]
fn an_item_is_meant_by_its_model_its_place_or_both() {
    let item = |fields: &str| {
        let text = bot_with_action(&format!(r#"{{"do": "loot", "seconds": 5, {fields}}}"#));
        match read_action(&text).kind {
            ActionKind::Loot { item, .. } => item,
            other => panic!("{other:?}"),
        }
    };
    let (at, model) = (Some(Position::new(1.0, 2.0)), Some(ModelId(7)));
    let both = ItemFilter { model, at };
    assert_eq!(item(r#""model": 7, "at": [1, 2]"#), both);
    let place = ItemFilter { model: None, at };
    assert_eq!(item(r#""at": [1, 2]"#), place);
    // In a campaign step only the model
    let step = step_with_action(r#"{"do": "loot", "at": [1, 2]}"#);
    assert_eq!(mistakes(&step)[0].0, "actions[0].model");
}

#[test]
fn only_the_team_of_the_user_can_need_a_hero() {
    let bot = |party: &str| {
        bot(&format!(
            r#""party": {party}, "actions": [{{"do": "resign"}}]"#
        ))
    };
    let needs = &read_bot(&bot(r#"{"needs": ["Koss"]}"#)).party.needs;
    assert_eq!(needs[0].display_name, "Koss");
    let alone = bot(r#"{"team": "none", "needs": ["Koss"]}"#);
    assert_mistake(&alone, "party.needs", "team of the user");
}

/// Mantids, with a mistake or without.
fn equipment(text: &str) -> String {
    bot(&format!(
        r#""actions": [{{"do": "resign"}}], "player": [{{"profession": "ranger", "equipment": {text}}}]"#
    ))
}

#[test]
fn equipment_is_shown_with_what_runes_and_insignias_give_together() {
    let text = equipment(
        r#"{"items": [
            {"set": 3, "item": "one-handed weapon", "energy": 5, "longer_enchantments": 20},
            {"item": "shield", "health": -50, "armor_against": {"piercing damage": 10}, "mods": ["for Tactics"]}],
          "insignias": "Survivor", "runes": ["Superior Vigor", "Major Expertise", "Attunement"],
          "ranks": {"Beast Mastery": 8, "Expertise": 14}, "note": "Eat well"}"#,
    );
    let player = &read_bot(&text).player[0];
    let lines = player.equipment.as_ref().unwrap().lines();
    // 40 of the insignias, 50 - 35 of the runes
    assert_eq!(
        lines,
        [
            "Set 3: one-handed weapon (+5 energy, 20% longer enchantments)",
            "Shield (for Tactics, -50 health, +10 armor against piercing damage)",
            "Armor: Survivor insignias; runes Superior Vigor, Major Expertise, Attunement",
            "Runes and insignias: +55 health, +2 energy",
            "With runes and headgear: 14 Expertise, 8 Beast Mastery",
            "Eat well",
        ]
    );
    // Bots of others may still have a plain text
    let player = &read_bot(&equipment(r#""A staff""#)).player[0];
    assert_eq!(player.equipment.as_ref().unwrap().lines(), ["A staff"]);
}

#[test]
fn equipment_that_the_profession_cannot_wear_is_a_mistake() {
    let place = |rest: &str| format!("player[0].equipment.{rest}");
    for (text, at, reason) in [
        (
            r#"{"insignias": "Sentrie"}"#,
            "insignias[0]",
            "\"Sentrie\" is not an insignia",
        ),
        (
            r#"{"insignias": "Knight's"}"#,
            "insignias[0]",
            "\"Knight's\" is only for a warrior",
        ),
        (
            r#"{"insignias": ["Blessed"]}"#,
            "insignias",
            "must be one name, or 5 for head, chest, hands, legs and feet",
        ),
        (
            r#"{"runes": ["Superior Curses"]}"#,
            "runes[0]",
            "\"Superior Curses\" is only for a necromancer",
        ),
        (
            r#"{"ranks": {"Cooking": 3}}"#,
            "ranks.Cooking",
            "is not an attribute",
        ),
        (r#"{"rune": "Vitae"}"#, "rune", ""),
    ] {
        assert_mistake(&equipment(text), &place(at), reason);
    }
}

//! Records small scenarios of the simulated game. Expected times are worked out from its numbers: a walk of 290 per second.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gw_core::*;
use gw_record::{EVERY, Entry, Offer, Recorder, Side, What};
use gw_sim::*;

const FIELD: MapId = MapId(200);

/// A file that can be read while it is written.
#[derive(Clone, Default)]
struct Paper(Arc<Mutex<Vec<u8>>>);

impl Write for Paper {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Paper {
    fn entries(&self) -> Vec<Entry> {
        let text = String::from_utf8(self.0.lock().unwrap().clone()).unwrap();
        text.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn find<T>(&self, which: impl Fn(&What) -> Option<T>) -> Vec<T> {
        self.entries()
            .iter()
            .filter_map(|it| which(&it.what))
            .collect()
    }
}

fn start(sim: &Sim) -> (Recorder<Paper>, Paper) {
    let paper = Paper::default();
    let bot = Some(("Test", "test.json"));
    let clock = Duration::from_millis(1_000);
    let recorder = Recorder::start(paper.clone(), sim.now(), clock, bot, Some("Tester One"));
    (recorder.unwrap(), paper)
}

fn watch(recorder: &mut Recorder<Paper>, sim: &Sim, time: Duration) {
    let end = sim.now() + time;
    while sim.now() < end {
        recorder.look(sim).unwrap();
        sim.sleep(EVERY);
    }
}

fn at(x: f32, y: f32) -> Position {
    Position::new(x, y)
}

fn field() -> Map {
    Map::explorable(FIELD, at(0.0, 0.0))
}

fn flare() -> SimSkill {
    // GWA2_ID_Skills.au3: ID_FLARE
    SimSkill::damage(194, 400)
        .recharge(ms(5_000))
        .activation(ms(1_000))
}

fn use_skill(sim: &Sim, target: AgentId) {
    let slot = SkillSlot::new(1).unwrap();
    let target = Some(target);
    sim.send(&Command::UseSkill { slot, target }).unwrap();
}

#[test]
fn a_kill_can_be_followed_from_the_cast_to_the_death() {
    let fighter = Character::new()
        .professions(Profession::Elementalist, None)
        .skill(flare());
    let sim = Scenario::new(field().foe(Foe::at(900.0, 0.0).model(ModelId(77)).boss()))
        .player(fighter)
        .start();
    let foe = sim.world(|world| world.foes()[0].id);
    let me = sim.player_id().unwrap();
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(400));
    use_skill(&sim, foe);
    watch(&mut recorder, &sim, ms(3_000));

    let seen = paper.find(|what| match what {
        What::Seen {
            agent,
            side,
            model,
            boss,
            ..
        } => Some((*agent, *side, *model, *boss)),
        _ => None,
    });
    assert!(seen.contains(&(foe.0, Side::Foe, 77, true)), "{seen:?}");
    assert!(seen.contains(&(me.0, Side::Me, 0, false)), "{seen:?}");
    let mut story = paper.find(|what| match what {
        What::Casts { agent, name, .. } => Some(format!("{agent} casts {name:?}")),
        What::Recharges { member, slot, .. } => Some(format!("{member} used {slot}")),
        What::Died { agent } => Some(format!("{agent} died")),
        _ => None,
    });
    assert_eq!(story[0], format!("{me} casts Some(\"Flare\")"));
    // Both can be seen at the same look
    story[1..].sort();
    let mut rest = ["0 used 1".to_owned(), format!("{foe} died")];
    rest.sort();
    assert_eq!(story[1..], rest);
}

#[test]
fn heroes_are_recorded_like_the_player() {
    let healer = Character::new()
        .professions(Profession::Monk, Some(Profession::Mesmer))
        .attribute(AttributeId(13), 12);
    let player = Character::new().professions(Profession::Warrior, None);
    // GWA2_ID.au3: ID_DUNKORO
    let sim = Scenario::new(field())
        .player(player)
        .hero(HeroId(7), healer)
        .start();
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(200));
    let parties = paper.find(|what| match what {
        What::Party { members, .. } => Some(members.clone()),
        _ => None,
    });
    assert_eq!(parties.len(), 1);
    let hero = &parties[0][1];
    assert_eq!((hero.member, hero.hero.as_deref()), (1, Some("Dunkoro")));
    assert_eq!(hero.professions, ["monk", "mesmer"]);
    assert_eq!(hero.attributes["Healing Prayers"], 12);
    let places = paper.find(|what| match what {
        What::Places { all } => Some(all.clone()),
        _ => None,
    });
    let place = places[0].iter().find(|place| Some(place.a) == hero.agent);
    assert_eq!(place.unwrap().en, Some(100));
}

#[test]
fn a_walk_is_written_at_each_look_and_standing_is_not() {
    let sim = Scenario::new(field()).start();
    let (mut recorder, paper) = start(&sim);
    sim.send(&Command::Move(at(290.0, 0.0))).unwrap();
    watch(&mut recorder, &sim, ms(10_000));
    let ways = paper.find(|what| match what {
        What::Places { all } => Some(all[0].x),
        _ => None,
    });
    // A second of walking has 5 looks. The first and the last place come on top, and one between them
    assert!((5..=7).contains(&ways.len()), "{ways:?}");
    assert_eq!(ways.last(), Some(&290));
}

#[test]
fn the_same_map_again_begins_anew() {
    let town = MapId(1);
    let sim = Scenario::new(Map::outpost(town, at(0.0, 0.0))).start();
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(400));
    let district = District::English;
    let travel = Command::Travel {
        map: town,
        region: district.region(),
        number: 0,
        language: district.language(),
    };
    sim.send(&travel).unwrap();
    watch(&mut recorder, &sim, ms(8_000));
    let maps = paper.find(|what| match what {
        What::Map { id, explorable, .. } => Some((*id, *explorable)),
        _ => None,
    });
    assert_eq!(maps, [(1, false), (1, false)]);
}

/// As in a real run: the last hits before a portal came with the numbers of agents that are others on the next map.
#[test]
fn hits_from_the_last_map_are_left_out() {
    let next = MapId(201);
    let here =
        field()
            .foe(Foe::at(500.0, 0.0).health(1_000))
            .exit(at(-300.0, 0.0), next, at(0.0, 0.0));
    let sim = Scenario::new(here)
        .map(Map::explorable(next, at(0.0, 0.0)))
        .player(Character::new().skill(flare()))
        .start();
    let foe = sim.world(|world| world.foes()[0].id);
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(1_000));
    use_skill(&sim, foe);
    // Nobody looks before the next map
    sim.sleep(ms(2_000));
    sim.send(&Command::Move(at(-300.0, 0.0))).unwrap();
    sim.sleep(ms(10_000));
    assert_eq!(sim.map().unwrap().id, next);
    watch(&mut recorder, &sim, ms(500));
    let maps = paper.find(|what| match what {
        What::Map { id, .. } => Some(*id),
        _ => None,
    });
    assert_eq!(maps, [FIELD.0, next.0]);
    let hit = |what: &What| matches!(what, What::Hit { .. }).then_some(());
    assert_eq!(paper.find(hit).len(), 0);
}

#[test]
fn what_cannot_be_read_for_a_moment_is_written_later() {
    let sim = Scenario::new(field().foe(Foe::at(3_000.0, 0.0))).start();
    sim.world(|world| world.unreadable(Value::Agents, ms(1_500)));
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(1_000));
    let seen = |what: &What| matches!(what, What::Seen { .. }).then_some(());
    assert_eq!(paper.find(seen).len(), 0);
    watch(&mut recorder, &sim, ms(2_000));
    assert_eq!(paper.find(seen).len(), 2);
}

#[test]
fn a_closed_game_ends_the_recording_but_not_the_file() {
    let sim = Scenario::new(field()).start();
    let (mut recorder, paper) = start(&sim);
    recorder.look(&sim).unwrap();
    sim.world(|world| world.close_client());
    let result = recorder.look(&sim);
    assert_eq!(result, Err(Error::GameClosed));
    recorder.end(sim.now(), &result).unwrap();
    let last = paper.entries().pop().unwrap().what;
    assert_eq!(
        last,
        What::End {
            error: Some("the game client was closed".into())
        }
    );
}

#[test]
fn what_the_bot_says_is_in_it_without_the_name_of_the_character() {
    let sim = Scenario::new(field()).start();
    let (mut recorder, paper) = start(&sim);
    let event = Event::Message {
        level: Level::Warning,
        text: "Tester One is stuck".into(),
    };
    recorder.hears(ms(500), &event).unwrap();
    let entry = paper.entries().pop().unwrap();
    let expected = What::Message {
        level: "warning".into(),
        text: "<character> is stuck".into(),
    };
    assert_eq!((entry.t, entry.what), (500, expected));
}

#[test]
fn what_the_player_wears_is_written_with_its_numbers_and_runes() {
    // A sword of 15 to 22 that needs 9, and armor with a superior rune.
    // Utils-Items_Modstructs.au3: STRUCT_ASSASSIN_RUNES_SUPERIOR_SHADOW_ARTS
    let sword = [[9, 20, 0x98, 0x27], [15, 22, 0xA8, 0xA7]].concat();
    let armor = [[1, 2, 3, 4], [3, 0x1F, 0xE8, 0x21], [0x7B, 2, 0, 0]].concat();
    let worn =
        |model, kind, mods: &[u8]| Stuff::new(ModelId(model)).kind(kind).mods(mods).equipped();
    let sim = Scenario::new(field())
        .carries(worn(1, 27, &sword).customised())
        .carries(worn(2, 5, &armor))
        .carries(Stuff::new(ModelId(3)))
        .start();
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(3_000));
    let worn = paper.find(|what| match what {
        What::Worn { items } => Some(items.clone()),
        _ => None,
    });
    // Once on each map is enough
    assert_eq!(worn.len(), 1);
    let [sword, armor] = &worn[0][..] else {
        panic!("{worn:?}")
    };
    assert_eq!(
        (sword.damage, sword.needs, sword.shield),
        (Some((15, 22)), 9, None)
    );
    assert_eq!((sword.customised, armor.customised), (true, false));
    assert_eq!(armor.upgrades, ["ASSASSIN_RUNES_SUPERIOR_SHADOW_ARTS"]);
    assert_eq!(armor.damage, None);
}

/// As recorded in the game: Shadow Form was used again while it was still on, and nothing told that it lasts longer.
#[test]
fn an_effect_that_is_renewed_while_it_is_on_is_written_again() {
    let form = SkillId(826);
    let stuff = Stuff::new(ModelId(1)).lasting().effect(form, ms(5_000));
    let player = Character::new().professions(Profession::Assassin, None);
    let sim = Scenario::new(field()).player(player).carries(stuff).start();
    let bag = sim.bag(BagIndex::new(1).unwrap()).unwrap().unwrap();
    let item = bag.items[0].1.id;
    let (mut recorder, paper) = start(&sim);
    sim.send(&Command::UseItem(item)).unwrap();
    watch(&mut recorder, &sim, ms(3_000));
    sim.send(&Command::UseItem(item)).unwrap();
    watch(&mut recorder, &sim, ms(8_000));
    let effects = paper.find(|what| match what {
        What::Effect { skill, on, .. } => Some((*skill, *on)),
        _ => None,
    });
    assert_eq!(effects, [(826, true), (826, true), (826, false)]);
}

/// A folder that is gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("rust4gw-record-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        Self(folder)
    }

    fn files(&self) -> Vec<PathBuf> {
        let files = fs::read_dir(&self.0).into_iter().flatten();
        files.map(|file| file.unwrap().path()).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Two squares of 200 beside each other are one piece, and the one over the left of them is linked to it.
#[test]
fn the_ground_of_a_map_gets_a_file_when_it_has_loaded() {
    let folder = Folder::new("loaded");
    let ground = gw_sim::Ground::drawn(&["#.", "##"]);
    let map = Map::explorable(FIELD, at(100.0, 100.0)).ground(ground);
    let sim = Scenario::new(map).player(Character::new()).start();
    let (recorder, _) = start(&sim);
    let mut recorder = recorder.with_ground_in(folder.0.clone());
    watch(&mut recorder, &sim, ms(2_900));
    assert!(folder.files().is_empty());
    watch(&mut recorder, &sim, ms(1_200));
    let files = folder.files();
    assert_eq!(files.len(), 1);
    let file: serde_json::Value = serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap();
    assert_eq!(file["id"], 200);
    let pieces = "[[0,[200,0,400],[0,0,400]],[0,[400,0,200],[200,0,200]]]";
    assert_eq!(file["pieces"].to_string(), pieces);
    assert_eq!(file["links"].to_string(), "[[0,1]]");
}

/// In the made-up game the ground rises by 1 for each 10 to the east.
#[test]
fn the_heights_of_the_ground_follow_its_shape() {
    let folder = Folder::new("heights");
    let record = |lines: &[&str]| {
        let map = Map::explorable(FIELD, at(100.0, 100.0)).ground(gw_sim::Ground::drawn(lines));
        let sim = Scenario::new(map).player(Character::new()).start();
        let (recorder, _) = start(&sim);
        let mut recorder = recorder.with_ground_in(folder.0.clone());
        watch(&mut recorder, &sim, ms(8_000));
        let text = fs::read(&folder.files()[0]).unwrap();
        serde_json::from_slice::<serde_json::Value>(&text).unwrap()
    };
    // 400 wide and 200 high: a point at least every 150
    let file = record(&["##"]);
    let row = [0, 13, 27, 40];
    let all = [row, row, row].concat();
    let heights = serde_json::json!([{ "columns": 4, "all": all }]);
    assert_eq!(file["heights"], heights);

    // A file of an older version has none. This is more than the game is asked for at once: 28 points in 3 rows, 20 times
    let mut old = file;
    old.as_object_mut().unwrap().remove("heights");
    fs::write(&folder.files()[0], old.to_string()).unwrap();
    let file = record(&["####################"; 20]);
    let pieces = file["heights"].as_array().unwrap();
    assert_eq!(pieces.len(), 20);
    for piece in pieces {
        let all = piece["all"].as_array().unwrap();
        assert_eq!((piece["columns"].as_u64(), all.len()), (Some(28), 84));
        assert_eq!((&all[0], &all[83]), (&0.into(), &400.into()));
    }
}

/// While a map loads, the game can still have the ground of the one before, or a half of it.
#[test]
fn ground_that_is_known_or_wrong_is_not_written() {
    let folder = Folder::new("known");
    let square = || gw_sim::Ground::drawn(&["##", "##"]);
    let go = |start_at: Position, ground| {
        let map = Map::explorable(FIELD, start_at).ground(ground);
        let sim = Scenario::new(map).player(Character::new()).start();
        let (recorder, _) = start(&sim);
        let mut recorder = recorder.with_ground_in(folder.0.clone());
        watch(&mut recorder, &sim, ms(8_000));
        folder.files().len()
    };
    assert_eq!(go(at(5_000.0, 100.0), square()), 0);
    assert_eq!(go(at(100.0, 100.0), square().incomplete()), 0);
    assert_eq!(go(at(100.0, 100.0), square()), 1);
    // One that is there stays, and after it was deleted there is a new one
    let file = &folder.files()[0];
    fs::write(file, "mine").unwrap();
    assert_eq!(go(at(100.0, 100.0), square()), 1);
    assert_eq!(fs::read(file).unwrap(), b"mine");
    fs::remove_file(file).unwrap();
    assert_eq!(go(at(100.0, 100.0), square()), 1);
}

#[test]
fn a_town_gets_a_file_too_but_a_mission_of_the_same_number_counts_more() {
    let folder = Folder::new("town");
    let visit = |map: Map, rows: &[&str]| {
        let map = map.ground(gw_sim::Ground::drawn(rows));
        let sim = Scenario::new(map).player(Character::new()).start();
        let (recorder, _) = start(&sim);
        let mut recorder = recorder.with_ground_in(folder.0.clone());
        watch(&mut recorder, &sim, ms(8_000));
        let files = folder.files();
        assert_eq!(files.len(), 1);
        let file: serde_json::Value =
            serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap();
        (file["town"].clone(), file["pieces"][0][2][2].clone())
    };
    let town = || Map::outpost(FIELD, at(100.0, 100.0));
    let mission = || Map::explorable(FIELD, at(100.0, 100.0));
    assert_eq!(visit(town(), &["##"]), (true.into(), 400.into()));
    assert_eq!(visit(mission(), &["###"]), (false.into(), 600.into()));
    assert_eq!(visit(town(), &["##"]), (false.into(), 600.into()));
}

/// Somebody who only walks is written every 0.2 s, but a hit cannot wait for that.
#[test]
fn two_hits_a_tenth_of_a_second_apart_are_seen_as_two() {
    let sim = Scenario::new(field().foe(Foe::at(500.0, 0.0).health(100)))
        .player(Character::new())
        .start();
    let foe = sim.world(|world| world.foes()[0].id);
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(100));
    for health in [0.9, 0.7] {
        sim.world(|world| world.set_health(foe, health));
        watch(&mut recorder, &sim, ms(100));
    }
    let health = paper.find(|what| match what {
        What::Places { all } => all.iter().find(|it| it.a == foe.0).map(|it| it.hp),
        _ => None,
    });
    assert_eq!(health, [100, 90, 70]);
}

#[test]
fn hits_tell_who_whom_and_how_much_and_health_is_written_less_often() {
    let sim = Scenario::new(field().foe(Foe::at(500.0, 0.0).health(1_000)))
        .player(Character::new().skill(flare()))
        .start();
    let (me, foe) = sim.world(|world| (world.player().unwrap().id, world.foes()[0].id));
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(100));
    use_skill(&sim, foe);
    watch(&mut recorder, &sim, ms(2_000));
    let hits = || {
        paper.find(|what| match what {
            What::Hit {
                agent,
                by,
                name,
                part,
                points,
                ..
            } => Some((*agent, *by, name.clone(), *part, *points)),
            _ => None,
        })
    };
    // 400 of 1000
    let hit = (foe.0, me.0, Some("damage".to_owned()), -0.4, Some(-400));
    assert_eq!(hits()[0], hit);
    // And the foe hits back
    assert!(hits().iter().any(|it| (it.0, it.1) == (me.0, foe.0)));

    // Now it is known that hits are told, so health alone can wait for a second
    let health = || {
        paper.find(|what| match what {
            What::Places { all } => all.iter().find(|it| it.a == foe.0).map(|it| it.hp),
            _ => None,
        })
    };
    let before = health().len();
    for percent in (50..60).rev() {
        sim.world(|world| world.set_health(foe, percent as f32 / 100.0));
        watch(&mut recorder, &sim, ms(100));
    }
    let after = health();
    assert!(after.len() - before <= 2, "{after:?}");
    // But not the end
    sim.world(|world| world.set_health(foe, 0.0));
    watch(&mut recorder, &sim, ms(100));
    assert_eq!(health().last(), Some(&0));
}

/// A recording without hits is better than none, but it has to say so, and must not leave out health then.
#[test]
fn without_messages_of_the_server_the_recording_says_so_once_and_follows_the_health() {
    let sim = Scenario::new(field().foe(Foe::at(500.0, 0.0).health(100)))
        .player(Character::new())
        .start();
    sim.world(|world| world.lose_next_of(9, |it| *it == Command::WatchFights));
    let foe = sim.world(|world| world.foes()[0].id);
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(3_000));
    let warnings = paper.find(|what| match what {
        What::Message { level, text } if level == "warning" => Some(text.clone()),
        _ => None,
    });
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    for health in [0.9, 0.8, 0.7] {
        sim.world(|world| world.set_health(foe, health));
        watch(&mut recorder, &sim, ms(100));
    }
    let mut health = paper.find(|what| match what {
        What::Places { all } => all.iter().find(|it| it.a == foe.0).map(|it| it.hp),
        _ => None,
    });
    health.dedup();
    assert_eq!(health, [100, 90, 80, 70]);
}

/// The one without items is written after some tries, so that one can see it.
#[test]
fn what_heroes_wear_is_written_once_on_a_map() {
    let item = |id, model| Item::new(ItemId(id), ModelId(model));
    let monk = || Character::new().professions(Profession::Monk, None);
    let dressed = monk().wears(vec![item(5, 300), item(6, 400)]);
    let sim = Scenario::new(field())
        .player(Character::new())
        .hero(HeroId(7), dressed)
        .hero(HeroId(4), monk())
        .start();
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(10_000));
    let worn = paper.find(|what| match what {
        What::HeroWorn {
            member,
            weapon,
            items,
            ..
        } => Some((
            *member,
            *weapon,
            items.iter().map(|it| it.model).collect::<Vec<_>>(),
        )),
        _ => None,
    });
    assert_eq!(worn, [(1, Some(5), vec![300, 400]), (2, None, vec![])]);
}

/// Seven guards, of whom six are read, and two wolves, of whom only the first shows that the game knows nothing.
#[test]
fn what_some_foes_of_each_kind_hold_is_written() {
    let item = |id, model| Item::new(ItemId(id), ModelId(model));
    let mut map = field();
    for number in 0..7 {
        let holds = vec![item(10 + number, 300), item(20 + number, 400)];
        let guard = Foe::at(700.0 + 10.0 * number as f32, 0.0).model(ModelId(50));
        map = map.foe(guard.holds(holds));
    }
    for x in [800.0, 810.0] {
        map = map.foe(Foe::at(x, 0.0).model(ModelId(60)));
    }
    let sim = Scenario::new(map).player(Character::new()).start();
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(15_000));
    let held = paper.find(|what| match what {
        What::FoeHolds {
            weapon,
            offhand,
            items,
            ..
        } => Some((weapon.is_some(), offhand.is_some(), items.len())),
        _ => None,
    });
    let of = |wanted| held.iter().filter(|it| **it == wanted).count();
    assert_eq!(of((true, true, 2)), 6, "{held:?}");
    assert_eq!(of((false, false, 0)), 1, "{held:?}");
    assert_eq!(held.len(), 7);
}

const FIRST: DialogId = DialogId(0x84);
const SECOND: DialogId = DialogId(0x85);

#[test]
fn an_animal_is_recorded_with_its_name_and_is_no_foe() {
    let field = Map::explorable(MapId(2), at(0.0, 0.0));
    let field = field.npc(
        Npc::at(500.0, 0.0)
            .model(ModelId(41))
            .name("Tiger")
            .animal(),
    );
    let sim = Scenario::new(field).start();
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(2_500));
    let seen = paper.find(|what| match what {
        What::Seen { side, model, .. } if *side != Side::Me => Some((*side, *model)),
        _ => None,
    });
    assert_eq!(seen, [(Side::Animal, 41)]);
    let names = paper.find(|what| match what {
        What::Name { name, .. } => Some(name.clone()),
        _ => None,
    });
    assert_eq!(names, ["Tiger"]);
}

#[test]
fn each_kind_of_foe_is_recorded_with_its_name_once() {
    let foe = |x, model| Foe::at(x, 3_000.0).model(ModelId(model));
    let field = Map::explorable(MapId(2), at(0.0, 0.0));
    let field = field.foe(foe(0.0, 41)).foe(foe(200.0, 41));
    // More than are asked for at once
    let field = (42..48).fold(field, |field, model| field.foe(foe(400.0, model)));
    let sim = Scenario::new(field).start();
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(2_500));
    let mut names = paper.find(|what| match what {
        What::Name { name, .. } => Some(name.clone()),
        _ => None,
    });
    names.sort();
    let all: Vec<_> = (41..48).map(|model| format!("Foe {model}")).collect();
    assert_eq!(names, all);
}

#[test]
fn an_npc_in_a_town_is_recorded_with_its_name_and_each_page_of_its_dialog() {
    let npc = Npc::at(100.0, 0.0)
        .name("Kwat [Guide]")
        .says("Hello, Tester One.")
        .text(FIRST, "Tell Tester One more")
        .answer(FIRST, |world| world.say("The end.", &[(SECOND, "Bye")]));
    let town = Map::outpost(MapId(1), at(0.0, 0.0)).npc(npc);
    let sim = Scenario::new(town).start();
    let npc = sim.agents().unwrap()[1].id;
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(2_500));
    sim.send(&Command::TalkTo(npc)).unwrap();
    watch(&mut recorder, &sim, ms(2_000));
    sim.send(&Command::Dialog(FIRST)).unwrap();
    watch(&mut recorder, &sim, ms(2_000));
    // Nothing leads to the first page again, also not the answer before
    sim.send(&Command::Dialog(SECOND)).unwrap();
    watch(&mut recorder, &sim, ms(6_000));
    sim.send(&Command::TalkTo(npc)).unwrap();
    watch(&mut recorder, &sim, ms(2_000));

    let names = paper.find(|what| match what {
        What::Name { agent, name } => Some((*agent, name.clone())),
        _ => None,
    });
    assert_eq!(names, [(npc.0, "Kwat [Guide]".to_owned())]);
    let talks = paper.find(|what| matches!(what, What::Talk { .. }).then(|| what.clone()));
    let page = |after: Option<DialogId>, says: &str, offer: DialogId, text: &str| What::Talk {
        agent: npc.0,
        after: after.map(|id| id.0),
        text: Some(says.into()),
        offers: vec![Offer {
            id: offer.0,
            text: Some(text.into()),
        }],
    };
    let first = page(None, "Hello, <character>.", FIRST, "Tell <character> more");
    let second = page(Some(FIRST), "The end.", SECOND, "Bye");
    assert_eq!(talks, [first.clone(), second, first]);
}

#[test]
fn a_shop_is_recorded_with_its_wares_and_the_prices_a_trader_names() {
    let trader = Npc::at(100.0, 0.0).trader([(ModelId(930), 7_000), (ModelId(948), 90)]);
    let sim = Scenario::new(Map::outpost(MapId(1), at(0.0, 0.0)).npc(trader)).start();
    let npc = sim.agents().unwrap()[1].id;
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(300));
    sim.send(&Command::ChangeTarget(npc)).unwrap();
    sim.send(&Command::TalkTo(npc)).unwrap();
    watch(&mut recorder, &sim, ms(3_000));
    let shops = paper.find(|what| match what {
        What::Shop {
            agent,
            kind,
            counts,
            wares,
        } => Some((*agent, kind.clone(), counts.clone(), wares.clone())),
        _ => None,
    });
    let [(agent, kind, counts, wares)] = &shops[..] else {
        panic!("{shops:?}");
    };
    assert_eq!((*agent, kind.as_str()), (npc.0, "trader"));
    assert_eq!(counts[..], [2]);
    let models: Vec<_> = wares.iter().map(|ware| ware.model).collect();
    assert_eq!(models, [930, 948]);
    assert!(wares.iter().all(|ware| ware.name.is_some()), "{wares:?}");

    let item = ItemId(wares[0].item);
    let deal = Deal::Buy;
    sim.send(&Command::AskPrice { item, deal }).unwrap();
    watch(&mut recorder, &sim, ms(1_000));
    let prices = paper.find(|what| match what {
        What::Price { item, price } => Some((*item, *price)),
        _ => None,
    });
    assert_eq!(prices, [(item.0, 7_000)]);
}

#[test]
fn a_shop_whose_wares_cannot_be_read_is_recorded_too() {
    let trader = Npc::at(100.0, 0.0).trader([]);
    let sim = Scenario::new(Map::outpost(MapId(1), at(0.0, 0.0)).npc(trader)).start();
    let npc = sim.agents().unwrap()[1].id;
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(300));
    sim.send(&Command::ChangeTarget(npc)).unwrap();
    sim.send(&Command::TalkTo(npc)).unwrap();
    watch(&mut recorder, &sim, ms(20_000));
    let shops = paper.find(|what| match what {
        What::Shop { agent, wares, .. } => Some((*agent, wares.len())),
        _ => None,
    });
    assert_eq!(shops, [(npc.0, 0)]);
}

#[test]
fn projectiles_and_what_lands_at_a_place_are_written() {
    let sim = Scenario::new(field().foe(Foe::at(500.0, 0.0)))
        .player(Character::new())
        .start();
    let foe = sim.world(|world| world.foes()[0].id);
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(1_000));
    let arrow = Told::Projectile {
        agent: foe,
        to: at(3.4, -8.0),
        kind: [0, 9, 143, 1],
        is_attack: true,
    };
    let fire = Told::EffectAt {
        agent: foe,
        at: at(100.0, 200.0),
        plane: 1,
        effect: 77,
        more: [6, 7],
    };
    sim.world(|world| {
        world.tells(0, arrow);
        world.tells(0, fire);
    });
    watch(&mut recorder, &sim, ms(100));
    let found = paper.find(|what| match what {
        What::Projectile { .. } | What::EffectAt { .. } => Some(what.clone()),
        _ => None,
    });
    let expected = [
        What::Projectile {
            agent: foe.0,
            x: 3,
            y: -8,
            kind: [0, 9, 143, 1],
            attack: true,
            ago: 0,
        },
        What::EffectAt {
            agent: foe.0,
            x: 100,
            y: 200,
            p: 1,
            effect: 77,
            more: [6, 7],
            ago: 0,
        },
    ];
    assert_eq!(found, expected);
}

#[test]
fn a_dropped_item_is_written_once_and_a_vanquish_when_its_count_changes() {
    let map = field()
        .foe(Foe::at(500.0, 0.0))
        .foe(Foe::at(900.0, 0.0))
        .item(at(50.0, 60.0), Stuff::new(ModelId(77)));
    let sim = Scenario::new(map)
        .player(Character::new())
        .hard_mode()
        .start();
    let foe = sim.world(|world| world.foes()[0].id);
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(3_000));
    sim.world(|world| world.kill(foe));
    watch(&mut recorder, &sim, ms(3_000));
    let drops = paper.find(|what| match what {
        What::Dropped { model, x, y, .. } => Some((*model, *x, *y)),
        _ => None,
    });
    assert_eq!(drops, [(77, 50, 60)]);
    let counts = paper.find(|what| match what {
        What::Vanquish { killed, left } => Some((*killed, *left)),
        _ => None,
    });
    assert_eq!(counts, [(0, 2), (1, 1)]);
}

#[test]
fn adrenaline_is_written_when_it_changes() {
    let sim = Scenario::new(field().foe(Foe::at(500.0, 0.0).health(1_000)))
        .player(
            Character::new()
                .professions(Profession::Warrior, None)
                .skill(flare())
                .skill(flare().adrenaline(100)),
        )
        .start();
    let foe = sim.world(|world| world.foes()[0].id);
    let (mut recorder, paper) = start(&sim);
    watch(&mut recorder, &sim, ms(1_000));
    let lines = || {
        paper.find(|what| match what {
            What::Adrenaline { member, points } => Some((*member, *points)),
            _ => None,
        })
    };
    // Nothing before the first hit
    assert_eq!(lines(), []);
    use_skill(&sim, foe);
    watch(&mut recorder, &sim, ms(4_000));
    let first = lines()[0];
    assert_eq!((first.0, first.1[0]), (0, 0));
    assert!(first.1[1] > 0, "{first:?}");
}

#[test]
fn doors_are_written_when_one_opens_or_closes_and_anew_on_each_map() {
    let town = MapId(1);
    let ground = gw_sim::Ground::drawn(&["#####"]);
    let ground = ground.plane(&["#...."]).plane(&["....#"]).door(1);
    let sim = Scenario::new(Map::outpost(town, at(500.0, 100.0)).ground(ground))
        .at(ms(8_000), |world| world.close_door(2))
        .at(ms(30_000), |world| {
            world.open_door(1);
            world.open_door(2);
        })
        .start();
    let (mut recorder, paper) = start(&sim);
    let doors = || {
        paper.find(|what| match what {
            What::Doors { closed } => Some(closed.clone()),
            _ => None,
        })
    };
    watch(&mut recorder, &sim, ms(12_000));
    assert_eq!(doors(), [vec![1], vec![1, 2]]);
    let district = District::English;
    let travel = Command::Travel {
        map: town,
        region: district.region(),
        number: 0,
        language: district.language(),
    };
    sim.send(&travel).unwrap();
    watch(&mut recorder, &sim, ms(25_000));
    assert_eq!(doors(), [vec![1], vec![1, 2], vec![1, 2], vec![]]);
}

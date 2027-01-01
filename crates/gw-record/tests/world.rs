//! Puts recordings of made-up runs together, some of the simulated game and some written by hand.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::Duration;

use gw_core::*;
use gw_record::world::{
    self, Added, Counts, Group, Kind, KnownKind, MapSeen, NpcsOfMap, Numbers, Question,
};
use gw_record::{EVERY, Recorder};
use gw_sim::*;

/// One recording. It has to be readable.
fn add(home: &Path, recording: &Path) -> std::result::Result<Added, String> {
    let added = world::add(home, &[recording.to_owned()], true)?;
    match added.left_out.first() {
        Some(error) => Err(error.clone()),
        None => Ok(added),
    }
}

/// A folder of the program that is gone after the test.
struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("rust4gw-world-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join(gw_record::FOLDER)).unwrap();
        Self(folder)
    }

    /// Adds a recording with these lines after the first.
    fn add(&self, clock: u64, lines: &str) -> Added {
        add(&self.0, &self.write(clock, lines)).unwrap()
    }

    fn write(&self, clock: u64, lines: &str) -> PathBuf {
        let path = self.path(clock);
        let start = format!(
            r#"{{"t":0,"is":"start","format":"Rust4GW recording","version":1,"clock":{clock},"bot":null,"file":null}}"#
        );
        fs::write(&path, format!("{start}\n{lines}")).unwrap();
        path
    }

    fn path(&self, clock: u64) -> PathBuf {
        self.0
            .join(gw_record::FOLDER)
            .join(format!("{clock}.jsonl"))
    }

    fn foes(&self) -> Vec<Kind> {
        world::kinds(&self.0).unwrap()
    }

    fn drones(&self) -> Vec<KnownKind> {
        world::known_foes(&self.0, "Mantid Drone").unwrap()
    }

    fn change(&self, sql: &str) {
        world::sql(&self.0, sql, true).unwrap();
    }

    fn sql(&self, sql: &str) -> String {
        world::sql(&self.0, sql, false).unwrap()
    }

    /// The database of the repository, without what was recorded: that grows, and the tests have their own.
    fn with_our_database(self) -> Self {
        let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../world/world.db");
        fs::create_dir_all(self.0.join("world")).unwrap();
        fs::copy(ours, self.0.join("world/world.db")).unwrap();
        self.change(
            "DELETE FROM visit; DELETE FROM spawn_group; DELETE FROM seen_foe; DELETE FROM npc; DELETE FROM npc_visit;",
        );
        self
    }

    fn npcs(&self) -> NpcsOfMap {
        world::npcs(&self.0, 81).unwrap().unwrap()
    }

    fn map(&self) -> MapSeen {
        world::map(&self.0, 239).unwrap().unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const ARRIVED: &str = r#"{"t":0,"is":"map","id":239,"name":"Wajjun Bazaar","explorable":true,"since":500}
{"t":0,"is":"party","hard_mode":true,"members":[]}
{"t":0,"is":"seen","agent":1,"side":"me","model":3,"level":20,"profession":"ranger","boss":false}
{"t":0,"is":"places","all":[{"a":1,"x":0,"y":0,"hp":100}]}
"#;

fn foe(t: u64, agent: u32, model: u32, place: &str) -> String {
    format!(
        r#"{{"t":{t},"is":"seen","agent":{agent},"side":"foe","model":{model},"level":25,"profession":"necromancer","boss":false}}
{{"t":{t},"is":"places","all":[{{"a":{agent},"hp":100,{place}}}]}}
"#
    )
}

/// All the way from the simulated game: what the recorder writes is what is understood here.
#[test]
fn a_fight_gives_the_place_and_the_numbers_of_a_foe() {
    let home = Home::new("fight");
    let field = Map::explorable(MapId(239), Position::new(0.0, 0.0)).foe(
        Foe::at(3_000.0, 400.0)
            .model(ModelId(77))
            .health(350)
            .damage(1),
    );
    let sim = Scenario::new(field)
        .player(Character::new().damage(100))
        .hard_mode()
        .start();
    let foe = sim.world(|world| world.foes()[0].id);
    let path = home.path(1);
    let clock = Duration::from_secs(1);
    let file = File::create(&path).unwrap();
    let mut recorder = Recorder::start(file, sim.now(), clock, None, None).unwrap();
    let mut watch = |time| {
        let end = sim.now() + time;
        while sim.now() < end {
            recorder.look(&sim).unwrap();
            sim.sleep(EVERY);
        }
    };
    watch(ms(400));
    sim.send(&Command::Move(Position::new(2_100.0, 400.0)))
        .unwrap();
    watch(ms(9_000));
    sim.send(&Command::Attack(foe)).unwrap();
    watch(ms(9_000));
    assert!(sim.agent(foe).unwrap().unwrap().is_dead());

    let added = add(&home.0, &path).unwrap();
    assert_eq!((added.visits, added.new_groups, added.new_kinds), (1, 1, 1));
    let map = home.map();
    let group = &map.groups[0];
    let spawn = &group.foes[0];
    assert_eq!(
        (spawn.model, spawn.x, spawn.y, group.hard),
        (77, 3_000, 400, true)
    );
    assert_eq!((group.seen, group.of), (1, 1));
    assert!(!spawn.walking && !spawn.appeared);

    let foes = home.foes();
    let numbers = &foes[0].stats[0];
    // Every foe of the simulated game has level 20
    assert_eq!((numbers.map, numbers.hard, numbers.level), (239, true, 20));
    assert_eq!((numbers.seen, numbers.died), (1, 1));
    assert_eq!(numbers.max_health["350"], 1);
    // The simulated game attacks every 1.33 s and walks 290 in a second
    assert_eq!(numbers.attack_time["1.33"], 1);
    assert!(numbers.speed.keys().eq(["290"]), "{:?}", numbers.speed);
    // It notices at 1010. The player goes on for one look
    let at: Vec<u32> = numbers
        .noticed_at
        .keys()
        .map(|it| it.parse().unwrap())
        .collect();
    assert!(at.len() == 1 && (900..=1_050).contains(&at[0]), "{at:?}");
}

/// Those from before the speed was recorded.
#[test]
fn an_older_recording_gives_the_speed_of_patrols_by_the_places() {
    let home = Home::new("older");
    let at = |t: u64, x: u32, hp: u32| {
        format!(
            r#"{{"t":{t},"is":"places","all":[{{"a":7,"x":{x},"y":0,"hp":{hp}}}]}}{}"#,
            "\n"
        )
    };
    // 150 in a second on patrol. In a fight it may have stopped in between, so that says nothing
    let lines = ARRIVED.to_owned()
        + &foe(0, 7, 5, r#""x":4000,"y":0"#)
        + &at(1_001, 3_850, 100)
        + &at(2_001, 3_560, 80)
        + &at(2_201, 3_500, 80);
    home.add(1, &lines);
    let foes = home.foes();
    let numbers = &foes[0].stats[0];
    assert!(numbers.patrol_speed.keys().eq(["150"]), "{numbers:?}");
    assert!(numbers.speed.is_empty(), "{numbers:?}");
}

/// The recording was begun in the middle of a fight.
#[test]
fn the_place_of_a_foe_that_is_already_hurt_is_not_its_own() {
    let home = Home::new("hurt");
    let hurt = foe(0, 7, 5, r#""x":1000,"y":0"#).replace(r#""hp":100"#, r#""hp":40"#);
    let added = home.add(1, &(ARRIVED.to_owned() + &hurt));
    assert_eq!((added.new_groups, added.new_kinds), (0, 1));
}

#[test]
fn the_same_recording_counts_only_once() {
    let home = Home::new("twice");
    let lines = ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":0"#);
    assert_eq!(home.add(1, &lines).visits, 1);
    let before = (home.map().groups, home.foes());
    assert_eq!(home.add(1, &lines), Added::default());
    assert_eq!((home.map().groups, home.foes()), before);
}

/// On 2027-01-01 the bot was started twice on the same visit of Unwaking Waters, and the foes that it met first already fought when the
/// second recording began.
#[test]
fn recordings_that_go_on_with_the_same_stay_are_one_visit() {
    let home = Home::new("goes-on");
    let came = |since: u64| ARRIVED.replace("500", &since.to_string());
    let first = came(500)
        + &foe(0, 7, 5, r#""x":1000,"y":0"#)
        + &foe(0, 8, 5, r#""x":3000,"y":0"#)
        + &counter(100, 0, 3);
    // A minute later one of them fights somewhere else, one is where it was, and another one comes into sight
    let second = came(60_500)
        + &foe(0, 7, 5, r#""x":500,"y":300,"f":true,"v":288"#).replace(r#""hp":100"#, r#""hp":40"#)
        + &foe(0, 8, 5, r#""x":3000,"y":0"#)
        + &counter(100, 0, 3)
        + &foe(9_000, 9, 5, r#""x":6000,"y":0"#)
        + &counter(40_000, 3, 0);
    // The same map again, but the player came there anew
    let third = came(500) + &foe(0, 7, 5, r#""x":1000,"y":0"#);
    let files = [
        home.write(1_000_000, &first),
        home.write(1_060_000, &second),
        home.write(1_200_000, &third),
    ];
    let now = || {
        let foes = home.map().groups;
        let foes = foes.iter().flat_map(|group| &group.foes);
        let places: Vec<_> = foes.map(|it| it.x).collect();
        let runs = home.sql("SELECT seconds, dead_before, killed, still_left FROM seen_run");
        (home.map().visits.len(), places, runs)
    };

    let added = world::add(&home.0, &files[..2], true).unwrap();
    assert_eq!((added.visits, added.runs), (1, 1), "{added}");
    let (visits, places, runs) = now();
    assert_eq!((visits, places), (1, vec![1_000, 3_000, 6_000]));
    assert!(runs.ends_with("\n100\t0\t3\t0"), "{runs}");

    let added = world::add(&home.0, &files, true).unwrap();
    assert_eq!((added.visits, added.runs), (1, 0), "{added}");
    let all = now();
    assert_eq!((all.0, &all.1), (2, &vec![1_000, 3_000, 6_000]));
    world::add_again(&home.0, true).unwrap();
    assert_eq!(now(), all);
}

/// The second one could be in from a time when the first one was still missing.
#[test]
fn a_stay_of_which_the_later_part_is_known_is_not_counted_twice() {
    let home = Home::new("later-part");
    let came = |since: u64| ARRIVED.replace("500", &since.to_string());
    let stands = foe(0, 7, 5, r#""x":1000,"y":0"#);
    let files = [
        home.write(1_000_000, &(came(500) + &stands)),
        home.write(
            1_060_000,
            &(came(60_500) + &stands + &counter(20_000, 0, 1)),
        ),
    ];
    assert_eq!(world::add(&home.0, &files[1..], true).unwrap().visits, 1);
    let added = world::add(&home.0, &files, true).unwrap();
    assert_eq!((added.visits, added.left_out.len()), (0, 1), "{added}");
    assert_eq!(home.foes()[0].stats[0].seen, 1);
    // Reading all again puts them together
    world::add_again(&home.0, true).unwrap();
    assert_eq!(home.map().visits.len(), 1);
    assert_eq!(world::add(&home.0, &files, true).unwrap(), Added::default());
}

#[test]
fn a_group_whose_foes_walk_about_and_change_stays_one_group() {
    let home = Home::new("again");
    let stands = |foes: &[(u32, i32, i32)]| {
        let line = |(agent, (model, x, y)): (usize, &(u32, i32, i32))| {
            foe(0, 10 + agent as u32, *model, &format!(r#""x":{x},"y":{y}"#))
        };
        ARRIVED.to_owned() + &foes.iter().enumerate().map(line).collect::<String>()
    };
    let visits = [
        // Three together, and one far away
        [(5, 1_000, 0), (5, 1_200, 0), (6, 1_400, 0), (5, 3_000, 0)],
        // All stand elsewhere, and of the three another one is of the other kind
        [
            (6, 1_300, 400),
            (6, 1_500, 400),
            (5, 1_700, 400),
            (5, 2_900, 100),
        ],
    ];
    assert_eq!(home.add(1, &stands(&visits[0])).new_groups, 2);
    assert_eq!(home.add(2, &stands(&visits[1])).new_groups, 0);
    // A fight began before all three were seen
    assert_eq!(home.add(3, &stands(&visits[0][1..])).new_groups, 0);

    let map = home.map();
    let sizes = |group: &Group| (group.seen, group.of, group.foes.len());
    assert_eq!(
        map.groups.iter().map(sizes).collect::<Vec<_>>(),
        [(3, 3, 3), (3, 3, 1)]
    );
    let group = &map.groups[0];
    // The middles are 1200, 0 and 1500, 400 and 1300, 0
    assert!((group.x - 4_000.0 / 3.0).abs() < 0.1, "{}", group.x);
    assert!((group.y - 400.0 / 3.0).abs() < 0.1, "{}", group.y);
    assert_eq!(group.sizes, BTreeMap::from([(2, 1), (3, 2)]));
    let kinds: Vec<_> = group
        .kinds
        .iter()
        .map(|((model, _), it)| (*model, it.count))
        .collect();
    assert_eq!(kinds, [(5, 4), (6, 4)]);
    // As they really stood in one visit
    let places: Vec<_> = group.foes.iter().map(|it| (it.model, it.x)).collect();
    assert_eq!(places, [(5, 1_000), (5, 1_200), (6, 1_400)]);
    assert_eq!(home.foes()[0].stats[0].seen, 7);
    let count = home.sql("SELECT count(*) FROM foe_on_map WHERE map_name = 'Wajjun Bazaar'");
    assert!(count.contains('4'), "{count}");
}

#[test]
fn a_look_at_what_would_change_changes_nothing() {
    let home = Home::new("look");
    let near = ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":0"#);
    home.add(1, &near);
    let file = home.0.join("world/world.db");
    let logs = home
        .0
        .join(gw_record::VISITS_FOLDER)
        .join("239 Wajjun Bazaar.json");
    let before = (fs::read(&file).unwrap(), fs::read(&logs).unwrap());
    let start = r#"{"t":0,"is":"start","format":"Rust4GW recording","version":1,"clock":2,"bot":null,"file":null}"#;
    let more = near + &foe(0, 8, 5, r#""x":3000,"y":0"#);
    fs::write(home.path(2), format!("{start}\n{more}")).unwrap();
    fs::write(home.path(3), "no recording").unwrap();

    let both = [home.path(2), home.path(3)];
    let would = world::add(&home.0, &both, false).unwrap();
    assert_eq!(
        (would.visits, would.new_groups, would.left_out.len()),
        (1, 1, 1)
    );
    let line = "Wajjun Bazaar (239): before 1 foes in 1 groups from 1 visits, then 2 foes in 2 groups from 2 visits";
    assert_eq!(would.maps, [line]);
    assert_eq!((fs::read(&file).unwrap(), fs::read(&logs).unwrap()), before);

    assert_eq!(world::add(&home.0, &both, true).unwrap(), would);
    assert_eq!(home.map().groups.len(), 2);
}

#[test]
fn two_halves_of_a_group_are_not_counted_twice() {
    let home = Home::new("halves");
    let stand = |places: &[i32]| {
        let line =
            |(agent, x): (usize, &i32)| foe(0, 10 + agent as u32, 5, &format!(r#""x":{x},"y":0"#));
        ARRIVED.to_owned() + &places.iter().enumerate().map(line).collect::<String>()
    };
    let groups = || {
        let map = home.map();
        let size = |group: &Group| (group.seen, group.usual_size(), group.foes.len());
        map.groups.iter().map(size).collect::<Vec<_>>()
    };
    // Taken for two at first, then in one, and then apart again
    home.add(1, &stand(&[1_000, 1_100, 1_900, 2_000]));
    assert_eq!(groups(), [(1, 2, 2), (1, 2, 2)]);
    home.add(2, &stand(&[1_000, 1_300, 1_700, 2_000]));
    assert_eq!(groups(), [(2, 4, 4)]);
    home.add(3, &stand(&[1_100, 1_200, 1_900, 2_000]));
    assert_eq!(groups(), [(3, 4, 4)]);
    // More than it ever had: another one beside it
    home.add(4, &stand(&[1_000, 1_300, 1_700, 2_000, 2_700]));
    assert_eq!(groups(), [(4, 4, 4), (1, 1, 1)]);
}

#[test]
fn a_part_that_stands_far_from_the_middle_of_its_group_is_no_new_group() {
    let home = Home::new("part");
    let stand = |places: &[i32]| {
        let line =
            |(agent, x): (usize, &i32)| foe(0, 10 + agent as u32, 5, &format!(r#""x":{x},"y":0"#));
        ARRIVED.to_owned() + &places.iter().enumerate().map(line).collect::<String>()
    };
    // The middle is at 2000. Then the first two have walked on, to 900 on average
    home.add(1, &stand(&[1_000, 1_500, 2_000, 2_500, 3_000]));
    home.add(2, &stand(&[800, 1_000, 2_000, 2_500, 3_000]));
    let map = home.map();
    assert_eq!(map.groups.len(), 1);
    assert_eq!(map.groups[0].sizes, BTreeMap::from([(5, 2)]));
}

/// In two recordings of The Eternal Grove about 50 foes came out of the same gate. In the second one they were nearer to a group of 5.
#[test]
fn many_foes_are_not_taken_for_a_few_that_were_nearer() {
    let home = Home::new("many");
    let stand = |places: &[i32]| {
        let line =
            |(agent, x): (usize, &i32)| foe(0, 10 + agent as u32, 5, &format!(r#""x":{x},"y":0"#));
        ARRIVED.to_owned() + &places.iter().enumerate().map(line).collect::<String>()
    };
    // The middles are at 1,050 and 2,250, and then that of the six at 1,550
    home.add(
        1,
        &stand(&[1_000, 1_100, 2_000, 2_100, 2_200, 2_300, 2_400, 2_500]),
    );
    let added = home.add(2, &stand(&[1_300, 1_400, 1_500, 1_600, 1_700, 1_800]));
    assert_eq!(added.new_groups, 0);
    let map = home.map();
    let size = |group: &Group| (group.seen, group.foes.len());
    let sizes: Vec<_> = map.groups.iter().map(size).collect();
    assert_eq!(sizes, [(1, 2), (2, 6)]);
}

/// In three visits of Jaya Bluffs groups of Sensali were elsewhere each time, whole or in parts, and the same number was killed.
#[test]
fn a_group_that_has_walked_on_is_not_added_again() {
    let home = Home::new("walked");
    let stand = |foes: &[(u32, i32)]| {
        let line = |(agent, (model, x)): (usize, &(u32, i32))| {
            foe(0, 10 + agent as u32, *model, &format!(r#""x":{x},"y":0"#))
        };
        ARRIVED.to_owned() + &foes.iter().enumerate().map(line).collect::<String>()
    };
    let groups = || {
        let map = home.map();
        let size = |group: &Group| (group.x as i32, group.seen, group.of, group.foes.len());
        map.groups.iter().map(size).collect::<Vec<_>>()
    };
    home.add(1, &stand(&[(5, 1_000), (5, 1_200), (5, 1_400)]));
    // Two of them are 2,000 away, and the third stands alone
    let added = home.add(2, &stand(&[(5, 1_200), (5, 3_000), (5, 3_200)]));
    assert_eq!(added.new_groups, 0);
    assert_eq!(groups(), [(1_200, 2, 2, 3)]);
    // All of them are gone from there
    let added = home.add(3, &stand(&[(5, 3_000), (5, 3_200), (5, 3_400)]));
    assert_eq!(added.new_groups, 0);
    assert_eq!(groups(), [(1_200, 2, 2, 3)]);
    // It is whole, so others of this kind are new. And so are those of another kind
    let whole = [(5, 1_000), (5, 1_200), (5, 1_400)];
    let more = [(5, 3_000), (6, 4_000)];
    assert_eq!(
        home.add(4, &stand(&[&whole[..], &more].concat()))
            .new_groups,
        2
    );
}

#[test]
fn a_patrol_that_is_met_at_the_other_end_of_its_way_is_the_same() {
    let home = Home::new("ends");
    let walks = |model: u32, from: i32, to: i32| {
        let step = (to - from) / 4;
        let line = |second: i32| {
            let (t, x) = (1_000 * second, from + step * second);
            format!(r#"{{"t":{t},"is":"places","all":[{{"a":7,"x":{x},"y":0,"hp":100,"v":130}}]}}"#)
                + "\n"
        };
        let first = foe(0, 7, model, &format!(r#""x":{from},"y":0,"v":130"#));
        ARRIVED.to_owned() + &first + &(1..5).map(line).collect::<String>()
    };
    home.add(1, &walks(5, 1_000, 2_200));
    home.add(2, &walks(5, 3_400, 2_200));
    let groups = || {
        home.map()
            .groups
            .iter()
            .map(|it| it.seen)
            .collect::<Vec<_>>()
    };
    assert_eq!(groups(), [2]);
    // Another one that only comes by
    home.add(3, &walks(6, 3_400, 2_200));
    assert_eq!(groups(), [2, 1]);
}

#[test]
fn a_visit_that_did_not_come_near_says_nothing_about_a_place() {
    let home = Home::new("far");
    let way = r#"{"t":60000,"is":"places","all":[{"a":1,"x":9000,"y":0,"hp":100}]}
"#;
    home.add(
        1,
        &(ARRIVED.to_owned() + way + &foe(60_000, 7, 5, r#""x":13800,"y":0"#)),
    );
    home.add(2, ARRIVED);
    let group = &home.map().groups[0];
    assert_eq!((group.seen, group.of), (1, 1));
}

#[test]
fn only_the_first_place_of_a_foe_counts() {
    let home = Home::new("first");
    let lines = ARRIVED.to_owned()
        + &foe(0, 7, 5, r#""x":4000,"y":0,"v":100"#)
        + r#"{"t":5000,"is":"places","all":[{"a":7,"x":3000,"y":0,"hp":100,"v":100}]}
{"t":9000,"is":"gone","agents":[7]}
"#
        // The same one comes back, and another is there that was dead before
        + &foe(20_000, 7, 5, r#""x":4600,"y":900"#)
        + r#"{"t":20000,"is":"seen","agent":8,"side":"foe","model":5,"level":25,"profession":null,"boss":false}
{"t":20000,"is":"died","agent":8}
{"t":20000,"is":"places","all":[{"a":8,"x":4700,"y":0,"hp":0}]}
"#
        // Comes running from out of sight, and out of nowhere
        + &foe(30_000, 9, 5, r#""x":4800,"y":0,"f":true"#)
        + &foe(30_000, 10, 6, r#""x":500,"y":0,"f":true"#);
    home.add(1, &lines);
    let places: Vec<_> = home
        .map()
        .groups
        .iter()
        .flat_map(|it| &it.foes)
        .map(|it| (it.x, it.walking, it.appeared, it.player))
        .collect();
    assert_eq!(
        places,
        [(500, false, true, Some((0, 0))), (4_000, true, false, None)]
    );
    let foes = home.foes();
    assert_eq!(foes[0].stats[0].died, 0);
}

/// As the yetis that came with a boss on Jaya Bluffs, already running at other foes: without them the map had too few foes.
#[test]
fn a_foe_that_was_only_seen_running_or_fighting_is_not_forgotten() {
    let home = Home::new("runs");
    let lines = ARRIVED.to_owned()
        + &foe(30_000, 7, 5, r#""x":4800,"y":0,"v":380"#)
        + &foe(31_000, 8, 5, r#""x":4700,"y":100,"f":true"#)
        // Comes back into sight, so it is no other one
        + r#"{"t":32000,"is":"gone","agents":[8]}
"#
        + &foe(33_000, 8, 5, r#""x":4500,"y":0,"f":true"#)
        // This one stands in peace, and is in a group
        + &foe(40_000, 9, 6, r#""x":4900,"y":0"#);
    home.add(1, &lines);
    let map = home.map();
    let running: Vec<_> = map
        .running
        .iter()
        .map(|it| (it.model, it.x, it.y))
        .collect();
    assert_eq!(running, [(5, 4_800, 0), (5, 4_700, 100)]);
    let in_groups = map.groups.iter().flat_map(|it| &it.foes);
    assert!(in_groups.map(|it| it.model).eq([6]));
}

#[test]
fn a_bot_is_told_the_places_of_foes_that_the_game_counts_from_the_start() {
    let home = Home::new("places");
    let lines = ARRIVED.to_owned()
        + &foe(30_000, 7, 5, r#""x":4900,"y":0"#)
        // Out of nowhere, and running from elsewhere
        + &foe(40_000, 8, 5, r#""x":500,"y":0"#)
        + &foe(50_000, 9, 5, r#""x":4800,"y":2000,"v":380"#);
    home.add(1, &lines);
    // In normal mode, there can be others
    let normal = ARRIVED.replace(r#""hard_mode":true"#, r#""hard_mode":false"#);
    home.add(2, &(normal + &foe(30_000, 7, 5, r#""x":-4900,"y":0"#)));
    let places = world::places_of_foes(&home.0).unwrap();
    let expected = [(MapId(239), vec![Position::new(4_900.0, 0.0)])];
    assert_eq!(places, expected.into());
}

/// As on Panjiang Peninsula: seen for a moment from the edge of sight, then hidden until the player stands close.
#[test]
fn a_foe_that_hides_is_stored_where_it_came_out() {
    let home = Home::new("hides");
    let me = |t: u64, x: i32| {
        format!(
            r#"{{"t":{t},"is":"places","all":[{{"a":1,"x":{x},"y":0,"hp":100}}]}}{}"#,
            "\n"
        )
    };
    let gone =
        |t: u64, agent: u32| format!(r#"{{"t":{t},"is":"gone","agents":[{agent}]}}{}"#, "\n");
    let lines = ARRIVED.to_owned()
        + &foe(20_000, 7, 5, r#""x":4900,"y":0"#)
        + &gone(22_000, 7)
        // Walks out of sight, and is met again there
        + &foe(20_000, 8, 5, r#""x":0,"y":4900"#)
        + &gone(22_000, 8)
        + &foe(23_000, 8, 5, r#""x":0,"y":4950"#)
        // Comes out at once, so the second time is not where it hides
        + &foe(24_000, 9, 5, r#""x":-3900,"y":0"#)
        + &gone(25_000, 9)
        + &foe(26_000, 9, 5, r#""x":-3000,"y":0"#)
        + &me(60_000, 2_000)
        + &me(70_000, 4_000)
        + &foe(70_000, 7, 5, r#""x":4700,"y":100,"f":true"#)
        // The game does not know the place yet
        + &foe(71_000, 10, 5, r#""x":2147483647,"y":2147483647"#)
        // A defeat: these were there all the time
        + &me(80_000, 30_000)
        + &foe(81_000, 11, 5, r#""x":31000,"y":0"#);
    home.add(1, &lines);
    let groups = home.map().groups;
    let foes = groups.iter().flat_map(|it| &it.foes);
    let mut places: Vec<_> = foes.map(|it| (it.x, it.y, it.player)).collect();
    places.sort_unstable();
    let came_out = (4_700, 100, Some((4_000, 0)));
    assert_eq!(
        places,
        [
            (-3_900, 0, Some((0, 0))),
            (0, 4_900, None),
            came_out,
            (31_000, 0, None)
        ]
    );
}

/// As the mantids in the tunnels of Sunqua Vale: each one came 1 to 2 s after the one before had died. Another one that comes out
/// long after a death, and one far away from it, wait for nobody.
#[test]
fn a_foe_that_comes_right_after_a_death_is_of_the_next_wave() {
    let home = Home::new("waves");
    let died = |t: u64, agent: u32| format!(r#"{{"t":{t},"is":"died","agent":{agent}}}{}"#, "\n");
    let lines = ARRIVED.to_owned()
        + &foe(0, 7, 5, r#""x":800,"y":0"#)
        + &died(20_000, 7)
        + &foe(21_500, 8, 6, r#""x":900,"y":0"#)
        + &foe(21_600, 9, 7, r#""x":-1500,"y":0"#)
        + &died(30_000, 8)
        + &foe(31_000, 10, 8, r#""x":900,"y":100"#)
        + &foe(40_000, 11, 9, r#""x":900,"y":200"#);
    home.add(1, &lines);
    let groups = home.map().groups;
    let foes = groups.iter().flat_map(|it| &it.foes);
    let mut waves: Vec<_> = foes.map(|it| (it.model, it.wave)).collect();
    waves.sort_unstable();
    assert_eq!(waves, [(5, 0), (6, 1), (7, 0), (8, 2), (9, 0)]);
}

/// Primal Rage has no casting time, and the game can tell of such a skill twice.
#[test]
fn skills_without_casting_time_count_too() {
    let home = Home::new("instant");
    let used = |t: u64| {
        format!(
            r#"{{"t":{t},"is":"told","agent":7,"name":"instant_skill","id":48,"value":831.0,"ago":5}}{}"#,
            "\n"
        )
    };
    let cast = r#"{"t":9100,"is":"casts","agent":7,"skill":831,"name":"Primal Rage"}
"#;
    let lines = ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":800,"y":0"#);
    home.add(1, &(lines + &used(9_000) + cast + &used(20_000)));
    let skill = &home.foes()[0].stats[0].skills[&831];
    assert_eq!(
        (skill.times, skill.name.as_deref()),
        (2, Some("Primal Rage"))
    );
}

#[test]
fn skills_have_how_often_and_how_soon_they_came_again() {
    let home = Home::new("skills");
    let cast = |t: u64, agent: u32| {
        format!(
            r#"{{"t":{t},"is":"casts","agent":{agent},"skill":100,"name":"Test"}}{}"#,
            "\n"
        )
    };
    let lines = ARRIVED.to_owned()
        + &foe(0, 7, 5, r#""x":1000,"y":0"#)
        + &foe(0, 8, 5, r#""x":1100,"y":0"#)
        + &cast(1_000, 7)
        + &cast(2_000, 8)
        + &cast(13_000, 7)
        + &cast(21_500, 7)
        // Not of a foe
        + &cast(22_000, 1);
    home.add(1, &lines);
    let foes = home.foes();
    let used = &foes[0].stats[0].skills[&100];
    assert_eq!((used.times, used.again_after), (4, Some(8.5)));
}

#[test]
fn what_the_wiki_says_stays_and_is_compared_with_what_was_seen() {
    let home = Home::new("hand").with_our_database();
    // Without the model, a foe has to be found by where it is, its profession and its level
    home.change("UPDATE foe SET model = NULL WHERE model = 4219");
    let (drones, places) = (home.drones(), home.sql("SELECT * FROM map_note"));
    assert!(!drones.is_empty());
    let lines = ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":0"#);
    // In hard mode a foe of level 25 has 680
    let hurt = r#"{"t":0,"is":"stats","agent":7,"max_health":680}"#;
    // The other necromancers of the map
    home.change(
        "DELETE FROM area_foe; DELETE FROM boss; DELETE FROM foe WHERE name NOT LIKE 'Mantid%'",
    );
    home.add(77, &(lines + hurt));
    assert_eq!(home.drones(), drones);
    assert_eq!(home.sql("SELECT * FROM map_note"), places);

    // The only necromancer of level 25 there, by the wiki
    let seen = &home.foes()[0];
    assert_eq!(seen.name.as_deref(), Some("Mantid Drone"));
    assert!(drones.iter().any(|it| Some(it.id) == seen.foe));
    assert_eq!(
        home.map().groups[0].foes[0].name.as_deref(),
        Some("Mantid Drone")
    );
    let report = world::report(&home.0).unwrap();
    assert!(report.contains("health 680 (by its level 680)"), "{report}");
    assert!(
        report.contains("Level 25 is what the wiki says"),
        "{report}"
    );

    // Another level is told, not hidden
    let higher = foe(0, 7, 6, r#""x":1000,"y":0"#).replace(r#""level":25"#, r#""level":26"#);
    home.add(78, &(ARRIVED.to_owned() + &higher));
    let report = world::report(&home.0).unwrap();
    let wrong = "LEVEL 26 IS NOT WHAT THE WIKI SAYS: Mantid Drone level 25";
    assert!(report.contains(wrong), "{report}");
}

#[test]
fn a_database_that_cannot_be_read_is_left_as_it_is() {
    let home = Home::new("damaged");
    let lines = ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":0"#);
    home.add(1, &lines);
    home.change("PRAGMA user_version = 99");
    let file = home.0.join("world/world.db");
    let newer = fs::read(&file).unwrap();
    let error = add(&home.0, &home.path(1)).unwrap_err();
    assert!(error.contains("another version"), "{error}");
    assert_eq!(fs::read(&file).unwrap(), newer);

    let text = "no database, but long enough to be looked at ".repeat(50);
    fs::write(&file, &text).unwrap();
    let error = add(&home.0, &home.path(1)).unwrap_err();
    assert!(error.contains("world.db"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

/// Git would keep another copy of the whole file.
#[test]
fn a_recording_that_is_in_already_does_not_touch_the_file() {
    let home = Home::new("untouched");
    home.add(
        1,
        &(ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":0"#)),
    );
    let file = home.0.join("world/world.db");
    let before = fs::read(&file).unwrap();
    assert_eq!(add(&home.0, &home.path(1)).unwrap(), Added::default());
    assert!(fs::read(&file).unwrap() == before);
}

#[test]
fn sql_only_changes_something_if_that_was_asked_for() {
    let home = Home::new("sql");
    home.add(
        1,
        &(ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":-20"#)),
    );
    let places = "SELECT seen_foe AS model, x, y, NULL AS empty FROM spawn";
    assert_eq!(home.sql(places), "model\tx\ty\tempty\n5\t1000\t-20\t");
    assert!(home.sql(".schema spawn").contains("CREATE TABLE spawn ("));

    let ask = |text: &str, is_change| world::sql(&home.0, text, is_change);
    let name = "UPDATE seen_foe SET name = 'Rat'";
    assert!(ask(name, false).is_err());
    let other = home.0.join("other.db");
    let attach = format!("ATTACH '{}' AS other", other.display());
    assert!(ask(&attach, false).is_err() && ask(&attach, true).is_err());
    assert!(!other.exists());
    // All or nothing, and no row that belongs to nothing
    assert!(ask(&format!("{name}; SELECT nonsense"), true).is_err());
    assert!(ask(&format!("{name}; UPDATE seen_foe SET foe = 77"), true).is_err());
    assert_eq!(home.foes()[0].name, None);
    assert_eq!(ask(name, true).unwrap(), "1 rows changed");
    assert_eq!(home.foes()[0].name.as_deref(), Some("Rat"));

    let many = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT i FROM n";
    let rows = home.sql(many);
    assert!(
        rows.contains("\n200\n") && !rows.contains("\n201"),
        "{rows}"
    );
}

#[test]
fn recordings_of_before_these_numbers_can_still_be_used() {
    let home = Home::new("old");
    let lines = r#"{"t":0,"is":"map","id":239,"name":"Wajjun Bazaar","explorable":true}
{"t":0,"is":"party","hard_mode":false,"members":[]}
{"t":0,"is":"seen","agent":1,"side":"me","model":3,"level":20,"profession":"monk","boss":false}
{"t":0,"is":"seen","agent":7,"side":"foe","model":5,"level":17,"profession":null,"boss":false}
{"t":0,"is":"places","all":[{"a":1,"x":0,"y":0,"hp":100,"en":100},{"a":7,"x":900,"y":0,"hp":100}]}
{"t":100,"is":"pla"#;
    assert_eq!(home.add(1, lines).new_groups, 1);
    let report = world::report(&home.0).unwrap();
    assert!(report.contains("Wajjun Bazaar (239), 1 visits"), "{report}");
    assert!(report.contains("MISSING: health, attack time"), "{report}");
}

#[test]
fn a_patrol_is_followed_until_the_fight_and_met_again_on_its_way() {
    let home = Home::new("patrol");
    let walks = |agent: u32, points: &[(i32, &str)]| {
        let line = |(second, (x, more)): (usize, &(i32, &str))| {
            let t = 1_000 * (second + 1);
            format!(
                r#"{{"t":{t},"is":"places","all":[{{"a":{agent},"x":{x},"y":0,"hp":100,"v":250{more}}}]}}{}"#,
                "\n"
            )
        };
        points.iter().enumerate().map(line).collect::<String>()
    };
    let far = |x: i32| foe(0, 7, 5, &format!(r#""x":{x},"y":0,"v":250"#));
    // The player comes near enough to fight
    let near = r#"{"t":3500,"is":"places","all":[{"a":1,"x":1500,"y":0,"hp":100}]}
"#;
    let lines = ARRIVED.to_owned()
        + near
        + &far(4_000)
        + &walks(7, &[(3_750, ""), (3_650, ""), (3_500, ""), (3_200, r#","f":true"#), (2_000, "")])
        // This one only stands around
        + &foe(0, 8, 6, r#""x":2000,"y":0"#)
        + &walks(8, &[(2_250, ""), (2_000, "")]);
    home.add(1, &lines);
    let map = home.map();
    let of = |model| {
        let mut groups = map.groups.iter();
        groups.find(|it| it.foes[0].model == model).unwrap()
    };
    assert_eq!(
        (of(5).foes[0].x, of(5).way.as_slice()),
        (4_000, &[(4_000, 0), (3_750, 0), (3_500, 0)][..])
    );
    assert_eq!(of(6).way, []);

    // Not near its first place, but on its way
    let added = home.add(2, &(ARRIVED.to_owned() + &far(3_450)));
    assert_eq!(added.new_groups, 0);
    let map = home.map();
    let patrol = map.groups.iter().find(|it| it.foes[0].model == 5).unwrap();
    assert_eq!(
        (patrol.foes[0].x, patrol.seen, patrol.way.len()),
        (4_000, 2, 3)
    );
}

/// One look a second, with the speed and what else there is.
fn walks(agent: u32, from: u32, looks: &[(i32, u32, &str)]) -> String {
    let line = |(second, (x, speed, more)): (u32, &(i32, u32, &str))| {
        let t = 1_000 * (from + second);
        format!(
            r#"{{"t":{t},"is":"places","all":[{{"a":{agent},"x":{x},"y":0,"hp":100,"v":{speed}{more}}}]}}{}"#,
            "\n"
        )
    };
    (0..).zip(looks).map(line).collect()
}

/// As all Outcasts that walked about in Rhea's Crater: they always ran, also 25,000 away from the party.
#[test]
fn a_group_that_runs_far_away_from_the_party_is_on_patrol() {
    let home = Home::new("runners");
    let to_and_fro: Vec<_> = (1..12).map(|it| (9_000 + 380 * it, 380, "")).collect();
    let lines = ARRIVED.to_owned()
        + &foe(10_000, 7, 5, r#""x":9000,"y":0,"v":380"#)
        + &walks(7, 11, &to_and_fro)
        // It rests, and later comes to a fight
        + &walks(7, 22, &[(13_180, 0, ""), (12_800, 380, ""), (12_420, 380, r#","f":true"#)]);
    home.add(1, &lines);
    let map = home.map();
    assert_eq!(map.running, []);
    let group = &map.groups[0];
    assert_eq!((group.foes[0].x, group.foes[0].walking), (9_000, true));
    assert_eq!(
        (group.way.len(), group.way.last()),
        (12, Some(&(13_180, 0)))
    );
    assert_eq!(group.speeds, [("380".to_owned(), 12)].into());

    // The same in the next visit, which adds to the numbers
    home.add(2, &lines);
    let map = home.map();
    assert_eq!(map.groups.len(), 1);
    assert_eq!(map.groups[0].speeds, [("380".to_owned(), 24)].into());
}

/// As an Afflicted Ritualist on Sunjiang District, that went 1,129 away while four others stayed. The simulated group went there as a
/// whole, and joined fights that it had kept out of.
#[test]
fn one_foe_that_strolls_far_away_is_no_patrol_of_its_group() {
    let home = Home::new("stroller");
    let stands = |agent: u32, x: i32| foe(0, agent, 5, &format!(r#""x":{x},"y":0"#));
    let there = [1, 2, 3, 4, 5].map(|it| (4_000 + 280 * it, 130, ""));
    let arrived = ARRIVED.to_owned() + &stands(7, 4_000) + &stands(8, 4_100) + &stands(9, 4_200);
    // Another one strolls too, but not there
    let alone = arrived.clone() + &walks(8, 1, &[(3_800, 130, "")]) + &walks(7, 1, &there[..1]);
    home.add(1, &(alone.clone() + &walks(7, 2, &there[1..])));
    let map = home.map();
    assert_eq!((map.groups.len(), map.groups[0].foes.len()), (1, 3));
    assert_eq!(map.groups[0].way, []);

    // Nobody knows whether those went along that were out of sight then
    let unseen = Home::new("stroller unseen");
    let gone = "{\"t\":1500,\"is\":\"gone\",\"agents\":[8,9]}\n";
    unseen.add(1, &(alone.clone() + gone + &walks(7, 2, &there[1..])));
    assert_eq!(unseen.map().groups[0].way.last(), Some(&(5_400, 0)));

    // In the next visit one of the two others goes along, a bit behind
    let last = walks(7, 1, &there) + &walks(9, 1, &there.map(|(x, ..)| (x - 100, 130, "")));
    let mut last: Vec<_> = last.lines().collect();
    last.sort_unstable();
    home.add(2, &(arrived + &last.join("\n") + "\n"));
    let map = home.map();
    assert_eq!((map.groups.len(), map.groups[0].seen), (1, 2));
    assert_eq!(map.groups[0].way.last(), Some(&(5_400, 0)));
}

/// As in Raisu Palace, where four on a patrol were first seen beside the first boss and his guards.
#[test]
fn a_patrol_that_comes_by_foes_who_stay_where_they_are_is_another_group() {
    let home = Home::new("comes by");
    let guard = foe(0, 7, 5, r#""x":4000,"y":0"#) + &foe(0, 8, 5, r#""x":4200,"y":0"#);
    let arrived = ARRIVED.to_owned() + &guard + &foe(0, 9, 6, r#""x":4100,"y":0,"v":160"#);
    let way: Vec<_> = (1..=40)
        .map(|second| {
            (
                4_100 + 160 * second.min(10),
                if second > 10 { 0 } else { 160 },
                "",
            )
        })
        .collect();
    home.add(1, &(arrived.clone() + &walks(9, 1, &way)));
    let mut groups = home.map().groups;
    groups.sort_by_key(|group| group.foes.len());
    let sizes: Vec<_> = groups.iter().map(|group| group.foes.len()).collect();
    assert_eq!(sizes, [1, 2]);
    assert_eq!(groups[0].way.last(), Some(&(5_700, 0)));
    assert_eq!(groups[1].way, []);

    // As long as nobody knows whether the others stay, they are one group
    let short = Home::new("comes by, but not for long");
    short.add(1, &(arrived + &walks(9, 1, &way[..12])));
    assert_eq!(short.map().groups.len(), 1);
}

/// As three Afflicted in Xaquang Skyway, that nobody saw taking a step in 10 minutes. A recording only has those that move.
#[test]
fn how_long_a_foe_was_watched_in_peace_is_known_also_if_it_stands() {
    let home = Home::new("stands");
    let lines = ARRIVED.to_owned()
        + &foe(10_000, 7, 5, r#""x":2000,"y":0"#)
        + &walks(1, 20, &[(100, 0, ""), (200, 0, "")])
        + &walks(1, 45, &[(300, 0, "")])
        // The fight begins
        + &walks(7, 50, &[(2_000, 0, r#","f":true"#)])
        + &walks(1, 90, &[(400, 0, "")]);
    home.add(1, &lines);
    let group = &home.map().groups[0];
    assert_eq!((group.watched, group.speeds.len()), (40, 0));
}

#[test]
fn a_foe_that_runs_from_its_patrol_to_a_fight_leaves_its_way() {
    let home = Home::new("called");
    let lines = ARRIVED.to_owned()
        + &foe(10_000, 7, 5, r#""x":9000,"y":0,"v":130"#)
        + &walks(
            7,
            11,
            &[(8_870, 130, ""), (8_740, 130, ""), (8_500, 130, "")],
        )
        + &walks(
            7,
            14,
            &[
                (8_120, 380, ""),
                (7_740, 380, ""),
                (7_360, 380, r#","f":true"#),
            ],
        );
    home.add(1, &lines);
    let group = &home.map().groups[0];
    assert_eq!(group.way, [(9_000, 0), (8_740, 0), (8_500, 0)]);
    assert_eq!(group.speeds, [("130".to_owned(), 4)].into());
}

#[test]
fn the_same_kind_has_its_own_numbers_on_each_map_and_for_each_level_and_mode() {
    let home = Home::new("levels");
    let hurt = |agent: u32, most: u32| {
        format!(
            r#"{{"t":0,"is":"stats","agent":{agent},"max_health":{most}}}{}"#,
            "\n"
        )
    };
    let foe = |agent: u32, x: i32| foe(0, agent, 5, &format!(r#""x":{x},"y":0"#));
    let weaker = foe(8, 3_000).replace("\"level\":25", "\"level\":22");
    let here = ARRIVED.to_owned() + &foe(7, 1_000) + &weaker + &hurt(7, 500) + &hurt(8, 440);
    let there = ARRIVED.replace("239", "200") + &foe(7, 1_000) + &hurt(7, 700);
    let normal =
        ARRIVED.replace("true,\"members", "false,\"members") + &foe(7, 1_000) + &hurt(7, 300);
    // Twice on the first map
    for (clock, lines) in [(1, &here), (2, &there), (3, &normal), (4, &here)] {
        assert_eq!(home.add(clock, lines).visits, 1);
    }
    let foes = home.foes();
    assert_eq!(foes.len(), 1);
    let stats: Vec<_> = foes[0]
        .stats
        .iter()
        .map(|it| {
            (
                it.map,
                it.hard,
                it.level,
                it.seen,
                it.max_health.keys().cloned().collect::<String>(),
            )
        })
        .collect();
    let expected = [
        (200, true, 25, 1, "700"),
        (239, false, 25, 1, "300"),
        (239, true, 22, 2, "440"),
        (239, true, 25, 2, "500"),
    ];
    assert_eq!(
        stats,
        expected.map(|(map, hard, level, seen, most)| (map, hard, level, seen, most.to_owned()))
    );
}

/// As recorded in the game: ranger foes of level 26 stand next to the mantids, which have level 25.
#[test]
fn a_foe_is_not_compared_with_one_whose_model_is_known_to_be_another() {
    let home = Home::new("model").with_our_database();
    home.change(
        "DELETE FROM area_foe; DELETE FROM boss; DELETE FROM foe WHERE name NOT LIKE 'Mantid%'",
    );
    let other = foe(0, 8, 4243, r#""x":3000,"y":0"#).replace("\"level\":25", "\"level\":26");
    let drone = foe(0, 7, 4219, r#""x":1000,"y":0"#);
    home.add(1, &(ARRIVED.to_owned() + &drone + &other));
    let foes = home.foes();
    let name = |model| {
        foes.iter()
            .find(|it| it.model == model)
            .unwrap()
            .name
            .clone()
    };
    assert_eq!(
        (name(4219).as_deref(), name(4243)),
        (Some("Mantid Drone"), None)
    );
    let report = world::report(&home.0).unwrap();
    assert!(!report.contains("IS NOT WHAT THE WIKI SAYS"), "{report}");
}

/// As recorded in the game: one of a group ran along without fighting, and another used a skill while nobody was near.
#[test]
fn running_is_no_patrol_and_a_skill_far_away_is_no_fight() {
    let home = Home::new("running");
    let runs = r#"{"t":1000,"is":"places","all":[{"a":7,"x":1000,"y":0,"hp":100,"v":380}]}
{"t":1200,"is":"places","all":[{"a":7,"x":900,"y":0,"hp":100,"v":130}]}
"#;
    let far = r#"{"t":1000,"is":"places","all":[{"a":8,"x":4650,"y":0,"hp":100,"v":130,"f":true}]}
"#;
    let lines = ARRIVED.to_owned()
        + &foe(0, 7, 5, r#""x":1400,"y":0,"v":130"#)
        + &foe(0, 8, 6, r#""x":4650,"y":0,"v":130"#)
        + runs
        + far;
    home.add(1, &lines);
    let foes = home.foes();
    let (near, away) = (&foes[0].stats[0], &foes[1].stats[0]);
    assert!(near.patrol_speed.keys().eq(["130"]), "{near:?}");
    assert!(near.speed.contains_key("380"), "{near:?}");
    // It noticed the player when it began to run
    assert!(near.noticed_at.keys().eq(["1000"]), "{near:?}");
    assert!(away.noticed_at.is_empty(), "{away:?}");
    assert!(away.speed.is_empty(), "{away:?}");
}

/// As three Shiro'ken Assassins of Raisu Palace, that looked as if they fought in the first look, 5,000 away.
#[test]
fn nobody_far_away_can_be_in_a_fight_when_the_party_arrives() {
    let home = Home::new("arrives");
    let lines = ARRIVED.to_owned()
        + &foe(0, 7, 5, r#""x":4900,"y":0,"f":true"#)
        // This one attacks at once
        + &foe(0, 8, 6, r#""x":800,"y":0,"f":true"#);
    home.add(1, &lines);
    let map = home.map();
    let there: Vec<_> = map.groups.iter().flat_map(|it| &it.foes).collect();
    assert_eq!((there.len(), there[0].model), (1, 5));
    assert_eq!((map.running.len(), map.running[0].model), (1, 6));
}

/// In a recording of Tahnnakai Temple, an elementalist did so when it came into sight, long after the party had arrived.
#[test]
fn a_foe_that_used_a_skill_far_away_when_it_came_into_sight_has_its_place() {
    let home = Home::new("preparation");
    let lines = ARRIVED.to_owned()
        + &foe(6_000, 7, 5, r#""x":4500,"y":0,"f":true"#)
        + &foe(6_000, 8, 6, r#""x":0,"y":4500,"f":true"#)
        + &foe(6_000, 9, 7, r#""x":0,"y":-4500,"f":true"#)
        + r#"{"t":9000,"is":"places","all":[{"a":7,"x":4500,"y":0,"hp":100},{"a":8,"x":0,"y":4100,"hp":100},{"a":9,"x":0,"y":-4500,"hp":100,"v":380,"f":true}]}
"#;
    home.add(1, &lines);
    // The second one had gone somewhere else, and the third one ran to a fight
    let places = "SELECT seen_foe AS model, x, y FROM spawn";
    assert_eq!(home.sql(places), "model\tx\ty\n5\t4500\t0");
    let running = "SELECT seen_foe AS model FROM running_foe ORDER BY model";
    assert_eq!(home.sql(running), "model\n6\n7");
}

#[test]
fn reading_all_again_forgets_nothing_that_cannot_be_read_again() {
    let home = Home::new("anew").with_our_database();
    let known = home.drones();
    home.add(
        1,
        &(ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":0"#)),
    );
    // Numbers that an older version has worked out wrongly
    home.change("UPDATE seen_stats SET seen = 9");
    assert_eq!(home.foes()[0].stats[0].seen, 9);
    let added = world::add_again(&home.0, true).unwrap();
    assert_eq!((added.visits, added.new_groups), (1, 1));
    assert_eq!(home.foes()[0].stats[0].seen, 1);
    assert_eq!((home.drones(), home.map().visits.len()), (known, 1));

    fs::remove_file(home.path(1)).unwrap();
    home.add(
        2,
        &(ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":0"#)),
    );
    let error = world::add_again(&home.0, true).unwrap_err();
    assert!(error.contains("1 visits of Wajjun Bazaar"), "{error}");
    assert_eq!(home.map().visits.len(), 2);
}

/// The groups of Jaya Bluffs roam, so a second visit seemed to add 13 groups, although the first one had killed all.
#[test]
fn a_visit_can_count_for_its_numbers_only() {
    let home = Home::new("numbers-only");
    let visit = |foe_at: &str, npc_at: &str| {
        let npc = foe(0, 8, 200, npc_at).replace(r#""foe""#, r#""npc""#);
        ARRIVED.to_owned() + &npc + &foe(0, 7, 5, foe_at)
    };
    home.add(1, &visit(r#""x":1000,"y":0"#, r#""x":100,"y":0"#));
    home.add(2, &visit(r#""x":9000,"y":0"#, r#""x":4000,"y":0"#));
    let npcs = || world::npcs(&home.0, 239).unwrap().unwrap().npcs.len();
    assert_eq!((home.map().groups.len(), npcs()), (2, 2));
    home.change(
        "INSERT INTO numbers_only SELECT recording, 'its groups roam' FROM visit ORDER BY id DESC LIMIT 1",
    );
    world::add_again(&home.0, true).unwrap();
    let map = home.map();
    assert_eq!((map.groups.len(), npcs(), map.visits.len()), (1, 1, 2));
    assert_eq!(home.foes()[0].stats[0].seen, 2);
}

#[test]
fn a_foe_that_only_ran_is_there_once_after_reading_all_again() {
    let home = Home::new("runs-anew");
    let runs = foe(30_000, 7, 5, r#""x":4800,"y":0,"v":380"#);
    home.add(1, &(ARRIVED.to_owned() + &runs));
    assert_eq!(home.map().running.len(), 1);
    world::add_again(&home.0, true).unwrap();
    assert_eq!(home.map().running.len(), 1);
}

#[test]
fn each_visit_is_in_the_logs_and_not_in_the_database() {
    let home = Home::new("visits");
    let goes = |x: i32| {
        format!(r#"{{"t":1000,"is":"places","all":[{{"a":1,"x":{x},"y":7,"hp":100}}]}}"#) + "\n"
    };
    let there = |x: i32| foe(1_000, 7, 5, &format!(r#""x":{x},"y":0"#));
    let file = home
        .0
        .join(gw_record::VISITS_FOLDER)
        .join("239 Wajjun Bazaar.json");
    let walks = || {
        let walks: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        let visits = walks["visits"].as_array().unwrap().clone();
        let way = |it: &serde_json::Value| it["way"].to_string();
        visits.iter().map(way).collect::<Vec<_>>()
    };
    // One visit near it without a foe there, one far away, and then one with it
    home.add(1, &(ARRIVED.to_owned() + &goes(2_000)));
    home.add(2, &(ARRIVED.to_owned() + &goes(9_000)));
    let first = walks();
    assert_eq!(first.len(), 2);
    assert!(first[0].ends_with("[2000,7]]"), "{first:?}");
    assert!(first[1].ends_with("[9000,7]]"), "{first:?}");

    home.add(3, &(ARRIVED.to_owned() + &goes(9_000) + &there(12_900)));
    let group = home.map().groups[0].clone();
    assert_eq!((group.seen, group.of), (1, 2));

    // Without the files it is still known how often it was there
    fs::remove_file(&file).unwrap();
    home.add(4, &(ARRIVED.to_owned() + &goes(9_500)));
    let group = home.map().groups[0].clone();
    assert_eq!((group.seen, group.of), (1, 3));
    assert_eq!(walks().len(), 1);

    // The recordings have them all, and no visit counts again
    let all = world::recordings(&home.0).unwrap();
    assert_eq!(world::add(&home.0, &all, true).unwrap().visits, 0);
    assert_eq!(walks().len(), 4);
    let group = home.map().groups[0].clone();
    assert_eq!((group.seen, group.of), (1, 3));
    let tables = home.sql("SELECT group_concat(name) FROM sqlite_master WHERE type = 'table'");
    assert!(!tables.contains("visit_point"), "{tables}");
}

#[test]
fn a_question_gets_only_what_was_asked_for() {
    let home = Home::new("facts");
    let hurt = r#"{"t":0,"is":"stats","agent":7,"max_health":680}
"#;
    let here = ARRIVED.to_owned()
        + &foe(0, 7, 5, r#""x":1000,"y":0"#)
        + &foe(0, 8, 5, r#""x":1200,"y":0"#)
        + hurt;
    let one = ARRIVED.to_owned() + &foe(0, 7, 5, r#""x":1000,"y":0"#);
    let there = ARRIVED.replace(
        "239,\"name\":\"Wajjun Bazaar\"",
        "200,\"name\":\"Mount Qinkai\"",
    ) + &foe(0, 9, 6, r#""x":50,"y":60"#);
    home.add(1, &here);
    home.add(2, &one);
    home.add(3, &there);
    let ask = |map: Option<&str>, foe: Option<&str>, hard| {
        let (map, foe) = (map.map(str::to_owned), foe.map(str::to_owned));
        let question = Question {
            map,
            foe,
            hard,
            ..Question::default()
        };
        world::facts(&home.0, &question)
    };

    let all = ask(None, None, None).unwrap();
    assert!(
        all.contains("Mount Qinkai (200), hard mode: 1 visits, 1 foes in 1 groups"),
        "{all}"
    );
    assert!(!all.contains("680"), "{all}");

    // One of the two foes was there in only one of two visits. The middles are 1100 and 1000
    let bazaar = ask(Some("wajjun"), None, None).unwrap();
    let group = "Group 1, hard mode: 2 foes at 1050, 0, in 2 of 2 visits, 50 away on average. 1.5 model 5 of level 25. \
                 Foes in visits: 1 in 1, 2 in 1";
    assert!(bazaar.contains(group), "{bazaar}");
    assert!(
        !bazaar.contains("Qinkai") && !bazaar.contains("model 6"),
        "{bazaar}"
    );
    assert!(
        !ask(Some("239"), None, Some(false))
            .unwrap()
            .contains("Group")
    );

    let foe = ask(None, Some("5"), None).unwrap();
    assert!(
        foe.contains("health: 680 (1x)") && !foe.contains("model 6"),
        "{foe}"
    );
    assert!(ask(Some("Qinkai"), Some("5"), None).is_err());
    assert!(ask(Some("Nowhere"), None, None).is_err());
}

#[test]
fn hits_of_a_foe_give_its_damage_and_how_often_it_gets_through() {
    let home = Home::new("hits");
    let hit = |by: u32, id: u32, points: i32| {
        format!(
            r#"{{"t":2000,"is":"hit","agent":1,"by":{by},"id":{id},"part":-0.01,"points":{points},"ago":5}}"#
        )
    };
    let told = |agent: u32, target: u32, id: u32| {
        format!(
            r#"{{"t":2000,"is":"told","agent":{agent},"target":{target},"id":{id},"value":0,"ago":5}}"#
        )
    };
    let attack = told(7, 1, 4);
    let lines = [
        ARRIVED.to_owned(),
        foe(1000, 7, 4219, r#""x":500,"y":0,"hp":100"#),
        attack.clone(),
        hit(7, 16, -6),
        // Of a spell, because nobody began to attack since the last one
        hit(7, 16, -90),
        attack.clone(),
        hit(7, 16, -6),
        attack.clone(),
        hit(7, 17, -16),
        // It uses a skill instead, and what hits then is that
        attack,
        told(7, 1, 60),
        hit(7, 16, -90),
        // Of a skill that ignores armor, and of somebody who is no foe
        hit(7, 55, -90),
        hit(1, 16, -5),
        // Blocked, as it is written now and as it was before
        told(7, 1, 38),
        told(1, 7, 38),
        told(7, 1, 3),
    ];
    home.add(1, &lines.join("\n"));
    let numbers = home.foes()[0].stats[0].clone();
    let counts = |all: &[(&str, u32)]| -> std::collections::BTreeMap<String, u32> {
        all.iter()
            .map(|(what, count)| ((*what).to_owned(), *count))
            .collect()
    };
    let attacks = counts(&[("hit", 2), ("critical", 1), ("failed", 2), ("stopped", 1)]);
    assert_eq!(numbers.attacks, attacks);
    assert_eq!(numbers.damage, counts(&[("6", 2)]));
    assert_eq!(numbers.critical_damage, counts(&[("16", 1)]));
}

/// Spirits have 6 armor for each level, so 100 on one of level 15 is 168 on 60 armor.
#[test]
fn plain_hits_on_spirits_and_minions_tell_how_hard_a_foe_hits() {
    let home = Home::new("plain");
    let seen = |agent: u32, side: &str, level: u8| {
        format!(
            r#"{{"t":1500,"is":"seen","agent":{agent},"side":"{side}","model":4280,"level":{level},"boss":false}}"#
        )
    };
    let told = |target: u32, id: u32| {
        format!(
            r#"{{"t":2000,"is":"told","agent":7,"target":{target},"id":{id},"value":0,"ago":5}}"#
        )
    };
    let hit = |agent: u32, id: u32, part: f32| {
        format!(r#"{{"t":2000,"is":"hit","agent":{agent},"by":7,"id":{id},"part":{part},"ago":5}}"#)
    };
    let lines = [
        ARRIVED.to_owned(),
        foe(1000, 7, 4219, r#""x":500,"y":0,"hp":100"#),
        seen(50, "spirit", 15),
        seen(51, "minion", 20),
        // A fifth of 450 health
        told(50, 4),
        hit(50, 16, -0.2),
        told(51, 4),
        hit(51, 16, -0.1),
        // Critical ones and attack skills say nothing about it
        told(51, 4),
        hit(51, 17, -0.1),
        told(51, 50),
        hit(51, 16, -0.1),
    ];
    home.add(1, &lines.join("\n"));
    let numbers = home.foes()[0].stats[0].clone();
    let expected = [("151".to_owned(), 1), ("48".to_owned(), 1)];
    assert_eq!(numbers.plain_damage, expected.into());
    assert_eq!(numbers.attacks["hit"], 3);
}

/// Seen in Ice Cliff Chasms: Chilling Wisps used Onslaught ten times, which takes a quarter of a second, and no look saw it.
#[test]
fn a_skill_that_is_over_at_once_is_known_by_its_message() {
    let home = Home::new("quick");
    let told = |t: u64, id: u32, skill: u32| {
        format!(r#"{{"t":{t},"is":"told","agent":7,"id":{id},"value":{skill},"ago":5}}"#)
    };
    let lines = [
        ARRIVED.to_owned(),
        foe(1000, 7, 4219, r#""x":500,"y":0,"hp":100"#),
        told(2000, 60, 1754),
        told(4000, 50, 332),
        // The look that sees the same one comes later
        told(6000, 60, 105),
        r#"{"t":6700,"is":"casts","agent":7,"skill":105,"name":"Deathly Swarm"}"#.to_owned(),
        told(9000, 60, 105),
    ];
    home.add(1, &lines.join("\n"));
    let skills = home.foes()[0].stats[0].skills.clone();
    let times: Vec<_> = skills.iter().map(|(id, used)| (*id, used.times)).collect();
    assert_eq!(times, [(105, 2), (332, 1), (1754, 1)]);
    assert_eq!(skills[&1754].name.as_deref(), Some("Onslaught"));
    assert_eq!(skills[&105].again_after, Some(3.0));
}

/// Seen in a real run: `Ratsu`, who is only there for a quest, gave its name to all assassins of the map.
#[test]
fn a_foe_that_the_area_lists_wins_over_one_that_is_seldom_there() {
    let home = Home::new("listed");
    home.change(
        "INSERT INTO location (id, name) VALUES (1, 'Wajjun Bazaar');
         INSERT INTO foe (id, name, profession, source) VALUES
             (1, 'Ratsu', 'necromancer', 'a'), (2, 'Am Fah Assassin', 'necromancer', 'b');
         INSERT INTO foe_level (foe, place, normal, hard) VALUES (1, 0, 17, 25), (2, 0, 17, 25);
         INSERT INTO foe_location (foe, location) VALUES (1, 1), (2, 1)",
    );
    let name_after = |clock| {
        let place = r#""x":500,"y":0"#;
        home.add(clock, &format!("{ARRIVED}{}", foe(1_000, 7, 99_999, place)));
        home.foes()[0].name.clone()
    };
    // Both could be it
    assert_eq!(name_after(1), None);
    home.change(
        "INSERT INTO area (id, location, type, source) VALUES (1, 1, 'Explorable area', 'here');
         INSERT INTO area_foe (area, foe, name, boss) VALUES (1, 2, 'Am Fah Assassin', 0)",
    );
    assert_eq!(name_after(2).as_deref(), Some("Am Fah Assassin"));
}

/// A plan for a new map begins before anybody was there.
#[test]
fn a_map_without_a_recording_tells_what_the_wiki_says() {
    let home = Home::new("area");
    home.change(
        "INSERT INTO damage_type (name, kind) VALUES ('blunt', 'physical'), ('holy', 'other');
         INSERT INTO location (id, name) VALUES (1, 'Far Field'), (2, 'Town');
         INSERT INTO foe (id, name, profession, source) VALUES (1, 'Skeleton Priest', 'monk', 'here');
         INSERT INTO foe_weakness (foe, damage_type, resists) VALUES (1, 'blunt', 0), (1, 'holy', 0);
         INSERT INTO area (id, location, type, vanquish, source) VALUES (1, 1, 'Explorable area', 120, 'here');
         INSERT INTO area_exit (area, leads_to) VALUES (1, 2);
         INSERT INTO area_foe (id, area, foe, name, boss, only_if) VALUES (1, 1, 1, 'Skeleton Priest', 1, 'at night');
         INSERT INTO area_foe_level (area_foe, place, normal, hard) VALUES (1, 0, 20, 26)",
    );
    let ask = |hard| {
        let question = Question {
            map: Some("far".into()),
            hard,
            ..Question::default()
        };
        world::facts(&home.0, &question).unwrap()
    };
    let both = ask(None);
    for part in [
        "About 120 foes",
        "Leads to Town",
        "Skeleton Priest, level 20 (26), boss, monk, weak to blunt and holy, at night",
    ] {
        assert!(both.contains(part), "{part}: {both}");
    }
    assert!(ask(Some(true)).contains("level 26,"));
    assert!(ask(Some(false)).contains("level 20,"));
}

#[test]
fn weaknesses_and_gear_are_answered_without_a_recording() {
    let home = Home::new("weak").with_our_database();
    home.change(
        "INSERT INTO foe (id, name, profession, creature, source)
             VALUES (99999, 'Test Priest', 'monk', 'Skeleton', 'here');
         INSERT INTO foe_armor (foe, damage_type, armor) VALUES (99999, 'blunt', 40);
         INSERT INTO foe_weakness (foe, damage_type, resists) VALUES (99999, 'blunt', 0), (99999, 'piercing', 1)",
    );
    let foe = Some("test priest".to_owned());
    let foe = world::facts(
        &home.0,
        &Question {
            foe,
            ..Question::default()
        },
    )
    .unwrap();
    for part in [
        "weak to: blunt",
        "resists: piercing",
        "creature: Skeleton",
        "blunt 40",
    ] {
        assert!(foe.contains(part), "{part}: {foe}");
    }
    let ask = |gear: &str| {
        let gear = Some(gear.to_owned());
        world::facts(
            &home.0,
            &Question {
                gear,
                ..Question::default()
            },
        )
    };
    assert!(ask("superior vigor").unwrap().contains("50"));
    assert!(ask("teapot").is_err());
}

/// From the vanquish of Sunqua Vale: the spirits of a ritualist were counted as 16 more foes.
#[test]
fn spirits_of_the_foes_are_no_foes() {
    let home = Home::new("spirits");
    let attack = r#"{"t":1500,"is":"casts","agent":8,"skill":1248,"name":"Pain (attack)"}"#;
    let text = ARRIVED.to_owned()
        + &foe(0, 7, 3962, r#""x":1000,"y":0"#)
        + &foe(1000, 8, 4265, r#""x":1000,"y":0"#)
        + attack
        + "\n"
        // One that does not attack, once seen as what it is
        + &foe(2000, 9, 4275, r#""x":1000,"y":0"#).replace("foe", "spirit")
        + &foe(3000, 10, 4275, r#""x":1000,"y":0"#);
    home.add(1, &text);
    let models: Vec<_> = home.foes().iter().map(|kind| kind.model).collect();
    assert_eq!(models, [3962]);
    assert_eq!(
        home.sql("SELECT count(*) AS foes FROM spawn")
            .matches('1')
            .count(),
        1
    );
}

/// From the vanquish of Bukdek Byway: near its exit stands a friend of the kind of 18 foes, and the game shows it as a spirit.
/// All 18 were missing.
#[test]
fn foes_that_walk_are_no_spirits_because_a_friend_is_shown_as_one() {
    let home = Home::new("friend-as-spirit");
    let friend = foe(9000, 9, 4249, r#""x":3000,"y":0"#).replace("foe", "spirit");
    let text = ARRIVED.to_owned()
        + &foe(0, 7, 4249, r#""x":1000,"y":0"#)
        + r#"{"t":1000,"is":"places","all":[{"a":7,"hp":100,"x":1100,"y":0,"v":100}]}
"# + &friend;
    home.add(1, &text);
    let models: Vec<_> = home.foes().iter().map(|kind| kind.model).collect();
    assert_eq!(models, [4249]);
    let spawns = home.sql("SELECT count(*) AS foes FROM spawn");
    assert!(spawns.ends_with("\n1"), "{spawns}");
}

/// From the vanquish of Minister Cho's Estate: 9 of 212 foes had the number and the model of one that had died before.
#[test]
fn another_foe_with_the_number_of_a_dead_one_is_a_foe_too() {
    let home = Home::new("number-again");
    let gone = |t| format!("{{\"t\":{t},\"is\":\"gone\",\"agents\":[9]}}\n");
    let died = |t| format!("{{\"t\":{t},\"is\":\"died\",\"agent\":9}}\n");
    let body = foe(5000, 9, 77, r#""x":1000,"y":0"#).replace(r#""hp":100"#, r#""hp":0"#);
    let lines = ARRIVED.to_owned()
        + &foe(1000, 9, 77, r#""x":1000,"y":0"#)
        + &died(3000)
        + &gone(4000)
        + &body
        + &died(5000)
        + &gone(6000)
        + &foe(60_000, 9, 77, r#""x":9000,"y":0"#)
        // Out of sight and back is still the same one
        + &gone(61_000)
        + &foe(62_000, 9, 77, r#""x":9000,"y":400"#);
    home.add(1, &lines);
    let places = home.sql("SELECT x, y FROM spawn_group ORDER BY x");
    assert!(places.ends_with("\n1000\t0\n9000\t0"), "{places}");
    assert_eq!(home.foes()[0].stats[0].seen, 2);
}

/// From the vanquish of Jaya Bluffs: these two fight each other, and the game shows them as foes.
#[test]
fn an_npc_that_fights_for_a_quest_is_no_foe() {
    let home = Home::new("quest").with_our_database();
    let name = |agent, name| {
        format!("{{\"t\":2000,\"is\":\"name\",\"agent\":{agent},\"name\":\"{name}\"}}\n")
    };
    let lines = ARRIVED.to_owned()
        + &foe(1000, 8, 3109, r#""x":1000,"y":0"#)
        + &name(8, "Gull Hookbeak")
        // Both a foe and an NPC of the wiki
        + &foe(1000, 9, 3110, r#""x":1100,"y":0"#)
        + &name(9, "Am Fah Assassin");
    home.add(1, &lines);
    let models: Vec<_> = home.foes().iter().map(|kind| kind.model).collect();
    assert_eq!(models, [3110]);
    assert!(
        home.sql("SELECT SUM(count) FROM spawn_kind")
            .ends_with("\n1")
    );
}

/// From the vanquish of Haiju Lagoon: turtles raise them, so they stand nowhere by themselves.
#[test]
fn minions_of_foes_have_no_place_but_numbers() {
    let home = Home::new("minions");
    let name = |agent, name| {
        format!("{{\"t\":2000,\"is\":\"name\",\"agent\":{agent},\"name\":\"{name}\"}}\n")
    };
    let lines = ARRIVED.to_owned()
        + &foe(1000, 8, 3946, r#""x":1000,"y":0"#)
        + &name(8, "Bonesnap Turtle")
        + r#"{"t":1500,"is":"casts","agent":8,"skill":85,"name":"Animate Bone Minions"}
"# + &foe(2000, 9, 2282, r#""x":1100,"y":0"#)
        + &name(9, "Bone Minion")
        // Nobody raised this one
        + &foe(2000, 10, 5000, r#""x":1200,"y":0"#)
        + &name(10, "Bone Horror");
    home.add(1, &lines);
    let models: Vec<_> = home.foes().iter().map(|kind| kind.model).collect();
    assert_eq!(models, [2282, 3946, 5000]);
    let groups = home.map().groups;
    let standing = groups.iter().flat_map(|group| &group.foes);
    let mut standing: Vec<_> = standing.map(|foe| foe.model).collect();
    standing.sort_unstable();
    assert_eq!(standing, [3946, 5000]);
}

/// From the mission Unwaking Waters: https://wiki.guildwars.com/wiki/Corrupted_Dragon_Scales
#[test]
fn creatures_that_a_foe_creates_have_no_place() {
    let home = Home::new("created");
    let lines = ARRIVED.to_owned()
        + &foe(1000, 8, 4016, r#""x":1000,"y":0"#)
        + r#"{"t":1500,"is":"casts","agent":8,"skill":1184,"name":"Corrupted Dragon Scales"}
"# + &foe(2000, 9, 4017, r#""x":1100,"y":0"#)
        + r#"{"t":2000,"is":"name","agent":9,"name":"Corrupted Scale"}
"#;
    home.add(1, &lines);
    let groups = home.map().groups;
    let standing = groups.iter().flat_map(|group| &group.foes);
    let standing: Vec<_> = standing.map(|foe| foe.model).collect();
    assert_eq!(standing, [4016]);
}

/// From the vanquish of Minister Cho's Estate: the game told this one as a foe. In Drazach Thicket it did so 31 times with those of
/// Lacerate, which have another name than the skill.
#[test]
fn a_spirit_that_the_game_shows_as_a_foe_is_none() {
    let home = Home::new("spirit-as-foe");
    let name = |agent, name| {
        format!("{{\"t\":2000,\"is\":\"name\",\"agent\":{agent},\"name\":\"{name}\"}}\n")
    };
    let lines = ARRIVED.to_owned()
        + &foe(1000, 8, 3925, r#""x":1000,"y":0"#)
        + &name(8, "Afflicted Ritualist")
        + r#"{"t":1500,"is":"casts","agent":8,"skill":981,"name":"Recuperation"}
"# + &foe(2000, 9, 4271, r#""x":1100,"y":0"#)
        + &name(9, "Spirit of Recuperation")
        + &foe(2000, 11, 4283, r#""x":1100,"y":0"#)
        + &name(11, "Spirit of Laceration")
        + &foe(2000, 10, 5000, r#""x":1200,"y":0"#)
        + &name(10, "Spirit of the Woods");
    home.add(1, &lines);
    let models: Vec<_> = home.foes().iter().map(|kind| kind.model).collect();
    assert_eq!(models, [3925, 5000]);
}

#[test]
fn a_foe_gets_its_name_when_that_becomes_known() {
    let home = Home::new("named");
    home.add(
        1,
        &(ARRIVED.to_owned() + &foe(0, 7, 4219, r#""x":1000,"y":0"#)),
    );
    assert_eq!(
        (home.foes()[0].name.clone(), home.foes()[0].foe),
        (None, None)
    );
    home.change(
        "INSERT INTO foe (id, name, model, source) VALUES (3, 'Mantid Drone', 4219, 'here')",
    );
    world::add_again(&home.0, true).unwrap();
    let seen = &home.foes()[0];
    assert_eq!(
        (seen.name.as_deref(), seen.foe),
        (Some("Mantid Drone"), Some(3))
    );
}

/// The wiki has five foes with the name Kappa, so somebody has written down which one it is.
#[test]
fn which_foe_of_the_wiki_it_is_stays_after_reading_all_again() {
    let home = Home::new("same-names");
    let name = r#"{"t":2000,"is":"name","agent":7,"name":"Kappa"}"#;
    let seen = foe(0, 7, 4000, r#""x":1000,"y":0"#);
    home.add(1, &(ARRIVED.to_owned() + &seen + name + "\n"));
    home.change(
        "INSERT INTO foe (id, name, profession, source) VALUES (1, 'Kappa', 'elementalist', 'a'), (2, 'Kappa', 'elementalist', 'b')",
    );
    home.change("UPDATE seen_foe SET foe = 2");
    world::add_again(&home.0, true).unwrap();
    let kappa = &home.foes()[0];
    assert_eq!((kappa.name.as_deref(), kappa.foe), (Some("Kappa"), Some(2)));
}

/// The game calls Whyk Steelshell of Gyala Hatchery `Whyk  Steelshell`, with two spaces.
#[test]
fn a_name_with_two_spaces_is_the_one_of_the_wiki() {
    let home = Home::new("two-spaces");
    home.change("INSERT INTO foe (id, name, source) VALUES (1, 'Whyk Steelshell', 'here')");
    let name = r#"{"t":2000,"is":"name","agent":7,"name":"Whyk  Steelshell"}"#;
    let seen = foe(0, 7, 4026, r#""x":1000,"y":0"#);
    home.add(1, &(ARRIVED.to_owned() + &seen + name + "\n"));
    let whyk = &home.foes()[0];
    assert_eq!(
        (whyk.name.as_deref(), whyk.foe),
        (Some("Whyk Steelshell"), Some(1))
    );
}

/// Bound Naku of Tahnnakai Temple is the same kind as the Gate Guard of Raisu Palace, who was recorded first. The simulated mission
/// asks for Naku by the name.
#[test]
fn a_foe_with_two_names_keeps_the_one_it_had_after_reading_all_again() {
    let home = Home::new("two-names");
    let named = |name: &str| {
        let name = format!(r#"{{"t":2000,"is":"name","agent":7,"name":"{name}"}}"#);
        ARRIVED.to_owned() + &foe(0, 7, 4135, r#""x":1000,"y":0"#) + &name + "\n"
    };
    home.change("INSERT INTO foe (id, name, model, source) VALUES (1, 'Bound Naku', 4135, 'here')");
    home.add(1, &named("Gate Guard"));
    home.add(2, &named("Bound Naku"));
    home.change("UPDATE seen_foe SET name = 'Bound Naku'");
    world::add_again(&home.0, true).unwrap();
    let naku = &home.foes()[0];
    assert_eq!(
        (naku.name.as_deref(), naku.foe),
        (Some("Bound Naku"), Some(1))
    );
}

#[test]
fn a_name_from_the_game_replaces_a_guess_also_for_older_recordings() {
    let home = Home::new("guess");
    home.add(1, ARRIVED);
    home.change(
        "INSERT INTO foe (id, name, source) VALUES (1, 'Naga Scout', 'here'), (2, 'Naga Welp', 'there');
         INSERT INTO foe_guess (model, foe, why) VALUES (3987, 1, 'a test')",
    );
    let naga = foe(0, 7, 3987, r#""x":1000,"y":0"#);
    home.add(2, &(ARRIVED.to_owned() + &naga));
    let known = || {
        let kind = home.foes().remove(0);
        (kind.name.unwrap(), kind.is_guess, kind.foe)
    };
    assert_eq!(known(), ("Naga Scout".to_owned(), true, Some(1)));

    let name = r#"{"t":100,"is":"name","agent":7,"name":"Naga Welp"}"#;
    home.add(3, &(ARRIVED.to_owned() + &naga + name + "\n"));
    let real = ("Naga Welp".to_owned(), false, Some(2));
    assert_eq!(known(), real);
    // One without the name does not take it away
    home.add(4, &(ARRIVED.to_owned() + &naga));
    assert_eq!(known(), real);
    let spawns = home.sql("SELECT DISTINCT name FROM foe_on_map");
    assert!(spawns.contains("Naga Welp"), "{spawns}");
    assert!(!spawns.contains("Naga Scout"), "{spawns}");
}

#[test]
fn a_question_about_a_foe_tells_what_it_drops() {
    let home = Home::new("loot");
    home.change(
        "INSERT INTO foe (id, name, source) VALUES (1, 'Naga Scout', 'here'), (2, 'Oni', 'there');
         INSERT INTO wiki_item (id, name, kind, source) VALUES (1, 'Naga Skin', NULL, 'a'), (2, 'Scale', 'material', 'b'), (3, 'Keen Oni Claw', NULL, 'c');
         INSERT INTO wiki_drop VALUES (1, 1, 'level 10', NULL), (1, 2, NULL, NULL), (2, 3, NULL, NULL);",
    );
    let question = Question {
        foe: Some("Naga".into()),
        ..Question::default()
    };
    let told = world::facts(&home.0, &question).unwrap();
    assert!(
        told.contains("drops: Naga Skin (level 10), Scale (material)"),
        "{told}"
    );
    assert!(!told.contains("Oni"), "{told}");
}

/// The pages of the wiki: Banish does more damage to summoned creatures, Shadow Form takes 30 s to recharge.
#[test]
fn a_question_about_a_skill_tells_what_it_does_and_against_whom() {
    let home = Home::new("ask_skills").with_our_database();
    home.change(
        "DELETE FROM area_foe; DELETE FROM boss; DELETE FROM foe;
         INSERT INTO foe (id, name, source) VALUES (1, 'Bone Horror', 'a test');
         INSERT INTO foe_weakness (foe, damage_type, resists) VALUES (1, 'holy', 0)",
    );

    let skill = |name: &str| {
        let skill = Some(name.to_owned());
        world::facts(
            &home.0,
            &Question {
                skill,
                ..Question::default()
            },
        )
    };
    let banish = skill("banish").unwrap();
    for part in ["against summoned", "weak to holy: Bone Horror", "monk"] {
        assert!(banish.contains(part), "{part}: {banish}");
    }
    assert!(skill("Shadow Form").unwrap().contains("recharge 30"));
    assert!(skill("teapot").is_err());

    let against = |word: &str| {
        let against = Some(word.to_owned());
        world::facts(
            &home.0,
            &Question {
                against,
                ..Question::default()
            },
        )
    };
    let holy = against("Holy").unwrap();
    assert!(holy.contains("Banish") && !holy.contains("Shadow Form"));
    let mistake = against("teapot").unwrap_err();
    assert!(mistake.contains("summoned"), "{mistake}");
}

#[test]
fn a_skill_trainer_does_not_keep_a_recording_out() {
    let home = Home::new("trainer");
    let trainer = r#"{"t":10,"is":"shop","agent":7,"kind":"other 10","wares":[]}"#;
    assert_eq!(
        home.add(1, &town(100, &(NAME.to_owned() + trainer))).npcs,
        1
    );
    assert!(
        home.sql("SELECT name, shop FROM npc")
            .ends_with("\nZin [Trader]\t")
    );
}

#[test]
fn runes_and_dyes_with_the_same_name_are_told_apart() {
    let home = Home::new("exactly").with_our_database();
    // As the game had them: a rune of minor absorption, a red dye of a trader and a gray one of a merchant
    let wares = [
        (903, 8, "0000B825FC000824F9013025EA02E827000000C0"),
        (146, 10, "0105D0240500E824000000C0"),
        (918, 10, "010BD8240B00E824000000C0"),
    ];
    let wares = wares.iter().enumerate().map(|(item, (model, kind, mods))| {
        format!(r#"{{"item":{item},"model":{model},"kind":{kind},"value":1,"pieces":1,"mods":"{mods}"}}"#)
    });
    let wares = wares.collect::<Vec<_>>().join(",");
    let shop = format!(r#"{{"t":10,"is":"shop","agent":7,"kind":"trader","wares":[{wares}]}}"#);
    home.add(1, &town(100, &shop));
    let names = home.sql("SELECT exactly FROM ware_exactly ORDER BY place");
    assert!(names.ends_with("\nMinor Absorption\nRed\nGray"), "{names}");
}

#[test]
fn a_closed_door_is_stored_once_also_in_a_town() {
    let home = Home::new("doors");
    let town = ARRIVED.replace("\"explorable\":true", "\"explorable\":false");
    let doors = |closed: &str| format!(r#"{{"t":3000,"is":"doors","closed":{closed}}}"#) + "\n";
    let first = town.clone() + &doors("[63]") + &doors("[37,63]") + &doors("[]");
    assert_eq!(home.add(1, &first).new_doors, 2);
    let doors_now = "SELECT map, plane FROM door ORDER BY plane";
    assert!(
        home.sql(doors_now).ends_with("\n239\t37\n239\t63"),
        "{}",
        home.sql(doors_now)
    );

    // Open again later, it is still a door
    assert_eq!(home.add(2, &(town + &doors("[63]"))).new_doors, 0);
    assert!(home.sql(doors_now).ends_with("\n239\t37\n239\t63"));
    assert_eq!(world::doors(&home.0, 239).unwrap(), [37, 63]);
    assert!(world::doors(&home.0, 238).unwrap().is_empty());
}

/// The game calls the outpost "Tahnakai Temple", and the wiki "Tahnnakai Temple (outpost)".
#[test]
fn the_npcs_of_an_outpost_are_found_in_the_wiki_also_if_the_game_spells_its_name_differently() {
    let home = Home::new("spelling");
    let temple = r#"{"t":0,"is":"map","id":217,"name":"Tahnakai Temple","explorable":false,"since":500}
{"t":10,"is":"seen","agent":7,"side":"npc","model":100,"level":20,"profession":"warrior","boss":false}
{"t":10,"is":"name","agent":7,"name":"Kaji [Merchant]"}
{"t":10,"is":"places","all":[{"a":7,"x":0,"y":0,"hp":100}]}
"#;
    home.add(1, ARRIVED);
    home.change(
        "INSERT INTO location (id, name) VALUES (900, 'Tahnnakai Temple (outpost)');
         INSERT INTO wiki_npc (id, name, source) VALUES (900, 'Kaji', 'here');
         INSERT INTO wiki_npc_location (npc, location) VALUES (900, 900);",
    );
    home.add(2, temple);
    let found =
        home.sql("SELECT name FROM npc JOIN npc_of_wiki ON npc = npc.id WHERE wiki_npc = 900");
    assert!(found.ends_with("\nKaji [Merchant]"), "{found}");
}

fn animal(agent: u32, side: &str, x: i32, name: Option<&str>) -> String {
    let mut lines = format!(
        r#"{{"t":1000,"is":"seen","agent":{agent},"side":"{side}","model":41,"level":3,"profession":null,"boss":false}}
{{"t":1000,"is":"places","all":[{{"a":{agent},"hp":100,"x":{x},"y":0}}]}}
"#
    );
    if let Some(name) = name {
        lines += &format!(r#"{{"t":1200,"is":"name","agent":{agent},"name":"{name}"}}"#);
        lines += "\n";
    }
    lines
}

/// When, of which kind and color, and how many.
fn dropped(t: u64, agent: u32, kind: u32, rarity: u32, quantity: u32) -> String {
    format!(
        "{{\"t\":{t},\"is\":\"dropped\",\"agent\":{agent},\"model\":1,\"kind\":{kind},\"rarity\":{rarity},\"quantity\":{quantity},\"x\":0,\"y\":0}}\n"
    )
}

fn counter(t: u64, killed: u32, left: u32) -> String {
    format!("{{\"t\":{t},\"is\":\"vanquish\",\"killed\":{killed},\"left\":{left}}}\n")
}

#[test]
fn a_run_is_stored_once_with_its_time_and_what_dropped() {
    const COINS: u32 = 20;
    const SWORD: u32 = 27;
    let home = Home::new("runs");
    let now = |home: &Home| {
        let run = home.sql("SELECT map, seconds, dead_before, killed, still_left, coins FROM seen_run ORDER BY killed");
        run + "\n" + &home.sql("SELECT rarity, count FROM seen_run_drop ORDER BY rarity")
    };
    // The bot was started again after two foes were dead. It walks on for a while after the last one
    let run = ARRIVED.to_owned()
        + &counter(100, 2, 30)
        + &dropped(5_000, 7, COINS, 2621, 120)
        + &dropped(6_000, 8, SWORD, 2624, 1)
        + &counter(40_000, 10, 22)
        + &dropped(61_000, 9, SWORD, 2624, 1)
        + &dropped(62_000, 10, SWORD, 2621, 1)
        + &counter(63_000, 12, 0)
        + &dropped(64_000, 11, COINS, 2621, 5)
        + &counter(99_000, 12, 0);
    assert_eq!(home.add(1, &run).runs, 1);
    let known = now(&home);
    assert!(known.contains("\n239\t63\t2\t10\t0\t125\n"), "{known}");
    assert!(known.ends_with("\ngold\t2\nwhite\t1"), "{known}");
    // The same again, and one who only walked through
    assert_eq!(home.add(1, &run).runs, 0);
    let walk = ARRIVED.to_owned() + &counter(100, 0, 30) + &counter(9_000, 0, 41);
    assert_eq!(home.add(2, &walk).runs, 0);
    assert_eq!(now(&home), known);
    world::add_again(&home.0, true).unwrap();
    assert_eq!(now(&home), known);
    // Nothing was seen there, so nobody misses the visit, but the run would be lost
    home.change("DELETE FROM visit");
    fs::remove_file(home.path(1)).unwrap();
    world::add_again(&home.0, true).unwrap();
    assert_eq!(now(&home), known);
}

#[test]
fn where_the_party_fought_and_died_and_where_loot_lay_is_stored_once() {
    let home = Home::new("spots");
    let now = |home: &Home| {
        home.sql("SELECT map, hard, what, x, y, amount FROM seen_spot JOIN seen_stay USING (recording) ORDER BY what, x")
    };
    let hit = |t: u64| {
        format!(
            "{{\"t\":{t},\"is\":\"hit\",\"agent\":1,\"by\":7,\"name\":\"damage\",\"id\":16,\"part\":-0.01,\"points\":-6,\"ago\":5}}\n"
        )
    };
    let walks = |t: u64, x: i32| {
        format!(
            "{{\"t\":{t},\"is\":\"places\",\"all\":[{{\"a\":1,\"x\":{x},\"y\":0,\"hp\":90}}]}}\n"
        )
    };
    let hero = r#"{"t":100,"is":"seen","agent":2,"side":"hero","model":4,"level":20,"profession":"monk","boss":false}
{"t":100,"is":"places","all":[{"a":2,"x":300,"y":-10,"hp":100}]}
"#;
    let died = |t: u64, agent: u32| format!("{{\"t\":{t},\"is\":\"died\",\"agent\":{agent}}}\n");
    let run = ARRIVED.to_owned()
        + hero
        + &foe(200, 7, 100, r#""x":500,"y":0"#)
        // 2 s here and 2 s there
        + &hit(10_000)
        + &walks(12_000, 600)
        + &hit(14_000)
        + &died(15_000, 2)
        + &died(15_000, 7)
        // The fight is over, and the next one takes 1 s
        + &hit(30_000)
        + &hit(31_000)
        + &dropped(32_000, 8, 27, 2624, 1)
        + &dropped(32_000, 9, 27, 2624, 1);
    let path = home.write(1, &run);
    let known = "\n239\t1\tdeath\t300\t-10\t1\n239\t1\tfight\t125\t125\t2000\n239\t1\tfight\t625\t125\t3000\n239\t1\tgold\t0\t0\t2";
    // Without its foes
    let added = world::add_spots(&home.0, std::slice::from_ref(&path), true).unwrap();
    assert_eq!((added.stays, added.visits), (1, 0));
    assert!(now(&home).ends_with(known), "{}", now(&home));
    // And with them
    let added = home.add(1, &run);
    assert_eq!((added.stays, added.visits), (0, 1));
    assert!(now(&home).ends_with(known), "{}", now(&home));
    world::add_again(&home.0, true).unwrap();
    assert!(now(&home).ends_with(known), "{}", now(&home));
}

#[test]
fn each_animal_is_stored_once_and_not_as_a_foe() {
    let home = Home::new("animals");
    let now = |home: &Home| {
        home.sql("SELECT name, tameable, level, x, seen, visits FROM animal_on_map ORDER BY x")
    };
    // Two that stand together, and one of them is attacked and comes back as a foe
    let first = ARRIVED.to_owned()
        + &animal(7, "animal", 1000, Some("Tiger"))
        + &animal(8, "animal", 1200, None)
        + "{\"t\":1300,\"is\":\"gone\",\"agents\":[8]}\n"
        + &animal(8, "foe", 1300, None);
    assert_eq!(home.add(1, &first).new_animals, 2);
    assert!(home.foes().is_empty());
    home.change("INSERT INTO animal (name, source) VALUES ('Tiger', 'a test')");
    let known = now(&home);
    assert!(
        known.ends_with("\nTiger\tTiger\t3\t1000\t1\t1\nTiger\tTiger\t3\t1200\t1\t1"),
        "{known}"
    );

    // One of them has walked a little, and another stands far away. The own pet does not count
    let second = ARRIVED.to_owned()
        + &animal(20, "animal", 1500, Some("Tiger"))
        + &animal(21, "animal", 4000, Some("Tiger"))
        + &animal(22, "spirit", 9000, Some("Tiger"));
    assert_eq!(home.add(2, &second).new_animals, 1);
    let known = now(&home);
    assert!(
        known.ends_with(
            "\nTiger\tTiger\t3\t1000\t1\t2\nTiger\tTiger\t3\t1200\t2\t2\nTiger\tTiger\t3\t4000\t1\t2"
        ),
        "{known}"
    );
    // The same recording again
    assert_eq!(home.add(2, &second).new_animals, 0);
    assert_eq!(now(&home), known);
    world::add_again(&home.0, true).unwrap();
    assert_eq!(now(&home), known);

    let map = Some("239".to_owned());
    let question = Question {
        map,
        ..Question::default()
    };
    let told = world::facts(&home.0, &question).unwrap();
    assert!(
        told.contains("Tiger level 3 at 4000, 0: can be tamed"),
        "{told}"
    );
}

/// A player and a hero with one skill each, and a foe that both can hit.
const PARTY: &str = r#"{"t":0,"is":"map","id":239,"name":"Wajjun Bazaar","explorable":true,"since":500}
{"t":0,"is":"party","hard_mode":true,"members":[{"member":0,"agent":1,"hero":null,"professions":["ritualist"],"attributes":{"Channeling Magic":12},"with_runes":{"Channeling Magic":16},"skills":[1253],"skill_names":["Bloodsong"]},{"member":1,"agent":2,"hero":"A Hero","professions":["mesmer","monk"],"attributes":{},"with_runes":{},"skills":[39],"skill_names":["Energy Surge"]}]}
{"t":0,"is":"seen","agent":1,"side":"me","model":3,"level":20,"profession":"ritualist","boss":false}
{"t":0,"is":"seen","agent":2,"side":"hero","model":4,"level":20,"profession":"mesmer","boss":false}
{"t":0,"is":"seen","agent":5,"side":"spirit","model":4278,"level":15,"profession":null,"boss":false}
{"t":0,"is":"seen","agent":9,"side":"foe","model":3965,"level":22,"profession":"necromancer","boss":false}
"#;

fn casts(t: u64, agent: u32, skill: u32, name: &str) -> String {
    format!(r#"{{"t":{t},"is":"casts","agent":{agent},"skill":{skill},"name":"{name}"}}"#) + "\n"
}

fn hit(t: u64, agent: u32, by: u32, name: &str, part: f32) -> String {
    format!(
        r#"{{"t":{t},"is":"hit","agent":{agent},"by":{by},"name":"{name}","id":16,"part":{part:.2},"ago":0}}"#
    ) + "\n"
}

#[test]
fn the_uses_of_a_skill_are_counted_for_the_time_of_the_fights() {
    let home = Home::new("party-skills");
    let lines = PARTY.to_owned()
        + r#"{"t":500,"is":"places","all":[{"a":1,"x":0,"y":0,"hp":100,"en":100},{"a":2,"x":0,"y":120,"hp":100,"en":85}]}"#
        + "\n"
        // Before the fight, which begins at 2 s and goes on until 12 s
        + &casts(1000, 1, 1253, "Bloodsong")
        + &hit(2000, 9, 1, "damage", -0.1)
        + r#"{"t":2500,"is":"places","all":[{"a":2,"x":0,"y":120,"hp":100,"en":85}]}"#
        + "\n"
        + &casts(3000, 2, 39, "Energy Surge")
        // The end of the same use
        + r#"{"t":5000,"is":"recharges","agent":2,"member":1,"slot":0,"skill":39,"name":"Energy Surge"}"#
        + "\n"
        + &casts(5500, 5, 1254, "Bloodsong (attack)")
        + &hit(6000, 1, 9, "damage", -0.1)
        + &casts(7000, 2, 39, "Energy Surge")
        + &hit(12000, 9, 5, "armor_ignoring", -0.1)
        // Neither a heal nor what follows a long pause makes the fight longer
        + &hit(15000, 9, 1, "armor_ignoring", 0.2)
        + &casts(16000, 2, 39, "Energy Surge")
        + &hit(30000, 9, 1, "damage", -0.1);
    assert_eq!(home.add(1, &lines).parties, 1);
    let skills = || {
        home.sql("SELECT is_hero, profession, secondary, name, in_fights, outside, fight_seconds FROM seen_build JOIN seen_build_skill ON build = seen_build.id JOIN game_skill ON game_skill.id = game_skill ORDER BY is_hero")
    };
    let known = skills();
    assert!(
        known.ends_with(
            "\n0\tritualist\t\tBloodsong\t0\t1\t10\n1\tmesmer\tmonk\tEnergy Surge\t2\t1\t10"
        ),
        "{known}"
    );
    let values = home.sql("SELECT measure, value, count FROM seen_build_value JOIN seen_build ON id = build WHERE is_hero ORDER BY measure");
    assert!(
        values.ends_with("\nenergy\t80\t3\nfrom_player\t100\t1"),
        "{values}"
    );
    let spirit = home.sql("SELECT model, level, attack, attacks, fight_seconds FROM seen_spirit");
    assert!(spirit.ends_with("\n4278\t15\t1254\t1\t10"), "{spirit}");

    // The same recording never counts twice, also when all are read again
    assert_eq!(home.add(1, &lines).parties, 0);
    world::add_again(&home.0, true).unwrap();
    assert_eq!(skills(), known);
    // Another visit adds to the same build
    home.add(2, &lines);
    assert!(skills().ends_with("Energy Surge\t4\t2\t20"), "{}", skills());
    assert!(!home.sql("SELECT * FROM seen_build").contains("A Hero"));
}

/// The party of a recording can be played without adding it to the database.
#[test]
fn the_team_of_a_recording_is_known_only_if_it_fought() {
    let home = Home::new("team");
    let quiet = PARTY.to_owned() + &casts(1000, 2, 39, "Energy Surge");
    let fight = quiet.clone()
        + &hit(2000, 9, 1, "damage", -0.1)
        + &casts(3000, 2, 39, "Energy Surge")
        + &hit(7000, 9, 1, "damage", -0.1)
        + &hit(12000, 9, 1, "damage", -0.1);
    home.add(1, &quiet);
    home.add(2, &fight);
    assert!(world::team(&home.0, &home.path(1)).is_err());
    let team = world::team(&home.0, &home.path(2)).unwrap();
    let who: Vec<_> = team
        .iter()
        .map(|it| (it.is_hero, it.profession.as_deref(), it.fight_seconds))
        .collect();
    assert_eq!(
        who,
        [
            (false, Some("ritualist"), 10.0),
            (true, Some("mesmer"), 10.0)
        ]
    );
    assert_eq!(team[1].used.get(&39), Some(&1));
}

/// In a recording of Raisu Palace, four of the seven heroes were missing for the last seconds, when the party left the map.
/// https://wiki.guildwars.com/wiki/Party: "When in the field, leave and kick buttons are no longer available"
#[test]
fn heroes_that_are_missing_while_the_map_ends_belong_to_the_team() {
    let home = Home::new("team-leaves");
    let party = |t: u64, members: &str| {
        format!(r#"{{"t":{t},"is":"party","hard_mode":true,"members":[{members}]}}"#) + "\n"
    };
    let player = r#"{"member":0,"agent":1,"hero":null,"professions":["ritualist"],"attributes":{},"with_runes":{},"skills":[1253],"skill_names":["Bloodsong"]}"#;
    let another = r#"{"member":2,"agent":3,"hero":"Another","professions":["monk"],"attributes":{},"with_runes":{},"skills":[1],"skill_names":["Healing Signet"]}"#;
    // The third one was sent away before the first fight
    let lines = PARTY.replace(
        r#""skill_names":["Energy Surge"]}]"#,
        &format!(r#""skill_names":["Energy Surge"]}},{another}]"#),
    );
    assert!(lines.contains("Another"));
    let both = PARTY
        .lines()
        .nth(1)
        .unwrap()
        .replace(r#""t":0"#, r#""t":1000"#)
        + "\n";
    let lines = lines
        + &both
        + &hit(2000, 9, 1, "damage", -0.1)
        + &hit(7000, 9, 1, "damage", -0.1)
        + &party(9000, player);
    home.add(1, &lines);
    let team = world::team(&home.0, &home.path(1)).unwrap();
    let who: Vec<_> = team.iter().map(|it| it.profession.as_deref()).collect();
    assert_eq!(who, [Some("ritualist"), Some("mesmer")]);
}

/// Heroes of the recording of Archipelagos had 530 health and 52 energy, and 578 and 54 for most of the time, with 10% morale. Whoever
/// plays them again starts without it. https://wiki.guildwars.com/wiki/Morale_Boost
#[test]
fn the_health_of_the_team_is_that_without_morale() {
    let home = Home::new("team-morale");
    let stats = |t: u64, health: u32, energy: u32| {
        format!(
            r#"{{"t":{t},"is":"stats","agent":2,"max_health":{health},"max_energy":{energy},"attack_time":1.75,"attack_factor":1.0,"weapon":4,"health_regeneration":0.0,"energy_regeneration":0.0,"overcast":0.0}}"#
        ) + "\n"
    };
    let morale = |t: u64, percent: i32| {
        format!(r#"{{"t":{t},"is":"morale","member":1,"percent":{percent}}}"#) + "\n"
    };
    let lines = PARTY.to_owned()
        + &stats(0, 530, 52)
        + &hit(2000, 9, 1, "damage", -0.1)
        + &hit(7000, 9, 1, "damage", -0.1)
        + &morale(8000, 8)
        + &stats(8000, 568, 54)
        + &morale(9000, 10)
        + &stats(9000, 578, 54)
        + &stats(9500, 578, 54)
        + &stats(9600, 578, 54)
        // 15% less for a death
        + &morale(9700, -15)
        + &stats(9700, 458, 49);
    home.add(1, &lines);
    let team = world::team(&home.0, &home.path(1)).unwrap();
    assert_eq!(
        (team[1].max_health, team[1].max_energy),
        (Some(530), Some(52))
    );
    let values = home.sql("SELECT measure, value, count FROM seen_build_value JOIN seen_build ON id = build WHERE is_hero ORDER BY measure");
    assert!(values.ends_with("\nmax_health\t530\t6"), "{values}");
}

/// A blessing lasts until the party leaves the area. The game gives such effects 0 milliseconds.
#[test]
fn a_team_tells_which_effects_had_no_end() {
    let home = Home::new("endless");
    let effect = |member: u32, skill: u32, lasts: u64| {
        format!(
            r#"{{"t":0,"is":"effect","member":{member},"skill":{skill},"name":"","on":true,"lasts":{lasts}}}"#
        ) + "\n"
    };
    let lines = PARTY.to_owned()
        // Blessing of the Luxons, and Armor of Salvation for half an hour
        + &effect(0, 1946, 0)
        + &effect(0, 2520, 1_800_000)
        + &effect(1, 2520, 1_800_000)
        + &hit(2000, 9, 1, "damage", -0.1)
        + &hit(7000, 9, 1, "damage", -0.1);
    home.add(1, &lines);
    let team = world::team(&home.0, &home.path(1)).unwrap();
    let endless: Vec<Vec<u32>> = team
        .iter()
        .map(|it| it.endless.iter().copied().collect())
        .collect();
    assert_eq!(endless, [vec![1946], vec![]]);
}

/// Recorded: a hero with Protective Was Kaolai had 40 energy while it held the ashes, and 50 with its weapon.
#[test]
fn a_team_tells_the_energy_with_and_without_ashes_in_the_hands() {
    let home = Home::new("ashes");
    let stats = |t: u64, energy: u32| {
        format!(r#"{{"t":{t},"is":"stats","agent":2,"max_health":530,"max_energy":{energy}}}"#)
            + "\n"
    };
    let fight =
        PARTY.to_owned() + &hit(2000, 9, 1, "damage", -0.1) + &hit(7000, 9, 1, "damage", -0.1);
    let often = [40, 50, 40, 50, 40].map(|energy| stats(8000, energy));
    // A single other number, as when it comes in, does not count
    let seldom = [30, 40, 40, 40, 40].map(|energy| stats(8000, energy));
    home.add(1, &(fight.clone() + &often.concat()));
    home.add(2, &(fight + &seldom.concat()));
    let energy = |clock: u64| {
        let hero = world::team(&home.0, &home.path(clock)).unwrap().remove(1);
        (hero.max_energy, hero.other_energy)
    };
    assert_eq!(energy(1), (Some(40), Some(50)));
    assert_eq!(energy(2), (Some(40), None));
}

#[test]
fn a_recording_tells_where_its_player_came_in() {
    let home = Home::new("came-in");
    let place = |t: u64, agent: u32, x: i32| {
        format!(r#"{{"t":{t},"is":"places","all":[{{"a":{agent},"x":{x},"y":5,"hp":100}}]}}"#)
            + "\n"
    };
    let map = PARTY.lines().next().unwrap();
    // The outpost of a mission has the same number
    let outpost = map.replace(r#""explorable":true"#, r#""explorable":false"#) + "\n";
    assert!(outpost.trim() != map);
    let party = PARTY.lines().nth(1).unwrap().to_owned() + "\n";
    // Somebody else first
    let places = place(500, 2, 40) + &place(600, 1, 50) + &place(700, 1, 60);
    home.add(1, &(outpost + &party + &place(0, 1, 30) + PARTY + &places));
    let at = |map| world::came_in_at(&home.path(1), map).unwrap();
    assert!(at(9_999).is_none());
    assert_eq!(at(239), Some((50, 5)));
}

#[test]
fn speeds_and_ranks_are_kept_with_what_changes_them() {
    let home = Home::new("party-speed");
    let effect = |t: u64, skill: u32, name: &str, on: bool, lasts: u64| {
        format!(
            r#"{{"t":{t},"is":"effect","member":0,"skill":{skill},"name":"{name}","on":{on},"lasts":{lasts}}}"#
        ) + "\n"
    };
    let walks = |t: u64, speed: u32| {
        format!(r#"{{"t":{t},"is":"places","all":[{{"a":1,"x":{t},"y":0,"hp":100,"v":{speed}}}]}}"#)
            + "\n"
    };
    let party = PARTY.lines().nth(1).unwrap();
    let stronger = party.replace(r#""Channeling Magic":16"#, r#""Channeling Magic":19"#);
    let lines = PARTY.to_owned()
        + &walks(1000, 288)
        + &effect(2000, 1945, "Birthday Cupcake (skill)", true, 600_000)
        // It has no influence on the speed
        + &effect(2000, 2604, "Candy Corn (skill)", true, 600_000)
        // An end that is none
        + &effect(2000, 1249, "Displacement", true, 10_000_000)
        + &walks(3000, 360)
        + &walks(4000, 0)
        + &effect(5000, 1945, "Birthday Cupcake (skill)", false, 0)
        + &walks(6000, 288)
        + &stronger
        + "\n"
        + &hit(7000, 9, 1, "damage", -0.1)
        + &hit(8000, 9, 1, "damage", -0.1);
    home.add(1, &lines);
    let speeds = home.sql("SELECT effects, speed, count FROM seen_party_speed ORDER BY speed");
    assert!(
        speeds.ends_with("\n\t288\t2\nBirthday Cupcake (skill)\t360\t1"),
        "{speeds}"
    );
    let effects = home.sql("SELECT game_skill, seconds, begun FROM seen_party_effect ORDER BY 1");
    assert!(
        effects.ends_with("begun\n1945\t600\t1\n2604\t600\t1"),
        "{effects}"
    );
    let ranks = home.sql("SELECT attribute, lowest, highest FROM seen_build_rank");
    assert!(ranks.ends_with("\nChanneling Magic\t16\t19"), "{ranks}");
}

#[test]
fn the_first_ground_of_a_map_stays() {
    let home = Home::new("ground");
    let ground = |right: i32| {
        format!(
            r#"{{"t":4000,"is":"ground","pieces":[[0,[200,0,{right}],[0,0,{right}]]],"links":[],"exits":[[5,6]]}}"#
        ) + "\n"
    };
    home.add(1, &(ARRIVED.to_owned() + &ground(400)));
    let first = world::ground(&home.0, 239, false).unwrap().unwrap();
    assert_eq!(first.pieces.len(), 1);
    assert_eq!(first.exits, [(5, 6)]);
    let most = "SELECT max(top_right) FROM ground_piece";
    assert!(home.sql(most).ends_with("\n400"));

    // A door can be open the next time, but the first one stays
    home.add(2, &(ARRIVED.to_owned() + &ground(600)));
    assert!(home.sql(most).ends_with("\n400"));

    // But a file counts more, because somebody can have deleted the old one
    let folder = home.0.join("logs/ground");
    fs::create_dir_all(&folder).unwrap();
    let file = r#"{"format":"Rust4GW ground","version":1,"id":239,"name":"Wajjun Bazaar",
        "pieces":[[0,[200,0,800],[0,0,800]]],"links":[],"exits":[]}"#;
    fs::write(folder.join("239 Wajjun Bazaar.json"), file).unwrap();
    home.add(3, ARRIVED);
    assert!(home.sql(most).ends_with("\n800"));
    assert!(
        world::ground(&home.0, 239, false)
            .unwrap()
            .unwrap()
            .exits
            .is_empty()
    );

    // The user deletes the files when they were read
    fs::remove_dir_all(&folder).unwrap();
    home.add(4, ARRIVED);
    assert!(home.sql(most).ends_with("\n800"));
}

#[test]
fn the_ground_of_a_town_is_taken_but_not_instead_of_that_of_its_mission() {
    let home = Home::new("town-ground");
    let folder = home.0.join("logs/ground");
    fs::create_dir_all(&folder).unwrap();
    let write = |town: bool, right: i32| {
        let file = format!(
            r#"{{"format":"Rust4GW ground","version":1,"id":239,"name":"Wajjun Bazaar","town":{town},
            "pieces":[[0,[200,0,{right}],[0,0,{right}]]],"links":[],"exits":[]}}"#
        );
        fs::write(folder.join("239 Wajjun Bazaar.json"), file).unwrap();
    };
    let most = || home.sql("SELECT max(top_right) FROM ground_piece");
    let town = ARRIVED.replace("\"explorable\":true", "\"explorable\":false");
    write(true, 400);
    let added = home.add(1, &town);
    assert!(most().ends_with("\n400"));
    assert_eq!(added.visits, 0);
    assert!(added.maps[0].ends_with("new ground"), "{added}");
    // The town was made again
    write(true, 500);
    home.add(2, &town);
    assert!(most().ends_with("\n500"));

    write(false, 800);
    home.add(3, ARRIVED);
    assert!(most().ends_with("\n800"));
    write(true, 600);
    home.add(4, &town);
    assert!(most().ends_with("\n800"));
}

#[test]
fn heights_are_kept_when_an_older_file_has_none() {
    let home = Home::new("heights");
    let folder = home.0.join("logs/ground");
    fs::create_dir_all(&folder).unwrap();
    let write = |right: i32, heights: &str| {
        let file = format!(
            r#"{{"format":"Rust4GW ground","version":1,"id":239,"name":"Wajjun Bazaar",
            "pieces":[[0,[200,0,{right}],[0,0,{right}]]],"links":[],"exits":[]{heights}}}"#
        );
        fs::write(folder.join("239 Wajjun Bazaar.json"), file).unwrap();
    };
    let heights = || home.sql("SELECT columns, heights FROM ground_height");
    // A database from before there was this table
    write(400, "");
    home.add(1, ARRIVED);
    let db = rusqlite::Connection::open(home.0.join("world/world.db")).unwrap();
    db.execute_batch("DROP TABLE seen_spot; DROP TABLE seen_stay; DROP TABLE seen_run_drop; DROP TABLE seen_run; DROP TABLE wiki_picture; DROP TABLE wiki_drop; DROP TABLE wiki_item; DROP TABLE foe_army; DROP TABLE character_level; DROP TABLE attribute_cost; DROP TABLE title_rank; DROP TABLE blessing; DROP TABLE weapon_attribute; DELETE FROM rule WHERE name IN ('energy_of_energy_storage', 'highest_rank', 'damage_without_the_ranks_divided_by'); ALTER TABLE weapon DROP COLUMN energy_without_the_ranks; DROP TABLE numbers_only; DROP TABLE spawn_speed; ALTER TABLE spawn_group DROP COLUMN watched; DROP TABLE partly_seen; DROP VIEW foe_item; DROP TABLE seen_holding_item; DROP TABLE seen_holding; DROP TABLE seen_item_upgrade; DROP TABLE seen_item; DROP VIEW foe_equipment; DROP TABLE weapon_code; DROP TABLE weapon_drop; DROP TABLE weapon_drop_rarity; DROP TABLE npc_prey; DROP TABLE foe_reach; DROP TABLE foe_weapon; DROP VIEW npc_quest; DROP VIEW wiki_quest_class; DROP VIEW npc_is; DROP VIEW wiki_npc_is; DROP TABLE npc_kind_word; DROP TABLE npc_kind; DROP TABLE npc_way; ALTER TABLE npc DROP COLUMN patrol_speed; DROP TABLE wiki_main_quest; DROP TABLE wiki_quest_reward; DROP TABLE wiki_quest_step; DROP TABLE wiki_quest_next; DROP TABLE wiki_quest_requirement; DROP TABLE wiki_quest; DROP TABLE wiki_npc_skill; DROP TABLE wiki_npc_rank; DROP TABLE ally_must_live; ALTER TABLE npc DROP COLUMN goes_along; DROP TABLE running_foe; DROP TABLE seen_armor; DROP TABLE foe_armor_level; DROP VIEW ground_effect_missing; DROP TABLE ground_effect_area; DROP TABLE ground_effect_place; DROP TABLE ground_effect_does; DROP TABLE ground_effect; DROP TABLE shrine; DROP TABLE foe_rival; DROP TABLE foe_habit; DROP VIEW npc_of_wiki; DROP VIEW location_key; DROP TABLE wiki_npc_quest; DROP TABLE wiki_npc_ware_cost; DROP TABLE wiki_npc_ware; DROP TABLE wiki_npc_location; DROP TABLE wiki_npc_service; DROP TABLE wiki_npc; DROP TABLE seen_build_skill; DROP TABLE seen_build_rank; DROP TABLE seen_build_value; DROP TABLE seen_build; DROP TABLE seen_party_speed; DROP TABLE seen_party_effect; DROP TABLE seen_spirit; DROP TABLE party_visit; DROP TABLE foe_rank; DROP TABLE consumable_effect; DROP TABLE consumable; DELETE FROM measure WHERE name IN ('energy', 'from_player', 'plain_damage'); DELETE FROM rule WHERE name IN ('move_speed', 'fastest_move_percent'); DROP TABLE foe_guess; ALTER TABLE seen_foe DROP COLUMN is_guess; DROP VIEW late_foe; ALTER TABLE spawn DROP COLUMN wave; ALTER TABLE spawn DROP COLUMN player_x; ALTER TABLE spawn DROP COLUMN player_y; DROP VIEW animal_on_map; DROP TABLE seen_animal; DROP TABLE animal_visit; DROP TABLE area_animal; DROP TABLE animal; DROP TABLE evolution; DROP TABLE ground_height; DROP TABLE door; DROP VIEW ware_exactly; DROP TABLE dye; ALTER TABLE upgrade DROP COLUMN digits; DROP TABLE boss_spawn_when; DROP TABLE boss_spawn_point; DROP TABLE boss_spawn; DROP TABLE boss; CREATE TABLE boss_place (id INTEGER); PRAGMA user_version = 2")
        .unwrap();
    drop(db);

    write(400, r#","heights":[{"columns":2,"all":[10,-20,null,30]}]"#);
    home.add(2, ARRIVED);
    let known = heights();
    assert!(known.contains("[10,-20,null,30]"), "{known}");
    write(400, "");
    home.add(3, ARRIVED);
    assert_eq!(heights(), known);
    // Other ground, so the old heights are wrong
    write(500, "");
    home.add(4, ARRIVED);
    assert!(!heights().contains("30"));
}

/// The game does not sort the links.
#[test]
fn ground_that_is_known_already_is_not_new() {
    let home = Home::new("same-ground");
    let folder = home.0.join("logs/ground");
    fs::create_dir_all(&folder).unwrap();
    let file = r#"{"format":"Rust4GW ground","version":1,"id":239,"name":"Wajjun Bazaar",
        "pieces":[[0,[200,0,9],[100,0,9]],[0,[100,0,9],[50,0,9]],[0,[50,0,9],[0,0,9]]],
        "links":[[1,2],[0,1]],"exits":[],
        "heights":[{"columns":2,"all":[1,2,3,4]},{"columns":2,"all":[1,2,3,4]},{"columns":2,"all":[1,2,3,4]}]}"#;
    fs::write(folder.join("239 Wajjun Bazaar.json"), file).unwrap();
    let first = home.add(1, ARRIVED).to_string();
    assert!(first.contains("new ground"), "{first}");
    let second = home.add(2, ARRIVED).to_string();
    assert!(!second.contains("new ground"), "{second}");
}

/// The next bot begins where the last one was stopped, and leaves at once.
#[test]
fn the_last_moment_of_a_stay_is_no_second_visit() {
    let home = Home::new("moment");
    let far = foe(0, 7, 5, r#""x":1000,"y":0"#);
    let stay = ARRIVED.to_owned() + &far;
    home.add(1, &stay);
    let of_a_stay = |since: &str, end: &str| {
        ARRIVED.replace("\"since\":500", &format!("\"since\":{since}"))
            + &format!("{{\"t\":{end},\"is\":\"end\",\"error\":null}}\n")
    };
    assert_eq!(home.add(2, &of_a_stay("61154", "600")).visits, 0);
    assert_eq!(home.add(3, &of_a_stay("61154", "9000")).visits, 1);
    assert_eq!(home.add(4, &of_a_stay("500", "600")).visits, 1);
}

/// As recorded in Sunjiang District: after the fourth spirit a cutscene brings the party to the bosses on the same map, whose clock goes on.
#[test]
fn a_cutscene_that_brings_the_party_elsewhere_does_not_end_the_visit() {
    let home = Home::new("brought");
    let first = foe(0, 7, 5, r#""x":1000,"y":0"#);
    let after = ARRIVED
        .replace("\"t\":0", "\"t\":60000")
        .replace("\"since\":500", "\"since\":60480")
        .replace("\"x\":0", "\"x\":9000")
        + &foe(60_000, 7, 5, r#""x":1000,"y":0"#)
        + &foe(60_000, 8, 6, r#""x":9500,"y":0"#);
    let fight = r#"{"t":61000,"is":"hit","agent":8,"by":1,"id":16,"part":-0.1,"ago":5}"#;
    // What nobody fights after it was only shown in a scene
    let scene = home.add(1, &(ARRIVED.to_owned() + &first + &after));
    assert_eq!((scene.visits, scene.new_groups), (1, 1));
    let home = Home::new("brought to a fight");
    let added = home.add(1, &(ARRIVED.to_owned() + &first + &after + fight));
    assert_eq!((added.visits, added.new_groups), (1, 2));
    let map = world::map(&home.0, 239).unwrap().unwrap();
    let foes: Vec<_> = map
        .groups
        .iter()
        .flat_map(|it| &it.foes)
        .map(|it| (it.model, it.appeared))
        .collect();
    assert_eq!(foes, [(5, false), (6, false)]);
}

/// As recorded in the game: while the next map loads, its number is there already, but still with everybody of the last one.
#[test]
fn nobody_of_the_last_map_is_counted_to_the_next_one() {
    let home = Home::new("loading");
    let first = foe(0, 7, 5, r#""x":1000,"y":0"#);
    let between = ARRIVED
        .replace("\"t\":0", "\"t\":60000")
        .replace(
            "239,\"name\":\"Wajjun Bazaar\"",
            "200,\"name\":\"Mount Qinkai\"",
        )
        .replace("\"since\":500", "\"since\":60510")
        + &foe(60_000, 7, 5, r#""x":1000,"y":0"#);
    let next = between
        .replace("\"t\":60000", "\"t\":61000")
        .replace("60510", "700")
        .replace("\"model\":5", "\"model\":6");
    let added = home.add(1, &(ARRIVED.to_owned() + &first + &between + &next));
    assert_eq!((added.visits, added.new_groups), (2, 2));
    let map = world::map(&home.0, 200).unwrap().unwrap();
    let models: Vec<_> = map
        .groups
        .iter()
        .flat_map(|it| &it.foes)
        .map(|it| it.model)
        .collect();
    assert_eq!(models, [6]);
}

/// In a town, with a trader as agent 7 there, and what it does.
fn town(x: i32, lines: &str) -> String {
    format!(
        r#"{{"t":0,"is":"map","id":81,"name":"Ascalon City","explorable":false}}
{{"t":0,"is":"seen","agent":7,"side":"npc","model":200,"level":15,"profession":"monk","boss":false}}
{{"t":0,"is":"places","all":[{{"a":7,"x":{x},"y":50,"hp":100,"r":90}}]}}
{lines}
"#
    )
}

const NAME: &str = r#"{"t":9,"is":"name","agent":7,"name":"Zin [Trader]"}
"#;

/// From the vanquish of Haiju Lagoon: Brother Hanjui waited for a quest, and the game had no place for them.
#[test]
fn an_npc_gets_its_place_when_it_is_on_the_map() {
    let home = Home::new("npc-without-place");
    let later = r#"{"t":500,"is":"places","all":[{"a":7,"x":300,"y":50,"hp":100,"r":90}]}"#;
    home.add(1, &town(i32::MAX, &(NAME.to_owned() + later)));
    assert!(home.sql("SELECT x, y FROM npc").contains("300"));

    let home = Home::new("npc-never-placed");
    home.add(1, &town(i32::MAX, NAME));
    assert!(home.sql("SELECT COUNT(*) FROM npc").ends_with("\n0"));
}

/// From the end of the mission Unwaking Waters, where a scene with Master Togo was skipped. Whoever helps the player also appears close
/// by, but earlier, and a guard at the exit comes into sight from far away. In Imperial Sanctum, Shiro kills Master Togo in a scene.
#[test]
fn those_of_the_scenes_of_a_mission_do_not_stand_on_the_map() {
    let home = Home::new("last-scene");
    let npc = |t: u64, agent: u32, model: u32, x: i32| {
        format!(
            r#"{{"t":{t},"is":"seen","agent":{agent},"side":"npc","model":{model},"level":20,"profession":"monk","boss":false}}
{{"t":{t},"is":"places","all":[{{"a":{agent},"x":{x},"y":0,"hp":100}}]}}
"#
        )
    };
    let lines = ARRIVED.to_owned()
        + &npc(1_000, 20, 3591, 200)
        + &npc(30_700, 24, 3159, 800)
        + r#"{"t":32300,"is":"died","agent":24}
"# + &npc(49_000, 21, 3592, 900)
        + r#"{"t":70000,"is":"died","agent":21}
"# + &npc(160_500, 22, 3481, 4_800)
        + &npc(161_000, 23, 3266, 1_300)
        + r#"{"t":162500,"is":"map","id":277,"name":"Harvest Temple","explorable":false}
"#;
    home.add(1, &lines);
    let found = home.sql("SELECT group_concat(model) FROM (SELECT model FROM npc ORDER BY model)");
    assert!(found.ends_with("\n3481,3591,3592"), "{found}");
}

/// From the mission Imperial Sanctum: Brother Mhenlo stays far behind until a scene, which puts him next to the player.
#[test]
fn whom_the_game_puts_next_to_the_player_goes_along() {
    let along = |name: &str, last: i32, t: u64| {
        let home = Home::new(name);
        let place = |t: u64, me: i32, npc: i32| {
            format!(
                r#"{{"t":{t},"is":"places","all":[{{"a":1,"x":{me},"y":0,"hp":100}},{{"a":22,"x":{npc},"y":0,"hp":100}}]}}
"#
            )
        };
        let lines = ARRIVED.to_owned()
            + r#"{"t":0,"is":"seen","agent":22,"side":"npc","model":3160,"level":20,"profession":"monk","boss":false}
"# + &place(0, 0, 1_400)
            + &place(28_000, 7_600, 3_500)
            + &place(t, 9_050, last);
        home.add(1, &lines);
        home.sql("SELECT goes_along FROM npc").ends_with("\n1")
    };
    assert!(along("brought", 9_040, 28_500));
    assert!(!along("still-behind", 3_600, 28_500));
    // Nobody knows how it got there in that time
    assert!(!along("seen-again", 9_040, 60_000));
}

/// The other party in Unwaking Waters stood 300 to 600 away from its places of the first recording in the second one. Hector is the
/// pet of Aurora, and stood where she did.
#[test]
fn those_who_go_along_are_the_same_ones_wherever_they_begin() {
    let home = Home::new("along-from-elsewhere");
    let visit = |begin: i32, walks: bool| {
        let place = |t: u64, me: i32, x: i32| {
            format!(
                r#"{{"t":{t},"is":"places","all":[{{"a":1,"x":{me},"y":0,"hp":100}},{{"a":22,"x":{x},"y":0,"hp":100}},{{"a":23,"x":{},"y":0,"hp":100}}]}}
"#,
                x + 100
            )
        };
        let seen = |agent: u32| {
            format!(
                r#"{{"t":0,"is":"seen","agent":{agent},"side":"npc","model":3597,"level":20,"profession":"ranger","boss":false}}
"#
            )
        };
        let mut lines = ARRIVED.to_owned() + &seen(22) + &seen(23) + &place(0, 0, begin);
        lines += &animal(24, "animal", begin, Some("Hector"));
        lines += &animal(25, "animal", begin + 400, Some("Tiger"));
        for step in 1..=20 * i32::from(walks) {
            let t = 2_000 + u64::from(step.unsigned_abs()) * 1_000;
            lines += &place(t, step * 300, begin + step * 300);
        }
        lines
    };
    let count = "SELECT count(*), sum(goes_along), sum(seen) FROM npc";
    home.add(1, &visit(100, true));
    assert!(home.sql(count).ends_with("\n2\t2\t2"));
    home.add(2, &visit(700, true));
    assert!(home.sql(count).ends_with("\n2\t2\t4"));
    let animals = home.sql("SELECT DISTINCT name FROM seen_animal");
    assert!(animals.ends_with("name\nTiger"), "{animals}");

    // Whoever only stands there is somebody else
    home.add(3, &visit(-900, false));
    assert!(home.sql(count).ends_with("\n4\t2\t6"));
}

fn shop(kind: &str, price: u32) -> String {
    format!(
        r#"{{"t":10,"is":"shop","agent":7,"kind":"{kind}","wares":[
{{"item":70,"model":948,"name":"Iron Ingot","kind":11,"value":4,"pieces":10}},
{{"item":71,"model":930,"name":"Ecto","kind":11,"value":250,"pieces":1}}]}}
{{"t":11,"is":"price","item":70,"price":{price}}}"#
    )
    .replace("[\n", "[")
    .replace(",\n{\"item", ",{\"item")
}

#[test]
fn npcs_of_several_visits_are_put_together_with_their_dialogs_and_prices() {
    let home = Home::new("npcs");
    let talk = |after: &str, text: &str, id: u32| {
        format!(
            r#"{{"t":20,"is":"talk","agent":7{after},"text":"{text}","offers":[{{"id":{id},"text":"Yes"}}]}}
"#
        )
    };
    let first = town(100, &(talk("", "Hello", 0x83_3E03) + &shop("trader", 90)));
    let added = home.add(1, &first);
    assert_eq!((added.visits, added.npcs), (0, 1));
    // It stands a little further away, and now its name and another page are known
    let second = NAME.to_owned()
        + &talk("", "Hello", 0x83_3E03)
        + &talk(r#","after":132"#, "More", 0x85)
        + &shop("trader", 120);
    assert_eq!(home.add(2, &town(150, &second)).npcs, 1);
    // Nothing new in it, and the same recording twice
    assert_eq!(home.add(3, &town(100, NAME)).npcs, 0);
    assert_eq!(home.add(3, &town(100, NAME)).npcs, 0);

    let file = home.npcs();
    assert_eq!((file.npcs.len(), file.visits.len()), (1, 3));
    let npc = &file.npcs[0];
    assert_eq!(npc.name.as_deref(), Some("Zin [Trader]"));
    assert_eq!((npc.x, npc.y, npc.looks, npc.seen), (100, 50, 90, 3));
    let pages: Vec<_> = npc.pages.iter().map(|it| (it.after, &it.text)).collect();
    let texts = [Some("Hello".to_owned()), Some("More".to_owned())];
    assert_eq!(pages, [(None, &texts[0]), (Some(132), &texts[1])]);
    // CampaignStory.au3: CampaignStoryQuestID
    assert_eq!(npc.pages[0].offers[0].quest, Some(0x33E));
    assert_eq!(npc.pages[1].offers[0].quest, None);
    let prices: Vec<_> = npc.wares.iter().map(|ware| ware.price).collect();
    assert_eq!(prices, [Some((90, 120)), None]);

    let ask = |npc: &str| {
        let npc = Some(npc.to_owned());
        let question = Question {
            npc,
            ..Question::default()
        };
        world::facts(&home.0, &question)
    };
    let answer = ask("iron").unwrap();
    let line = "sells 10 Iron Ingot 948 for 90 to 120 gold";
    assert!(answer.contains(line), "{answer}");
    assert_eq!(ask("Zin").unwrap(), answer);
    assert!(ask("nobody").is_err());

    // Again from the recordings gives the same, and without one of them nothing is changed
    world::add_again(&home.0, true).unwrap();
    assert_eq!(home.npcs().npcs, file.npcs);
    fs::remove_file(home.path(2)).unwrap();
    assert!(world::add_again(&home.0, true).is_err());
    assert_eq!(home.npcs().npcs, file.npcs);
}

/// As recorded in a town: the list keeps the room of the longest shop, and the page for selling comes behind each shop.
#[test]
fn a_shop_gets_only_its_own_wares() {
    let home = Home::new("own-wares");
    let line = |kind: &str, counts: &str, wares: &[(u32, u32, &str)]| {
        let wares = wares.iter().map(|(item, model, name)| {
            format!(
                r#"{{"item":{item},"model":{model},"name":{name},"kind":11,"value":4,"pieces":1}}"#
            )
        });
        let wares = wares.collect::<Vec<_>>().join(",");
        format!(
            "{{\"t\":10,\"is\":\"shop\",\"agent\":7,\"kind\":\"{kind}\"{counts},\"wares\":[{wares}]}}\n"
        )
    };
    let shop = || {
        let npc = home.npcs().npcs.remove(0);
        let wares = npc
            .wares
            .into_iter()
            .map(|it| (it.model, it.name, it.price));
        (npc.shop.unwrap(), wares.collect::<Vec<_>>())
    };
    // One of the player is in front, and one of the shop before behind them
    let all = [
        (60, 6532, r#""Amber""#),
        (70, 927, r#""Damask""#),
        (71, 6532, r#""Amber""#),
        (50, 938, r#""Sapphire""#),
    ];
    let trader = line("trader", "", &[]) + &line("trader", r#","counts":[3,1]"#, &all);
    let price = "{\"t\":11,\"is\":\"price\",\"item\":71,\"price\":2300}\n";
    home.add(1, &town(100, &(trader + price)));
    let amber = (6532, Some("Amber".to_owned()), Some((2300, 2300)));
    let damask = (927, Some("Damask".to_owned()), None);
    assert_eq!(shop(), ("trader".to_owned(), vec![damask, amber]));

    let home = Home::new("own-wares-crafter");
    let first =
        line("crafter", "", &[]) + &line("merchant", "", &[(80, 1, "null"), (71, 2, "null")]);
    let later = line("merchant", "", &[(90, 3, "null"), (80, 1, r#""Cleaver""#)]);
    let later = later.replace("\"agent\":7", "\"agent\":8");
    home.add(1, &town(100, &(first + &later)));
    let npc = &home.npcs().npcs[0];
    let wares: Vec<_> = npc.wares.iter().map(|it| (it.model, it.price)).collect();
    assert_eq!(
        (npc.shop.as_deref(), wares),
        (Some("crafter"), vec![(1, None)])
    );
    assert_eq!(npc.wares[0].name.as_deref(), Some("Cleaver"));
}

#[test]
fn a_merchant_sells_for_twice_the_value_and_a_crafter_says_no_price() {
    // GWA2.au3: BuyItem
    let prices = |clock, kind| {
        let home = Home::new(kind);
        let lines = shop(kind, 0).replace(r#""is":"price","item":70"#, r#""is":"price","item":1"#);
        home.add(clock, &town(100, &lines));
        let npcs = home.npcs().npcs;
        let prices = npcs[0].wares.iter().map(|ware| ware.price);
        prices.collect::<Vec<_>>()
    };
    let twice = [Some((80, 80)), Some((500, 500))];
    assert_eq!(prices(1, "merchant"), twice);
    assert_eq!(prices(1, "crafter"), [None, None]);
}

#[test]
fn an_npc_is_not_lost_when_a_foe_gets_its_number() {
    let home = Home::new("number");
    let lines = NAME.to_owned() + &foe(30, 7, 5, r#""x":900,"y":900"#);
    home.add(1, &town(100, &lines));
    let npcs = home.npcs().npcs;
    assert_eq!(npcs.len(), 1);
    assert_eq!((npcs[0].model, npcs[0].x), (200, 100));
}

/// The game writes the name of a map without the signs that the wiki has, and what an NPC does behind its name.
/// From Zen Daijun and Minister Cho's Estate, which got locations of their own beside those of the wiki.
#[test]
fn an_explorable_map_is_the_location_of_the_wiki() {
    let home = Home::new("explorable-location");
    home.add(1, &town(100, NAME));
    home.change(
        "INSERT INTO location (id, name) VALUES (901, 'Minister Cho''s Estate'), (902, 'Droknar''s Forge'),
         (903, 'Droknar''s Forge (explorable area)'), (904, 'Archipelagos'), (905, 'Jade Flats (Luxon)'),
         (906, 'Melandru''s Hope'), (907, 'Unwaking Waters'), (908, 'Monastery Overlook'),
         (909, 'Raisu Palace'), (910, 'Raisu Palace (outpost)'), (911, 'Unwaking Waters (Luxon)');
         INSERT INTO area (location, type, source) VALUES (907, 'Mission', 'x'), (908, 'Explorable area', 'x'), (909, 'Mission', 'x');",
    );
    let maps = [
        (245, "Minister Chos Estate Explorable"),
        (783, "Droknars Forge Explorable"),
        (362, "Jade Explorable"),
        (198, "Archipelago"),
        (391, "Jade Flats Luxon"),
        (201, "Melandus Hope"),
        (204, "Unwaking Waters Mission"),
        (416, "Monastery Overlook Mission"),
        (225, "Raisu Palace Mission"),
        (297, "Unwaking Waters Luxon Mission"),
    ];
    for (clock, (id, name)) in (2..).zip(maps) {
        let town = town(100, NAME).replace("Ascalon City", name);
        home.add(clock, &town.replace("\"id\":81", &format!("\"id\":{id}")));
    }
    let of = |id| {
        home.sql(&format!(
            "SELECT name FROM map JOIN location ON location.id = location WHERE map.id = {id}"
        ))
    };
    assert!(of(245).ends_with("\nMinister Cho's Estate"), "{}", of(245));
    assert!(of(783).ends_with("(explorable area)"), "{}", of(783));
    assert!(of(198).ends_with("\nArchipelagos"), "{}", of(198));
    assert!(of(391).ends_with("\nJade Flats (Luxon)"), "{}", of(391));
    assert!(of(201).ends_with("\nMelandru's Hope"), "{}", of(201));
    assert!(of(204).ends_with("\nUnwaking Waters"), "{}", of(204));
    // The outpost has the same number as the mission,
    assert!(of(225).ends_with("\nRaisu Palace"), "{}", of(225));
    // or one of its own
    assert!(of(297).ends_with(" (Luxon)"), "{}", of(297));
    // The wiki has no mission of this name, only an area
    assert!(of(416).ends_with(" Mission"), "{}", of(416));
    // The wiki has nothing with this name
    assert!(of(362).ends_with("\nJade Explorable"), "{}", of(362));
}

#[test]
fn npcs_are_found_in_the_wiki_by_name_and_map() {
    let home = Home::new("wiki-npcs");
    let town = town(100, NAME).replace("Ascalon City", "Droknars Forge Default");
    home.add(1, &town);
    home.change(
        "INSERT INTO location (id, name) VALUES (901, 'Droknar''s Forge'), (902, 'Beetletun');
         INSERT INTO wiki_npc (id, name, source) VALUES (1, 'Zin', 'a'), (2, 'Zin', 'b'), (3, 'Moles', 'c');
         INSERT INTO wiki_npc_location VALUES (1, 901, NULL), (2, 902, NULL), (3, 901, 'during a quest');
         INSERT INTO wiki_npc_service VALUES (1, 'rune trader'), (3, 'collector');
         INSERT INTO wiki_npc_quest VALUES (1, 'Lost Rune', 1);
         INSERT INTO wiki_npc_ware VALUES (3, 0, 'collector', 'Axe', NULL, NULL), (3, 1, 'sells', 'Bag', NULL, 100);
         INSERT INTO wiki_npc_ware_cost VALUES (3, 0, 'Scale', 5);",
    );
    let found = home.sql("SELECT wiki_npc FROM npc_of_wiki");
    assert!(found.contains('1') && !found.contains('2'), "{found}");

    let ask = |npc: Option<&str>, map: Option<&str>| {
        let question = Question {
            npc: npc.map(str::to_owned),
            map: map.map(str::to_owned),
            ..Question::default()
        };
        world::facts(&home.0, &question).unwrap()
    };
    // The recorded one has its place and what the wiki says, and is not there a second time
    let answer = ask(Some("rune trader"), None);
    assert!(answer.contains("at 100, 50"), "{answer}");
    assert!(answer.contains("gives the quests: Lost Rune"), "{answer}");
    assert!(!answer.contains("not recorded"), "{answer}");
    // Who can do its quest, and what comes after it
    home.change(
        "INSERT INTO wiki_quest VALUES ('Lost Rune', 'Primary quest', 'Prophecies', 0, 1, 0, 'd');
         INSERT INTO wiki_quest_requirement VALUES ('Lost Rune', 0, 'profession', 'monk', 'monk', NULL),
             ('Lost Rune', 1, 'profession', 'ranger', 'ranger', NULL), ('Lost Rune', 2, 'level', 'Level 6 or higher', NULL, 6);
         INSERT INTO wiki_quest_next VALUES ('First Rune', 'Lost Rune'), ('Lost Rune', 'Last Rune');
         INSERT INTO wiki_quest_reward VALUES ('Lost Rune', 0, 'Experience', 500, NULL), ('Lost Rune', 1, 'Smite', 1, 'monk');",
    );
    let answer = ask(Some("rune trader"), None);
    let quest = "Lost Rune [main quest, without a party; needs monk or ranger, Level 6 or higher; after First Rune; then Last Rune; \
                 reward 500 Experience, Smite (monk)]";
    assert!(answer.contains(quest), "{answer}");
    // Two classes can do the main quest, and all the other one
    home.change("INSERT INTO wiki_npc_quest VALUES (1, 'Other', 0)");
    let quests = home.sql("SELECT quest, gives, is_main, classes FROM npc_quest ORDER BY quest");
    assert!(
        quests.contains("monk, ranger") && quests.contains("Other"),
        "{quests}"
    );
    // Who does several things is of the kind that comes first
    let kind = |sql: &str| {
        home.change(sql);
        home.sql("SELECT kind FROM npc_is")
    };
    assert!(kind("INSERT INTO wiki_npc_service VALUES (1, 'henchman')").contains("runes"));
    assert!(kind("INSERT INTO wiki_npc_service VALUES (1, 'merchant')").contains("merchant"));
    home.change("DELETE FROM wiki_npc_service WHERE service IN ('merchant', 'henchman')");
    let all = home.sql("SELECT kind FROM wiki_npc_is ORDER BY wiki_npc");
    assert!(
        all.contains("runes") && all.contains("others") && all.contains("collector"),
        "{all}"
    );
    // One that nobody has met yet
    let answer = ask(Some("Moles"), Some("Droknar"));
    for part in [
        "Moles (collector), by the wiki, not recorded",
        "during a quest",
        "Axe for 5 Scale",
        "Bag for 100 gold",
    ] {
        assert!(answer.contains(part), "{part}: {answer}");
    }
    let answer = ask(None, Some("Droknar"));
    assert!(answer.contains("1 more NPCs by the wiki"), "{answer}");
    assert!(answer.contains("  Moles (collector)"), "{answer}");
}

/// A visit of a mission or an explorable area, with the player and an NPC who are at these places one after the other.
fn with_npc(map: (u32, &str), npc: (&str, u8, &str), places: &[(i32, i32)]) -> String {
    let ((id, map), (name, level, profession)) = (map, npc);
    let mut text = format!(
        r#"{{"t":0,"is":"map","id":{id},"name":"{map}","explorable":true,"since":500}}
{{"t":0,"is":"seen","agent":1,"side":"me","model":3,"level":20,"profession":"ranger","boss":false}}
{{"t":0,"is":"seen","agent":7,"side":"npc","model":200,"level":{level},"profession":"{profession}","boss":false}}
{{"t":0,"is":"name","agent":7,"name":"{name}"}}
"#
    );
    for (t, (me, npc)) in places.iter().enumerate() {
        text += &format!(
            r#"{{"t":{t},"is":"places","all":[{{"a":1,"x":{me},"y":0,"hp":100}},{{"a":7,"x":{npc},"y":0,"hp":100}}]}}
"#
        );
    }
    text
}

/// The skills are those of https://wiki.guildwars.com/wiki/Master_Togo: "Not in Minister Cho's Estate", and Restoration Magic 15,
/// 20 in hard mode. He "must survive" in the mission.
#[test]
fn an_ally_has_the_skills_and_ranks_that_the_wiki_gives_for_the_map() {
    let home = Home::new("ally-of-mission").with_our_database();
    let togo = ("Master Togo", 20, "ritualist");
    let way = [(0, 100), (3_000, 2_500), (6_000, 5_400), (9_000, 8_300)];
    home.add(1, &with_npc((213, "Zen Daijun"), togo, &way));
    let of = |is_hard| world::allies(&home.0, 213, is_hard).unwrap().remove(0);
    let (normal, hard) = (of(false), of(true));
    assert!(normal.skills.contains(&"Spirit Rift".into()));
    assert!(normal.skills.contains(&"Recuperation".into()));
    // Of the Bonus Mission Pack, and only for the mainland
    assert!(!normal.skills.contains(&"Dragon Empire Rage".into()));
    assert!(!normal.skills.contains(&"Vengeful Was Khanhei".into()));
    assert_eq!(normal.ranks["Restoration Magic"], 15);
    assert_eq!(hard.ranks["Restoration Magic"], 20);
    assert!(normal.goes_along && normal.must_live);
}

/// https://wiki.guildwars.com/wiki/Canthan_Guard: another set of skills "During Winds of Change", and Tactics 14 to 16 at level 20.
#[test]
fn a_guard_does_not_go_along_and_has_the_skills_of_no_other_quest() {
    let home = Home::new("ally-with-post").with_our_database();
    let guard = ("Canthan Guard", 20, "warrior");
    // The player walks past, while the guard is on patrol
    let way = [(0, 1_000), (1_000, 3_000), (9_000, 5_000), (15_000, 1_000)];
    home.add(1, &with_npc((237, "Haiju Lagoon"), guard, &way));
    let all = world::allies(&home.0, 237, true).unwrap();
    let ally = &all[0];
    assert!(!ally.goes_along && !ally.must_live);
    let skills = [
        "\"Watch Yourself!\"",
        "Healing Signet",
        "Protector's Defense",
        "Seeking Blade",
    ];
    assert_eq!(ally.skills, skills);
    assert_eq!(ally.ranks["Tactics"], 15);
}

#[test]
fn somebody_whose_skills_nobody_knows_is_no_ally() {
    let home = Home::new("no-ally").with_our_database();
    let nobody = ("Nobody Knows", 20, "warrior");
    home.add(1, &with_npc((237, "Haiju Lagoon"), nobody, &[(0, 100)]));
    assert_eq!(world::allies(&home.0, 237, true).unwrap(), []);
}

/// https://wiki.guildwars.com/wiki/Luxon_Priest names Fort Aspenwood and Pongmei Valley. They were recorded at Maishang Hills too.
#[test]
fn an_ally_on_a_map_that_its_page_does_not_name_has_its_skills_too() {
    let home = Home::new("ally-elsewhere").with_our_database();
    home.add(
        1,
        &with_npc(
            (199, "Maishang Hills"),
            ("Luxon Priest", 20, "monk"),
            &[(0, 100)],
        ),
    );
    let all = world::allies(&home.0, 199, true).unwrap();
    assert_eq!(all.len(), 1);
    assert!(all[0].skills.iter().any(|it| it == "Word of Healing"));
}

/// Two guards who walk their patrol side by side. Met at another point of it in the next visit, they are the same two.
#[test]
fn guards_on_patrol_are_stored_once_with_their_way() {
    let home = Home::new("guards-on-patrol").with_our_database();
    let visit = |from: i32| {
        let guard = ("Canthan Guard", 20, "warrior");
        let mut text = with_npc((237, "Haiju Lagoon"), guard, &[]);
        text += &text
            .lines()
            .filter(|line| line.contains("\"agent\":7"))
            .map(|line| line.replace("\"agent\":7", "\"agent\":8") + "\n")
            .collect::<String>();
        for step in 0..30 {
            let (t, x) = (step * 1_000, from + 80 * step);
            text += &format!(
                r#"{{"t":{t},"is":"places","all":[{{"a":1,"x":0,"y":900,"hp":100}},{{"a":7,"x":{x},"y":0,"hp":100,"v":80}},{{"a":8,"x":{x},"y":100,"hp":100,"v":80}}]}}
"#
            );
        }
        text
    };
    home.add(1, &visit(0));
    home.add(2, &visit(1_000));
    let all = world::allies(&home.0, 237, true).unwrap();
    assert_eq!(all.len(), 2);
    for guard in all {
        assert_eq!(guard.patrol_speed, Some(80));
        // Every 200 or a little more: 0, 240, 480 up to 2,160
        assert_eq!(guard.way.len(), 10);
        assert_eq!(guard.way[9].0, 2_160);
    }
}

/// Guards of Tanglewood Copse and others run on their patrol. Whoever runs to a fight, or back from it, is not on patrol.
#[test]
fn guards_who_run_without_a_fight_are_on_patrol() {
    // Runs 300 in each second for so long, and is seen once more after that
    let visit = |seconds: i32, later: i32, last: &str| {
        let guard = ("Canthan Guard", 20, "warrior");
        let mut text = with_npc((237, "Haiju Lagoon"), guard, &[]);
        let mut look = |second: i32, x: i32, how: &str| {
            let t = second * 1_000;
            text += &format!(
                r#"{{"t":{t},"is":"places","all":[{{"a":1,"x":0,"y":9000,"hp":100}},{{"a":7,"x":{x},"y":0,"hp":100{how}}}]}}
"#
            );
        };
        for second in 0..seconds {
            look(second, 300 * second, r#","v":300"#);
        }
        look(seconds, 300 * seconds, "");
        look(seconds + later, 300 * seconds, last);
        text
    };
    let way = |name: &str, text: &str| {
        let home = Home::new(name).with_our_database();
        home.add(1, text);
        let guard = world::allies(&home.0, 237, true).unwrap().remove(0);
        (guard.way.len(), guard.patrol_speed)
    };
    let fights = r#","f":true"#;
    // After 8 s without a fight it was no run to one
    let long = way("long-run", &visit(10, 1, fights));
    assert_eq!(long, (9, Some(300)));
    let short = way("short-run", &visit(4, 5, ""));
    assert_eq!(short, (4, Some(300)));
    // In Haiju Lagoon guards stopped beside a foe up to 1.5 s before they attacked it
    let to_a_fight = way("run-to-fight", &visit(4, 2, fights));
    assert_eq!(to_a_fight, (0, None));
    let back = visit(10, 1, "").replace(r#""t":"#, r#""t":10"#);
    let back: String = back
        .lines()
        .skip(4)
        .map(|line| line.to_owned() + "\n")
        .collect();
    let from_a_fight = way("run-from-fight", &(visit(1, 1, fights) + &back));
    assert_eq!(from_a_fight, (0, None));
}

/// "The priests tend to follow allies if any of them need to be healed": https://wiki.guildwars.com/wiki/Kurzick_Priest. In a
/// recording of Ferndale one walked up to the party at 200, healed, and walked after it.
#[test]
fn a_priest_who_follows_the_party_to_heal_it_is_not_on_patrol() {
    let home = Home::new("priest").with_our_database();
    let mut text = with_npc((210, "Ferndale"), ("Kurzick Priest", 20, "monk"), &[]);
    let mut x = 0;
    for second in 0..30 {
        let heals = (4..7).contains(&second);
        let how = if heals { r#""f":true"# } else { r#""v":200"# };
        x += if heals { 0 } else { 200 };
        let t = second * 1_000;
        text += &format!(
            r#"{{"t":{t},"is":"places","all":[{{"a":1,"x":0,"y":900,"hp":100}},{{"a":7,"x":{x},"y":0,"hp":100,{how}}}]}}
"#
        );
    }
    home.add(1, &text);
    let priest = world::allies(&home.0, 210, true).unwrap().remove(0);
    assert_eq!((priest.way.len(), priest.patrol_speed), (0, None));
}

/// The player passes a caravan, as in Pongmei Valley, and finds it again at its goal, so it is near in most looks.
#[test]
fn a_caravan_that_the_player_meets_does_not_go_along() {
    let home = Home::new("caravan").with_our_database();
    let passes = (0..40).map(|step| (12_000 - 300 * step, 300 * step));
    let at_its_goal = (0..60).map(|_| (12_000, 12_000));
    let way: Vec<_> = passes.chain(at_its_goal).collect();
    let guard = ("Canthan Guard", 20, "warrior");
    home.add(1, &with_npc((237, "Haiju Lagoon"), guard, &way));
    assert!(!world::allies(&home.0, 237, true).unwrap()[0].goes_along);
}

/// The mods are those of a wand and a focus that heroes had in a recording. A second visit adds to the first one.
#[test]
fn what_foes_hold_is_counted_for_each_kind() {
    let home = Home::new("held");
    let wand = r#"{"model":1953,"kind":22,"sets":0,"damage":[11,22],"needs":12,"upgrades":["MOD_ICY","MOD_HCT_20"],"mods":"0C0298270006B824"}"#;
    let focus = r#"{"model":11742,"kind":12,"sets":0,"needs":9,"upgrades":[],"mods":"09029827"}"#;
    let holds = |agent, items: &str| {
        format!(
            "{{\"t\":10,\"is\":\"foe_holds\",\"agent\":{agent},\"weapon\":null,\"offhand\":null,\"items\":[{items}]}}\n"
        )
    };
    let stand = |agent, model| foe(0, agent, model, r#""x":1000,"y":0"#);
    let lines = ARRIVED.to_owned()
        + &stand(5, 50)
        + &stand(6, 50)
        + &stand(7, 60)
        + &holds(5, &format!("{wand},{focus}"))
        + &holds(6, &format!("{focus},{wand}"))
        + &holds(7, "");
    home.add(1, &lines);
    home.add(2, &lines);
    let foes = home.foes();
    let of = |model| {
        let kind = foes.iter().find(|it| it.model == model).unwrap();
        &kind.stats[0].holds
    };
    let guards: Vec<_> = of(50).iter().collect();
    let [(items, count)] = guards[..] else {
        panic!("{guards:?}");
    };
    assert_eq!(*count, 4);
    let kinds: Vec<_> = items.iter().map(|it| it.kind()).collect();
    assert_eq!(kinds, [Some("wand"), Some("focus")]);
    assert_eq!(items[0].damage, Some((11, 22)));
    assert_eq!(items[0].attribute(), Some("Domination Magic"));
    assert_eq!(items[0].upgrades, ["MOD_HCT_20", "MOD_ICY"]);
    assert_eq!(of(60).get(&vec![]), Some(&2));
    let shown =
        home.sql("SELECT kind, times, looked_at, requirement FROM foe_item WHERE model = 50");
    assert!(shown.contains("focus") && shown.contains('9'), "{shown}");
}

/// One guard was seen fighting with its icy wand, and one that nobody looked at with a wand of fire. The creature has an item that only
/// tells its kind of damage, which is chaos.
#[test]
fn the_equipment_of_a_kind_tells_what_is_recorded_and_what_is_an_estimate() {
    let home = Home::new("equipment").with_our_database();
    let stand = |agent, model| foe(0, agent, model, r#""x":1000,"y":0"#);
    let fights = |agent, code| {
        format!(
            "{{\"t\":20,\"is\":\"stats\",\"agent\":{agent},\"max_health\":700,\"max_energy\":0,\"attack_time\":1.75,\"attack_factor\":1.0,\"weapon\":{code},\"health_regeneration\":0.0,\"energy_regeneration\":0.0,\"overcast\":1.0}}\n"
        )
    };
    let holds = |agent, items: &str| {
        format!("{{\"t\":10,\"is\":\"foe_holds\",\"agent\":{agent},\"items\":[{items}]}}\n")
    };
    let wand = r#"{"model":588,"kind":22,"sets":0,"damage":[11,21],"needs":10,"upgrades":["MOD_ICY"],"mods":"0A2298270003B8240B15A8A7"}"#;
    let focus =
        r#"{"model":576,"kind":12,"sets":0,"needs":10,"upgrades":[],"mods":"0A229827060CC867"}"#;
    let own =
        r#"{"model":8308,"kind":28,"sets":0,"upgrades":[],"mods":"000118260006B824121C88A4"}"#;
    let lines = ARRIVED.to_owned()
        + &stand(5, 50)
        + &stand(6, 50)
        + &stand(7, 60)
        + &holds(5, &format!("{wand},{focus}"))
        + &holds(7, own)
        + &fights(5, 9)
        + &fights(6, 13)
        + &fights(7, 512);
    home.add(1, &lines);
    let shown = home.sql(
        "SELECT model, weapon, damage_type, most_damage, damage_source, other_hand FROM foe_equipment ORDER BY model, damage_type",
    );
    let rows: Vec<Vec<_>> = shown.lines().map(|it| it.split('\t').collect()).collect();
    let estimate = "estimate: the best weapon of this kind";
    assert_eq!(rows[1], ["50", "wand", "cold", "21", "recorded", "focus 1"]);
    assert_eq!(rows[2], ["50", "wand", "fire", "22", estimate, "focus 1"]);
    assert_eq!(rows[3], ["60", "", "chaos", "", "", ""]);
    assert_eq!(rows.len(), 4);
}

/// The import does not know that a run ended early, so somebody has to write it down.
#[test]
fn facts_tell_that_a_map_was_only_partly_seen() {
    let home = Home::new("partly");
    home.add(1, ARRIVED);
    let tells = || {
        let question = Question {
            map: Some("Wajjun".to_owned()),
            ..Question::default()
        };
        world::facts(&home.0, &question).unwrap()
    };
    assert!(!tells().contains("PARTLY"));
    home.change("INSERT INTO partly_seen VALUES (239, 'only the north', 'the run ended early')");
    assert!(
        tells().contains("ONLY PARTLY SEEN: only the north"),
        "{}",
        tells()
    );
}

fn counts(of: &[(&str, u32)]) -> Counts {
    let pairs = of.iter().map(|(value, count)| (value.to_string(), *count));
    pairs.collect()
}

/// Recorded on Jaya Bluffs, in Rhea's Crater and in Sunjiang District. A foe of level 25 has 680 and one of level 26 has 720 in hard
/// mode, and Endure Pain adds 328 at rank 17 and 356 at rank 19: https://wiki.guildwars.com/wiki/Endure_Pain
#[test]
fn the_health_of_a_foe_is_the_one_without_its_skills() {
    let health = |of: &[(&str, u32)]| {
        let numbers = Numbers {
            max_health: counts(of),
            ..Default::default()
        };
        numbers.own_health()
    };
    let yeti = [("1008", 43), ("680", 42)];
    assert_eq!(health(&yeti), Some(680));
    let warrior = [("1076", 4), ("720", 3)];
    assert_eq!(health(&warrior), Some(720));
    // Single ones had more or less when they were seen
    let mesmer = [("700", 1), ("720", 11), ("744", 1)];
    assert_eq!(health(&mesmer), Some(720));
    let mender = [("540", 1), ("560", 2)];
    assert_eq!(health(&mender), Some(560));
    assert_eq!(health(&[]), None);
}

/// Recorded in Panjiang Peninsula and in Minister Cho's Estate.
#[test]
fn the_speed_of_a_foe_is_the_one_when_it_runs() {
    let speed = |of: &[(&str, u32)]| {
        let numbers = Numbers {
            speed: counts(of),
            ..Default::default()
        };
        numbers.running_speed()
    };
    let kappa = [("80", 686), ("270", 129), ("260", 7), ("200", 2)];
    assert_eq!(speed(&kappa), Some(270.0));
    let lynx = [("200", 172), ("480", 126), ("240", 8), ("360", 3)];
    assert_eq!(speed(&lynx), Some(480.0));
    assert_eq!(speed(&[("130", 20)]), None);
}

//! Playing back recordings, with files written by hand.

use std::collections::BTreeMap;

use gw_core::Vanquish;
use gw_record::{Entry, Place, Playing, Side, What};

use super::*;
use crate::replay::{self, End, Moment, Playback, Replay, Summary};

const TOWN: u32 = 9_001;
const AREA: u32 = 9_002;
const ME: u32 = 1;
const HERO: u32 = 2;
const FOE: u32 = 3;
const CORPSE: u32 = 4;

/// The file is deleted with the test.
struct File(PathBuf);

impl File {
    fn with(lines: &[(u64, What)]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rust4gw-replay-{}-{number}.jsonl", process::id());
        let path = env::temp_dir().join(name);
        let mut text = String::new();
        for (t, what) in lines {
            let what = what.clone();
            text += &serde_json::to_string(&Entry { t: *t, what }).unwrap();
            text += "\n";
        }
        fs::write(&path, text).unwrap();
        Self(path)
    }

    fn summary(&self) -> Summary {
        Summary::read(&self.0).unwrap()
    }

    fn replay(&self) -> Replay {
        Replay::read(&self.0).unwrap()
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn start() -> What {
    What::Start {
        format: "Rust4GW recording".into(),
        version: 1,
        clock: 1_000,
        bot: Some("Tester".into()),
        file: None,
        program: None,
    }
}

fn map(id: u32) -> What {
    What::Map {
        id,
        name: None,
        explorable: id == AREA,
        since: None,
    }
}

fn seen(agent: u32, side: Side) -> What {
    What::Seen {
        agent,
        side,
        model: 100 + agent,
        level: 20,
        profession: Some("Ranger".into()),
        secondary: None,
        boss: false,
    }
}

fn place(a: u32, x: i32, hp: u8) -> Place {
    Place {
        a,
        x,
        y: 0,
        hp,
        en: (a == ME).then_some(50),
        fx: 0,
        kd: false,
        h: 0,
        v: 0,
        r: 90,
        f: false,
        p: 0,
    }
}

fn places(all: &[Place]) -> What {
    What::Places { all: all.to_vec() }
}

fn party() -> What {
    let playing = |member, agent, hero: Option<&str>| Playing {
        member,
        agent: Some(agent),
        hero: hero.map(str::to_owned),
        professions: Vec::new(),
        attributes: BTreeMap::new(),
        with_runes: BTreeMap::new(),
        skills: Vec::new(),
        skill_names: Vec::new(),
    };
    What::Party {
        hard_mode: true,
        members: vec![playing(0, ME, None), playing(1, HERO, Some("Olias"))],
    }
}

fn died(agent: u32) -> What {
    What::Died { agent }
}

fn end(error: Option<&str>) -> What {
    let error = error.map(str::to_owned);
    What::End { error }
}

/// A minute in a town, then ten seconds outside. There the player goes from 0 to 1,000 and fights with a foe, and somebody lies
/// there who was dead before.
fn run() -> Vec<(u64, What)> {
    vec![
        (0, start()),
        (0, map(TOWN)),
        (60_000, map(AREA)),
        (60_000, seen(ME, Side::Me)),
        (60_000, seen(HERO, Side::Hero)),
        (60_000, party()),
        (60_000, places(&[place(ME, 0, 100), place(HERO, -100, 100)])),
        (62_000, seen(FOE, Side::Foe)),
        (62_000, seen(CORPSE, Side::Foe)),
        (62_000, died(CORPSE)),
        (
            62_000,
            places(&[place(FOE, 2_000, 100), place(CORPSE, 9, 0)]),
        ),
        (65_000, places(&[place(ME, 1_000, 80)])),
        (66_000, places(&[place(FOE, 1_500, 40)])),
        (67_000, died(HERO)),
        (68_000, died(FOE)),
        (69_000, What::Revived { agent: HERO }),
        (70_000, end(None)),
    ]
}

fn at(replay: &Replay, t: u64) -> Moment {
    replay.at(t).unwrap()
}

fn texts(replay: &Replay) -> Vec<&str> {
    replay.lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn the_list_tells_how_a_run_went() {
    let file = File::with(&run());
    let summary = file.summary();
    assert_eq!(summary.player(), "Tester");
    // The area comes first, though the time in the town was longer
    let maps = [(AREA, 10), (TOWN, 60)];
    let maps = maps.map(|(id, seconds)| (MapId(id as _), Duration::from_secs(seconds)));
    assert_eq!(summary.maps, maps);
    assert_eq!(summary.length, Duration::from_secs(70));
    assert!(summary.hard_mode);
    // The one who was dead before is no kill
    assert_eq!((summary.killed, summary.deaths), (1, 1));
    assert_eq!(summary.end, End::Done);
    assert_eq!(file.replay().summary, summary);
}

#[test]
fn the_list_tells_how_a_run_ended() {
    let ends = |last: Option<What>| {
        let mut lines = vec![(0, start()), (0, map(TOWN))];
        lines.extend(last.map(|last| (5, last)));
        File::with(&lines).summary().end
    };
    assert_eq!(ends(Some(end(None))), End::Done);
    let stopped = Error::Stopped.to_string();
    assert_eq!(ends(Some(end(Some(&stopped)))), End::Stopped);
    let failed = End::Failed("the party died".into());
    assert_eq!(ends(Some(end(Some("the party died")))), failed);
    assert_eq!(ends(None), End::CutOff);
}

#[test]
fn a_line_that_was_cut_off_does_not_matter_but_another_file_does() {
    let file = File::with(&run()[..4]);
    let mut text = fs::read_to_string(&file.0).unwrap();
    text += r#"{"t":60500,"is":"places","all":[{"a":1,"x""#;
    fs::write(&file.0, text).unwrap();
    assert_eq!(file.summary().end, End::CutOff);
    assert_eq!(file.replay().scenes.len(), 2);

    fs::write(&file.0, "something else\n{}\n").unwrap();
    assert!(Summary::read(&file.0).is_err());
    assert!(Replay::read(&file.0).is_err());
}

#[test]
fn the_game_counts_kills_that_nobody_saw() {
    let mut lines = run();
    let left = |killed, left| What::Vanquish { killed, left };
    lines.insert(15, (68_000, left(3, 7)));
    let file = File::with(&lines);
    assert_eq!(file.summary().killed, 3);
    let replay = file.replay();
    let count = |t| at(&replay, t).seen.vanquish;
    assert_eq!(count(67_000), None);
    assert_eq!(count(68_000), Some(Vanquish { killed: 3, left: 7 }));
}

#[test]
fn everybody_walks_between_two_places() {
    let replay = File::with(&run()).replay();
    let x = |t| at(&replay, t).seen.player.x;
    // Nobody wrote that the player moved before the last second
    assert_eq!([x(60_000), x(64_000)], [0., 0.]);
    assert_eq!([x(64_500), x(65_000), x(70_000)], [500., 1_000., 1_000.]);
    let way = at(&replay, 65_000).seen.way;
    assert_eq!(way, [0., 1_000.].map(|x| Position::new(x, 0.)));
    // 90 degrees is the way of growing y
    let (east, north) = at(&replay, 65_000).seen.looks;
    assert!(east.abs() < 0.001 && (north - 1.).abs() < 0.001);
}

#[test]
fn who_is_put_somewhere_else_does_not_walk_there() {
    let mut lines = run();
    lines.insert(12, (65_500, places(&[place(ME, 9_000, 80)])));
    let replay = File::with(&lines).replay();
    assert_eq!(at(&replay, 65_400).seen.player.x, 1_000.);
    assert_eq!(at(&replay, 65_500).seen.player.x, 9_000.);
}

#[test]
fn foes_and_the_party_are_as_they_were_then() {
    let replay = File::with(&run()).replay();
    assert_eq!(at(&replay, 61_000).seen.foes, []);

    let hurt = at(&replay, 66_000);
    assert_eq!(hurt.wounded, [(Position::new(1_500., 0.), 40)]);
    let dead = |moment: &Moment| moment.seen.foes.iter().filter(|foe| foe.is_dead).count();
    assert_eq!((hurt.seen.foes.len(), dead(&hurt)), (2, 1));

    let killed = at(&replay, 68_000);
    assert_eq!((dead(&killed), killed.wounded.len()), (2, 0));
    let party = |t| {
        let members = at(&replay, t).members.into_iter();
        let all = members.map(|member| (member.name, member.health, member.energy, member.is_dead));
        all.collect::<Vec<_>>()
    };
    let me = || ("You".to_owned(), 80, Some(50), false);
    let hero = |is_dead| ("Olias".to_owned(), 100, None, is_dead);
    assert_eq!(party(67_000), [me(), hero(true)]);
    assert_eq!(party(69_000), [me(), hero(false)]);
}

/// The game gives the numbers of the dead to others.
#[test]
fn a_foe_with_the_number_of_a_dead_one_lives() {
    let mut lines = run();
    lines.pop();
    lines.extend([
        // The dead one comes into sight again
        (70_000, seen(FOE, Side::Foe)),
        (150_000, seen(FOE, Side::Foe)),
        (150_000, places(&[place(FOE, 1_200, 60)])),
        (160_000, died(FOE)),
        (170_000, end(None)),
    ]);
    let file = File::with(&lines);
    let replay = file.replay();
    let foes = |t| {
        let foes = at(&replay, t).seen.foes.into_iter();
        let mut foes: Vec<_> = foes.map(|foe| (foe.at.x, foe.is_dead)).collect();
        foes.sort_by(|a, b| a.0.total_cmp(&b.0));
        foes
    };
    let corpse = (9., true);
    assert_eq!(foes(75_000), [corpse, (1_500., true)]);
    assert_eq!(foes(155_000), [corpse, (1_200., false), (1_500., true)]);
    assert_eq!(at(&replay, 155_000).wounded.len(), 1);
    assert_eq!(foes(165_000), [corpse, (1_200., true), (1_500., true)]);
    assert_eq!(file.summary().killed, 2);
}

#[test]
fn a_foe_out_of_sight_stays_on_the_map_only_if_it_is_far_away() {
    let gone_from = |x| {
        let mut lines = run();
        lines.truncate(12);
        lines.push((66_000, places(&[place(FOE, x, 100)])));
        lines.push((67_000, What::Gone { agents: vec![FOE] }));
        let replay = File::with(&lines).replay();
        let foes = at(&replay, 67_000).seen.foes;
        foes.into_iter().filter(|foe| !foe.is_dead).count()
    };
    // The player is at 1,000, and sees everybody closer than 4,000
    assert_eq!(gone_from(4_900), 0);
    assert_eq!(gone_from(5_100), 1);
}

#[test]
fn the_log_uses_names_that_came_later() {
    let name = What::Name {
        agent: FOE,
        name: "Dredge Gutter".into(),
    };
    let mut lines = run();
    lines.insert(15, (68_500, name));
    let replay = File::with(&lines).replay();
    let expected = [
        "Map 9001, outpost",
        "Map 9002",
        "Olias died",
        "Dredge Gutter was killed",
        "Finished",
    ];
    assert_eq!(texts(&replay), expected);
    assert_eq!(
        (replay.kills.as_slice(), replay.deaths.as_slice()),
        (&[68_000][..], &[67_000][..])
    );
    assert_eq!(replay.line_at(67_500, true), Some(2));

    let unnamed = File::with(&run()).replay();
    assert_eq!(texts(&unnamed)[3], "A level 20 Ranger was killed");
}

#[test]
fn the_log_goes_on_from_line_to_line_without_the_hidden_skills() {
    let casts = || What::Casts {
        agent: HERO,
        skill: 1,
        name: None,
    };
    let mut lines = run();
    // Olias dies at 67 seconds, and the foe at 68
    lines.insert(15, (68_500, casts()));
    lines.insert(15, (68_500, casts()));
    let replay = File::with(&lines).replay();
    let killed = 3;
    assert_eq!(texts(&replay)[killed], "A level 20 Ranger was killed");
    assert_eq!(replay.line_at(68_500, false), Some(killed));
    assert_eq!(replay.line_at(68_500, true), Some(killed + 2));

    let finished = replay.lines.len() - 1;
    assert_eq!(replay.line_above(finished, 2, false), killed - 1);
    assert_eq!(replay.line_above(finished, 2, true), killed + 1);
    // Nothing is above the first one
    assert_eq!(replay.line_above(0, 2, false), 0);
}

#[test]
fn the_playback_keeps_its_place_when_something_changes() {
    let begin = Instant::now();
    let after = |seconds: u64| begin + Duration::from_secs(seconds);
    let mut playback = Playback::new(100_000);
    assert_eq!(
        (playback.at(after(5)), playback.is_playing(after(5))),
        (0, false)
    );

    playback.play_or_pause(after(5));
    assert_eq!(playback.at(after(8)), 3_000);
    // Faster from here on, not for the time before
    playback.set_speed(10, after(8));
    assert_eq!(playback.at(after(10)), 23_000);
    playback.skip(Duration::from_secs(10), true, after(10));
    assert_eq!(playback.at(after(11)), 23_000);

    playback.play_or_pause(after(11));
    assert_eq!(playback.at(after(60)), 23_000);
    playback.go_to(90_000, after(60));
    assert!(!playback.is_playing(after(60)));
    playback.skip(Duration::from_secs(20), false, after(60));
    assert_eq!(playback.at(after(60)), 100_000);

    // At the end it begins again
    playback.play_or_pause(after(61));
    assert_eq!(playback.at(after(62)), 10_000);
    assert_eq!(
        (playback.at(after(99)), playback.is_playing(after(99))),
        (100_000, false)
    );
}

#[test]
fn a_missing_folder_has_no_recordings() {
    let files = replay::files(Path::new("no such folder"));
    assert_eq!(files.unwrap(), Vec::<PathBuf>::new());
}

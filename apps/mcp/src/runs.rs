//! Makes short texts out of recordings, which are far too long for an AI.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use gw_core::{ModelId, range};
use gw_data::FOES;
use gw_record::{Entry, FOLDER, Place, Side, What};

type Answer = Result<String, String>;

/// A fight is over when nobody was hurt and no foe died for this long.
const PAUSE: u64 = 8_000;
/// Most runs that are listed.
const NEWEST: usize = 30;

pub struct Runs {
    folder: PathBuf,
}

/// Somebody on one map.
#[derive(Clone)]
struct Person {
    side: Side,
    name: String,
}

struct Fight {
    from: u64,
    to: u64,
    foes: BTreeSet<u32>,
    killed: usize,
    party_deaths: Vec<String>,
    lowest: u8,
    used: usize,
    place: Option<(i32, i32)>,
}

/// What a run comes to.
struct Summary {
    bot: String,
    /// `None`: the file has no end. `Some(None)`: finished.
    end: Option<Option<String>>,
    time: u64,
    maps: Vec<(u64, String, bool)>,
    fights: Vec<Fight>,
    killed: usize,
    deaths: Vec<(u64, String)>,
    lowest: u8,
    /// By member and name of the skill.
    used: BTreeMap<(usize, String), usize>,
    members: BTreeMap<usize, String>,
    warnings: Vec<(u64, String)>,
    steps: Vec<(u64, String)>,
}

impl Runs {
    pub fn new(home: &Path) -> Self {
        Self {
            folder: home.join(FOLDER),
        }
    }

    /// The newest first. Their names begin with the day and time.
    pub fn list(&self) -> Answer {
        let entries = fs::read_dir(&self.folder).map_err(|_| {
            "There are no recordings yet. The user can switch on \"Record each run\" in the settings of the window, or record a \
             run played by hand with `mcp record`."
        })?;
        let names = entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok());
        let mut names: Vec<_> = names.filter(|name| name.ends_with(".jsonl")).collect();
        names.sort_by(|one, other| other.cmp(one));
        let mut out = String::new();
        for name in names.iter().take(NEWEST) {
            let _ = match self.read(name).map(|entries| Summary::of(&entries)) {
                Ok(run) => writeln!(out, "{name}: {}", run.line()),
                Err(error) => writeln!(out, "{name}: {error}"),
            };
        }
        if names.len() > NEWEST {
            let _ = writeln!(out, "and {} older ones", names.len() - NEWEST);
        }
        Ok(out)
    }

    pub fn overview(&self, name: &str) -> Answer {
        Ok(Summary::of(&self.read(name)?).text())
    }

    /// What happened between two moments, given in seconds, and where everybody was every so many seconds.
    pub fn detail(&self, name: &str, from: f64, to: f64, every: f64, only: &[String]) -> Answer {
        if !(from >= 0.0 && to > from) {
            return Err("`to` has to be later than `from`".into());
        }
        let entries = self.read(name)?;
        Ok(detail(
            &entries,
            (from * 1000.0) as u64,
            (to * 1000.0) as u64,
            (every.max(0.2) * 1000.0) as u64,
            only,
        ))
    }

    pub fn compare(&self, names: &[String]) -> Answer {
        if !(2..=20).contains(&names.len()) {
            return Err("give 2 to 20 recordings".into());
        }
        let mut out = String::from(
            "run | bot | result | time | fights | time in fights | foes killed | party deaths | lowest health of the player | \
             skills used\n",
        );
        for name in names {
            let run = Summary::of(&self.read(name)?);
            let in_fights = run.fights.iter().map(|fight| fight.to - fight.from).sum();
            let _ = writeln!(
                out,
                "{name} | {} | {} | {} | {} | {} | {} | {} | {}% | {}",
                run.bot,
                run.result(),
                clock(run.time),
                run.fights.len(),
                clock(in_fights),
                run.killed,
                run.deaths.len(),
                run.lowest,
                run.used.values().sum::<usize>(),
            );
        }
        out += "One run says little: foes move differently each time.";
        Ok(out)
    }

    fn read(&self, name: &str) -> Result<Vec<Entry>, String> {
        if name.contains(['/', '\\']) || !name.ends_with(".jsonl") {
            return Err("give the name of a recording as list_runs shows it".into());
        }
        let text = fs::read_to_string(self.folder.join(name))
            .map_err(|error| format!("{name}: {error}"))?;
        // The last line can be cut off if the program was closed
        let entries: Vec<Entry> = text
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        match entries.first().map(|entry| &entry.what) {
            Some(What::Start { version: 1, .. }) => Ok(entries),
            Some(What::Start { .. }) => Err("made by another version of this program".into()),
            _ => Err("not a recording".into()),
        }
    }
}

/// Minutes and seconds.
fn clock(time: u64) -> String {
    let seconds = time / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Who is who, as far as the lines before tell. Agents have other numbers on each map.
#[derive(Default)]
struct People {
    by_agent: BTreeMap<u32, Person>,
    /// From the last line about the party, which can come before or after somebody is seen.
    heroes: BTreeMap<u32, String>,
}

impl People {
    fn learn(&mut self, what: &What) {
        match what {
            What::Map { .. } => *self = Self::default(),
            What::Party { members, .. } => {
                let heroes = members
                    .iter()
                    .filter_map(|it| Some((it.agent?, it.hero.clone()?)));
                self.heroes = heroes.collect();
            }
            What::Seen {
                agent,
                side,
                model,
                boss,
                ..
            } => {
                let kind = match side {
                    Side::Me => "player",
                    Side::Hero => "hero",
                    Side::Party => "ally",
                    Side::Foe if *boss => "boss",
                    Side::Foe => "foe",
                    Side::Spirit => "spirit",
                    Side::Minion => "minion",
                    Side::Npc => "NPC",
                };
                let name = match side {
                    Side::Me => kind.into(),
                    Side::Hero | Side::Party => format!("{kind} {agent}"),
                    _ => match FOES.names(ModelId(*model)).next() {
                        Some(name) => format!("{kind} {agent} ({name})"),
                        None => format!("{kind} {agent} (model {model})"),
                    },
                };
                self.by_agent.insert(*agent, Person { side: *side, name });
            }
            _ => {}
        }
    }

    fn side(&self, agent: u32) -> Option<Side> {
        self.by_agent.get(&agent).map(|person| person.side)
    }

    fn name(&self, agent: u32) -> String {
        let hero = self.heroes.get(&agent).cloned();
        hero.or_else(|| self.by_agent.get(&agent).map(|person| person.name.clone()))
            .unwrap_or(format!("agent {agent}"))
    }

    fn is_party(&self, agent: u32) -> bool {
        matches!(self.side(agent), Some(Side::Me | Side::Hero | Side::Party))
    }

    fn is_foe(&self, agent: u32) -> bool {
        self.side(agent) == Some(Side::Foe)
    }
}

impl Summary {
    fn of(entries: &[Entry]) -> Self {
        let mut run = Self {
            bot: "by hand".into(),
            end: None,
            time: entries.last().map_or(0, |entry| entry.t),
            maps: Vec::new(),
            fights: Vec::new(),
            killed: 0,
            deaths: Vec::new(),
            lowest: 100,
            used: BTreeMap::new(),
            members: BTreeMap::new(),
            warnings: Vec::new(),
            steps: Vec::new(),
        };
        let mut people = People::default();
        let mut health = BTreeMap::new();
        let mut me = None;
        for Entry { t, what } in entries {
            people.learn(what);
            match what {
                What::Start { bot, .. } => run.bot = bot.clone().unwrap_or(run.bot),
                What::Map {
                    id,
                    name,
                    explorable,
                } => {
                    let name = name.clone().unwrap_or(format!("map {id}"));
                    run.maps.push((*t, name, *explorable));
                    health.clear();
                    me = None;
                }
                What::Party { members, .. } => {
                    for member in members {
                        let name = member.hero.clone().unwrap_or("player".into());
                        run.members.insert(member.member, name);
                    }
                }
                What::Places { all } => {
                    for place in all {
                        let is_me = people.side(place.a) == Some(Side::Me);
                        if is_me {
                            me = Some((place.x, place.y));
                            run.lowest = run.lowest.min(place.hp);
                        }
                        let before = health.insert(place.a, place.hp);
                        let is_hurt = before.is_some_and(|before| place.hp < before);
                        // A party that loses health on its own, such as by a sacrifice, is no fight without a foe
                        if is_hurt && people.is_foe(place.a) {
                            run.fight(*t, me).foes.insert(place.a);
                        } else if is_hurt && people.is_party(place.a) {
                            run.fight(*t, me);
                        }
                        if is_me && let Some(fight) = run.open_fight(*t) {
                            fight.lowest = fight.lowest.min(place.hp);
                        }
                    }
                }
                What::Died { agent } if people.is_foe(*agent) => {
                    run.killed += 1;
                    let fight = run.fight(*t, me);
                    fight.foes.insert(*agent);
                    fight.killed += 1;
                }
                What::Died { agent } if people.is_party(*agent) => {
                    let name = people.name(*agent);
                    run.deaths.push((*t, name.clone()));
                    run.fight(*t, me).party_deaths.push(name);
                }
                What::Recharges {
                    member,
                    skill,
                    name,
                    ..
                } => {
                    let name = name.clone().unwrap_or(format!("skill {skill}"));
                    *run.used.entry((*member, name)).or_default() += 1;
                    if let Some(fight) = run.open_fight(*t) {
                        fight.used += 1;
                    }
                }
                What::Step {
                    number,
                    total,
                    name,
                } => {
                    run.steps.push((*t, format!("{number} of {total}: {name}")));
                }
                What::Message { level, text } if level == "warning" || level == "error" => {
                    run.warnings.push((*t, format!("{level}: {text}")));
                }
                What::End { error } => run.end = Some(error.clone()),
                _ => {}
            }
        }
        run.fights
            .retain(|fight| !fight.foes.is_empty() || !fight.party_deaths.is_empty());
        run
    }

    fn open_fight(&mut self, now: u64) -> Option<&mut Fight> {
        self.fights
            .last_mut()
            .filter(|fight| now <= fight.to + PAUSE)
    }

    /// The fight that goes on, or a new one.
    fn fight(&mut self, now: u64, place: Option<(i32, i32)>) -> &mut Fight {
        let goes_on = self.open_fight(now).is_some();
        if !goes_on {
            self.fights.push(Fight {
                from: now,
                to: now,
                foes: BTreeSet::new(),
                killed: 0,
                party_deaths: Vec::new(),
                lowest: 100,
                used: 0,
                place,
            });
        }
        let last = self.fights.len() - 1;
        let fight = &mut self.fights[last];
        fight.to = now;
        fight
    }

    fn result(&self) -> String {
        match &self.end {
            None => "no end".into(),
            Some(None) => "finished".into(),
            Some(Some(error)) => format!("failed: {error}"),
        }
    }

    fn line(&self) -> String {
        format!(
            "{}, {}, {}, {} foes killed, {} party deaths",
            self.bot,
            self.result(),
            clock(self.time),
            self.killed,
            self.deaths.len()
        )
    }

    fn text(&self) -> String {
        let mut out = self.line() + "\n";
        let mut section = |title: &str, lines: Vec<String>| {
            if !lines.is_empty() {
                let _ = writeln!(out, "\n{title}\n{}", lines.join("\n"));
            }
        };
        let maps = self.maps.iter().map(|(t, name, explorable)| {
            let kind = if *explorable { "" } else { " (outpost)" };
            format!("{} {name}{kind}", clock(*t))
        });
        section("Maps", maps.collect());
        let at = |(t, text): &(u64, String)| format!("{} {text}", clock(*t));
        let fights = self.fights.iter().enumerate().map(|(number, fight)| {
            let place = fight.place.map_or(String::new(), |(x, y)| format!(" at {x}, {y}"));
            let deaths = match fight.party_deaths.is_empty() {
                true => String::new(),
                false => format!(", DIED: {}", fight.party_deaths.join(", ")),
            };
            format!(
                "{}. {} to {}{place}: {} of {} foes killed, {} skills used, player down to {}%{deaths}",
                number + 1,
                clock(fight.from),
                clock(fight.to),
                fight.killed,
                fight.foes.len(),
                fight.used,
                fight.lowest,
            )
        });
        section("Fights", fights.collect());
        let used = self.members.iter().filter_map(|(member, name)| {
            let of_member = self.used.iter().filter(|((of, _), _)| of == member);
            let mut skills: Vec<_> = of_member
                .map(|((_, skill), count)| (count, skill))
                .collect();
            skills.sort_by(|one, other| other.cmp(one));
            let skills: Vec<_> = skills
                .iter()
                .map(|(count, it)| format!("{it} {count}x"))
                .collect();
            (!skills.is_empty()).then(|| format!("{name}: {}", skills.join(", ")))
        });
        section("Skills used outside of outposts", used.collect());
        section("Steps of the bot", self.steps.iter().map(at).collect());
        section("Warnings", self.warnings.iter().map(at).collect());
        out
    }
}

fn detail(entries: &[Entry], from: u64, to: u64, every: u64, only: &[String]) -> String {
    let mut people = People::default();
    let mut places: BTreeMap<u32, Place> = BTreeMap::new();
    let mut out = String::new();
    let mut next = from;
    let is_wanted = |name: &str| {
        only.is_empty()
            || only
                .iter()
                .any(|it| name.to_lowercase().contains(&it.to_lowercase()))
    };
    let tenths = |t: u64| format!("{}.{}", clock(t), t % 1000 / 100);
    for Entry { t, what } in entries {
        if *t > to {
            break;
        }
        // Before the line itself, so that it shows the state up to then
        if *t >= next && *t > from {
            show_places(&mut out, &tenths(next), &people, &places, &is_wanted);
            next += (*t - next) / every * every + every;
        }
        people.learn(what);
        match what {
            What::Map { .. } => places.clear(),
            What::Places { all } => places.extend(all.iter().map(|place| (place.a, *place))),
            What::Gone { agents } => places.retain(|agent, _| !agents.contains(agent)),
            _ => {}
        }
        if *t < from {
            continue;
        }
        let skill = |id: &u32, name: &Option<String>| name.clone().unwrap_or(format!("skill {id}"));
        let (who, text) = match what {
            What::Map { id, name, .. } => (
                None,
                format!("map {}", name.clone().unwrap_or(id.to_string())),
            ),
            What::Died { agent } => (Some(*agent), "DIED".into()),
            What::Revived { agent } => (Some(*agent), "is revived".into()),
            What::Casts {
                agent,
                skill: id,
                name,
            } => (Some(*agent), format!("begins {}", skill(id, name))),
            What::Recharges {
                agent: Some(agent),
                slot,
                skill: id,
                name,
                ..
            } => (
                Some(*agent),
                format!("used {} (slot {slot})", skill(id, name)),
            ),
            What::Effect {
                member: 0,
                skill: id,
                name,
                on,
            } => {
                let change = if *on { "begins" } else { "ends" };
                (None, format!("player: effect {} {change}", skill(id, name)))
            }
            What::Target { agent: Some(agent) } => {
                (None, format!("player: target {}", people.name(*agent)))
            }
            What::Step { number, name, .. } => (None, format!("step {number}: {name}")),
            What::Message { level, text } => (None, format!("{level}: {text}")),
            What::End { error } => (
                None,
                format!("end: {}", error.as_deref().unwrap_or("finished")),
            ),
            _ => continue,
        };
        let line = match who {
            Some(agent) => format!("{} {text}", people.name(agent)),
            None => text,
        };
        if who.is_none() || is_wanted(&line) {
            let _ = writeln!(out, "{} {line}", tenths(*t));
        }
    }
    match out.is_empty() {
        true => "Nothing was recorded in this time.".into(),
        false => out,
    }
}

/// The party, and the foes close to the player.
fn show_places(
    out: &mut String,
    time: &str,
    people: &People,
    places: &BTreeMap<u32, Place>,
    is_wanted: &dyn Fn(&str) -> bool,
) {
    let me = places
        .values()
        .find(|place| people.side(place.a) == Some(Side::Me));
    let mut shown = Vec::new();
    for place in places.values() {
        let away = me.map(|me| f64::from(place.x - me.x).hypot(f64::from(place.y - me.y)));
        let is_close = away.is_none_or(|away| away <= f64::from(range::WIDE_PLAYER_AGGRO));
        let name = people.name(place.a);
        let is_shown =
            people.is_party(place.a) || people.is_foe(place.a) && is_close && place.hp > 0;
        if !is_shown || !is_wanted(&name) {
            continue;
        }
        let energy = place
            .en
            .map_or(String::new(), |energy| format!(" {energy}% energy"));
        let down = if place.kd { " knocked down" } else { "" };
        let place_text = match away {
            Some(away) if away >= 1.0 => format!("{away:.0} away"),
            _ => format!("at {}, {}", place.x, place.y),
        };
        shown.push(format!("{name} {}%{energy} {place_text}{down}", place.hp));
    }
    if !shown.is_empty() {
        let _ = writeln!(out, "{time} [{}]", shown.join("; "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run of 61 s: a group of two of which one dies, a pause, and a fight in which the player dies.
    const RUN: &str = r#"{"t":0,"is":"start","format":"Rust4GW recording","version":1,"clock":1,"bot":"Test","file":"test.json"}
{"t":0,"is":"map","id":200,"name":"Mount Qinkai","explorable":true}
{"t":0,"is":"party","hard_mode":false,"members":[{"member":0,"agent":1,"hero":null,"professions":["monk"],"attributes":{},"skills":[],"skill_names":[]},{"member":1,"agent":2,"hero":"Koss","professions":["warrior"],"attributes":{},"skills":[],"skill_names":[]}]}
{"t":0,"is":"seen","agent":1,"side":"me","model":3,"level":20,"profession":"monk","boss":false}
{"t":0,"is":"seen","agent":2,"side":"hero","model":4,"level":20,"profession":"warrior","boss":false}
{"t":0,"is":"seen","agent":7,"side":"foe","model":5249,"level":24,"profession":null,"boss":false}
{"t":0,"is":"seen","agent":8,"side":"foe","model":5,"level":24,"profession":null,"boss":true}
{"t":0,"is":"places","all":[{"a":1,"x":0,"y":0,"hp":100,"en":100},{"a":2,"x":100,"y":0,"hp":100,"en":100},{"a":7,"x":300,"y":400,"hp":100},{"a":8,"x":4000,"y":0,"hp":100}]}
{"t":5000,"is":"places","all":[{"a":1,"x":0,"y":0,"hp":90,"en":100}]}
{"t":10000,"is":"casts","agent":1,"skill":194,"name":"Flare"}
{"t":11000,"is":"recharges","agent":1,"member":0,"slot":1,"skill":194,"name":"Flare"}
{"t":11000,"is":"places","all":[{"a":7,"x":300,"y":400,"hp":50},{"a":1,"x":0,"y":0,"hp":60,"en":88}]}
{"t":15000,"is":"places","all":[{"a":7,"x":300,"y":400,"hp":0},{"a":8,"x":500,"y":0,"hp":90}]}
{"t":15000,"is":"died","agent":7}
{"t":40000,"is":"places","all":[{"a":2,"x":100,"y":0,"hp":95,"en":100}]}
{"t":60000,"is":"places","all":[{"a":1,"x":0,"y":0,"hp":0,"en":80}]}
{"t":60000,"is":"died","agent":1}
{"t":60500,"is":"message","level":"warning","text":"all is lost"}
{"t":61000,"is":"end","error":"the party was wiped"}
{"t":61000,"is":"en"#;

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("rust4gw-{name}-{}", std::process::id()));
            fs::create_dir_all(folder.join(FOLDER)).unwrap();
            fs::write(folder.join(FOLDER).join("a.jsonl"), RUN).unwrap();
            Self(folder)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_overview_has_each_fight_and_who_died() {
        let home = Home::new("overview");
        let text = Runs::new(&home.0).overview("a.jsonl").unwrap();
        let expected = [
            "Test, failed: the party was wiped, 1:01, 1 foes killed, 1 party deaths",
            "0:00 Mount Qinkai",
            "1. 0:05 to 0:15 at 0, 0: 1 of 2 foes killed, 1 skills used, player down to 60%",
            "2. 1:00 to 1:00 at 0, 0: 0 of 0 foes killed, 0 skills used, player down to 0%, DIED: player",
            "player: Flare 1x",
            "1:00 warning: all is lost",
        ];
        for line in expected {
            assert!(
                text.lines().any(|it| it == line),
                "{line}\nis not in\n{text}"
            );
        }
        // Koss was hurt at 0:40, but by no foe
        assert!(!text.contains("0:40"), "{text}");
    }

    #[test]
    fn a_detail_has_only_its_time_and_the_wanted_ones() {
        let home = Home::new("detail");
        let runs = Runs::new(&home.0);
        let all = runs.detail("a.jsonl", 10.0, 16.0, 1.0, &[]).unwrap();
        assert!(all.starts_with("0:10.0 player begins Flare\n"), "{all}");
        assert!(all.contains("0:11.0 player used Flare (slot 1)"), "{all}");
        assert!(all.contains("foe 7 (ANGUISH_TITAN) DIED"), "{all}");
        assert!(all.contains("foe 7 (ANGUISH_TITAN) 50% 500 away"), "{all}");
        assert!(!all.contains("lost"), "{all}");
        // Too far away to matter before it comes
        assert!(!all.contains("4000 away"), "{all}");

        let koss = runs
            .detail("a.jsonl", 10.0, 16.0, 1.0, &["koss".into()])
            .unwrap();
        assert!(koss.contains("Koss 100%"), "{koss}");
        assert!(!koss.contains("TITAN") && !koss.contains("Flare"), "{koss}");
    }

    #[test]
    fn only_recordings_can_be_read() {
        let home = Home::new("names");
        let runs = Runs::new(&home.0);
        fs::write(home.0.join("secret.jsonl"), RUN).unwrap();
        for name in [
            "../../secret.jsonl",
            "..\\..\\secret.jsonl",
            "a.json",
            "b.jsonl",
        ] {
            assert!(runs.overview(name).is_err(), "{name}");
        }
        assert!(runs.list().unwrap().starts_with("a.jsonl: Test, failed"));
    }
}

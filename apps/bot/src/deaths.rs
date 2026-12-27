//! Why somebody of the party has died, in words, and the link that opens the party in the build editor. No GPUI in here.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use gw_core::{Position, Profession, SkillId};
use gw_data::{AttributeId, heroes, skills};
use gw_json::template::{self, Template};
use gw_record::Playing;
use gw_record::deaths::{Cause, Dead, Deaths, Fight, Report, With};

use crate::builds::skill_name;
use crate::log::clock;
use crate::replay::{Replay, name_of_member};

/// Opens a team that comes after the `#`. That part of an address stays in the browser.
// tools/website/src/build-editor/link.ts: linkTo
const BUILD_EDITOR: &str = "https://build.shape-box.com/#team=";
/// Of the kinds of foes, only so many are shown.
const MOST_KINDS: usize = 6;
/// Around a fight, for the lines of the health.
const MORE: u64 = 4_000;
/// The lines show at most this much before a death and after it.
const LONGEST: (u64, u64) = (90_000, 30_000);

/// One line of the list: everybody who died at almost the same time.
#[derive(Clone, Debug, PartialEq)]
pub struct Story {
    /// When the first one died, and the last one, in milliseconds of the recording.
    pub from: u64,
    pub to: u64,
    /// The numbers of the members.
    pub dead: Vec<usize>,
    pub who: String,
    /// The skill or the foe, if anybody knows.
    pub by: Option<String>,
    pub title: String,
    pub about: String,
    /// The place in the report. `None` if nobody was hit before.
    pub fight: Option<usize>,
    /// Of this fight until then, by kind of foe, the most first.
    pub damage: Vec<(String, u32)>,
    /// How many foes there were at once.
    pub foes: Option<String>,
    pub strike: Option<Strike>,
    /// The time that the lines of the health show.
    pub shown: (u64, u64),
}

/// One hit that all of them had.
#[derive(Clone, Debug, PartialEq)]
pub struct Strike {
    pub name: String,
    pub on: usize,
    /// A circle around all of them.
    pub at: Position,
    pub reach: f32,
}

/// Every death of a recording, in order.
pub fn stories(report: &Report, replay: &Replay) -> Vec<Story> {
    let mut all = Vec::new();
    for (place, fight) in report.fights.iter().enumerate() {
        all.extend(fight.deaths.iter().map(|it| of_fight(place, fight, it)));
    }
    all.extend(report.others.iter().map(|(t, number)| {
        let member = replay.party(*t).iter().find(|it| it.member == *number);
        let who = member.map_or_else(|| "Somebody".into(), |it| short(&name_of_member(it)));
        let about = match report.has_hits {
            true => "No foe hit anybody shortly before, so nobody knows why.",
            false => {
                "This recording does not tell who hit whom, so nobody knows why. Newer ones do."
            }
        };
        Story {
            from: *t,
            to: *t,
            dead: vec![*number],
            title: format!("{who} died at {}", time(*t)),
            who,
            by: None,
            about: about.into(),
            fight: None,
            damage: Vec::new(),
            foes: None,
            strike: None,
            shown: (t.saturating_sub(LONGEST.1), t + LONGEST.1 / 2),
        }
    }));
    all.sort_by_key(|story| story.from);
    all
}

fn of_fight(place: usize, fight: &Fight, deaths: &Deaths) -> Story {
    let name = |number: usize| {
        let hero = fight.member(number).and_then(|it| it.hero.as_deref());
        short(hero.unwrap_or("You"))
    };
    let from = deaths.t;
    let to = deaths.dead.iter().map(|it| it.t).max().unwrap_or(from);
    let at = time(from);
    let dead: Vec<_> = deaths.dead.iter().map(|it| it.member).collect();
    let causes = || deaths.dead.iter().flat_map(|it| &it.causes);
    let worst = worst(causes());
    let strike = deaths.strike.as_ref().map(|it| {
        let on = it.on.iter().map(|(_, at)| position(*at));
        let on: Vec<_> = on.collect();
        let count = on.len().max(1) as f32;
        let sum = |of: fn(&Position) -> f32| on.iter().map(of).sum::<f32>() / count;
        let at = Position::new(sum(|it| it.x), sum(|it| it.y));
        let reach = on.iter().map(|it| it.distance_to(at));
        Strike {
            name: with(it.with).unwrap_or_else(|| "One hit".into()),
            on: on.len(),
            at,
            reach: reach.fold(0., f32::max) + 60.,
        }
    });
    let (who, title, about) = match (&deaths.strike, deaths.dead.as_slice()) {
        (_, [dead]) => {
            let who = name(dead.member);
            (
                who.clone(),
                format!("{who} died at {at}"),
                about_one(fight, dead),
            )
        }
        (strike, all) => {
            let count = count(all.len());
            let who = format!("{} at once", capital(&count));
            let skill = strike.as_ref().and_then(|it| with(it.with));
            let title = match &skill {
                Some(skill) => format!("One {skill} killed {count} of you at {at}"),
                None => format!("{} of you died together at {at}", capital(&count)),
            };
            let about = match strike {
                Some(strike) => {
                    let names = strike.on.iter().map(|(number, _)| name(*number));
                    let places: Vec<_> = strike.on.iter().map(|it| position(it.1)).collect();
                    let far = places
                        .iter()
                        .flat_map(|a| places.iter().map(|b| a.distance_to(*b)));
                    // The game counts in steps of inches, and nobody can stand so exactly
                    let far = (far.fold(0., f32::max) / 50.).ceil().max(1.) * 50.;
                    let one = if skill.is_some() { "It" } else { "One hit" };
                    let points = match strike.points {
                        0 => String::new(),
                        _ => format!("{} together", points(strike.points)),
                    };
                    let on = count_of(strike.on.len());
                    let names = and(names.collect());
                    format!("{names} stood within {far} of each other. {one} hit {on}{points}.")
                }
                None => format!("{}.", and(all.iter().map(|it| name(it.member)).collect())),
            };
            (who, title, about)
        }
    };
    let by = deaths.strike.as_ref().and_then(|it| with(it.with));
    let by = by.or_else(|| worst.map(|model| kind(fight, model)));
    let mut damage: BTreeMap<u32, u32> = BTreeMap::new();
    for hit in fight.hits.iter().filter(|hit| hit.t <= to) {
        if let Some(foe) = fight.foe(hit.by) {
            *damage.entry(foe.model).or_default() += hit.points;
        }
    }
    let mut damage: Vec<_> = damage
        .into_iter()
        .filter(|(_, points)| *points > 0)
        .collect();
    damage.sort_by_key(|(_, points)| std::cmp::Reverse(*points));
    damage.truncate(MOST_KINDS);
    let fighting: Vec<_> = fight.fighting(from).collect();
    let groups: BTreeSet<_> = fighting.iter().map(|foe| foe.group).collect();
    let foes = match (fighting.len(), groups.len()) {
        (0, _) => None,
        (1, _) => Some("One foe at that moment.".to_owned()),
        (foes, 1) => Some(format!("{foes} foes at once.")),
        (foes, groups) => Some(format!(
            "{foes} foes at once, out of {} groups.",
            count(groups)
        )),
    };
    Story {
        from,
        to,
        dead,
        who,
        by,
        title,
        about,
        fight: Some(place),
        damage: damage
            .into_iter()
            .map(|(model, points)| (kind(fight, model), points))
            .collect(),
        foes,
        strike,
        shown: (
            fight
                .from
                .saturating_sub(MORE)
                .max(from.saturating_sub(LONGEST.0)),
            (fight.to + MORE).min(to + LONGEST.1),
        ),
    }
}

/// The kind of foe that did the most.
fn worst<'a>(causes: impl Iterator<Item = &'a Cause>) -> Option<u32> {
    let mut all: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    for cause in causes {
        let (points, hits) = all.entry(cause.model).or_default();
        *points += cause.points;
        *hits += cause.hits;
    }
    let worst = all.into_iter().max_by_key(|(_, amount)| *amount);
    worst.map(|(model, _)| model)
}

fn about_one(fight: &Fight, dead: &Dead) -> String {
    let seconds = dead.fell_in as f32 / 1_000.;
    let fell = match dead.fell_in {
        0 => "It happened at once.".to_owned(),
        _ => format!("From healthy to dead in {seconds:.1} seconds."),
    };
    let Some(cause) = dead.causes.first() else {
        return fell;
    };
    let foe = kind(fight, cause.model);
    let foes = match cause.foes {
        0 | 1 => foe,
        foes => format!("{foes} × {foe}"),
    };
    let what = match cause.with {
        With::Skill(id) => format!("{} by {foes}", skill_name(SkillId(id))),
        With::Attack => format!("attacks by {foes}"),
        With::Unknown => foes,
    };
    let hits = if cause.hits == 1 { "hit" } else { "hits" };
    format!(
        "{fell} Worst of all: {what}, {} {hits}{}.",
        cause.hits,
        points(cause.points)
    )
}

/// `, 567 damage`, or nothing if the game has not told.
fn points(points: u32) -> String {
    match points {
        0 => String::new(),
        points => format!(", {} damage", number(points)),
    }
}

/// `5,658`
pub fn number(number: u32) -> String {
    match number {
        0..1_000 => number.to_string(),
        _ => format!("{},{:03}", number / 1_000, number % 1_000),
    }
}

fn with(with: With) -> Option<String> {
    match with {
        With::Skill(id) => Some(skill_name(SkillId(id))),
        With::Attack | With::Unknown => None,
    }
}

/// The name of a kind of foe, or what else is known of it.
fn kind(fight: &Fight, model: u32) -> String {
    let foe = fight.foes.iter().find(|foe| foe.model == model);
    let name = foe.and_then(|foe| foe.name.clone());
    name.or_else(|| foe?.profession.as_deref().map(capital))
        .unwrap_or_else(|| "A foe".into())
}

/// `Hero 4` for `Mercenary Hero 4`: the player has given it another name anyway.
pub fn short(name: &str) -> String {
    let number = name.strip_prefix("Mercenary ");
    number
        .filter(|it| it.starts_with("Hero "))
        .unwrap_or(name)
        .to_owned()
}

/// `You, Hero 1 and Hero 2`
fn and(names: Vec<String>) -> String {
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [others @ .., last] => format!("{} and {last}", others.join(", ")),
    }
}

fn count(count: usize) -> String {
    let words = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight",
    ];
    words
        .get(count)
        .map_or_else(|| count.to_string(), |word| (*word).into())
}

fn count_of(all: usize) -> String {
    match all {
        2 => "both".into(),
        _ => format!("all {}", count(all)),
    }
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().map(|it| it.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

pub fn time(t: u64) -> String {
    clock(Duration::from_millis(t))
}

fn position((x, y): (i32, i32)) -> Position {
    Position::new(x as f32, y as f32)
}

/// An address that opens this party in the build editor. `None` if nobody knows what the player played.
// tools/website/src/build-editor/link.ts: shortened, pack
pub fn link(party: &[Playing], map: u32, is_hard: bool, name: &str) -> Option<String> {
    const VERSION: u32 = 2;
    // An insignia and a rune for each of 5 pieces: a recording only knows how they work
    let armor = [0; 10];
    if party.first()?.hero.is_some() {
        return None;
    }
    let members = party.iter().filter_map(|member| {
        let hero = match &member.hero {
            Some(name) => Some(hero_of(name)?),
            None => None,
        };
        let code = template::write(&template_of(member)?);
        let name = name_of_member(member);
        Some(serde_json::json!([
            hero, name, code, null, armor, null, null
        ]))
    });
    let members: Vec<_> = members.collect();
    let nothing: [u32; 0] = [];
    let is_normal = u32::from(!is_hard);
    let team = serde_json::json!([
        VERSION,
        name,
        "",
        map,
        nothing,
        nothing,
        nothing,
        {},
        members,
        is_normal
    ]);
    Some(format!(
        "{BUILD_EDITOR}{}",
        packed(team.to_string().as_bytes())
    ))
}

fn hero_of(name: &str) -> Option<u32> {
    heroes::by_name(name).map(|hero| hero.id.0)
}

fn template_of(member: &Playing) -> Option<Template> {
    let profession = |place: usize| {
        let name = member.professions.get(place)?;
        Profession::ALL
            .into_iter()
            .find(|it| it.name().eq_ignore_ascii_case(name))
    };
    let attributes = member.attributes.iter().filter_map(|(name, rank)| {
        let mut all = (0..64).map(AttributeId);
        let id = all.find(|id| skills::attribute_name(*id) == Some(name.as_str()))?;
        Some((id, *rank))
    });
    let mut bar = [None; 8];
    for (slot, id) in bar.iter_mut().zip(&member.skills) {
        *slot = Some(*id).filter(|id| *id != 0).map(SkillId);
    }
    Some(Template {
        primary: profession(0)?,
        secondary: profession(1),
        attributes: attributes.collect(),
        skills: bar,
    })
}

/// As the build editor packs it, only that nothing gets smaller: deflate can also keep bytes as they are.
// RFC 1951, 3.2.4: one last block, its length, the same with all bits turned round, and the bytes
fn packed(bytes: &[u8]) -> String {
    let length = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
    let mut all = vec![1];
    all.extend(length.to_le_bytes());
    all.extend((!length).to_le_bytes());
    all.extend(bytes.iter().take(usize::from(length)));
    letters(&all)
}

/// Base64 for addresses, without anything at the end.
fn letters(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let letters = bytes.chunks(3).flat_map(|three| {
        let bits = (0..3).fold(0, |bits, at| {
            bits << 8 | u32::from(*three.get(at).unwrap_or(&0))
        });
        let all = [18, 12, 6, 0].map(|shift| char::from(LETTERS[(bits >> shift & 63) as usize]));
        all.into_iter().take(three.len() + 1)
    });
    letters.collect()
}

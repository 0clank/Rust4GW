//! Pictures and descriptions of skills. They are not part of this program: those that a bot shows are loaded from the Guild Wars
//! Wiki and kept in the folder `data`, in the same files as in BotsHub.
// BotsHub-Builds.au3: regions Skill descriptions and Downloads

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use std::{fs, io, process, thread};

use gw_core::SkillId;
use md5::{Digest, Md5};
use serde_json::Value;

use crate::builds::skill_name;

/// Gets what is at an address.
pub type Fetch = dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync;

const PICTURES: &str = "https://wiki.guildwars.com/images/";
/// Answers with the text of up to [`MOST_PAGES`] pages.
const PAGES: &str = "https://wiki.guildwars.com/api.php?action=query&format=json&formatversion=2&redirects=1&prop=revisions&rvprop=content&rvslots=main&rvsection=0&titles=";
const MOST_PAGES: usize = 50;
/// Pictures loaded at the same time.
const AT_ONCE: usize = 4;
const LONGEST: Duration = Duration::from_secs(20);
/// Both are far smaller.
const LARGEST: u64 = 10 * 1024 * 1024;

pub fn internet() -> Arc<Fetch> {
    let config = ureq::Agent::config_builder().timeout_global(Some(LONGEST));
    let agent = ureq::Agent::new_with_config(config.build());
    Arc::new(move |address| {
        let answer = agent.get(address).call();
        let read = answer.and_then(|mut answer| {
            let body = answer.body_mut().with_config().limit(LARGEST);
            body.read_to_vec()
        });
        read.map_err(|error| error.to_string())
    })
}

/// Something that is there now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loaded {
    Picture(SkillId, PathBuf),
    /// The costs in the first line and then the description. Empty if the wiki has none.
    Description(SkillId, String),
    /// Why something could not be loaded.
    Failed(String),
}

/// What is known about skills, for the window.
#[derive(Debug, Default)]
pub struct Skills {
    pictures: HashMap<SkillId, PathBuf>,
    descriptions: HashMap<SkillId, String>,
    /// What failed is only tried again when the user wants it.
    asked: HashSet<SkillId>,
    /// Why the last one failed.
    pub problem: Option<String>,
    /// How many workers are loading some.
    pub loading: usize,
}

impl Skills {
    pub fn picture(&self, id: SkillId) -> Option<&Path> {
        self.pictures.get(&id).map(PathBuf::as_path)
    }

    pub fn description(&self, id: SkillId) -> Option<&str> {
        self.descriptions.get(&id).map(String::as_str)
    }

    pub fn add(&mut self, loaded: Loaded) {
        match loaded {
            Loaded::Picture(id, file) => {
                self.pictures.insert(id, file);
            }
            Loaded::Description(id, text) => {
                self.descriptions.insert(id, text);
            }
            Loaded::Failed(problem) => self.problem = Some(problem),
        }
    }

    fn is_complete(&self, id: SkillId) -> bool {
        self.pictures.contains_key(&id) && self.descriptions.contains_key(&id)
    }

    /// Those that nobody asked for yet. They count as asked for from now on.
    pub fn ask(&mut self, ids: BTreeSet<SkillId>) -> Vec<SkillId> {
        ids.into_iter()
            .filter(|id| self.asked.insert(*id))
            .collect()
    }

    /// Some of these could not be loaded.
    pub fn have_failed(&self, ids: &BTreeSet<SkillId>) -> bool {
        let is_missing = |id: &SkillId| self.asked.contains(id) && !self.is_complete(*id);
        self.loading == 0 && ids.iter().any(is_missing)
    }

    /// What failed can be asked for again.
    pub fn forget_failed(&mut self) {
        self.problem = None;
        let asked = std::mem::take(&mut self.asked);
        self.asked = asked
            .into_iter()
            .filter(|id| self.is_complete(*id))
            .collect();
    }
}

/// Takes what is in the folder and loads the rest. What fails is left out.
pub fn load(
    ids: &[SkillId],
    data: &Path,
    fetch: &(dyn Fn(&str) -> Result<Vec<u8>, String> + Sync),
    say: &(dyn Fn(Loaded) + Sync),
) {
    let folders = [data.join("skill_icons"), data.join("skill_descriptions")];
    for folder in &folders {
        if let Err(error) = fs::create_dir_all(folder) {
            eprintln!("{} cannot be made: {error}", folder.display());
        }
    }
    let [pictures, descriptions] = folders;
    let picture = |id: SkillId| pictures.join(format!("{id}.jpg"));
    let description = |id: SkillId| descriptions.join(format!("{id}.txt"));

    let mut missing = Vec::new();
    for id in ids {
        match fs::read_to_string(description(*id)) {
            Ok(text) => say(Loaded::Description(*id, text)),
            Err(_) => missing.push(*id),
        }
    }
    let no_picture: Vec<_> = ids.iter().filter(|id| !picture(**id).is_file()).collect();
    for id in ids.iter().filter(|id| !no_picture.contains(id)) {
        say(Loaded::Picture(*id, picture(*id)));
    }

    for ids in missing.chunks(MOST_PAGES) {
        let answer = fetch(&pages_address(ids)).and_then(|answer| {
            read_pages(&answer, ids).ok_or_else(|| "the wiki gave no descriptions".into())
        });
        match answer {
            Ok(texts) => texts.into_iter().for_each(|(id, text)| {
                // If it cannot be kept, it is loaded again the next time
                let _ = write(&description(id), text.as_bytes());
                say(Loaded::Description(id, text));
            }),
            Err(problem) => say(Loaded::Failed(problem)),
        }
    }
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(no_picture.len()) {
            scope.spawn(|| {
                while let Some(id) = no_picture.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let address = picture_address(&skill_name(**id));
                    let loaded = load_picture(&address, &picture(**id), fetch);
                    say(match loaded {
                        Ok(()) => Loaded::Picture(**id, picture(**id)),
                        Err(problem) => Loaded::Failed(problem),
                    });
                }
            });
        }
    });
}

fn load_picture(
    address: &str,
    file: &Path,
    fetch: &(dyn Fn(&str) -> Result<Vec<u8>, String> + Sync),
) -> Result<(), String> {
    let bytes = fetch(address)?;
    // An error page is no picture. A JPEG begins with FF D8
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return Err("the wiki gave no picture".into());
    }
    write(file, &bytes).map_err(|error| format!("{} cannot be written: {error}", file.display()))
}

/// Another window never sees half a file.
fn write(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let part = file.with_extension(format!("{}.part", process::id()));
    fs::write(&part, bytes)?;
    fs::rename(part, file)
}

/// PvP, Luxon and Kurzick versions have the picture of the normal skill.
// BotsHub-Builds.au3: SkillIconURL
fn picture_address(name: &str) -> String {
    let versions = [" (PvP)", " (Luxon)", " (Kurzick)"];
    let mut ends = versions.iter();
    let name = ends.find_map(|end| name.strip_suffix(end)).unwrap_or(name);
    let file = name.replace(' ', "_") + ".jpg";
    // The wiki sorts its files into folders by the MD5 of their name
    let first = Md5::digest(file.as_bytes())[0];
    format!("{PICTURES}{:x}/{first:02x}/{}", first >> 4, encoded(&file))
}

// BotsHub-Builds.au3: DescriptionsURL
fn pages_address(ids: &[SkillId]) -> String {
    let titles = ids.iter().map(|id| encoded(&skill_name(*id)));
    PAGES.to_owned() + &titles.collect::<Vec<_>>().join("%7C")
}

// BotsHub-Builds.au3: EncodeUrl
fn encoded(text: &str) -> String {
    let letters = text.bytes().map(|byte| match byte {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' => char::from(byte).into(),
        _ => format!("%{byte:02X}"),
    });
    letters.collect()
}

/// A description for each of these. Empty for a skill without a page or a description. `None` if this is no answer.
// BotsHub-Builds.au3: SaveDescriptions
fn read_pages(answer: &[u8], ids: &[SkillId]) -> Option<Vec<(SkillId, String)>> {
    let answer: Value = serde_json::from_slice(answer).ok()?;
    let query = &answer["query"];
    let pages: HashMap<_, _> = query["pages"]
        .as_array()?
        .iter()
        .filter_map(|page| {
            let text = page["revisions"][0]["slots"]["main"]["content"].as_str()?;
            Some((page["title"].as_str()?, text))
        })
        .collect();
    let lists = [&query["normalized"], &query["redirects"]];
    let moved: HashMap<_, _> = lists
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|one| Some((one["from"].as_str()?, one["to"].as_str()?)))
        .collect();
    let read = |id: &SkillId| {
        let name = skill_name(*id);
        let mut title = name.as_str();
        // First written in another way, and then moved
        for _ in 0..2 {
            title = moved.get(title).copied().unwrap_or(title);
        }
        let page = pages.get(title).copied().unwrap_or_default();
        (*id, description(page))
    };
    Some(ids.iter().map(read).collect())
}

/// Costs and description, from the text of a page.
// BotsHub-Builds.au3: ParseDescription
fn description(page: &str) -> String {
    let Some(text) = field(page, "description") else {
        return String::new();
    };
    let costs = [
        ("type", ""),
        ("energy", " energy"),
        ("adrenaline", " adrenaline"),
        ("upkeep", " upkeep"),
        ("sacrifice", " health sacrifice"),
        ("overcast", " overcast"),
        ("activation", "s cast"),
        ("recharge", "s recharge"),
    ];
    let costs = costs.into_iter();
    let costs = costs.filter_map(|(name, unit)| Some(field(page, name)? + unit));
    format!("{}\n{text}", costs.collect::<Vec<_>>().join(", "))
}

/// A field of the box about the skill: `| energy = 5`.
// BotsHub-Builds.au3: WikiField
fn field(page: &str, name: &str) -> Option<String> {
    let mut values = page.lines().filter_map(|line| {
        let line = line.trim_start().strip_prefix('|')?.trim_start();
        let value = line.strip_prefix(name)?.trim_start();
        Some(value.strip_prefix('=')?.trim())
    });
    let value = values.find(|value| !value.is_empty() && !value.starts_with(['|', '}']))?;
    Some(plain(value)).filter(|value| !value.is_empty())
}

/// Without the marks of the wiki.
fn plain(text: &str) -> String {
    let text = replaced(text, "{{", "}}", |inside| {
        let parts: Vec<_> = inside.split('|').collect();
        match parts[..] {
            // Grows with the attribute
            ["gr" | "gr2", low, high, ..] => format!("{low}...{high}"),
            // {{1/4}} is a fraction, and {{sic}} a remark
            [only] if !only.starts_with("sic") => only.to_owned(),
            [first, ..] if first.starts_with("sic") => String::new(),
            [_, ref rest @ ..] => rest.join("|"),
            [] => String::new(),
        }
    });
    let text = replaced(&text, "[[", "]]", |inside| {
        let shown = inside.split_once('|').map_or(inside, |(_, shown)| shown);
        shown.to_owned()
    });
    let text = replaced(&text, "<", ">", |_| String::new());
    let text = text.replace("'''", "").replace("''", "");
    let text = text.replace("&nbsp;", " ");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Replaces everything between these marks, the innermost first. A mark without its other half stays.
fn replaced(text: &str, open: &str, close: &str, by: impl Fn(&str) -> String) -> String {
    let mut done = String::new();
    let mut left = text;
    while let Some(end) = left.find(close) {
        done.push_str(&left[..end]);
        left = &left[end + close.len()..];
        match done.rfind(open) {
            Some(start) => {
                let new = by(&done[start + open.len()..]);
                done.truncate(start);
                done.push_str(&new);
            }
            None => done.push_str(close),
        }
    }
    done + left
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn id(name: &str) -> SkillId {
        gw_data::SKILLS.id(name).unwrap()
    }

    // The folders are the first digits of `printf '%s' Shadow_Form.jpg | md5sum` and so on
    #[test]
    fn a_picture_is_where_the_wiki_keeps_it() {
        let address = |name| picture_address(name).split_off(PICTURES.len());
        assert_eq!(address("Shadow Form"), "e/e4/Shadow_Form.jpg");
        assert_eq!(address("Shadow Form (PvP)"), address("Shadow Form"));
        assert_eq!(
            address("\"I Am Unstoppable!\""),
            "e/ed/%22I_Am_Unstoppable%21%22.jpg"
        );
    }

    #[test]
    fn a_description_loses_the_marks_of_the_wiki() {
        let page = "{{Skill infobox
| name = Test
| energy = 5
| adrenaline =
| activation = {{1/4}}
| recharge = 20
| type = [[Enchantment Spell|Elite enchantment]]
| description = For {{gr|5|17}} seconds, '''foes''' within [[earshot]] lose {{attribute|{{gr|1|3}} energy}}.{{sic}}<br/> Ends&nbsp;early.
}}";
        assert_eq!(
            description(page),
            "Elite enchantment, 5 energy, 1/4s cast, 20s recharge\n\
             For 5...17 seconds, foes within earshot lose 1...3 energy. Ends early."
        );
        assert_eq!(description("{{Disambig}}"), "");
        assert_eq!(plain("a > b }} c"), "a > b }} c");
    }

    #[test]
    fn loads_what_is_missing_once_and_keeps_no_error_page() {
        let data = std::env::temp_dir().join(format!("rust4gw-wiki-{}", process::id()));
        let (form, dash) = (id("SHADOW_FORM"), id("DASH"));
        let asked = Mutex::new(Vec::new());
        let fetch = |address: &str| {
            asked.lock().unwrap().push(address.to_owned());
            if address.starts_with(PAGES) {
                // Dash was moved to another page
                let answer = r#"{"query": {
                    "redirects": [{"from": "Dash", "to": "Dash (skill)"}],
                    "pages": [
                        {"title": "Shadow Form", "missing": true},
                        {"title": "Dash (skill)", "revisions": [{"slots": {"main":
                            {"content": "| type = Stance\n| description = You run."}}}]}
                    ]}}"#;
                return Ok(answer.into());
            }
            Ok(match address.contains("Dash") {
                true => vec![0xFF, 0xD8, 1],
                false => b"<html>".to_vec(),
            })
        };
        let run = || {
            let mut skills = Skills::default();
            let ids = skills.ask([form, dash].into());
            let heard = Mutex::new(Vec::new());
            load(&ids, &data, &fetch, &|loaded| {
                heard.lock().unwrap().push(loaded)
            });
            heard
                .into_inner()
                .unwrap()
                .into_iter()
                .for_each(|one| skills.add(one));
            skills
        };
        let mut skills = run();
        assert_eq!(skills.description(dash), Some("Stance\nYou run."));
        assert_eq!(skills.description(form), Some(""));
        assert!(skills.picture(dash).unwrap().is_file());
        assert_eq!(skills.picture(form), None);
        assert_eq!(skills.problem.as_deref(), Some("the wiki gave no picture"));
        assert_eq!(asked.lock().unwrap().len(), 3);

        // Only what failed is asked for again
        assert!(skills.have_failed(&[form].into()));
        assert!(!skills.have_failed(&[dash].into()));
        assert_eq!(skills.ask([form, dash].into()), []);
        skills.forget_failed();
        assert_eq!(skills.ask([form, dash].into()), [form]);
        run();
        let asked = asked.into_inner().unwrap();
        assert_eq!(asked.len(), 4);
        assert!(asked[3].ends_with("Shadow_Form.jpg"));
        fs::remove_dir_all(&data).unwrap();
    }
}

//! The loot settings as a tree: what is shown of it, and what a click changes. The files are read and written by
//! [`LootEditor`], one for the file that is chosen.
// BotsHub-GUI.au3: CreateInventoryPage, GuiLootTabButtonHandler, BuildTreeViewFromCache

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gw_engine::Permitted;
use gw_json::loot_file::{LootFile, Value};
use gw_json::setup::{LOOT_FILE, LOOT_FOLDER};

/// The names of all levels, from the section on.
pub type Names = Vec<String>;

/// The copy that is made by the first change of the settings that come with the program.
const OWN_FILE: &str = "My loot settings";

/// A line of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub path: Names,
    pub kind: RowKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// How many settings are in it, and how many of them are on. While searching, only those that fit count.
    Group {
        is_open: bool,
        on: usize,
        all: usize,
    },
    Setting {
        is_on: bool,
    },
}

impl Row {
    pub fn name(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }

    pub fn depth(&self) -> usize {
        self.path.len().saturating_sub(1)
    }

    /// Why a click here can lose items. Only for groups, or it would stand in every line.
    pub fn warning(&self) -> Option<&'static str> {
        let RowKind::Group { .. } = self.kind else {
            return None;
        };
        let [section] = self.path.as_slice() else {
            return self.is_final().then_some("Gone for good");
        };
        match section.as_str() {
            "Sell items" => Some("Sold items are gone for good"),
            "Salvage items" => Some("Salvaged items are gone for good"),
            "Keep components" => Some("What is off can be lost"),
            "Buy items" => Some("Spends your gold"),
            _ => None,
        }
    }

    /// Whether it is about something that cannot be undone.
    pub fn is_final(&self) -> bool {
        let section = self.path.first().map(String::as_str);
        matches!(section, Some("Sell items" | "Salvage items"))
    }

    /// For a whole section: the bots may not do this at all now, whatever is on.
    pub fn is_forbidden(&self, permitted: Permitted) -> bool {
        self.depth() == 0
            && match self.name() {
                "Identify items" => !permitted.identify,
                "Salvage items" => !permitted.salvage,
                "Sell items" | "Buy items" => !permitted.sell,
                "Store items" => !permitted.store,
                _ => false,
            }
    }
}

#[derive(Default)]
pub struct LootEditor {
    file: LootFile,
    /// Why the file cannot be shown or could not be written.
    problem: Option<String>,
    /// What a reset did, until something else happens.
    said: Option<String>,
    open: HashSet<Names>,
    /// In lower case.
    search: Vec<String>,
    /// Groups that were closed although something in them fits the search.
    closed_hits: HashSet<Names>,
    rows: Vec<Row>,
}

impl LootEditor {
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn said(&self) -> Option<&str> {
        self.said.as_deref()
    }

    /// Whether something would change.
    pub fn can_reset(&self) -> bool {
        self.problem.is_some() || LootFile::defaults().is_ok_and(|defaults| defaults != self.file)
    }

    pub fn is_searching(&self) -> bool {
        !self.search.is_empty()
    }

    /// Reads the file with this name again.
    pub fn read(&mut self, conf: &Path, name: &str) {
        (self.file, self.problem) = match read(conf, name) {
            Ok(file) => (file, None),
            Err(problem) => (LootFile::default(), Some(problem)),
        };
        self.said = None;
        self.update();
    }

    /// Each word has to be the beginning of one in the names of a setting or its groups. A number has to be the same.
    pub fn search_for(&mut self, text: &str) {
        let words: Vec<_> = text.split_whitespace().map(str::to_lowercase).collect();
        if words != self.search {
            self.search = words;
            self.closed_hits.clear();
            self.update();
        }
    }

    pub fn open_or_close(&mut self, path: &Names) {
        let groups = match self.is_searching() {
            true => &mut self.closed_hits,
            false => &mut self.open,
        };
        if !groups.remove(path) {
            groups.insert(path.clone());
        }
        self.update();
    }

    pub fn close_all(&mut self) {
        self.open.clear();
        if self.is_searching() {
            self.closed_hits = groups(&self.file).collect();
        }
        self.update();
    }

    pub fn open_all(&mut self) {
        self.closed_hits.clear();
        if !self.is_searching() {
            self.open = groups(&self.file).collect();
        }
        self.update();
    }

    /// Switches a setting, or all that are shown of a group: on, unless all of them are. Saves it at once, and gives the name
    /// of the file that has it now.
    ///
    /// The file is read again before, so that nothing is lost that was changed there meanwhile. One that cannot be read is
    /// not touched.
    // BotsHub-GUI.au3: ToggleCheckboxCascade
    pub fn switch(&mut self, path: &Names, conf: &Path, name: &str) -> Option<String> {
        let mut leaves = Vec::new();
        self.hits(&self.file, &mut Vec::new(), &mut |leaf, is_on| {
            if leaf.starts_with(path) {
                leaves.push((leaf.clone(), is_on));
            }
        });
        self.said = None;
        let turns_on = !leaves.iter().all(|(_, is_on)| *is_on);
        let saved = read(conf, name).and_then(|mut file| {
            for (leaf, _) in &leaves {
                file.set(leaf, turns_on);
            }
            let name = save(&file, conf, name)?;
            Ok((file, name))
        });
        let name = match saved {
            Ok((file, name)) => {
                (self.file, self.problem) = (file, None);
                Some(name)
            }
            Err(problem) => {
                self.problem = Some(problem);
                None
            }
        };
        self.update();
        name
    }

    /// Puts the default settings into the file, also if it is gone or cannot be read. What was in it is copied into a new file
    /// first, and without that nothing is changed. Gives the name of the copy, if one was needed.
    pub fn reset(&mut self, conf: &Path, name: &str) -> Option<String> {
        self.said = None;
        let (file, kept) = match reset(conf, name) {
            Ok(done) => done,
            Err(problem) => {
                self.problem = Some(problem);
                return None;
            }
        };
        (self.file, self.problem) = (file, None);
        self.said = Some(match &kept {
            Some(kept) => format!(
                "These are the default settings now. The ones from before are in \"{kept}\", which can be chosen on the page Items."
            ),
            None => "These are the default settings now.".into(),
        });
        self.update();
        kept
    }

    /// Goes through all settings that fit the search.
    fn hits(&self, group: &LootFile, path: &mut Names, found: &mut impl FnMut(&Names, bool)) {
        for entry in &group.entries {
            path.push(entry.name.clone());
            match &entry.value {
                Value::Group(group) => self.hits(group, path, found),
                Value::Ticked(is_on) if self.fits(path) => found(path, *is_on),
                Value::Ticked(_) => {}
            }
            path.pop();
        }
    }

    fn fits(&self, path: &Names) -> bool {
        if self.search.is_empty() {
            return true;
        }
        let text = path.join(" ").to_lowercase();
        let words: Vec<_> = text
            .split(|letter: char| !letter.is_alphanumeric())
            .collect();
        self.search.iter().all(|wanted| {
            let is_number = wanted.chars().all(|letter| letter.is_ascii_digit());
            words.iter().any(|word| match is_number {
                true => word == wanted,
                false => word.starts_with(wanted.as_str()),
            })
        })
    }

    fn update(&mut self) {
        let mut rows = Vec::new();
        self.add_rows(&self.file, &mut Vec::new(), true, &mut rows);
        self.rows = rows;
    }

    /// Adds the lines of a group if it is shown, and counts what is on in it and what there is.
    fn add_rows(
        &self,
        group: &LootFile,
        path: &mut Names,
        is_shown: bool,
        rows: &mut Vec<Row>,
    ) -> (usize, usize) {
        let mut sum = (0, 0);
        for entry in &group.entries {
            path.push(entry.name.clone());
            let (on, all) = match &entry.value {
                Value::Ticked(is_on) if self.fits(path) => {
                    if is_shown {
                        let kind = RowKind::Setting { is_on: *is_on };
                        let path = path.clone();
                        rows.push(Row { path, kind });
                    }
                    (usize::from(*is_on), 1)
                }
                Value::Ticked(_) => (0, 0),
                Value::Group(group) => {
                    let is_open = match self.is_searching() {
                        true => !self.closed_hits.contains(path),
                        false => self.open.contains(path),
                    };
                    let place = rows.len();
                    let (on, all) = self.add_rows(group, path, is_shown && is_open, rows);
                    if is_shown && all > 0 {
                        let kind = RowKind::Group { is_open, on, all };
                        let path = path.clone();
                        rows.insert(place, Row { path, kind });
                    }
                    (on, all)
                }
            };
            path.pop();
            sum = (sum.0 + on, sum.1 + all);
        }
        sum
    }
}

fn groups(file: &LootFile) -> impl Iterator<Item = Names> {
    fn add(group: &LootFile, path: &Names, all: &mut Vec<Names>) {
        for entry in &group.entries {
            if let Value::Group(group) = &entry.value {
                let mut path = path.clone();
                path.push(entry.name.clone());
                add(group, &path, all);
                all.push(path);
            }
        }
    }
    let mut all = Vec::new();
    add(file, &Names::new(), &mut all);
    all.into_iter()
}

pub fn path_of(conf: &Path, name: &str) -> PathBuf {
    conf.join(LOOT_FOLDER).join(format!("{name}.json"))
}

/// Without a file of the user, the first one is that of the program.
fn read(conf: &Path, name: &str) -> Result<LootFile, String> {
    let file = match LootFile::read(&path_of(conf, name)) {
        Ok(Some(file)) => return Ok(file),
        Ok(None) if name == LOOT_FILE => LootFile::defaults(),
        Ok(None) => {
            return Err(format!(
                "\"{name}\" is not there any more. Reset it to the default settings, or choose another file on the page Items."
            ));
        }
        Err(error) => Err(error),
    };
    file.map_err(|error| format!("\"{name}\" cannot be changed here: {error}"))
}

/// Gives the default settings, and the name of the copy of the old ones.
fn reset(conf: &Path, name: &str) -> Result<(LootFile, Option<String>), String> {
    let defaults = LootFile::defaults().map_err(|error| error.to_string())?;
    let path = path_of(conf, name);
    let failed = |error| format!("\"{name}\" was not reset: {error}");
    match LootFile::read(&path) {
        Ok(Some(file)) if file == defaults => return Ok((defaults, None)),
        // Without a file, these already are those of the program
        Ok(None) if name == LOOT_FILE => return Ok((defaults, None)),
        Ok(None) => {
            defaults.create(&path).map_err(failed)?;
            return Ok((defaults, None));
        }
        // A broken one is kept too: the user may want to repair it
        Ok(Some(_)) | Err(_) => {}
    }
    let mut kept = format!("{name} before reset");
    let mut number = 1;
    while path_of(conf, &kept).exists() {
        number += 1;
        kept = format!("{name} before reset {number}");
    }
    std::fs::copy(&path, path_of(conf, &kept)).map_err(failed)?;
    defaults.replace(&path).map_err(failed)?;
    Ok((defaults, Some(kept)))
}

/// Gives the name of the file that was written: the default one is never changed, but copied.
fn save(file: &LootFile, conf: &Path, name: &str) -> Result<String, String> {
    let failed = |name: &str, error| format!("\"{name}\" could not be saved: {error}");
    if name != LOOT_FILE {
        let result = file.replace(&path_of(conf, name));
        return match result {
            Ok(()) => Ok(name.to_owned()),
            Err(error) => Err(failed(name, error)),
        };
    }
    let mut name = OWN_FILE.to_owned();
    let mut number = 1;
    loop {
        match file.create(&path_of(conf, &name)) {
            Ok(()) => return Ok(name),
            // One from before
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                number += 1;
                name = format!("{OWN_FILE} {number}");
            }
            Err(error) => return Err(failed(&name, error)),
        }
    }
}

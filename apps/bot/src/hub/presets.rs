//! Presets: options saved under a name, to copy them into those that are being changed.

use gw_json::setup::{LOOT_FILE, LOOT_FOLDER};

use super::Hub;
use crate::options::RunOptions;
use crate::presets::{self, Preset};

/// What the page with the presets knows.
#[derive(Default)]
pub(super) struct Page {
    presets: Vec<Preset>,
    asks: Option<Ask>,
    /// What the last press has led to, and whether that is a problem.
    said: Option<(bool, String)>,
}

/// Something that has to be confirmed, with the name of the preset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Delete(String),
    Replace(String),
}

impl Hub {
    /// When their page is opened. The user can change the files in other ways too.
    pub fn read_presets(&mut self) {
        self.preset_page.asks = None;
        self.preset_page.said = None;
        self.list_presets();
    }

    fn list_presets(&mut self) {
        match presets::all(&self.conf()) {
            Ok(presets) => self.preset_page.presets = presets,
            Err(error) => {
                self.preset_page.presets.clear();
                self.say(true, format!("The presets cannot be read: {error}"));
            }
        }
    }

    fn say(&mut self, is_problem: bool, text: String) {
        self.preset_page.said = Some((is_problem, text));
    }

    /// Those in the folder, also the ones that cannot be used.
    pub fn presets(&self) -> &[Preset] {
        &self.preset_page.presets
    }

    /// What has to be confirmed: [`Hub::save_preset`] or [`Hub::delete_preset`] with the same name does it.
    pub fn asks_about_preset(&self) -> Option<&Ask> {
        self.preset_page.asks.as_ref()
    }

    pub fn keep_preset(&mut self) {
        self.preset_page.asks = None;
    }

    pub fn said_about_presets(&self) -> Option<(bool, &str)> {
        let (is_problem, text) = self.preset_page.said.as_ref()?;
        Some((*is_problem, text))
    }

    /// Saves the options that are being changed. Only asks first, if there is a preset with this name. True if it was saved.
    pub fn save_preset(&mut self, name: &str) -> bool {
        let asked = self.preset_page.asks.take();
        self.preset_page.said = None;
        let name = name.trim();
        if let Err(problem) = presets::check_name(name) {
            self.say(true, format!("{problem}."));
            return false;
        }
        // Somebody may have changed the files
        self.list_presets();
        // They are the same file on Windows
        let is_same = |preset: &&Preset| preset.name.to_lowercase() == name.to_lowercase();
        let old = self.preset_page.presets.iter().find(is_same);
        let name = old.map_or(name, |preset| &preset.name).to_owned();
        let replaces = old.is_some();
        if old.is_some_and(|preset| preset.options.is_err()) {
            let text = format!(
                "\"{name}\" is there already and cannot be read, so it is not overwritten. Take another name, or correct or \
                 delete that one."
            );
            self.say(true, text);
            return false;
        }
        let ask = Ask::Replace(name.clone());
        if replaces && asked.as_ref() != Some(&ask) {
            self.preset_page.asks = Some(ask);
            return false;
        }
        let saved = presets::save(&self.conf(), &name, &self.options(), replaces);
        self.list_presets();
        match saved {
            Ok(()) => self.say(false, format!("Saved as \"{name}\".")),
            Err(problem) => self.say(true, format!("{problem}.")),
        }
        self.preset_page.said.as_ref().is_some_and(|said| !said.0)
    }

    /// Copies a preset into the options that are being changed. It is not connected with them afterwards.
    pub fn use_preset(&mut self, name: &str) {
        self.preset_page.asks = None;
        // As it is now, and not as it was when the page was opened
        self.list_presets();
        let mut presets = self.preset_page.presets.iter();
        let preset = presets.find(|preset| preset.name == name);
        let options = match preset.map(|preset| &preset.options) {
            Some(Ok(options)) => options.clone(),
            Some(Err(problem)) => {
                let text = format!("\"{name}\" cannot be used: {problem}.");
                return self.say(true, text);
            }
            None => return self.say(true, format!("\"{name}\" is not there any more.")),
        };
        self.copy(&format!("\"{name}\" was copied"), options);
    }

    /// The bot's own options become what the shared ones are now.
    pub fn use_shared_options(&mut self) {
        self.preset_page.asks = None;
        self.copy("The shared options were copied", self.settings.shared());
    }

    fn copy(&mut self, what: &str, options: RunOptions) {
        let to = match self.bot().filter(|_| self.changes_own_options()) {
            Some(bot) => format!("the options of {}", bot.name),
            None => "the shared options".into(),
        };
        let loot = options.loot_file().to_owned();
        self.change_options(|changed| *changed = options);
        let is_there = self.has_loot_file(&loot);
        self.say(
            !is_there,
            match is_there {
                true => format!("{what} into {to}."),
                false => format!(
                    "{what} into {to}, but the loot settings \"{loot}\" are not there. Choose others on the page Items, or \
                     nothing is picked up, sold or stored."
                ),
            },
        );
    }

    /// Only asks at first.
    pub fn delete_preset(&mut self, name: &str) {
        let ask = Ask::Delete(name.to_owned());
        let asked = self.preset_page.asks.take();
        self.preset_page.said = None;
        if asked.as_ref() != Some(&ask) {
            self.preset_page.asks = Some(ask);
            return;
        }
        let deleted = presets::delete(&self.conf(), name);
        self.list_presets();
        match deleted {
            Ok(()) => self.say(false, format!("\"{name}\" was deleted.")),
            Err(problem) => self.say(true, format!("{problem}.")),
        }
    }

    fn has_loot_file(&self, name: &str) -> bool {
        let folder = self.conf().join(LOOT_FOLDER);
        name == LOOT_FILE || folder.join(format!("{name}.json")).exists()
    }
}

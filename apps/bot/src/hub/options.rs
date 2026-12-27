//! Which options a bot uses, and those that are being changed.

use super::Hub;
use crate::options::RunOptions;

impl Hub {
    // Which ones a bot uses

    fn key(&self) -> Option<String> {
        self.key_of(self.bot.as_deref()?)
    }

    /// Whether the selected bot has options of its own, instead of the shared ones.
    pub fn has_own_options(&self) -> bool {
        self.bot().is_some()
            && self
                .settings
                .own_options_of(self.key().as_deref())
                .is_some()
    }

    /// From the next run on. Its own options begin as a copy of the shared ones. If it had some before, it gets them back.
    // BotsHub-GUI.au3: LoadBotOptions, GuiResetOptionsHandler
    pub fn choose_own_options(&mut self, own: bool) {
        let Some(key) = self.key().filter(|_| self.bot().is_some()) else {
            return;
        };
        if own {
            if !self.settings.own_options.contains_key(&key) {
                let shared = self.settings.shared();
                self.settings.own_options.insert(key.clone(), shared);
            }
            self.settings.with_own_options.insert(key);
        } else {
            self.settings.with_own_options.remove(&key);
        }
        self.save();
    }

    /// Those that the selected bot uses: its own, or the shared ones.
    pub fn used_options(&self) -> RunOptions {
        self.settings.options_of(self.key().as_deref())
    }

    /// The same in a few words.
    pub fn options_in_words(&self) -> String {
        self.used_options().summary()
    }

    /// How many bots do not use the shared ones.
    pub fn bots_with_own_options(&self) -> usize {
        self.settings.with_own_options.len()
    }

    // Those that are being changed

    /// Which options the pages show from now on: those of the selected bot, if it has some, or the shared ones.
    pub fn change_own_options(&mut self, own: bool) {
        self.changes_own = own;
    }

    /// The pages show the options of the selected bot and not the shared ones.
    pub fn changes_own_options(&self) -> bool {
        self.changes_own && self.has_own_options()
    }

    pub(super) fn changed_key(&self) -> Option<String> {
        self.key().filter(|_| self.changes_own_options())
    }

    pub(super) fn options(&self) -> RunOptions {
        self.settings.options_of(self.changed_key().as_deref())
    }

    pub(super) fn change_options(&mut self, change: impl FnOnce(&mut RunOptions)) {
        let key = self.changed_key();
        let mut options = self.settings.options_of(key.as_deref());
        change(&mut options);
        match key {
            Some(key) => {
                self.settings.own_options.insert(key, options);
            }
            None => self.settings.set_shared(options),
        }
        self.save();
    }
}

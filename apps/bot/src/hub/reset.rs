//! All settings back to the default ones.

use super::Hub;
use crate::settings::{self, Settings};

impl Settings {
    /// The default ones, with what the user would otherwise have to look for again: which game is played, the bot that is
    /// selected, and where the games are and how to log in to them.
    fn reset(&self) -> Self {
        Self {
            game: self.game,
            last_bot: self.last_bot.clone(),
            games: self.games.clone(),
            logins: self.logins.clone(),
            ..Self::default()
        }
    }
}

impl Hub {
    /// `None` if the settings can be reset.
    pub fn why_not_reset(&self) -> Option<&'static str> {
        // With Repeat, the next run would be another one
        if self.is_anything_running() {
            return Some("Not while a bot runs or you record.");
        }
        (self.settings == self.settings.reset()).then_some("All settings are the default ones.")
    }

    /// Reset was pressed, and has to be confirmed.
    pub fn asks_to_reset(&self) -> bool {
        self.asks_to_reset && self.why_not_reset().is_none()
    }

    pub fn keep_settings(&mut self) {
        self.asks_to_reset = false;
    }

    /// Only asks at first. Teams, presets, loot settings, recorded bots and the progress of campaigns are files of their own
    /// and stay. The settings from before are kept in a file too, and without it nothing is changed.
    pub fn reset_settings(&mut self) {
        let is_confirmed = self.asks_to_reset();
        self.asks_to_reset = !is_confirmed && self.why_not_reset().is_none();
        if !is_confirmed {
            return;
        }
        if let Err(problem) = settings::keep_old(&self.parts.home) {
            self.settings_problem = Some(problem);
            return;
        }
        self.settings = self.settings.reset();
        self.save();
        // Another team may play the selected bot now
        self.load_skills();
    }
}

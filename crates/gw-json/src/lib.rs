//! JSON bots and campaign steps: read, checked, and only then played.
//!
//! [`read_file`] gives a [`File`] in which everything is known to be valid, or every [`Mistake`] in it. Nothing here needs the
//! game. [`File::not_built_yet`] says what is valid but cannot be played by this version. [`JsonBot`] plays the rest,
//! and [`CampaignBot`] the steps of a campaign.

mod built;
pub mod campaign;
mod check;
pub mod classes;
pub mod clearing;
pub mod equipment;
pub mod format;
pub mod gear;
pub mod general;
pub mod inventory;
pub mod loot;
pub mod loot_file;
mod mistake;
mod own_team;
mod play;
pub mod progress;
pub mod setup;
pub mod skill_rules;
pub mod teams;
pub mod template;
#[cfg(test)]
mod tests;
mod zaishen;

pub use campaign::{Campaign, CampaignBot, CampaignChoices, StepFile, Story, Then};
pub use check::{File, read_file, read_text};
pub use clearing::{ItemChoices, dry_run};
pub use format::{Action, ActionKind, Bot, Content, Fight, Step};
pub use general::{FactionPoints, GeneralOptions, Status};
pub use mistake::Mistake;
pub use own_team::OwnTeam;
pub use play::party::Places;
pub use play::{JsonBot, step_name};
pub use progress::{Progress, ProgressFile};
pub use setup::{Allowed, Choices, ScriptPlayer, Setup};
pub use zaishen::ZaishenBot;

/// What plays the bot in a file, or everything in it that this version cannot play.
pub fn bot_of(file: &File, choices: Choices) -> Result<Box<dyn gw_core::Bot>, Vec<Mistake>> {
    match file.bot(choices.variant.as_deref())?.play {
        format::Play::Zaishen(_) => Ok(Box::new(ZaishenBot::new(file, choices)?)),
        _ => Ok(Box::new(JsonBot::new(file, choices)?)),
    }
}

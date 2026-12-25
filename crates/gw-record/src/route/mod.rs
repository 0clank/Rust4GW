//! Turns what somebody plays by hand into a bot.
//!
//! [`RouteRecorder`] looks at a game again and again and notes what the player does. [`Route::steps`] makes the steps of a bot
//! of it, and [`Route::bot`] the whole file, as `docs/bot-format.md` describes it.
//!
//! The original writes down every packet with its time, and sends them again. Here only the purpose is kept: the bot walks and
//! fights by itself, so it matters where the player went, not when and with which skill.
// ActionRecorder.au3, PathActionRecorder.au3, CampaignRecorder.au3

mod file;
mod look;
mod path;
mod steps;

use std::time::Duration;

use gw_core::{DialogId, MapId, ModelId, Position, QuestId};

pub use file::FOLDER as OWN_BOTS;
pub use look::RouteRecorder;
pub use steps::{Step, StepKind};

/// Begins the note of a step that a person has to complete.
pub const MISSING: &str = "MISSING";

/// Whom the player talked to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Npc {
    at: Position,
    model: ModelId,
}

/// How the player left a map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaving {
    /// Walking, so through an exit.
    Walking,
    Standing,
    /// The party was defeated, or had resigned.
    Defeated,
}

/// What the player did, or what happened to them.
#[derive(Clone, Debug, PartialEq)]
enum Happening {
    Came {
        map: MapId,
        is_explorable: bool,
    },
    Went(Position),
    /// A foe died near the player, who stood here.
    Killed(Position),
    /// Foes were close enough to fight.
    MetFoes,
    Answered {
        npc: Option<Npc>,
        /// Where the player stood.
        at: Position,
        dialog: DialogId,
        /// What the window showed for it, if that was seen.
        text: Option<String>,
        /// False: only the quest log told of it.
        was_seen: bool,
    },
    Abandoned(QuestId),
    /// A lever, a gate or something else at this place.
    Used(Position),
    /// The player took something in both hands.
    Carries,
    Died(Position),
    Revived(Position),
    Vanquished,
    Left(Leaving),
}

/// What was played so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Route {
    /// On the clock of the game.
    moments: Vec<(Duration, Happening)>,
    is_hard: bool,
    /// Without long pauses.
    played: Duration,
    chests: usize,
    sees_answers: bool,
}

impl Route {
    /// How long it took, without long pauses.
    pub fn played(&self) -> Duration {
        self.played
    }

    /// Chests that the player went to. They get no step: they stand somewhere else each time, and bots open those that are close
    /// to their way.
    pub fn chests(&self) -> usize {
        self.chests
    }

    /// Whether the choices in dialogs were seen. If not, only the quests that were taken and handed in are known.
    pub fn sees_answers(&self) -> bool {
        self.sees_answers
    }
}

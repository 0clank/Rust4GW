//! Goes where the game points to for a quest.

use std::time::Duration;

use gw_api::quests::{find_quest, quest_marker};
use gw_core::{Error, Position, QuestId, Result};
use gw_data::quests::display_name;
use gw_engine::{Ended, GoOptions, Hold};

use super::stage::Stage;
use crate::format::{Action, ActionKind, Fight};

/// The player is at the marker.
const THERE: f32 = 400.0;
/// So long without foes, and the game should have pointed to somewhere else. New foes can take a while to come.
const QUIET: Duration = Duration::from_secs(8);
/// As long as it stays in one place at a time before it looks at the marker again.
const STAY: Duration = Duration::from_secs(60);

fn name_of(quest: QuestId) -> String {
    display_name(gw_data::QuestId(quest.0)).map_or_else(
        || format!("quest {}", quest.0),
        |name| format!("\"{name}\""),
    )
}

impl Stage<'_> {
    /// The action with the place that the game points to. `None` if it has no marker, or a place of its own that counts now.
    pub fn at_marker(&self, action: &Action) -> Result<Option<Action>> {
        let Some(marker) = action.marker else {
            return Ok(None);
        };
        let at = match quest_marker(self.session, marker.quest) {
            Err(Error::CommandLost(_)) if !marker.is_only_place => None,
            result => result?,
        };
        let Some(at) = at else {
            let name = name_of(marker.quest);
            return match marker.is_only_place {
                true => Err(Error::Failed(format!(
                    "the game points to no place for {name}"
                ))),
                false => Ok(None),
            };
        };
        let mut action = action.clone();
        match &mut action.kind {
            ActionKind::Route { points, .. } => *points = vec![at],
            ActionKind::Talk { at: place, .. } => *place = Some(at),
            ActionKind::Hold { at: place, .. } => *place = at,
            _ => {}
        }
        Ok(Some(action))
    }

    /// Goes to the marker of a quest and kills the foes there, until its reward can be had. An exit that the game points to leads to the
    /// next map, which ends it.
    pub fn go_on_with_quest(
        &mut self,
        quest: QuestId,
        radius: f32,
        limit: Duration,
        fight: &Fight,
    ) -> Result<Ended> {
        let session = self.session;
        let start = session.now();
        // Where no way led to
        let mut closed: Option<Position> = None;
        loop {
            let name = name_of(quest);
            let Some(now) = find_quest(session, quest)? else {
                return Err(Error::Failed(format!("{name} is not in the quest log")));
            };
            if now.has_reward() {
                return Ok(Ended::Done);
            }
            let left = limit.saturating_sub(session.now().saturating_sub(start));
            if left.is_zero() {
                let minutes = limit.as_secs() / 60;
                return Err(Error::Failed(format!(
                    "{name} is not done after {minutes} minutes"
                )));
            }
            let marker = quest_marker(session, quest)?;
            let me = self.read("the player", || Ok(session.player()?.position))?;
            let goes = marker.filter(|at| at.distance_to(me) > THERE && closed != Some(*at));
            let walker = self.walker_for(fight)?;
            let ended = match goes {
                Some(at) => {
                    let options = GoOptions {
                        timeout: left,
                        ..GoOptions::default()
                    };
                    match walker.go_to(session, at, &options) {
                        Ok(Ended::Done) => Ended::Done,
                        Ok(Ended::TimeLimit) | Err(Error::Failed(_)) => {
                            closed = Some(at);
                            Ended::Done
                        }
                        result => result?,
                    }
                }
                None => {
                    closed = None;
                    let hold = Hold {
                        at: marker.unwrap_or(me),
                        radius,
                        quiet: Some(QUIET),
                        until: None,
                        limit: left.min(STAY),
                    };
                    walker.hold(session, &hold)?
                }
            };
            if !matches!(ended, Ended::Done | Ended::TimeLimit) {
                return Ok(ended);
            }
        }
    }
}

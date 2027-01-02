//! Goes where the game points to for a quest.

use std::collections::HashMap;
use std::time::Duration;

use gw_api::npc::{NpcFilter, find_npcs};
use gw_api::quests::{QuestStep, find_quest, quest_marker};
use gw_core::{AgentId, Answer, Error, MapId, Position, QuestId, Result};
use gw_data::maps::without_festival;
use gw_data::quests::display_name;
use gw_engine::cinematics::wait_loaded;
use gw_engine::{Ended, GoOptions, Hold, Talk, Talked};

use super::stage::Stage;
use crate::format::{Action, ActionKind, Fight};

/// The player is at the marker.
const THERE: f32 = 400.0;
/// So long without foes, and the game should have pointed to somewhere else. New foes can take a while to come.
const QUIET: Duration = Duration::from_secs(8);
/// As long as it stays in one place at a time before it looks at the marker again.
const STAY: Duration = Duration::from_secs(60);
/// So long in one place without a fight or a new marker, and nothing comes of it any more: whoever had to live is dead, or foes are stuck
/// somewhere. It begins anew when the party comes back to the map.
// https://wiki.guildwars.com/wiki/To_Zen_Daijun, https://wiki.guildwars.com/wiki/To_the_Rescue_(Factions_quest)
const NOTHING_HAPPENS: Duration = Duration::from_secs(4 * 60);
/// Waiting for foes took so much longer than [`QUIET`] that there were some.
const FOUGHT: Duration = Duration::from_secs(5);
/// The quest is given up when the party is wiped once more.
const WIPES_ALLOWED: u32 = 3;
/// Whoever is this close to the marker is the one that it stands for.
const BESIDE: f32 = 500.0;
/// The same person is asked again only after this time: some want to be defended first.
const ASK_AGAIN: Duration = Duration::from_secs(30);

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
            ActionKind::Hold { at: place, .. } | ActionKind::Exit { at: place, .. } => *place = at,
            ActionKind::Loot { item, .. } => item.at = Some(at),
            _ => {}
        }
        Ok(Some(action))
    }

    /// Goes from marker to marker of a quest until its reward can be had: talks to whoever stands there, takes the exit, or kills the
    /// foes around. It begins anywhere, so a step that is played again goes on where it stopped.
    pub fn go_on_with_quest(
        &mut self,
        quest: QuestId,
        until: Option<MapId>,
        radius: f32,
        limit: Duration,
        fight: &Fight,
    ) -> Result<Ended> {
        let session = self.session;
        let start = session.now();
        let mut wipes = 0;
        // Where no way led to
        let mut closed: Option<Position> = None;
        // Who was asked, and when
        let mut asked: HashMap<AgentId, Duration> = HashMap::new();
        // Where the game points to, and since when nothing has happened
        let mut idle: (Option<Position>, Duration) = (None, start);
        loop {
            let name = name_of(quest);
            let Some(now) = find_quest(session, quest)? else {
                return Err(Error::Failed(format!("{name} is not in the quest log")));
            };
            let here = without_festival(self.loaded_map()?.id);
            if now.has_reward() || until.map(without_festival) == Some(here) {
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
            if marker != idle.0 {
                idle = (marker, session.now());
            }
            let me = self.read("the player", || Ok(session.player()?.position))?;
            let ended = match marker {
                Some(at) if at.distance_to(me) > THERE && closed != Some(at) => {
                    let options = GoOptions {
                        timeout: left,
                        ..GoOptions::default()
                    };
                    match self.walker_for(fight)?.go_to(session, at, &options) {
                        // As near as the ground permits
                        Ok(Ended::Done | Ended::TimeLimit) | Err(Error::Failed(_)) => {
                            closed = Some(at);
                            let now = self.read("the player", || Ok(session.player()?.position))?;
                            if now.distance_to(me) > THERE {
                                idle.1 = session.now();
                            }
                            Ended::Done
                        }
                        result => result?,
                    }
                }
                _ => {
                    closed = None;
                    let limit = left.min(STAY);
                    let (ended, has_fought) =
                        self.act_at_marker(quest, marker, radius, limit, &mut asked, fight)?;
                    let now = session.now();
                    if has_fought {
                        idle.1 = now;
                    } else if now.saturating_sub(idle.1) > NOTHING_HAPPENS {
                        if let Some(step) = &mut self.step {
                            step.is_stuck = true;
                        }
                        return Err(Error::Failed(format!(
                            "{name} does not go on: nothing happens where the game points to"
                        )));
                    }
                    ended
                }
            };
            let is_wiped = ended == Ended::PartyWiped || self.was_wiped();
            if is_wiped {
                wipes += 1;
                if wipes > WIPES_ALLOWED {
                    return Ok(Ended::PartyWiped);
                }
                session.warn(format!(
                    "The party was wiped. The marker of {name} leads back"
                ));
            }
            if is_wiped || ended == Ended::MapChanged {
                wait_loaded(session)?;
                self.forget_map();
                self.remember_outpost()?;
                (closed, asked) = (None, HashMap::new());
                idle.1 = session.now();
                // Until the player is revived, at a shrine or in the last town
                let _ = self.walker()?.wait(session, Duration::ZERO)?;
            }
        }
    }

    /// The player is at the marker, or there is none. Also tells whether there were foes.
    fn act_at_marker(
        &mut self,
        quest: QuestId,
        marker: Option<Position>,
        radius: f32,
        limit: Duration,
        asked: &mut HashMap<AgentId, Duration>,
        fight: &Fight,
    ) -> Result<(Ended, bool)> {
        let session = self.session;
        if let Some(at) = marker {
            let now = session.now();
            let was_just_asked = |id| {
                let last = asked.get(&id).copied();
                last.is_some_and(|last| now.saturating_sub(last) < ASK_AGAIN)
            };
            let filter = NpcFilter {
                at: Some(at),
                model: None,
            };
            let mut people = self.read("who is here", || find_npcs(session, &filter))?;
            people.retain(|one| one.position.distance_to(at) < BESIDE);
            if let Some(person) = people.iter().find(|one| !was_just_asked(one.id)) {
                asked.insert(person.id, now);
                let talk = Talk {
                    npc: NpcFilter {
                        at: Some(person.position),
                        model: Some(person.model),
                    },
                    answers: &[Answer::Id(QuestStep::GoOn.answer(quest))],
                    expect: None,
                    find_limit: Duration::ZERO,
                };
                match self.walker_for(fight)?.talk(session, &talk) {
                    Ok(Talked::MapChanged) => return Ok((Ended::MapChanged, false)),
                    Ok(Talked::Done | Talked::InVain) | Err(Error::Failed(_)) => {}
                    Err(error) => return Err(error),
                }
            } else {
                let walker = self.walker_for(fight)?;
                if walker.has_exit_at(at) {
                    match walker.exit_anywhere(session, at) {
                        Ok(Ended::Done) => return Ok((Ended::MapChanged, false)),
                        // Somebody has to open it first
                        Err(Error::Failed(why)) => session.warn(why),
                        result => return result.map(|ended| (ended, false)),
                    }
                }
            }
        }
        let hold = Hold {
            at: match marker {
                Some(at) => at,
                None => self.read("the player", || Ok(session.player()?.position))?,
            },
            radius,
            quiet: Some(QUIET),
            until: None,
            limit,
        };
        let before = session.now();
        let ended = self.walker_for(fight)?.hold(session, &hold)?;
        let took = session.now().saturating_sub(before);
        Ok((ended, took > QUIET + FOUGHT))
    }
}

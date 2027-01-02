//! Hunting one boss that a quest is about, and not the whole area.

use std::cell::Cell;
use std::time::Duration;

use gw_core::{Agent, AgentKind, Allegiance, Error, Named, Position, QuestId, Result, Session};
use gw_engine::{Ended, GoOptions, Sweep};

use super::ends_run;
use super::stage::{Stage, has_left};
use crate::format::Fight;

/// Walks and fights ask much more often than anything changes.
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// The log shows a moment after the boss has died that the quest is done.
const LOG_LIMIT: Duration = Duration::from_secs(5);

impl Stage<'_> {
    /// Goes to the places where the boss can be, and fights only who comes close on the way. From there on, or once the boss is on
    /// the compass, it goes to all foes of the area, until the quest is done.
    ///
    /// Fails with [`Error::Refused`] if the whole area was searched and the quest is not done: another search would hardly find more.
    pub(super) fn hunt(
        &mut self,
        quest: QuestId,
        boss: Option<&str>,
        places: &[Position],
        fight: &Fight,
    ) -> Result<Ended> {
        let session = self.session;
        let is_done = now_and_then(session, || is_done(session, quest));
        let is_found = now_and_then(session, || {
            boss.is_some_and(|name| is_in_sight(session, name))
        });
        for place in places {
            if is_done() || is_found() {
                break;
            }
            let options = GoOptions {
                timeout: self.at_most(GoOptions::default().timeout),
                ..GoOptions::default()
            };
            self.keep_up()?;
            let until = || is_done() || is_found();
            let walker = self.walker_for(fight)?;
            match walker.go_to_until(session, *place, &options, Some(&until)) {
                Ok(Ended::Done) => {}
                Ok(_) => return Err(has_left()),
                Err(error @ (Error::Failed(_) | Error::Timeout { .. })) => {
                    session.info(format!("{error}. Searching the area instead"));
                }
                Err(error) => return Err(error),
            }
        }
        if !is_done() {
            let ended = self.sweep(Sweep::HUNT, fight, Some(&is_done))?;
            if ended != Ended::Done {
                return Ok(ended);
            }
        }
        let is_over = || Ok(self::is_done(session, quest));
        match session.wait_until("the quest log", LOG_LIMIT, LOOK_EVERY, is_over) {
            Ok(()) => {}
            Err(Error::Timeout { .. }) => {
                let who = boss.unwrap_or("the boss");
                return Err(Error::Refused(format!(
                    "the whole area was searched, and the quest is still not done: {who} was not there this time"
                )));
            }
            Err(error) => return Err(error),
        }
        self.finish_hunt(fight)
    }

    /// The others who are still fighting, and what the boss has dropped. The quest is done, so nothing of this can fail it.
    fn finish_hunt(&mut self, fight: &Fight) -> Result<Ended> {
        let options = self.fight_options(fight);
        let session = self.session;
        let fought = match self.looter() {
            Some(looter) => looter.kill_foes(session, &options, None),
            None => Ok(Ended::Done),
        };
        match fought.and_then(|_| self.loot_all(1)) {
            Err(error) if ends_run(&error) => return Err(error),
            Err(error) => session.warn(format!("After the death of the boss: {error}")),
            Ok(_) => {}
        }
        Ok(Ended::Done)
    }
}

/// Looks only now and then, and answers the same in between. Once it was yes, it stays so.
fn now_and_then<'a>(session: &'a Session, look: impl Fn() -> bool + 'a) -> impl Fn() -> bool + 'a {
    let last = Cell::new((None, false));
    move || {
        let (at, answer) = last.get();
        let now = session.now();
        let is_recent = at.is_some_and(|at| now.saturating_sub(at) < LOOK_EVERY);
        if answer || is_recent {
            return answer;
        }
        let answer = look();
        last.set((Some(now), answer));
        answer
    }
}

/// No if it cannot be read.
fn is_done(session: &Session, quest: QuestId) -> bool {
    let log = session.quest_log().unwrap_or_default();
    log.iter().any(|one| one.id == quest && one.has_reward())
}

/// Whether the compass shows a boss with this name. The game tells names only a moment after it was asked for them.
fn is_in_sight(session: &Session, name: &str) -> bool {
    let agents = session.agents().unwrap_or_default();
    let bosses = agents.iter().filter(|agent| is_alive_boss(agent));
    let mut is_there = false;
    // Asks for all of them at once
    for boss in bosses {
        let found = session.name(Named::Agent(boss.id)).ok().flatten();
        is_there |= found.is_some_and(|found| is_same(&found, name));
    }
    is_there
}

fn is_alive_boss(agent: &Agent) -> bool {
    agent.kind == AgentKind::Living
        && agent.allegiance == Allegiance::Foe
        && agent.is_boss()
        && !agent.is_dead()
}

/// Quests shorten names, such as Verata the Necromancer, and can be about one of two, such as Harn and Maxine Coldstone.
fn is_same(boss: &str, in_quest: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        let words = text.split(|letter: char| !letter.is_alphanumeric() && letter != '\'');
        words
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    let (boss, in_quest) = (words(boss), words(in_quest));
    let has_all = |one: &[String], other: &[String]| one.iter().all(|word| other.contains(word));
    !boss.is_empty() && (has_all(&boss, &in_quest) || has_all(&in_quest, &boss))
}

#[cfg(test)]
mod tests {
    use super::is_same;

    // The names of the quests and of the bosses, as the wiki has them
    #[test]
    fn a_boss_is_known_by_the_name_of_its_quest() {
        let quests = [
            ("Rotscale", "Rotscale"),
            ("Chung, the Attuned", "Chung, the Attuned"),
            ("Verata the Necromancer", "Verata"),
            ("Harn Coldstone", "Harn and Maxine Coldstone"),
            ("Maxine Coldstone", "Harn and Maxine Coldstone"),
        ];
        for (boss, quest) in quests {
            assert!(is_same(boss, quest), "{boss}");
        }
        // Bosses who are near them
        assert!(!is_same("Jarimiya the Unmerciful", "Korshek the Immolated"));
        assert!(!is_same("", "Rotscale"));
    }
}

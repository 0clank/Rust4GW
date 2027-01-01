//! What a new character does to become stronger: its second profession, skills from trainers, and the build that goes with them.

use std::sync::Arc;
use std::time::Duration;

use gw_api::learning::{Learned, learn_skill};
use gw_api::npc::NpcFilter;
use gw_api::quests::QuestStep;
use gw_core::{Answer, DialogId, Error, Member, Position, Profession, QuestId, Result};
use gw_engine::{Ended, Talk, Talked};

use super::stage::Stage;
use crate::classes::Classes;
use crate::format::{Action, ActionKind};

/// The game changes the character only a moment after the answer.
const CHOICE_LIMIT: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_millis(250);
const FIND_LIMIT: Duration = Duration::from_secs(20);
/// Until the game has the list of a trainer whose window has opened.
const LIST_TIME: Duration = Duration::from_secs(1);

impl Stage<'_> {
    /// What is planned for the character. `None` in a bot, and if the user wants nothing of it.
    fn classes(&self) -> Option<Arc<Classes>> {
        self.step.as_ref()?.team.classes()
    }

    /// Asks for the second profession that is planned for the character. Nothing to do if it has one.
    pub fn choose_second_profession(
        &mut self,
        action: &Action,
        at: Position,
        quest: QuestId,
        answers: &[(Profession, DialogId)],
    ) -> Result<Ended> {
        let session = self.session;
        let build = self.read("the professions", || session.build(Member::Player))?;
        if let Some(second) = build.secondary {
            session.info(format!(
                "The second profession is {} already",
                second.name()
            ));
            return Ok(Ended::Done);
        }
        let classes = self.classes().unwrap_or_default();
        let wanted = classes.second_for(build.primary);
        let found = answers.iter().find(|(one, _)| Some(*one) == wanted);
        let Some((second, answer)) = found else {
            return Err(Error::Refused(format!(
                "choose a second profession yourself and press start again: {} cannot be had here",
                wanted.map_or("one for this character", Profession::name)
            )));
        };
        session.info(format!(
            "Choosing {} as the second profession",
            second.name()
        ));
        let talk = Action {
            kind: ActionKind::Talk {
                at: Some(at),
                model: None,
                name: None,
                dialogs: vec![
                    Answer::Id(*answer),
                    Answer::Id(QuestStep::TakeReward.answer(quest)),
                ],
                expect: None,
                skip_if_done: false,
            },
            ..action.clone()
        };
        let ended = self.talk(&talk)?;
        session.wait_until("the second profession", CHOICE_LIMIT, LOOK_AGAIN, || {
            Ok(session.build(Member::Player)?.secondary.is_some())
        })?;
        Ok(ended)
    }

    /// Buys the skills that the build of the character needs and that the trainer at this place has, as long as its own gold and its
    /// skill points last. Then loads the build.
    pub fn learn(&mut self, at: Position) -> Result<()> {
        let session = self.session;
        let Some(classes) = self.classes().filter(|classes| classes.buys_skills) else {
            session.info("Skills are left to you: nothing is bought");
            return Ok(());
        };
        let book = self.read("the learned skills", || session.skill_book())?;
        if book.points == 0 {
            session.info("There is no skill point left for another skill");
            return Ok(());
        }
        let trainer = Talk {
            npc: NpcFilter {
                at: Some(at),
                model: None,
            },
            answers: &[],
            expect: None,
            find_limit: FIND_LIMIT,
        };
        if self.walker()?.talk(session, &trainer)? != Talked::Done {
            return Err(Error::Failed("the skill trainer did not answer".into()));
        }
        // Until then, the list is that of the trainer before
        session.sleep_about(LIST_TIME)?;
        let build = self.read("the professions", || session.build(Member::Player))?;
        let taught = self.read("the skills of the trainer", || session.taught_skills())?;
        for skill in classes.to_learn(build.primary, build.secondary, &book, &taught) {
            let name = gw_data::skills::info(skill).map_or("a skill", |info| info.name);
            let learned = match learn_skill(session, skill, 0) {
                // The story can go on without it
                Err(error @ (Error::CommandLost(_) | Error::Failed(_))) => {
                    session.warn(format!("{name}: {error}"));
                    continue;
                }
                result => result?,
            };
            match learned {
                Learned::Done => session.info(format!("Learned {name}")),
                Learned::NoPoint => {
                    session.info("There is no skill point left for another skill");
                    break;
                }
                Learned::TooExpensive(price) => {
                    session.info(format!(
                        "{name} costs {price} gold, which the character does not have"
                    ));
                    break;
                }
                // The list is for everybody, so this one is for others
                Learned::NotTaught => {}
            }
        }
        match &self.step {
            Some(step) => step.team.load_own_build(session),
            None => Ok(()),
        }
    }
}

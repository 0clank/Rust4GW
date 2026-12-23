//! The quest log, and what the NPC offers that the player talks to.

use gw_core::{DialogId, DialogOffer, DialogWindow, Error, QuestId, Result};
use gw_memory::Memory;
use gw_memory::inject::{DialogPart, DialogText};

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};

// GWA2_Assembly.au3: $QUEST_STRUCT_TEMPLATE, GWA2.au3: GetQuestByID
const QUEST_SIZE: u32 = 0x34;
/// More than the game has quests, so a longer log is none.
const MOST_QUESTS: u32 = 2_000;

impl<M: Memory> GameClient<M> {
    // GWA2.au3: GetQuestByID
    pub(crate) fn read_quests(&self) -> Result<Vec<QuestId>> {
        self.check_loaded()?;
        let failed = unreadable("the quest log");
        let count = self.read_chain(&[0, 0x18, 0x2C, 0x534]).map_err(&failed)?;
        if count == 0 {
            return Ok(Vec::new());
        }
        if count > MOST_QUESTS {
            return Err(Error::Unreadable(format!("a log of {count} quests")));
        }
        let read = || -> MemoryResult<_> {
            let list = self.read_chain(&[0, 0x18, 0x2C, 0x52C])?;
            let ids = (0..count).map(|index| self.memory.read_u32(list + QUEST_SIZE * index));
            ids.map(|id| id.map(QuestId)).collect()
        };
        read().map_err(failed)
    }

    /// `None` if nobody has asked for it with [`gw_core::Command::WatchDialogs`].
    // Utils-DialogCapture.au3: DialogOffersUpdate
    pub(crate) fn read_dialog(&self) -> Result<Option<DialogWindow>> {
        let Some(messages) = self.dialog_messages()? else {
            return Ok(None);
        };
        let mut window = DialogWindow {
            messages: messages.count,
            offers: Vec::new(),
            complete: true,
        };
        for message in messages.last {
            window.complete &= message.text != DialogText::Pending;
            let text = match message.text {
                DialogText::Known(text) => Some(text),
                DialogText::Pending | DialogText::Unknown => None,
            };
            match message.what {
                DialogPart::Closed => {}
                DialogPart::Opened => window.offers.extend(links(&text.unwrap_or_default())),
                DialogPart::Option { id } => window.offers.push(DialogOffer {
                    id: DialogId(id),
                    text: text.map(|text| without_tags(&text)),
                }),
            }
        }
        Ok(Some(window))
    }
}

/// Options that are links inside the text: `<a=84>Yes</a>`.
fn links(text: &str) -> Vec<DialogOffer> {
    let mut found = Vec::new();
    for part in text.split("<a=").skip(1) {
        let Some((id, rest)) = part.split_once('>') else {
            continue;
        };
        if let Ok(id) = id.parse() {
            let text = rest.split('<').next().unwrap_or_default();
            found.push(DialogOffer {
                id: DialogId(id),
                text: Some(text.to_owned()),
            });
        }
    }
    found
}

/// Without what the game has in it for colours and the like.
fn without_tags(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, tag)) = rest.split_once('<') {
        let Some((_, after)) = tag.split_once('>') else {
            break;
        };
        result.push_str(before);
        rest = after;
    }
    result.push_str(rest);
    result
}

/// What an answer has to do with a quest.
// CampaignStory.au3: CampaignStoryQuestKind
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestStep {
    Take,
    Ask,
    GoOn,
    AskAgain,
    AskForReward,
    TakeReward,
}

/// The quest that an answer is about: these are `0x8QQQKK`, with the quest and what happens to it. `None` for all others.
// CampaignStory.au3: CampaignStoryQuestKind, CampaignStoryQuestID
pub fn quest_of(dialog: DialogId) -> Option<(QuestId, QuestStep)> {
    // 0x80xxxx are general dialogs
    if !(0x81_0000..=0xFF_FFFF).contains(&dialog.0) {
        return None;
    }
    let step = match dialog.0 & 0xFF {
        1 => QuestStep::Take,
        3 => QuestStep::Ask,
        4 => QuestStep::GoOn,
        5 => QuestStep::AskAgain,
        6 => QuestStep::AskForReward,
        7 => QuestStep::TakeReward,
        _ => return None,
    };
    Some((QuestId((dialog.0 >> 8) & 0x7FFF), step))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeGame;
    use gw_core::{Command, Game};
    use gw_memory::MemoryError;

    #[test]
    fn quests_are_read_from_the_log() {
        let game = FakeGame::new();
        assert_eq!(game.client().quests(), Ok(vec![]));

        let mut log = vec![0; 2 * 0x34];
        log[0..4].copy_from_slice(&0x33Eu32.to_le_bytes());
        log[0x34..0x38].copy_from_slice(&0x2A7u32.to_le_bytes());
        game.add(0x9_0000, &log);
        game.set(FakeGame::WORLD + 0x52C, 0x9_0000);
        game.set(FakeGame::WORLD + 0x534, 2);
        let expected = vec![QuestId(0x33E), QuestId(0x2A7)];
        assert_eq!(game.client().quests(), Ok(expected));

        game.set(FakeGame::WORLD + 0x534, u32::MAX);
        assert!(game.client().quests().unwrap_err().is_passing());
    }

    #[test]
    fn dialogs_say_which_quest_they_are_about() {
        let quest = |id| quest_of(DialogId(id));
        assert_eq!(quest(0x83_3E01), Some((QuestId(0x33E), QuestStep::Take)));
        let reward = (QuestId(0x33E), QuestStep::TakeReward);
        assert_eq!(quest(0x83_3E07), Some(reward));
        // Unlocks a hero, a general dialog, one of a mission, and one beyond
        for other in [0x83_3E02, 0x80_3E01, 0x84, 0x183_3E01] {
            assert_eq!(quest(other), None, "{other:#x}");
        }
    }

    #[test]
    fn options_in_the_text_are_found() {
        let text = "Well met. <a=132>Follow me</a> or <a=x>no</a> <a=8601607>stay <b>here</a>";
        let found = links(text);
        let found: Vec<_> = found
            .iter()
            .map(|offer| (offer.id.0, offer.text.as_deref()))
            .collect();
        assert_eq!(
            found,
            [(132, Some("Follow me")), (8_601_607, Some("stay "))]
        );
        assert_eq!(without_tags("<c=@Q>Take</c> it < now"), "Take it < now");
    }

    #[test]
    fn dialogs_are_only_watched_when_somebody_asks() {
        let game = FakeGame::new();
        // `push ebp`, `mov ebp,esp`, `push esi`, `push edi`
        game.add(
            FakeGame::UI_MESSAGE,
            &[
                0x55, 0x8B, 0xEC, 0x56, 0x57, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90, 0x90,
                0x90, 0x90,
            ],
        );
        let client = game.client();
        assert_eq!(client.dialog(), Ok(None));
        assert_eq!(game.installed(), 0);
        for _ in 0..2 {
            client.send(&Command::WatchDialogs).unwrap();
            let empty = DialogWindow {
                complete: true,
                ..DialogWindow::default()
            };
            assert_eq!(client.dialog(), Ok(Some(empty)));
            // Not the main loop, which only commands need
            assert_eq!(game.installed(), 1);
        }
    }

    #[test]
    fn without_the_address_only_the_dialogs_are_missing() {
        let game = FakeGame::new();
        let client = game.client_with(|addresses| {
            addresses.dialogs.ui_message = Err(MemoryError::Other("UIMessage".into())).into();
        });
        let error = client.send(&Command::WatchDialogs).unwrap_err();
        assert!(error.to_string().contains("UIMessage"), "{error}");
        assert_eq!(client.dialog(), Ok(None));
        assert_eq!(client.send(&Command::SkipCinematic), Ok(()));
    }
}

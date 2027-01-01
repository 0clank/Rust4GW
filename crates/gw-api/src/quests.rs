//! The quest log, and what the NPC offers that the player talks to.

use std::time::Duration;

use gw_core::{
    AgentId, Command, DialogAnswers, DialogId, DialogOffer, DialogWindow, Error, Position, Quest,
    QuestId, Result, Session,
};
use gw_memory::Memory;
use gw_memory::inject::{DialogPart, DialogText};

use crate::GameClient;
use crate::builds::comes_true;
use crate::client::{MemoryResult, unreadable};
use crate::inventory::send_until;
use crate::wait::read_patiently;

// GWA2_Assembly.au3: $QUEST_STRUCT_TEMPLATE, GWA2.au3: GetQuestByID
const QUEST_SIZE: u32 = 0x34;
const QUEST_STATE: u32 = 0x4;
const QUEST_MARKER: u32 = 0x18;
/// More than the game has quests, so a longer log is none.
const MOST_QUESTS: u32 = 2_000;

impl<M: Memory> GameClient<M> {
    // GWA2.au3: GetQuestByID
    pub(crate) fn read_quests(&self) -> Result<Vec<Quest>> {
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
            let quests = (0..count).map(|index| {
                let quest = list + QUEST_SIZE * index;
                let place = |offset| {
                    let bits = self.memory.read_u32(quest + QUEST_MARKER + offset)?;
                    Ok::<_, gw_memory::MemoryError>(f32::from_bits(bits))
                };
                let marker = Position::new(place(0)?, place(4)?);
                Ok(Quest {
                    id: QuestId(self.memory.read_u32(quest)?),
                    state: self.memory.read_u32(quest + QUEST_STATE)?,
                    // Infinity stands for none
                    marker: Some(marker).filter(|at| at.x.is_finite() && at.y.is_finite()),
                })
            });
            quests.collect()
        };
        read().map_err(failed)
    }

    // Not in the original. Right before the log, as in the public headers of GWCA that Py4GW_Reforged_Native has:
    // include/GW/context/world.h, active_quest_id
    pub(crate) fn read_active_quest(&self) -> Result<Option<QuestId>> {
        self.check_loaded()?;
        let quest = self.read_chain(&[0, 0x18, 0x2C, 0x528]);
        let quest = quest.map_err(unreadable("the active quest"))?;
        Ok(Some(QuestId(quest)).filter(|quest| quest.0 != 0))
    }

    /// `None` as with [`Self::read_dialog`].
    pub(crate) fn read_answers(&self) -> Result<Option<DialogAnswers>> {
        let answers = self.clicked_answers()?;
        Ok(answers.map(|answers| DialogAnswers {
            count: answers.count,
            last: answers.last.into_iter().map(DialogId).collect(),
        }))
    }

    /// `None` if nobody has asked for it with [`gw_core::Command::WatchDialogs`].
    // Utils-DialogCapture.au3: DialogOffersUpdate
    pub(crate) fn read_dialog(&self) -> Result<Option<DialogWindow>> {
        let Some(messages) = self.dialog_messages()? else {
            return Ok(None);
        };
        let mut window = DialogWindow {
            messages: messages.count,
            npc: None,
            text: None,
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
                DialogPart::Opened { agent } => {
                    window.npc = Some(AgentId(agent));
                    window
                        .offers
                        .extend(links(text.as_deref().unwrap_or_default()));
                    window.text = text.map(|text| without_tags(&with_lines(&text)));
                }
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

/// The game has tags for line breaks and paragraphs.
fn with_lines(text: &str) -> String {
    text.replace("<brk>", "\n").replace("<p>", "\n")
}

/// Without what the game has in it for colours and the like.
pub(crate) fn without_tags(text: &str) -> String {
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

impl QuestStep {
    pub const ALL: [Self; 6] = [
        Self::Take,
        Self::Ask,
        Self::GoOn,
        Self::AskAgain,
        Self::AskForReward,
        Self::TakeReward,
    ];

    /// In bot files.
    pub fn name(self) -> &'static str {
        match self {
            Self::Take => "take",
            Self::Ask => "ask",
            Self::GoOn => "go_on",
            Self::AskAgain => "ask_again",
            Self::AskForReward => "ask_for_reward",
            Self::TakeReward => "reward",
        }
    }

    /// The last two digits of the answer.
    fn digits(self) -> u32 {
        match self {
            Self::Take => 1,
            Self::Ask => 3,
            Self::GoOn => 4,
            Self::AskAgain => 5,
            Self::AskForReward => 6,
            Self::TakeReward => 7,
        }
    }

    /// The answer that does this with a quest. The other way around: [`quest_of`].
    // GWA2.au3: AcceptQuest, QuestReward
    pub fn answer(self, quest: QuestId) -> DialogId {
        DialogId(0x80_0000 | quest.0 << 8 | self.digits())
    }
}

/// The quest that an answer is about: these are `0x8QQQKK`, with the quest and what happens to it. `None` for all others.
// CampaignStory.au3: CampaignStoryQuestKind, CampaignStoryQuestID
pub fn quest_of(dialog: DialogId) -> Option<(QuestId, QuestStep)> {
    // 0x80xxxx are general dialogs
    if !(0x81_0000..=0xFF_FFFF).contains(&dialog.0) {
        return None;
    }
    let mut steps = QuestStep::ALL.into_iter();
    let step = steps.find(|step| step.digits() == dialog.0 & 0xFF)?;
    Some((QuestId((dialog.0 >> 8) & 0x7FFF), step))
}

/// The quest as it is in the log, `None` if it is not there. For some moments after a map has loaded, the log can be empty.
// GWA2.au3: GetQuestByID
pub fn find_quest(session: &Session, quest: QuestId) -> Result<Option<Quest>> {
    let log = read_patiently(session, || session.quest_log())?;
    Ok(log.into_iter().find(|one| one.id == quest))
}

/// The game sends the marker a moment after the quest was made the active one.
const MARKER_LIMIT: Duration = Duration::from_secs(3);

/// Where the game points to on this map, to go on with a quest: to whoever or whatever it is about, or to the exit that leads there.
/// `None` if it points nowhere, or if the quest is not in the log. Makes it the active quest, because the game does not send the markers
/// of others.
pub fn quest_marker(session: &Session, quest: QuestId) -> Result<Option<Position>> {
    if find_quest(session, quest)?.is_none() {
        return Ok(None);
    }
    let is_active = || Ok(session.active_quest()? == Some(quest));
    let marker = || Ok(find_quest(session, quest)?.and_then(|quest| quest.marker));
    if !read_patiently(session, is_active)? {
        let before = marker()?;
        let command = Command::SetActiveQuest(quest);
        send_until(session, "choosing the active quest", &command, is_active)?;
        // The one of another map may still be there
        comes_true(session, MARKER_LIMIT, || Ok(marker()? != before))?;
    }
    comes_true(session, MARKER_LIMIT, || Ok(marker()?.is_some()))?;
    marker()
}

fn is_in_log(session: &Session, quest: QuestId) -> Result<bool> {
    Ok(session.quests()?.contains(&quest))
}

/// Whether the log shows that this answer has nothing to do: a quest that is taken already, or a reward that is not there.
/// False for all other answers.
// Utils.au3: TakeQuest, TakeQuestReward
pub fn is_needless(session: &Session, dialog: DialogId) -> Result<bool> {
    Ok(match quest_of(dialog) {
        Some((quest, QuestStep::Take)) => find_quest(session, quest)?.is_some(),
        Some((quest, QuestStep::TakeReward)) => {
            find_quest(session, quest)?.is_none_or(|quest| !quest.has_reward())
        }
        _ => false,
    })
}

/// Takes a quest out of the log, wherever the player is. False, with nothing done, if it is not there.
// GWA2.au3: AbandonQuest, which does not check whether it worked
pub fn abandon_quest(session: &Session, quest: QuestId) -> Result<bool> {
    if find_quest(session, quest)?.is_none() {
        return Ok(false);
    }
    let command = Command::AbandonQuest(quest);
    send_until(session, "abandoning a quest", &command, || {
        Ok(!is_in_log(session, quest)?)
    })?;
    Ok(true)
}

/// Takes a quest from the NPC whose dialog is open. Does nothing if it is in the log already.
// GWA2.au3: AcceptQuest, Utils.au3: TakeQuest
pub fn take_quest(session: &Session, quest: QuestId) -> Result<()> {
    if find_quest(session, quest)?.is_some() {
        return Ok(());
    }
    let command = Command::Dialog(QuestStep::Take.answer(quest));
    send_until(session, "taking a quest", &command, || {
        is_in_log(session, quest)
    })
}

/// Takes the reward of a quest from the NPC whose dialog is open. [`Error::Failed`] if the log has no reward for it.
// GWA2.au3: QuestReward, Utils.au3: TakeQuestReward
pub fn take_reward(session: &Session, quest: QuestId) -> Result<()> {
    let found = find_quest(session, quest)?;
    if found.is_none_or(|quest| !quest.has_reward()) {
        let why = "there is no reward for this quest yet, or the quest is not in the log";
        return Err(Error::Failed(why.to_owned()));
    }
    let command = Command::Dialog(QuestStep::TakeReward.answer(quest));
    send_until(session, "taking the reward of a quest", &command, || {
        Ok(!is_in_log(session, quest)?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::{NpcFilter, talk};
    use crate::testing::FakeGame;
    use crate::wait::tests::{count, play};
    use gw_core::{Game, MapId, Position};
    use gw_memory::MemoryError;
    use gw_sim::{Map, Npc, Scenario, Sim};

    #[test]
    fn quests_are_read_from_the_log() {
        let game = FakeGame::new();
        assert_eq!(game.client().quests(), Ok(vec![]));

        let mut log = vec![0; 2 * 0x34];
        log[0..4].copy_from_slice(&0x33Eu32.to_le_bytes());
        log[0x34..0x38].copy_from_slice(&0x2A7u32.to_le_bytes());
        // Of an area, and with its reward: ID_QUEST_AREA_PRIMARY and ID_QUEST_REWARD
        log[0x38..0x3C].copy_from_slice(&0x42u32.to_le_bytes());
        game.add(0x9_0000, &log);
        game.set(FakeGame::WORLD + 0x52C, 0x9_0000);
        game.set(FakeGame::WORLD + 0x534, 2);
        let expected = vec![QuestId(0x33E), QuestId(0x2A7)];
        assert_eq!(game.client().quests(), Ok(expected));
        let log = game.client().quest_log().unwrap();
        assert_eq!([log[0].has_reward(), log[1].has_reward()], [false, true]);

        game.set(FakeGame::WORLD + 0x534, u32::MAX);
        assert!(game.client().quests().unwrap_err().is_passing());
    }

    #[test]
    fn the_log_has_the_active_quest_and_where_to_go() {
        let game = FakeGame::new();
        assert_eq!(game.client().active_quest(), Ok(None));
        let words = |words: &[u32]| -> Vec<u8> {
            words.iter().flat_map(|word| word.to_le_bytes()).collect()
        };
        let mut log = vec![0; 2 * 0x34];
        log[0..4].copy_from_slice(&0x33Eu32.to_le_bytes());
        let place = [(-1_500.0f32).to_bits(), 2_250.5f32.to_bits()];
        log[0x18..0x20].copy_from_slice(&words(&place));
        log[0x34..0x38].copy_from_slice(&0x2A7u32.to_le_bytes());
        log[0x4C..0x54].copy_from_slice(&words(&[f32::INFINITY.to_bits(); 2]));
        game.add(0x9_0000, &log);
        game.set(FakeGame::WORLD + 0x528, 0x2A7);
        game.set(FakeGame::WORLD + 0x52C, 0x9_0000);
        game.set(FakeGame::WORLD + 0x534, 2);
        assert_eq!(game.client().active_quest(), Ok(Some(QuestId(0x2A7))));
        let log = game.client().quest_log().unwrap();
        let markers: Vec<_> = log.iter().map(|quest| quest.marker).collect();
        assert_eq!(markers, [Some(Position::new(-1_500.0, 2_250.5)), None]);
    }

    #[test]
    fn the_marker_of_a_quest_that_is_not_active_is_asked_for() {
        let (here, there) = (Position::new(700.0, 0.0), Position::new(0.0, 900.0));
        for lost in [0, 1] {
            let sim = with_npc();
            let session = play(&sim);
            assert_eq!(quest_marker(&session, QUEST), Ok(None));
            sim.world(|world| {
                world.take_quest(QUEST);
                world.mark_quest(QUEST, MapId(1), here);
            });
            // Whatever was taken last is the active one
            assert_eq!(quest_marker(&session, QUEST), Ok(Some(here)));
            assert_eq!(asked(&sim, Command::SetActiveQuest(QUEST)), 0);
            sim.world(|world| {
                world.take_quest(QuestId(5));
                world.mark_quest(QUEST, MapId(1), there);
                world.lose_next(lost);
            });
            assert_eq!(quest_marker(&session, QUEST), Ok(Some(there)));
            let sent = asked(&sim, Command::SetActiveQuest(QUEST));
            assert_eq!(sent, 1 + lost as usize);
            // On another map
            assert_eq!(quest_marker(&session, QuestId(5)), Ok(None));
        }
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

    const QUEST: QuestId = QuestId(0x33E);
    const TAKE: DialogId = DialogId(0x83_3E01);
    const REWARD: DialogId = DialogId(0x83_3E07);

    /// In front of an NPC with a quest and its reward.
    fn with_npc() -> Sim {
        let npc = Npc::at(50.0, 0.0)
            .answer(TAKE, |world| world.take_quest(QUEST))
            .answer(REWARD, |world| world.end_quest(QUEST));
        let sim = Scenario::new(Map::outpost(MapId(1), Position::default()).npc(npc)).start();
        talk(&play(&sim), &NpcFilter::default(), &[]).unwrap();
        sim
    }

    fn asked(sim: &Sim, command: Command) -> usize {
        count(sim, |sent| *sent == command)
    }

    #[test]
    fn a_quest_is_taken_and_abandoned_also_when_a_command_is_lost() {
        for lost in [0, 1] {
            let sim = with_npc();
            let session = play(&sim);
            sim.world(|world| world.lose_next(lost));
            take_quest(&session, QUEST).unwrap();
            assert_eq!(session.quests(), Ok(vec![QUEST]));
            // It is there already
            take_quest(&session, QUEST).unwrap();
            assert_eq!(asked(&sim, Command::Dialog(TAKE)), 1 + lost as usize);

            sim.world(|world| world.lose_next(lost));
            assert_eq!(abandon_quest(&session, QUEST), Ok(true));
            assert_eq!(session.quests(), Ok(vec![]));
            assert_eq!(abandon_quest(&session, QUEST), Ok(false));
            let sent = asked(&sim, Command::AbandonQuest(QUEST));
            assert_eq!(sent, 1 + lost as usize);
        }
    }

    #[test]
    fn a_reward_is_only_asked_for_when_the_log_has_one() {
        let sim = with_npc();
        let session = play(&sim);
        assert!(matches!(
            take_reward(&session, QUEST),
            Err(Error::Failed(_))
        ));
        sim.world(|world| world.take_quest(QUEST));
        assert!(matches!(
            take_reward(&session, QUEST),
            Err(Error::Failed(_))
        ));
        assert_eq!(asked(&sim, Command::Dialog(REWARD)), 0);
        sim.world(|world| world.finish_quest(QUEST));
        take_reward(&session, QUEST).unwrap();
        assert_eq!(session.quests(), Ok(vec![]));
    }

    #[test]
    fn a_quest_that_never_comes_or_goes_is_an_error() {
        let sim = with_npc();
        let session = play(&sim);
        let unknown = take_quest(&session, QuestId(5));
        assert!(matches!(unknown, Err(Error::CommandLost(_))), "{unknown:?}");
        sim.world(|world| world.take_quest(QUEST));
        sim.world(|world| world.lose_next(99));
        let kept = abandon_quest(&session, QUEST);
        assert!(matches!(kept, Err(Error::CommandLost(_))), "{kept:?}");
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
        assert_eq!(client.answers(), Ok(None));
        assert_eq!(game.installed(), 0);
        for _ in 0..2 {
            client.send(&Command::WatchDialogs).unwrap();
            let empty = DialogWindow {
                complete: true,
                ..DialogWindow::default()
            };
            assert_eq!(client.dialog(), Ok(Some(empty)));
            assert_eq!(client.answers(), Ok(Some(DialogAnswers::default())));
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

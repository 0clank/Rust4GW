//! Campaigns: the step files in `campaign` folders, and a bot that plays them one after the other.
//!
//! The name of a file says when it is played and by whom: `<index>_<campaign>_<who>_<name>.json`. At each index a character
//! plays the file for its profession and its side, or else the one for all. An index without a file for it is skipped.
// RecordedBots.au3, region Campaign

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gw_api::consumables::{Consumables, Need};
use gw_api::inventory::ALL_BAGS;
use gw_core::{Command, Error, Profession, Result, Session};
use gw_engine::Looter;

use crate::check::{File, read_file};
use crate::format::{Content, Faction, Step};
use crate::mistake::Mistake;
use crate::play::party::PartyPlan;
use crate::play::stage::Supplies;
use crate::play::step::StepPlayer;
use crate::progress::{self, Progress, ProgressFile};
use crate::setup::Choices;

/// A step file, with what its name says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepFile {
    pub path: PathBuf,
    /// Its place in the campaign. Files for different characters can have the same.
    pub index: u32,
    /// `None`: all.
    pub profession: Option<Profession>,
    /// `None`: both.
    pub side: Option<Faction>,
    pub name: String,
}

/// All steps of one campaign, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Campaign {
    pub name: String,
    /// Never empty.
    pub steps: Vec<StepFile>,
}

/// Who plays, and how. The name of the character is only used for its progress.
#[derive(Clone, Debug)]
pub struct CampaignChoices {
    /// Steps have no teams of their own, and are always played in normal mode.
    pub user: Choices,
    /// As the game has it.
    pub character: String,
    pub side: Option<Faction>,
    /// The campaign is stopped after this index.
    pub last: Option<u32>,
    pub progress: ProgressFile,
    /// The time to be noted for a step that is done: `2026-12-23 20:15`.
    pub local_time: fn() -> String,
}

impl StepFile {
    /// The campaign and the step. `None` if the name does not begin with an index and a campaign.
    // ActionRecorder.au3: ActionRecordingParseCampaignFileName
    pub fn parse(path: &Path) -> Option<(String, Self)> {
        let file_name = path.file_name()?.to_str()?;
        let is_json = path.extension()?.eq_ignore_ascii_case("json");
        let base = &file_name[..file_name.len().checked_sub(5).filter(|_| is_json)?];
        let parts: Vec<&str> = base.split('_').collect();
        let [index, campaign, rest @ ..] = &parts[..] else {
            return None;
        };
        if campaign.is_empty() || !index.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let index = index.parse().ok()?;
        let who = rest.first().and_then(|who| who_is(who));
        // Otherwise it belongs to the name already
        let name = if who.is_some() { &rest[1..] } else { rest };
        let name: Vec<&str> = name
            .iter()
            .copied()
            .filter(|part| !part.is_empty())
            .collect();
        let (profession, side) = who.unwrap_or_default();
        let step = Self {
            path: path.to_owned(),
            index,
            profession,
            side,
            name: match name.is_empty() {
                true => format!("Step {index}"),
                false => name.join(" "),
            },
        };
        Some((campaign_name(campaign), step))
    }

    /// Index and name.
    // RecordedBots.au3: CampaignStepLabel
    pub fn label(&self) -> String {
        format!("{:04} · {}", self.index, self.name)
    }
}

// ActionRecorder.au3: ActionRecordingCampaignName
fn campaign_name(text: &str) -> String {
    let names = [
        ("Prophecies", ["Prophecies", "Proph", "Prophecy"]),
        ("Factions", ["Factions", "Fact", "Faction"]),
        ("Nightfall", ["Nightfall", "NF", "NF"]),
        ("EotN", ["EotN", "Eye", "GWEN"]),
    ];
    let is_named = |names: &[&str; 3]| names.iter().any(|name| name.eq_ignore_ascii_case(text));
    let known = names.iter().find(|(_, names)| is_named(names));
    known.map_or(text, |(name, _)| name).to_owned()
}

/// Profession and side: `All`, `Warrior`, `Kurzick`, `Warrior-Kurzick`.
// ActionRecorder.au3: ActionRecordingParseCampaignSlot
fn who_is(text: &str) -> Option<(Option<Profession>, Option<Faction>)> {
    let (mut profession, mut side) = (None, None);
    for part in text.split('-') {
        let is = |name: &str| part.eq_ignore_ascii_case(name);
        if is("All") || is("Any") || is("Generic") {
            continue;
        }
        if let Some(found) = Profession::from_name(part) {
            profession = Some(found);
        } else if is("Kurzick") {
            side = Some(Faction::Kurzick);
        } else if is("Luxon") {
            side = Some(Faction::Luxon);
        } else {
            return None;
        }
    }
    Some((profession, side))
}

impl Campaign {
    /// The campaigns that these files belong to, by name. Files with other names are left out.
    // RecordedBots.au3: CampaignReadSteps
    pub fn all_of(paths: impl IntoIterator<Item = PathBuf>) -> Vec<Self> {
        let mut campaigns: Vec<Self> = Vec::new();
        for (name, step) in paths.into_iter().filter_map(|path| StepFile::parse(&path)) {
            match campaigns.iter_mut().find(|one| one.name == name) {
                Some(campaign) => campaign.steps.push(step),
                None => campaigns.push(Self {
                    name,
                    steps: vec![step],
                }),
            }
        }
        for campaign in &mut campaigns {
            let order = |step: &StepFile| (step.index, step.path.clone());
            campaign.steps.sort_by_key(order);
        }
        campaigns.sort_by(|a, b| a.name.cmp(&b.name));
        campaigns
    }

    /// The steps that such a character plays.
    // RecordedBots.au3: CampaignStepRecording
    pub fn steps_for(&self, profession: Profession, side: Option<Faction>) -> Vec<&StepFile> {
        let mut chosen = Vec::new();
        for same_index in self.steps.chunk_by(|a, b| a.index == b.index) {
            let fits = same_index.iter().filter(|step| {
                step.profession.is_none_or(|one| one == profession)
                    && (step.side.is_none() || step.side == side)
            });
            let score = |step: &&StepFile| {
                2 * u8::from(step.profession.is_some()) + u8::from(step.side.is_some())
            };
            // The first one if two fit as well
            let best = fits.rev().max_by_key(score);
            chosen.extend(best);
        }
        chosen
    }
}

/// Plays a campaign from the step to go on with to its end.
pub struct CampaignBot {
    campaign: Campaign,
    /// One for each step of the campaign. `None` before the one to go on with.
    files: Vec<Option<File>>,
    choices: CampaignChoices,
    party: PartyPlan,
    start: u32,
}

impl CampaignBot {
    /// Fails with every mistake in the files that are left to play.
    pub fn new(
        campaign: Campaign,
        choices: CampaignChoices,
        now: SystemTime,
    ) -> std::result::Result<Self, Vec<Mistake>> {
        let progress = read_progress(&campaign, &choices).map_err(|problem| vec![problem])?;
        let start = progress.start();
        let mut mistakes = Vec::new();
        let mut files = Vec::new();
        for step in &campaign.steps {
            let is_left = step.index >= start && choices.last.is_none_or(|last| step.index <= last);
            if !is_left {
                files.push(None);
                continue;
            }
            match read_file(&step.path, now) {
                Ok(file) if matches!(file.content, Content::Step(_)) => files.push(Some(file)),
                Ok(_) => mistakes.push(Mistake {
                    file: step.path.clone(),
                    line: None,
                    place: "format".into(),
                    reason: "is not a campaign step".into(),
                }),
                Err(found) => mistakes.extend(found),
            }
        }
        if !mistakes.is_empty() {
            return Err(mistakes);
        }
        let party = PartyPlan::of_user(choices.user.teams.clone());
        Ok(Self {
            campaign,
            files,
            choices,
            party,
            start,
        })
    }

    /// The steps left for this character, with what is in their files.
    fn left_for(&self, profession: Profession) -> Vec<(&StepFile, &File, &Step)> {
        let chosen = self.campaign.steps_for(profession, self.choices.side);
        let all = self.campaign.steps.iter().zip(&self.files);
        all.filter(|(step, _)| chosen.contains(step))
            .filter_map(
                |(step, file)| match file.as_ref().map(|file| (file, &file.content)) {
                    Some((file, Content::Step(content))) => Some((step, file, content)),
                    _ => None,
                },
            )
            .collect()
    }

    /// The index after this one, or 0 if it was the last.
    fn next_index(&self, index: u32) -> u32 {
        let mut later = self.campaign.steps.iter().map(|step| step.index);
        later.find(|later| *later > index).unwrap_or(0)
    }

    fn note(&self, session: &Session, values: &[(&str, &str)]) {
        let CampaignChoices {
            character,
            progress,
            ..
        } = &self.choices;
        if let Err(error) = progress.set(character, &self.campaign.name, values) {
            session.warn(format!("The progress could not be saved: {error}"));
        }
    }
}

fn read_progress(
    campaign: &Campaign,
    choices: &CampaignChoices,
) -> std::result::Result<Progress, Mistake> {
    let progress = choices.progress.read(&choices.character, &campaign.name);
    progress.map_err(|error| Mistake {
        file: choices.progress.path().to_owned(),
        line: None,
        place: String::new(),
        reason: format!("cannot be read: {error}"),
    })
}

impl gw_core::Bot for CampaignBot {
    // RecordedBots.au3: CampaignPlay
    fn run(&self, session: &Session) -> Result<()> {
        if let Some(last) = self.choices.last.filter(|last| *last < self.start) {
            return Err(Error::Refused(format!(
                "the step to stop after, {last}, comes before the one to go on with, {}",
                self.start
            )));
        }
        let profession = profession(session)?;
        let number = (profession as u32).to_string();
        self.note(session, &[(progress::PROFESSION, &number)]);
        let left = self.left_for(profession);
        self.check_built(session, &left)?;

        watch_dialogs(session)?;
        let user = &self.choices.user;
        let mut consumables = Consumables::new(ALL_BAGS);
        // CampaignStory.au3: CampaignStoryEnterMap
        if user.allowed.summoning_stone {
            consumables = consumables.summoning_stone(Need::Allowed);
        }
        let supplies = Supplies {
            looter: Looter::new(user.loot.clone()),
            consumables,
        };
        let mut player = StepPlayer::new(session, user.districts, &self.party, supplies);
        for (step, file, content) in left {
            if !file.not_built_yet().is_empty() {
                return Err(Error::Refused(format!(
                    "the campaign cannot go on: step {} is not built yet. Play it by hand, then choose the next one",
                    step.label()
                )));
            }
            session.info(format!("Step {}", step.label()));
            let count = content.actions.len();
            // Read now, as a step can end where the next one goes on
            let progress = read_progress(&self.campaign, &self.choices);
            let from = progress
                .ok()
                .and_then(|progress| progress.checkpoint(&step.path, count));
            let save = |reached| {
                let text = progress::checkpoint_text(&step.path, reached, count);
                self.note(session, &[(progress::CHECKPOINT, &text)]);
            };
            // If it fails, the step to go on with stays this one
            player
                .play(content, from, &save)
                .map_err(|error| match error {
                    Error::Stopped | Error::GameClosed => error,
                    Error::Refused(why) => {
                        Error::Refused(format!("step {} failed: {why}", step.label()))
                    }
                    error => Error::Failed(format!("step {} failed: {error}", step.label())),
                })?;
            let next = self.next_index(step.index).to_string();
            self.note(
                session,
                &[
                    (progress::CHECKPOINT, ""),
                    (&progress::key_of(&step.path), &(self.choices.local_time)()),
                    (progress::START, &next),
                ],
            );
        }
        // Also when there was nothing for this character in the last steps
        let next = self.choices.last.map_or(0, |last| self.next_index(last));
        self.note(session, &[(progress::START, &next.to_string())]);
        session.info(match self.choices.last.filter(|_| next != 0) {
            Some(last) => {
                format!("Stopped after step {last}: the campaign goes on with step {next}")
            }
            None => format!("The campaign {} is complete", self.campaign.name),
        });
        Ok(())
    }
}

impl CampaignBot {
    /// Says at the beginning where the campaign will have to stop. Fails if that is at once.
    fn check_built(&self, session: &Session, left: &[(&StepFile, &File, &Step)]) -> Result<()> {
        let mut missing = left
            .iter()
            .map(|(step, file, _)| (step, file.not_built_yet()))
            .filter(|(_, missing)| !missing.is_empty());
        let Some((step, reasons)) = missing.next() else {
            return Ok(());
        };
        for reason in reasons {
            session.warn(reason.to_string());
        }
        let others = missing.count();
        if left
            .first()
            .is_some_and(|(first, ..)| first.path == step.path)
        {
            return Err(Error::Refused(format!(
                "step {} is not built yet. Play it by hand, then choose the next one",
                step.label()
            )));
        }
        session.warn(format!(
            "The campaign will stop before step {}, which is not built yet, as {others} after it",
            step.label()
        ));
        Ok(())
    }
}

/// Without it dialogs are still sent, but a wrong one cannot be replaced.
// CampaignStory.au3: CampaignStoryPlayFile
fn watch_dialogs(session: &Session) -> Result<()> {
    match session.send(Command::WatchDialogs) {
        Err(error @ (Error::Stopped | Error::GameClosed)) => Err(error),
        Err(error) => {
            session.warn(format!(
                "What NPCs offer cannot be read, so wrong dialogs cannot be replaced: {error}"
            ));
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

fn profession(session: &Session) -> Result<Profession> {
    let mut found = None;
    let limit = Duration::from_secs(90);
    session.wait_until(
        "reading the profession",
        limit,
        Duration::from_millis(250),
        || {
            found = session.player()?.primary;
            Ok(found.is_some())
        },
    )?;
    found.ok_or_else(|| Error::Unreadable("the profession of the character".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(name: &str) -> Option<(String, StepFile)> {
        StepFile::parse(Path::new(name))
    }

    #[test]
    fn a_file_name_says_when_and_for_whom_a_step_is() {
        // campaign/README.md and the names in RecordedBots.au3
        let (warrior, luxon) = (Some(Profession::Warrior), Some(Faction::Luxon));
        for (name, campaign, index, profession, side, step) in [
            (
                "0001_Prophecies_All_Leaving Ascalon.json",
                "Prophecies",
                1,
                None,
                None,
                "Leaving Ascalon",
            ),
            (
                "0002_proph_Warrior_Warrior Test.JSON",
                "Prophecies",
                2,
                warrior,
                None,
                "Warrior Test",
            ),
            (
                "40_FACT_luxon-warrior_A_B.json",
                "Factions",
                40,
                warrior,
                luxon,
                "A B",
            ),
            (
                "0007_NF_The Way_All.json",
                "Nightfall",
                7,
                None,
                None,
                "The Way All",
            ),
            ("0009_gwen.json", "EotN", 9, None, None, "Step 9"),
            ("0003_My own_All.json", "My own", 3, None, None, "Step 3"),
        ] {
            let expected = StepFile {
                path: name.into(),
                index,
                profession,
                side,
                name: step.into(),
            };
            assert_eq!(parse(name), Some((campaign.into(), expected)), "{name}");
        }
        for name in [
            "README.md",
            "one_EotN_All_x.json",
            "0001.json",
            "0001__All.json",
            "é.json",
        ] {
            assert_eq!(parse(name), None, "{name}");
        }
    }

    #[test]
    fn each_character_plays_the_file_made_for_it() {
        let names = [
            "0003_X_All_Last.json",
            "0001_X_All_For all.json",
            "0001_X_Kurzick_Side.json",
            "0001_X_Monk_Class.json",
            "0001_X_Monk-Luxon_Both.json",
            "0002_X_Dervish_Only.json",
            "0001_Y_All_Other.json",
        ];
        let campaigns = Campaign::all_of(names.map(PathBuf::from));
        assert_eq!(campaigns.len(), 2);
        let played = |profession, side| -> Vec<&str> {
            let steps = campaigns[0].steps_for(profession, side);
            steps.iter().map(|step| step.name.as_str()).collect()
        };
        let (luxon, kurzick) = (Some(Faction::Luxon), Some(Faction::Kurzick));
        assert_eq!(played(Profession::Monk, luxon), ["Both", "Last"]);
        assert_eq!(played(Profession::Monk, kurzick), ["Class", "Last"]);
        assert_eq!(played(Profession::Warrior, kurzick), ["Side", "Last"]);
        assert_eq!(played(Profession::Warrior, luxon), ["For all", "Last"]);
        assert_eq!(
            played(Profession::Dervish, None),
            ["For all", "Only", "Last"]
        );
    }
}

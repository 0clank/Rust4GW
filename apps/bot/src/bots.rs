//! The bots in the folder `bots` and those of the user: only what their JSON files say.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gw_data::maps;
use gw_json::format::{Play, Story, Team};
use gw_json::teams::Teams;
use gw_json::{Campaign, Content, Mistake, StepFile, read_file};

use crate::builds::Builds;
use crate::steps::{Plan, Route};

/// A bot file, in whatever state it is, or a campaign.
#[derive(Clone, Debug, PartialEq)]
pub struct BotFile {
    /// For a campaign, its name in the folder of its steps: there is no such file.
    pub path: PathBuf,
    pub name: String,
    pub category: String,
    /// Its place in the story, for a mission.
    pub story: Option<Story>,
    pub description: Option<String>,
    /// Average time for a run, if it is known.
    pub duration: Option<Duration>,
    pub start: Option<String>,
    /// It brings the user's own team.
    pub has_own_team: bool,
    /// Each run is recorded, whatever the user has set.
    pub record: bool,
    /// Names of its variants.
    pub variants: Vec<String>,
    /// First those of the bot as it is, then those of each variant. Empty for a campaign.
    pub builds: Vec<Builds>,
    /// The steps, in the same order.
    pub plans: Vec<Plan>,
    /// To show it on a map, if the file says it.
    pub route: Option<Route>,
    pub campaign: Option<Campaign>,
    /// The campaign and the name of its step that plays this mission.
    pub campaign_step: Option<(String, String)>,
    pub state: BotState,
    /// The reasons for the state, if it is not ready.
    pub problems: Vec<Mistake>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotState {
    Ready,
    /// Valid, but this version of the program cannot play all of it.
    NotBuiltYet,
    /// A mission that no bot plays yet.
    Planned,
    /// A mission that a campaign plays, and no bot by itself.
    InCampaign,
    /// Needs the program for Python bots, which is not there.
    Python,
    Mistakes,
}

/// The bots found, sorted for the list, and what went wrong while looking for them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub bots: Vec<BotFile>,
    /// The user's own.
    pub teams: Teams,
    /// Why their file cannot be used.
    pub teams_problem: Option<String>,
    /// Names of the files with loot settings that the user has, sorted.
    pub loot_files: Vec<String>,
    pub problems: Vec<String>,
}

/// The folder that has `bots` in it, and gets `conf`.
pub fn home() -> PathBuf {
    let program = std::env::current_exe().unwrap_or_default();
    home_of(&program, std::env::current_dir().unwrap_or_default())
}

/// The folder of the program, the working directory, or one that the program is inside of: when it was built in the
/// repository, it lies in `target/debug` or `target/release`.
pub fn home_of(program: &Path, here: PathBuf) -> PathBuf {
    let has_bots = |folder: &&Path| folder.join("bots").is_dir();
    let folder = program.parent().unwrap_or(Path::new(""));
    let mut folders = [folder, &here]
        .into_iter()
        .chain(folder.ancestors().skip(1));
    folders
        .find(has_bots)
        .map_or_else(|| here.clone(), Path::to_owned)
}

/// [`find_in`] one folder.
#[cfg(test)]
pub fn find(folder: &Path, now: SystemTime) -> Found {
    find_in(vec![folder.to_owned()], now)
}

/// Reads all bots and campaigns below these folders, also in folders inside. Those that do not exist are left out.
pub fn find_in(folders: Vec<PathBuf>, now: SystemTime) -> Found {
    let mut found = Found::default();
    let mut steps = Vec::new();
    let mut left = folders;
    left.retain(|folder| !matches!(folder.try_exists(), Ok(false)));
    while let Some(folder) = left.pop() {
        let entries = std::fs::read_dir(&folder).and_then(Iterator::collect::<Result<Vec<_>, _>>);
        let entries = match entries {
            Ok(entries) => entries,
            Err(error) => {
                let problem = format!("{} cannot be read: {error}", folder.display());
                found.problems.push(problem);
                continue;
            }
        };
        for entry in entries {
            let path = entry.path();
            // The type of the entry itself, so a link to a folder further up is not followed forever
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                left.push(path);
            } else if path.extension().is_some_and(|end| end == "json") {
                match read(path, now) {
                    Read::Bot(bot) => found.bots.push(*bot),
                    Read::Step(path, problems) => steps.push((path, problems)),
                }
            }
        }
    }
    found.bots.extend(campaigns(steps));
    let order = |bot: &BotFile| {
        let has_mistakes = bot.state == BotState::Mistakes;
        let category = bot.category.to_lowercase();
        // Missions of the story in its order, after those without one
        let names = (category, bot.story, bot.name.to_lowercase());
        (has_mistakes, names, bot.path.clone())
    };
    found.bots.sort_by_key(order);
    found
}

/// The names of the files with loot settings in this folder, without their ending. If it does not exist, there are none.
// BotsHub-GUI.au3: FillConfigurationCombo
pub fn loot_files(folder: &Path) -> Vec<String> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let paths = files.map(|file| file.path());
    let paths = paths.filter(|path| path.extension().is_some_and(|end| end == "json"));
    let mut names: Vec<_> = paths
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// The steps, put together.
fn campaigns(steps: Vec<(PathBuf, Vec<Mistake>)>) -> Vec<BotFile> {
    let paths = steps.iter().map(|(path, _)| path.clone());
    let campaigns = Campaign::all_of(paths).into_iter().map(|campaign| {
        let is_own = |path: &PathBuf| campaign.steps.iter().any(|step| step.path == *path);
        let own = steps.iter().filter(|(path, _)| is_own(path));
        let problems: Vec<_> = own.flat_map(|(_, problems)| problems.clone()).collect();
        let first = campaign.steps.first();
        let folder = first.and_then(|step| step.path.parent());
        BotFile {
            path: folder.unwrap_or(Path::new("")).join(&campaign.name),
            name: campaign.name.clone(),
            category: "Campaign".into(),
            story: None,
            description: None,
            duration: None,
            start: None,
            // CampaignStory.au3: CampaignStoryPlayFile
            has_own_team: true,
            record: false,
            variants: Vec::new(),
            builds: Vec::new(),
            plans: Vec::new(),
            route: None,
            state: match problems.is_empty() {
                true => BotState::Ready,
                false => BotState::Mistakes,
            },
            problems,
            campaign: Some(campaign),
            campaign_step: None,
        }
    });
    campaigns.collect()
}

enum Read {
    Bot(Box<BotFile>),
    /// A step of a campaign, with its mistakes.
    Step(PathBuf, Vec<Mistake>),
}

fn read(path: PathBuf, now: SystemTime) -> Read {
    let file_name = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut bot = BotFile {
        name: file_name.into_owned(),
        category: "With mistakes".into(),
        story: None,
        description: None,
        duration: None,
        start: None,
        has_own_team: false,
        record: false,
        variants: Vec::new(),
        builds: Vec::new(),
        plans: Vec::new(),
        route: None,
        campaign: None,
        campaign_step: None,
        state: BotState::Mistakes,
        problems: Vec::new(),
        path,
    };
    let file = match read_file(&bot.path, now) {
        Ok(file) => file,
        Err(mistakes) if StepFile::parse(&bot.path).is_some() => {
            return Read::Step(bot.path, mistakes);
        }
        Err(mistakes) => {
            bot.problems = mistakes;
            return Read::Bot(Box::new(bot));
        }
    };
    bot.problems = file.not_built_yet();
    bot.state = match bot.problems.is_empty() {
        true => BotState::Ready,
        false => BotState::NotBuiltYet,
    };
    if gw_python::script(&file).is_some() {
        bot.problems = gw_python::not_built_yet(&file);
        if bot.problems.is_empty() {
            bot.state = BotState::Python;
        }
    }
    let start = match file.content {
        Content::Bot(content) => {
            bot.has_own_team = content.party.team == Team::User;
            let variants = content.variants.iter().map(|variant| &variant.bot);
            let folder = bot.path.parent().unwrap_or(Path::new(""));
            let all = [&content].into_iter().map(|bot| &**bot).chain(variants);
            (bot.builds, bot.plans) = all
                .map(|one| (Builds::of(one), Plan::of(one, folder)))
                .unzip();
            bot.route = Route::of(&content);
            bot.record = content.record;
            bot.name = content.name;
            let variants = content.variants.into_iter();
            bot.variants = variants.map(|variant| variant.name).collect();
            bot.category = content.category;
            bot.story = content.story;
            bot.description = content.description;
            bot.duration = Some(content.duration).filter(|duration| !duration.is_zero());
            match content.play {
                Play::Actions(_) | Play::Script(_) => {}
                Play::Planned => {
                    bot.state = BotState::Planned;
                    bot.problems.clear();
                }
                Play::CampaignStep { campaign, step } => {
                    bot.state = BotState::InCampaign;
                    bot.problems.clear();
                    bot.campaign_step = Some((campaign, step));
                }
            }
            content.start
        }
        Content::Step(_) if StepFile::parse(&bot.path).is_some() => {
            return Read::Step(bot.path, Vec::new());
        }
        Content::Step(_) => {
            bot.state = BotState::Mistakes;
            bot.problems = vec![Mistake {
                file: bot.path.clone(),
                line: None,
                place: String::new(),
                reason: "the name of a campaign step has to begin with its number and the campaign, such as \
                    0001_EotN_All_Name.json"
                    .into(),
            }];
            return Read::Bot(Box::new(bot));
        }
    };
    bot.start = start.and_then(maps::display_name).map(str::to_owned);
    Read::Bot(Box::new(bot))
}

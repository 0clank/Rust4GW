//! The bots in the folder `bots`: only what their JSON files say.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use gw_data::maps;
use gw_json::{Content, Mistake, read_file};

/// A bot file, in whatever state it is.
#[derive(Clone, Debug, PartialEq)]
pub struct BotFile {
    pub path: PathBuf,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
    /// Average time for a run.
    pub duration: Option<Duration>,
    pub start: Option<String>,
    pub state: BotState,
    /// The reasons for the state, if it is not ready.
    pub problems: Vec<Mistake>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotState {
    Ready,
    /// Valid, but this version of the program cannot play all of it.
    NotBuiltYet,
    /// Needs the program for Python bots, which is not there.
    Python,
    Mistakes,
}

/// The bots found, sorted for the list, and what went wrong while looking for them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub bots: Vec<BotFile>,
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

/// Reads all bots below `folder`, also in folders inside. If it does not exist, there are none.
pub fn find(folder: &Path, now: SystemTime) -> Found {
    let mut found = Found::default();
    if matches!(folder.try_exists(), Ok(false)) {
        return found;
    }
    let mut left = vec![folder.to_owned()];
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
                found.bots.push(read(path, now));
            }
        }
    }
    let order = |bot: &BotFile| {
        let has_mistakes = bot.state == BotState::Mistakes;
        let names = (bot.category.to_lowercase(), bot.name.to_lowercase());
        (has_mistakes, names, bot.path.clone())
    };
    found.bots.sort_by_key(order);
    found
}

fn read(path: PathBuf, now: SystemTime) -> BotFile {
    let file_name = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut bot = BotFile {
        name: file_name.into_owned(),
        category: "With mistakes".into(),
        description: None,
        duration: None,
        start: None,
        state: BotState::Mistakes,
        problems: Vec::new(),
        path,
    };
    let file = match read_file(&bot.path, now) {
        Ok(file) => file,
        Err(mistakes) => {
            bot.problems = mistakes;
            return bot;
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
            bot.name = content.name;
            bot.category = content.category;
            bot.description = content.description;
            bot.duration = Some(content.duration);
            content.start
        }
        Content::Step(step) => {
            bot.name = step.name.unwrap_or(bot.name);
            bot.category = "Campaign steps".into();
            bot.description = step.note;
            step.start
        }
    };
    bot.start = maps::display_name(start).map(str::to_owned);
    bot
}

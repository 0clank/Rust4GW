//! Lists, shows and checks bots, and saves those of the AI in a folder of their own.

use std::fmt::Write as _;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use gw_json::Content;
use gw_json::format::Play;

type Answer = Result<String, String>;

/// Below the folder `bots`. Nothing is ever written anywhere else.
const OWN: &str = "ai";

pub struct Bots {
    folder: PathBuf,
}

impl Bots {
    pub fn new(home: &Path) -> Self {
        Self {
            folder: home.join("bots"),
        }
    }

    pub fn list(&self) -> Answer {
        let mut files = Vec::new();
        let mut left = vec![self.folder.clone()];
        while let Some(folder) = left.pop() {
            let entries = fs::read_dir(&folder)
                .and_then(Iterator::collect::<Result<Vec<_>, _>>)
                .map_err(|error| format!("{}: {error}", folder.display()))?;
            for entry in entries {
                match entry.file_type() {
                    Ok(kind) if kind.is_dir() => left.push(entry.path()),
                    _ => files.push(entry.path()),
                }
            }
        }
        files.retain(|file| file.extension().is_some_and(|end| end == "json"));
        files.sort();
        let mut out = String::new();
        for file in files {
            let name = file.strip_prefix(&self.folder).unwrap_or(&file);
            let name = name.to_string_lossy().replace('\\', "/");
            let _ = match gw_json::read_file(&file, SystemTime::now()) {
                Ok(read) => match read.content {
                    Content::Bot(bot) => {
                        let kind = match bot.play {
                            Play::Script(_) => ", Python",
                            Play::Actions(_) => "",
                            Play::Planned => ", not built yet",
                            Play::CampaignStep { .. } => ", played by a campaign",
                        };
                        writeln!(out, "{name}: {} ({}{kind})", bot.name, bot.category)
                    }
                    Content::Step(_) => writeln!(out, "{name}: step of a campaign"),
                },
                Err(mistakes) => writeln!(out, "{name}: {} mistakes", mistakes.len()),
            };
        }
        Ok(out)
    }

    /// The text of a bot or of its script.
    pub fn read(&self, path: &str) -> Answer {
        let file = self.folder.join(inside(path)?);
        fs::read_to_string(&file).map_err(|error| format!("{path}: {error}"))
    }

    pub fn check(&self, text: &str) -> Answer {
        match gw_json::read_text(text, Path::new("bot.json"), SystemTime::now()) {
            Ok(file) => {
                let mut missing = file.not_built_yet();
                // Scripts are played by gw-python, not by gw-json
                missing.retain(|mistake| mistake.place != "script");
                if missing.is_empty() {
                    return Ok("No mistakes.".into());
                }
                Err(lines(&missing))
            }
            Err(mistakes) => Err(lines(&mistakes)),
        }
    }

    /// Saves a bot, and its script if it has one, as `bots/ai/NAME.json` and `bots/ai/NAME.py`. An older one of the same name
    /// is replaced.
    pub fn save(&self, name: &str, bot: &str, script: Option<&str>) -> Answer {
        let is_fine = |letter: char| letter.is_ascii_alphanumeric() || "_-".contains(letter);
        if name.is_empty() || name.len() > 60 || !name.chars().all(is_fine) {
            return Err("the name can only have letters, digits, _ and -".into());
        }
        self.check(bot)?;
        let wanted = match gw_json::read_text(bot, Path::new("bot.json"), SystemTime::now()) {
            Ok(file) => match file.content {
                Content::Bot(bot) => match bot.play {
                    Play::Script(script) => Some(script),
                    _ => None,
                },
                Content::Step(_) => return Err("this is a step of a campaign, not a bot".into()),
            },
            Err(mistakes) => return Err(lines(&mistakes)),
        };
        let script_name = format!("{name}.py");
        match (&wanted, script) {
            (Some(wanted), Some(_)) if **wanted == script_name => {}
            (Some(_), Some(_)) => return Err(format!("`script` has to be {script_name:?}")),
            (Some(_), None) => return Err("the text of the script is missing".into()),
            (None, Some(_)) => return Err("the bot has actions, so it has no script".into()),
            (None, None) => {}
        }
        let folder = self.folder.join(OWN);
        let write = || {
            fs::create_dir_all(&folder)?;
            if let Some(script) = script {
                fs::write(folder.join(&script_name), script)?;
            }
            fs::write(folder.join(format!("{name}.json")), bot)
        };
        write().map_err(|error| error.to_string())?;
        let mut out = format!("Saved as {OWN}/{name}.json. The user can start it in the window.");
        if script.is_some() {
            out += " The script was not checked: mistakes in it only show when it runs.";
        }
        Ok(out)
    }
}

fn lines(mistakes: &[gw_json::Mistake]) -> String {
    let lines: Vec<_> = mistakes.iter().map(ToString::to_string).collect();
    lines.join("\n")
}

/// Only files of bots, and nothing outside of their folder.
fn inside(path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(path.replace('\\', "/"));
    let is_inside = path
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    let is_bot = path
        .extension()
        .is_some_and(|end| end == "json" || end == "py");
    match is_inside && is_bot {
        true => Ok(path),
        false => Err("only .json and .py files in the folder of the bots can be read".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOT: &str = r#"{"format": "BotsHub bot", "version": 1, "name": "X", "category": "Farms", "duration": 5,
        "start": "MOUNT_QINKAI", "party": {"team": "keep"}, "actions": [{"do": "wait", "seconds": 1}]}"#;

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("rust4gw-{name}-{}", std::process::id()));
            fs::create_dir_all(folder.join("bots/farms")).unwrap();
            fs::write(folder.join("bots/farms/x.json"), "theirs").unwrap();
            fs::write(folder.join("secret.json"), "secret").unwrap();
            Self(folder)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn only_bots_can_be_read() {
        let home = Home::new("read");
        let bots = Bots::new(&home.0);
        assert_eq!(bots.read("farms/x.json").unwrap(), "theirs");
        let absolute = home.0.join("secret.json");
        for path in [
            "../secret.json",
            "farms/../../secret.json",
            "..\\secret.json",
        ] {
            assert!(bots.read(path).unwrap_err().contains("only"), "{path}");
        }
        assert!(bots.read(&absolute.to_string_lossy()).is_err());
    }

    #[test]
    fn only_bots_without_mistakes_are_saved_and_never_over_those_of_the_user() {
        let home = Home::new("save");
        let bots = Bots::new(&home.0);
        for name in ["../farms/x", "farms/x", "", "a.b"] {
            assert!(bots.save(name, BOT, None).is_err(), "{name}");
        }
        let broken = BOT.replace("MOUNT_QINKAI", "MOUNT_NOWHERE");
        assert!(
            bots.save("x", &broken, None)
                .unwrap_err()
                .contains("MOUNT_NOWHERE")
        );
        assert!(!home.0.join("bots/ai").exists());

        bots.save("x", BOT, None).unwrap();
        let saved = fs::read_to_string(home.0.join("bots/ai/x.json")).unwrap();
        assert_eq!(saved, BOT);
        assert_eq!(bots.read("farms/x.json").unwrap(), "theirs");
    }

    #[test]
    fn a_script_is_saved_under_the_name_that_the_bot_gives_it() {
        let home = Home::new("script");
        let bots = Bots::new(&home.0);
        let bot = BOT.replace(
            r#""actions": [{"do": "wait", "seconds": 1}]"#,
            r#""script": "x.py""#,
        );
        let script = "def run(gw):\n    pass\n";
        let reason = bots.save("x", &bot, None).unwrap_err();
        assert!(reason.contains("text of the script is missing"), "{reason}");
        assert!(bots.save("y", &bot, Some(script)).is_err());
        assert!(bots.save("x", BOT, Some(script)).is_err());
        bots.save("x", &bot, Some(script)).unwrap();
        assert_eq!(bots.read("ai/x.py").unwrap(), script);
    }
}

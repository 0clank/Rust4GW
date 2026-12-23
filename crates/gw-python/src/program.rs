//! Starts the program `gw-python`, passes on the buttons of the user, and makes sure that it ends.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use gw_core::{Control, Error, Level, Result};

use crate::lines::{PATIENCE, Said, Start, Told};

/// The program that plays Python bots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    /// The real one needs none.
    pub arguments: Vec<OsString>,
    /// Time from stop until it is ended by force.
    pub patience: Duration,
}

/// Longest time until the program hears of a button.
const LOOK_AGAIN: Duration = Duration::from_millis(50);

impl Program {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            arguments: Vec::new(),
            patience: PATIENCE,
        }
    }

    /// The program in this folder, if it is there.
    pub fn in_folder(folder: &Path) -> Option<Self> {
        let path = folder.join(format!("gw-python{}", std::env::consts::EXE_SUFFIX));
        path.is_file().then(|| Self::new(path))
    }

    /// Has one run played, and passes on what the program says about it, all but the end. That is the result.
    ///
    /// The program is gone when this returns, whatever happened.
    pub fn play(&self, start: &Start, control: &Control, mut hear: impl FnMut(Said)) -> Result<()> {
        let mut start = start.clone();
        start.is_taken_over = control.is_taken_over();
        start.patience = self.patience;
        let mut is_taken_over = start.is_taken_over;

        let mut running = Running::start(self)?;
        let (send, lines) = mpsc::channel();
        running.read(send);
        running.tell(&Told::Start(start));

        let mut stopped_at = None;
        let mut was_gone = false;
        loop {
            let heard = match lines.recv_timeout(LOOK_AGAIN) {
                // Another program that the script has started can keep the pipe open. What was said last may still be on
                // its way, so it has to be quiet once more
                Err(RecvTimeoutError::Timeout) if was_gone => Err(RecvTimeoutError::Disconnected),
                Err(RecvTimeoutError::Timeout) => {
                    was_gone = running.is_gone();
                    Err(RecvTimeoutError::Timeout)
                }
                heard => heard,
            };
            match heard {
                Ok(Said::Ended(end)) => {
                    running.has_ended = true;
                    return end.into();
                }
                Ok(said) => hear(said),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) if control.is_stopped() => {
                    return Err(Error::Stopped);
                }
                Err(RecvTimeoutError::Disconnected) => return Err(running.crashed()),
            }
            if control.is_taken_over() != is_taken_over {
                is_taken_over = !is_taken_over;
                running.tell(match is_taken_over {
                    true => &Told::TakeOver,
                    false => &Told::Release,
                });
            }
            if !control.is_stopped() {
                continue;
            }
            let stopped_at = *stopped_at.get_or_insert_with(|| {
                running.tell(&Told::Stop);
                Instant::now()
            });
            if stopped_at.elapsed() > self.patience {
                hear(Said::Message {
                    level: Level::Warning,
                    text: "The script did not stop, so it was ended".into(),
                });
                return Err(Error::Stopped);
            }
        }
    }
}

/// Time for the program to leave after it has said its last word.
const LEAVE_LIMIT: Duration = Duration::from_secs(2);

struct Running {
    child: Child,
    input: Option<ChildStdin>,
    /// It has said so. Otherwise it is ended by force.
    has_ended: bool,
}

impl Running {
    fn start(program: &Program) -> Result<Self> {
        let mut command = Command::new(&program.path);
        command
            .args(&program.arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: otherwise a console opens next to the window
            command.creation_flags(0x0800_0000);
        }
        let mut child = command.spawn().map_err(|error| {
            let path = program.path.display();
            Error::Failed(format!("{path} could not be started: {error}"))
        })?;
        Ok(Self {
            input: child.stdin.take(),
            child,
            has_ended: false,
        })
    }

    /// Reads both outputs until they are closed.
    fn read(&mut self, lines: Sender<Said>) {
        let output = self.child.stdout.take();
        let errors = self.child.stderr.take();
        if let Some(errors) = errors {
            // Python itself writes here when it cannot even start
            pass_on(errors, lines.clone(), |text| Said::Message {
                level: Level::Warning,
                text,
            });
        }
        if let Some(output) = output {
            pass_on(output, lines, |text| {
                // A library written in C can write past the module
                serde_json::from_str(&text).unwrap_or(Said::Message {
                    level: Level::Info,
                    text,
                })
            });
        }
    }

    /// If it does not listen any more it has ended, and that is noticed anyway.
    fn tell(&mut self, told: &Told) {
        if let (Some(input), Ok(line)) = (&mut self.input, serde_json::to_string(told)) {
            let _ = writeln!(input, "{line}").and_then(|()| input.flush());
        }
    }

    fn is_gone(&mut self) -> bool {
        !matches!(self.child.try_wait(), Ok(None))
    }

    fn crashed(&mut self) -> Error {
        let how = match self.wait(LEAVE_LIMIT) {
            Some(status) => status.to_string(),
            None => "it closed its output".into(),
        };
        Error::Failed(format!(
            "the program for Python bots ended without a result ({how})"
        ))
    }

    fn wait(&mut self, limit: Duration) -> Option<std::process::ExitStatus> {
        let start = Instant::now();
        loop {
            match self.child.try_wait() {
                Ok(None) if start.elapsed() < limit => thread::sleep(Duration::from_millis(5)),
                Ok(status) => return status,
                Err(_) => return None,
            }
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.input = None;
        if !self.has_ended || self.wait(LEAVE_LIMIT).is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

/// Sends every line on a thread of its own, until the pipe or the channel is closed.
fn pass_on(
    from: impl Read + Send + 'static,
    to: Sender<Said>,
    read: impl Fn(String) -> Said + Send + 'static,
) {
    let mut from = BufReader::new(from);
    let work = move || {
        let mut line = Vec::new();
        while from.read_until(b'\n', &mut line).is_ok_and(|size| size > 0) {
            let text = String::from_utf8_lossy(&line).trim_end().to_owned();
            line.clear();
            if !text.is_empty() && to.send(read(text)).is_err() {
                return;
            }
        }
    };
    if let Err(error) = thread::Builder::new()
        .name("lines of gw-python".into())
        .spawn(work)
    {
        eprintln!("No thread to read what gw-python says: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::{End, Played};
    use gw_api::travel::Districts;
    use gw_core::Difficulty;
    use gw_json::setup::LOOT_FILE;
    use gw_json::{Allowed, GeneralOptions, ItemChoices};

    /// The other side: [`Program`] starts this test program again with only this "test" in it. What it does is in the name
    /// of the bot.
    #[test]
    #[ignore = "only started by the other tests"]
    fn pretends_to_be_the_program() {
        let say = |said: Said| println!("{}", serde_json::to_string(&said).unwrap());
        let mut told = std::io::stdin()
            .lines()
            .map(|line| serde_json::from_str::<Told>(&line.unwrap()).unwrap());
        let Some(Told::Start(start)) = told.next() else {
            panic!("no start");
        };
        // The test runner has begun a line of its own
        println!();
        say(Said::Began);
        match start.bot.to_str().unwrap() {
            "plays" => {
                println!("not from the module");
                say(Said::Waiting);
                say(Said::Ended(End::Failed {
                    reason: "no luck".into(),
                }));
            }
            "crashes" => {
                eprintln!("the reason");
                std::process::exit(7);
            }
            "listens" => {
                for told in told {
                    say(Said::Message {
                        level: Level::Info,
                        text: serde_json::to_string(&told).unwrap(),
                    });
                    if told == Told::Stop {
                        break;
                    }
                }
                say(Said::Ended(End::Stopped));
            }
            "ignores" => loop {
                thread::sleep(Duration::from_secs(1));
            },
            other => panic!("{other}"),
        }
        // Without what the test runner says at the end
        std::process::exit(0);
    }

    fn program() -> Program {
        let name = "program::tests::pretends_to_be_the_program";
        let arguments = ["--ignored", "--exact", name, "--nocapture"];
        Program {
            path: std::env::current_exe().unwrap(),
            arguments: arguments.map(OsString::from).to_vec(),
            patience: Duration::from_millis(200),
        }
    }

    fn start(bot: &str) -> Start {
        Start {
            bot: bot.into(),
            game: Played::Simulated,
            client: 1,
            districts: Districts::Any,
            mode: Difficulty::Normal,
            conf: "conf".into(),
            allowed: Allowed::default(),
            general: GeneralOptions::default(),
            items: ItemChoices::default(),
            loot_file: LOOT_FILE.into(),
            variant: None,
            own_team: false,
            is_taken_over: false,
            patience: PATIENCE,
        }
    }

    /// What was said, and the result.
    fn play(bot: &str, control: &Control, mut hear: impl FnMut(&Said)) -> (Vec<Said>, Result<()>) {
        let mut heard = Vec::new();
        let result = program().play(&start(bot), control, |said| {
            hear(&said);
            heard.push(said);
        });
        // The test runner of the other side writes too
        let is_runner = |text: &str| text.starts_with("running 1") || text.starts_with("test ");
        heard.retain(|said| !matches!(said, Said::Message { text, .. } if is_runner(text)));
        (heard, result)
    }

    fn message(level: Level, text: &str) -> Said {
        let text = text.into();
        Said::Message { level, text }
    }

    #[test]
    fn passes_on_everything_in_order_and_gives_the_result() {
        let (heard, result) = play("plays", &Control::new(), |_| {});
        let noise = message(Level::Info, "not from the module");
        assert_eq!(heard, [Said::Began, noise, Said::Waiting]);
        assert_eq!(result, Err(Error::Failed("no luck".into())));
    }

    #[test]
    fn passes_on_the_buttons() {
        let control = Control::new();
        let (heard, result) = play("listens", &control, |said| {
            let Said::Message { text, .. } = said else {
                return control.take_over();
            };
            match &**text {
                r#"{"do":"take_over"}"# => control.release(),
                r#"{"do":"release"}"# => control.stop(),
                _ => {}
            }
        });
        let texts = heard.iter().skip(1).map(|said| match said {
            Said::Message { text, .. } => text.as_str(),
            other => panic!("{other:?}"),
        });
        let expected = [
            r#"{"do":"take_over"}"#,
            r#"{"do":"release"}"#,
            r#"{"do":"stop"}"#,
        ];
        assert_eq!(texts.collect::<Vec<_>>(), expected);
        assert_eq!(result, Err(Error::Stopped));
    }

    #[test]
    fn a_program_that_ignores_stop_is_ended() {
        let control = Control::new();
        let (heard, result) = play("ignores", &control, |_| control.stop());
        let warning = message(Level::Warning, "The script did not stop, so it was ended");
        assert_eq!(heard, [Said::Began, warning]);
        assert_eq!(result, Err(Error::Stopped));
    }

    #[test]
    fn a_program_that_crashes_is_an_error_and_not_an_end() {
        let (heard, result) = play("crashes", &Control::new(), |_| {});
        assert!(
            heard.contains(&message(Level::Warning, "the reason")),
            "{heard:?}"
        );
        let error = result.unwrap_err().to_string();
        assert!(
            error.contains("without a result") && error.contains('7'),
            "{error}"
        );
    }

    #[test]
    fn a_program_that_cannot_be_started_is_an_error() {
        let program = Program::new("no/such/program".into());
        let result = program.play(&start("x"), &Control::new(), |_| {});
        let error = result.unwrap_err().to_string();
        assert!(error.contains("could not be started"), "{error}");
    }
}

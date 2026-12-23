//! The program itself, as the window starts it. In real time, so the scripts are short.

// clippy.toml allows it only inside of the test functions
#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::{env, fs, process, thread};

use gw_api::travel::Districts;
use gw_core::{ClientId, Control, Difficulty, Error, Result};
use gw_json::Choices;
use gw_python::{Played, Program, Said, Start, Told};

/// A bot in the outpost where the simulated game starts, so that nothing has to be waited for.
struct Bot(PathBuf);

impl Bot {
    fn new(script: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("gw-python-program-{}-{number}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("test.py"), script).unwrap();
        let text = r#"{"format": "BotsHub bot", "version": 1, "name": "Test", "category": "Test", "duration": 1,
            "start": "ASPENWOOD_GATE_LUXON", "party": {"team": "keep"}, "fight": {"loot": false, "chests": false},
            "script": "test.py"}"#;
        fs::write(folder.join("test.json"), text).unwrap();
        Self(folder)
    }

    fn start(&self) -> Start {
        let choices = Choices {
            districts: Districts::Any,
            mode: Difficulty::Normal,
        };
        let bot = self.0.join("test.json");
        Start::new(bot, Played::Simulated, ClientId(1), choices)
    }
}

impl Drop for Bot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const PROGRAM: &str = env!("CARGO_BIN_EXE_gw-python");

/// Presses stop once the script has printed "stop me".
fn play(script: &str) -> (Vec<String>, Result<()>) {
    let program = Program {
        patience: Duration::from_millis(300),
        ..Program::new(PROGRAM.into())
    };
    let control = Control::new();
    let mut texts = Vec::new();
    let result = program.play(&Bot::new(script).start(), &control, |said| {
        if let Said::Message { text, .. } = said {
            if text == "stop me" {
                control.stop();
            }
            texts.push(text);
        }
    });
    (texts, result)
}

#[test]
fn plays_a_script_to_its_end() {
    let (texts, result) = play("def run(gw):\n    print(gw.map.name())\n");
    assert_eq!(texts, ["Aspenwood Gate Luxon"]);
    assert_eq!(result, Ok(()));
}

#[test]
fn stops_a_script_that_waits() {
    let (texts, result) = play("def run(gw):\n    print('stop me')\n    gw.sleep(50)\n");
    // It has stopped by itself
    assert_eq!(texts, ["stop me"]);
    assert_eq!(result, Err(Error::Stopped));
}

#[test]
fn ends_a_script_that_never_calls_the_module() {
    let (texts, result) = play("def run(gw):\n    print('stop me')\n    while True: pass\n");
    assert_eq!(texts[1], "The script did not stop, so it was ended");
    assert_eq!(result, Err(Error::Stopped));
}

#[test]
fn a_script_that_crashes_python_is_an_error() {
    let (_, result) = play("import os\n\ndef run(gw):\n    os._exit(3)\n");
    let error = result.unwrap_err().to_string();
    assert!(error.contains("ended without a result"), "{error}");
}

/// Plays without [`Program`], until this script has printed something.
fn begin(bot: &Bot) -> Child {
    let mut child = Command::new(PROGRAM)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut start = bot.start();
    start.patience = Duration::from_millis(300);
    let line = serde_json::to_string(&Told::Start(start)).unwrap();
    writeln!(child.stdin.as_mut().unwrap(), "{line}").unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("ready") {
        line.clear();
        assert!(output.read_line(&mut line).unwrap() > 0, "it has ended");
    }
    child
}

#[test]
fn ends_when_the_window_is_gone() {
    for script in [
        "def run(gw):\n    print('ready')\n    gw.sleep(50)\n",
        "def run(gw):\n    print('ready')\n    while True: pass\n",
    ] {
        let bot = Bot::new(script);
        let mut child = begin(&bot);
        drop(child.stdin.take());
        let limit = Instant::now() + Duration::from_secs(10);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() > limit {
                child.kill().unwrap();
                panic!("it still runs: {script}");
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

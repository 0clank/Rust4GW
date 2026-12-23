//! Python: starting it, reading the script, calling it, and what went wrong in it.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex, Once, PoisonError};

use gw_core::{Error, Level, MapId, Result};
use gw_python::lines::Said;
use pyo3::exceptions::{PyBaseException, PySyntaxError, PySystemExit};
use pyo3::prelude::*;

use crate::module::{self, Play, Tell, gw};

/// Starts Python, once. [`Script::enter`] does it too.
///
/// On Windows this hangs as long as another thread waits for a line of the standard input: Python looks at the same input
/// when it starts, and gets no answer until a line has come.
pub fn start_python() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        pyo3::append_to_inittab!(gw);
        Python::initialize();
    });
}

/// What a script says about itself.
pub struct Loaded {
    /// Its function `run`.
    pub run: Py<PyAny>,
    /// `STAY_IN`: the run begins in this outpost if the player is there already.
    pub stay_in: Option<MapId>,
}

/// A script while it has the game. Only one at a time.
pub struct Script {
    play: Rc<Play>,
    say: Tell,
    outputs: Vec<Py<Output>>,
}

impl Script {
    /// Starts Python, and gives this game to the module `gw` on this thread.
    pub fn enter(play: Rc<Play>, say: Tell) -> Result<Self> {
        start_python();
        module::set_play(Some(Rc::clone(&play)));
        let mut script = Self {
            play,
            say,
            outputs: Vec::new(),
        };
        let prepared = Python::attach(|py| script.prepare(py));
        prepared.map_err(|error| Error::Failed(format!("Python is not complete: {error}")))?;
        Ok(script)
    }

    /// What a script prints goes to the log: the standard output belongs to the window.
    fn prepare(&mut self, py: Python) -> PyResult<()> {
        let sys = py.import("sys")?;
        for (name, level) in [("stdout", Level::Info), ("stderr", Level::Warning)] {
            let output = Output {
                say: Arc::clone(&self.say),
                level,
                line: Mutex::default(),
            };
            let output = Py::new(py, output)?;
            sys.setattr(name, output.clone_ref(py))?;
            self.outputs.push(output);
        }
        // Nothing is left behind in the folder of the bots
        sys.setattr("dont_write_bytecode", true)
    }

    /// Reads the script. What stands outside of its functions is done now.
    pub fn load(&self, path: &Path) -> Result<Loaded> {
        self.guarded(path, |py| {
            if let Some(folder) = path.parent() {
                // For other files next to it
                let paths = py.import("sys")?.getattr("path")?;
                // As a text: Python does not look in anything else
                let folder = folder.as_os_str();
                if !paths.contains(folder)? {
                    paths.call_method1("insert", (0, folder))?;
                }
            }
            // As described for `importlib`: "Importing a source file directly"
            const NAME: &str = "gw_script";
            let tools = py.import("importlib.util")?;
            let spec = tools.call_method1("spec_from_file_location", (NAME, path))?;
            let script = tools.call_method1("module_from_spec", (&spec,))?;
            py.import("sys")?
                .getattr("modules")?
                .set_item(NAME, &script)?;
            spec.getattr("loader")?
                .call_method1("exec_module", (&script,))?;
            let Some(run) = script.getattr_opt("run")? else {
                return Ok(None);
            };
            let stay_in = match script.getattr_opt("STAY_IN")? {
                Some(outpost) => Some(outpost.extract::<module::Map>()?.0),
                None => None,
            };
            let run = run.unbind();
            Ok(Some(Loaded { run, stay_in }))
        })?
        .ok_or_else(|| {
            let name = file_name(path);
            Error::Failed(format!("{name} has no function run(gw)"))
        })
    }

    /// One run. Ends with what ended the run, even if the script has ignored it.
    pub fn call(&self, path: &Path, run: &Py<PyAny>) -> Result<()> {
        self.guarded(path, |py| {
            run.call1(py, (py.import("gw")?,))?;
            Ok(())
        })
    }

    fn guarded<T>(&self, path: &Path, work: impl FnOnce(Python) -> PyResult<T>) -> Result<T> {
        Python::attach(|py| {
            let result = work(py);
            for output in &self.outputs {
                output.get().end_line();
            }
            if let Some(error) = self.play.over() {
                return Err(error);
            }
            result.map_err(|error| self.explain(py, &error, path))
        })
    }

    /// What went wrong and where in the script. The whole way there goes to the log.
    fn explain(&self, py: Python, error: &PyErr, path: &Path) -> Error {
        let is_from_game = error.is_instance_of::<module::Error>(py);
        if error.is_instance_of::<PySystemExit>(py) {
            return Error::Failed(format!("the script ended itself: {error}"));
        }
        if error.is_instance_of::<module::Refused>(py) {
            return Error::Refused(error.value(py).to_string());
        }
        let mut reason = match is_from_game {
            true => error.value(py).to_string(),
            false => error.to_string(),
        };
        if let Some((file, line)) = place(py, error, path) {
            reason = format!("{reason} ({}, line {line})", file_name(&file));
        }
        let trace = py
            .import("traceback")
            .and_then(|traceback| traceback.call_method1("format_exception", (error.value(py),)))
            .and_then(|lines| lines.extract::<Vec<String>>());
        if let (Ok(trace), false) = (trace, is_from_game) {
            (self.say)(Said::Message {
                level: Level::Error,
                text: trace.concat().trim_end().to_owned(),
            });
        }
        Error::Failed(reason)
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        module::set_play(None);
    }
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// File and line of an error: the last one in the script itself, as that is where its author has to look.
fn place(py: Python, error: &PyErr, script: &Path) -> Option<(PathBuf, u32)> {
    let value: &Bound<PyBaseException> = error.value(py);
    if error.is_instance_of::<PySyntaxError>(py) {
        let file = value.getattr("filename").ok()?.extract().ok()?;
        return Some((file, value.getattr("lineno").ok()?.extract().ok()?));
    }
    let frames = py
        .import("traceback")
        .ok()?
        .call_method1("extract_tb", (error.traceback(py)?,))
        .ok()?;
    let mut places: Vec<(PathBuf, u32)> = Vec::new();
    for frame in frames.try_iter().ok()?.flatten() {
        let file = frame.getattr("filename").ok()?.extract().ok()?;
        places.push((file, frame.getattr("lineno").ok()?.extract().ok()?));
    }
    let in_script = places.iter().rposition(|(file, _)| file == script);
    match in_script {
        Some(index) => places.into_iter().nth(index),
        None => places.pop(),
    }
}

/// `sys.stdout` and `sys.stderr` of the script: every line becomes a message.
#[pyclass(frozen)]
struct Output {
    say: Tell,
    level: Level,
    line: Mutex<String>,
}

#[pymethods]
impl Output {
    fn write(&self, text: &str) -> usize {
        let mut line = self.line.lock().unwrap_or_else(PoisonError::into_inner);
        line.push_str(text);
        while let Some(end) = line.find('\n') {
            let rest = line.split_off(end + 1);
            self.say(&std::mem::replace(&mut *line, rest));
        }
        text.chars().count()
    }

    fn flush(&self) {}
}

impl Output {
    /// What was printed without an end of the line.
    fn end_line(&self) {
        let mut line = self.line.lock().unwrap_or_else(PoisonError::into_inner);
        self.say(&std::mem::take(&mut *line));
    }

    fn say(&self, line: &str) {
        let text = line.trim_end();
        if !text.is_empty() {
            (self.say)(Said::Message {
                level: self.level,
                text: text.to_owned(),
            });
        }
    }
}

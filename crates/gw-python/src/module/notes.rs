//! `gw.notes`: small files in which scripts keep what they have learned for later runs.

use std::path::{Path, PathBuf};
use std::{fs, io, process};

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::{enter, with};

/// The folder for notes in the user's folder `conf`, which is never part of the repository. The simulated game has one of its
/// own, so that its made-up maps do not get mixed up with the real ones.
pub fn folder(conf: &Path, is_simulated: bool) -> PathBuf {
    let folder = conf.join("notes");
    match is_simulated {
        true => folder.join("simulated"),
        false => folder,
    }
}

/// More than this is no note.
const LARGEST: usize = 1 << 20;

/// A name that is a good file name on every computer.
struct Name(String);

impl FromPyObject<'_, '_> for Name {
    type Error = PyErr;

    fn extract(value: Borrowed<'_, '_, PyAny>) -> PyResult<Self> {
        let name = value.extract::<String>()?;
        let is_good = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        if (1..=40).contains(&name.len()) && name.chars().all(is_good) {
            Ok(Self(name))
        } else {
            Err(PyValueError::new_err(format!(
                "the name of a note has up to 40 of the letters a to z, digits and _, unlike {name:?}"
            )))
        }
    }
}

/// Beside the file first, so that it is never half written.
fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let beside = path.with_extension(format!("{}.tmp", process::id()));
    let written = fs::write(&beside, text).and_then(|()| fs::rename(&beside, path));
    if written.is_err() {
        // It may not even be there
        let _ = fs::remove_file(&beside);
    }
    written
}

/// Files with what scripts have learned.
#[pymodule(submodule)]
pub mod notes {
    use super::*;

    /// What was saved under this name, by this script or another one. `default` if there is nothing yet. Raises Error if the
    /// file cannot be read, for example after a mistake in it.
    #[pyfunction]
    #[pyo3(signature = (name, default = None))]
    fn load(py: Python, name: Name, default: Option<Py<PyAny>>) -> PyResult<Py<PyAny>> {
        let path = enter()?.notes.join(format!("{}.json", name.0));
        let text = match fs::read_to_string(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(default.unwrap_or_else(|| py.None()));
            }
            read => read.map_err(|error| error.to_string()),
        };
        let read = text.and_then(|text| {
            let value = py
                .import("json")
                .and_then(|json| json.call_method1("loads", (text,)));
            value.map_err(|error| error.to_string())
        });
        read.map(Bound::unbind).or_else(|why| {
            with(|_| {
                Err(gw_core::Error::Failed(format!(
                    "the note {} cannot be read: {why}. Correct it or remove it",
                    path.display()
                )))
            })
        })
    }

    /// Saves lists, dicts, texts, numbers, True, False and None under this name for later runs, in place of what was there.
    #[pyfunction]
    fn save(py: Python, name: Name, value: Bound<PyAny>) -> PyResult<()> {
        let text: String = py
            .import("json")?
            .call_method1("dumps", (value,))?
            .extract()?;
        if text.len() > LARGEST {
            return Err(PyValueError::new_err(format!(
                "{} letters are too many for a note",
                text.len()
            )));
        }
        with(|play| {
            let path = play.notes.join(format!("{}.json", name.0));
            write(&path, &text).map_err(|error| {
                let path = path.display();
                gw_core::Error::Failed(format!("the note {path} cannot be saved: {error}"))
            })
        })
    }
}

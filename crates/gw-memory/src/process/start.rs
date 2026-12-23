//! Starts a game client on Windows.

use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use windows_sys::Win32::Foundation::{
    ERROR_ELEVATION_REQUIRED, ERROR_SHARING_VIOLATION, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CreateProcessW, PROCESS_INFORMATION, ResumeThread, STARTUPINFOW,
    TerminateProcess, WaitForSingleObject,
};

use gw_core::Login;

use super::client::{Process, failed, is, running};
use super::login::{arguments, prepare};
use super::second::allow_second;
use crate::MemoryError;

const STEAM: &str = "steam.exe";

/// A copy that finds another one ends within 4 seconds.
const LOOK: u32 = 8_000;

/// Starts the game with this program, next to other clients that run. Gives its process ID.
///
/// Waits a few seconds to see whether the game stays open. If something goes wrong before the game has run, the new process is
/// ended. Other clients are never touched.
pub fn start(program: &Path, login: Login) -> Result<u32, MemoryError> {
    let folder = program
        .parent()
        .filter(|_| program.is_file())
        .ok_or_else(|| MemoryError::Other(format!("there is no program {}", program.display())))?;
    if is_in_use(&folder.join("Gw.dat")) {
        return Err(MemoryError::Other(format!(
            "a client from {} is open already, and each one needs a folder of its own",
            folder.display()
        )));
    }
    if login == Login::Steam && running(STEAM)?.is_empty() {
        return Err(MemoryError::Other(
            "Steam is not running. Start it and sign in with the account of this game".to_owned(),
        ));
    }
    prepare(folder, login).map_err(|error| {
        failed(
            "the file steam_appid.txt in the folder of the game could not be changed",
            &error,
        )
    })?;
    let new = NewProcess::create(program, folder, arguments(login))?;
    let process = Process::open_new(new.id)?;
    allow_second(&process)?;
    new.run()
}

/// Whether another program has this file open. Closes it again at once.
fn is_in_use(file: &Path) -> bool {
    let opened = OpenOptions::new().read(true).share_mode(0).open(file);
    opened.is_err_and(|error| is(&error, ERROR_SHARING_VIOLATION))
}

/// A process that has not run yet. It is ended if it is dropped before it runs.
struct NewProcess {
    process: OwnedHandle,
    thread: OwnedHandle,
    id: u32,
    runs: bool,
}

impl NewProcess {
    fn create(program: &Path, folder: &Path, arguments: &str) -> Result<Self, MemoryError> {
        let name = wide(program.as_os_str());
        let folder = wide(folder.as_os_str());
        // The first word is the program itself. Windows may write into this text
        let mut line = Vec::from([u16::from(b'"')]);
        line.extend(program.as_os_str().encode_wide());
        line.push(u16::from(b'"'));
        line.extend(arguments.encode_utf16().chain([0]));
        let startup = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut new = PROCESS_INFORMATION::default();
        // SAFETY: all texts end with 0 and live until the call is over, the line can be written, `startup` states its size, and
        // `new` is valid for the answer. The others may be null.
        let done = unsafe {
            CreateProcessW(
                name.as_ptr(),
                line.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                CREATE_SUSPENDED,
                std::ptr::null(),
                folder.as_ptr(),
                &raw const startup,
                &raw mut new,
            )
        };
        if done == 0 {
            let error = io::Error::last_os_error();
            return Err(match is(&error, ERROR_ELEVATION_REQUIRED) {
                true => MemoryError::Other(
                    "Windows only starts this game with administrator rights: start Rust4GW as administrator"
                        .to_owned(),
                ),
                false => failed("could not start the game", &error),
            });
        }
        // SAFETY: both handles were just opened and belong to nobody else.
        let (process, thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(new.hProcess),
                OwnedHandle::from_raw_handle(new.hThread),
            )
        };
        Ok(Self {
            process,
            thread,
            id: new.dwProcessId,
            runs: false,
        })
    }

    fn run(mut self) -> Result<u32, MemoryError> {
        // SAFETY: the handle is that of the first thread, with all rights.
        if unsafe { ResumeThread(self.thread.as_raw_handle()) } == u32::MAX {
            let error = io::Error::last_os_error();
            return Err(failed("could not let the game run", &error));
        }
        self.runs = true;
        // SAFETY: the handle is open with all rights.
        let ended = unsafe { WaitForSingleObject(self.process.as_raw_handle(), LOOK) };
        if ended == WAIT_OBJECT_0 {
            return Err(MemoryError::Other(
                "the game has closed itself again. An old copy, such as the one in the folder of Steam, only hands over to the \
                 installed game: add the Gw.exe of that one instead. If it was updating itself, wait and start it once more"
                    .to_owned(),
            ));
        }
        Ok(self.id)
    }
}

impl Drop for NewProcess {
    fn drop(&mut self) {
        if !self.runs {
            // SAFETY: the handle is that of the process made here, with all rights. Nothing of it has run.
            unsafe { TerminateProcess(self.process.as_raw_handle(), 1) };
        }
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_is_not_the_game_never_runs() {
        let folder = std::env::var("SystemRoot").unwrap();
        let program = Path::new(&folder).join("SysWOW64\\cmd.exe");
        let new = NewProcess::create(&program, Path::new(&folder), "").unwrap();
        let process = Process::open_new(new.id).unwrap();
        assert!(allow_second(&process).is_err());
        drop(new);
        // Windows needs a moment to end it
        let start = std::time::Instant::now();
        while process.is_running() {
            assert!(start.elapsed().as_secs() < 10, "it is still there");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn a_folder_that_is_used_by_another_client_is_refused() {
        let folder = std::env::temp_dir().join(format!("rust4gw-start-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // No program that could run, so that nothing is started in any case
        let program = folder.join("Gw.exe");
        std::fs::write(&program, "").unwrap();
        let data = folder.join("Gw.dat");
        std::fs::write(&data, "").unwrap();
        assert!(!is_in_use(&data));
        let open = std::fs::File::open(&data).unwrap();
        let error = super::start(&program, Login::Normal).unwrap_err();
        assert!(error.to_string().contains("open already"), "{error}");
        drop(open);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_missing_program_is_named() {
        let error = super::start(Path::new("C:\\nowhere\\Gw.exe"), Login::Normal).unwrap_err();
        assert!(error.to_string().contains("nowhere"), "{error}");
    }
}

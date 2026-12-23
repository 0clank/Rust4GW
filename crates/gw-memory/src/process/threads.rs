//! Stops the game for the moment in which its code is changed.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, WAIT_OBJECT_0};
use windows_sys::Win32::System::Diagnostics::Debug::{
    WOW64_CONTEXT, WOW64_CONTEXT_CONTROL, Wow64GetThreadContext,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    GetProcessIdOfThread, OpenThread, ResumeThread, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION,
    THREAD_SUSPEND_RESUME, THREAD_SYNCHRONIZE, WaitForSingleObject, Wow64SuspendThread,
};

use super::client::{at_end, failed, is, not_opened, snapshot};
use crate::MemoryError;
use crate::inject::Paused;

/// How often the list of threads is read again to find new ones. A second time is enough unless the game just starts some.
const ROUNDS: u32 = 10;

/// The stopped threads of the game. All of them run on when this is dropped.
pub(super) struct PausedThreads {
    threads: Vec<(u32, OwnedHandle)>,
}

impl PausedThreads {
    /// Stops all threads of a process, also those that begin meanwhile.
    pub fn new(process: u32) -> Result<Self, MemoryError> {
        // From the first thread on this lets them run again, also if a later one fails
        let mut paused = Self {
            threads: Vec::new(),
        };
        let mut problem = None;
        for _ in 0..ROUNDS {
            let before = paused.threads.len();
            problem = None;
            for id in threads_of(process)? {
                if paused.threads.iter().any(|(known, _)| *known == id) {
                    continue;
                }
                let Some(thread) = open(id, process)? else {
                    continue;
                };
                // SAFETY: the handle is open with the right to stop the thread.
                if unsafe { Wow64SuspendThread(thread.as_raw_handle()) } != u32::MAX {
                    paused.threads.push((id, thread));
                } else {
                    let error = io::Error::last_os_error();
                    // One that is just ending cannot be stopped, and is gone in the next round
                    if !has_ended(&thread) {
                        problem = Some(failed("could not stop the game", &error));
                    }
                }
            }
            if problem.is_none() && paused.threads.len() == before {
                return if before == 0 {
                    Err(MemoryError::ProcessClosed)
                } else {
                    Ok(paused)
                };
            }
        }
        Err(problem.unwrap_or_else(|| {
            MemoryError::Other("could not stop the game: it keeps starting threads".to_owned())
        }))
    }
}

impl Paused for PausedThreads {
    // A stop only takes full effect when the state of the thread is asked for, so all of them are asked
    fn instruction_pointers(&self) -> Result<Vec<u32>, MemoryError> {
        let mut pointers = Vec::with_capacity(self.threads.len());
        for (_, thread) in &self.threads {
            let mut context = WOW64_CONTEXT {
                ContextFlags: WOW64_CONTEXT_CONTROL,
                ..Default::default()
            };
            // SAFETY: the handle is open with the right to read the state of the thread, which is stopped. `context` is valid
            // and says which part of it is wanted.
            let done = unsafe { Wow64GetThreadContext(thread.as_raw_handle(), &raw mut context) };
            if done != 0 {
                pointers.push(context.Eip);
            } else {
                let error = io::Error::last_os_error();
                if !has_ended(thread) {
                    return Err(failed("could not see where the game is", &error));
                }
            }
        }
        Ok(pointers)
    }
}

impl Drop for PausedThreads {
    fn drop(&mut self) {
        for (_, thread) in &self.threads {
            // SAFETY: the handle is open with the right to let the thread run, and it was stopped exactly once. This only
            // fails for a thread that has ended.
            unsafe { ResumeThread(thread.as_raw_handle()) };
        }
    }
}

fn threads_of(process: u32) -> Result<Vec<u32>, MemoryError> {
    let not_listed = |error| failed("could not list the threads of the game", &error);
    // The list is always that of all processes
    let snapshot = snapshot(TH32CS_SNAPTHREAD, 0).map_err(not_listed)?;
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut threads = Vec::new();
    // SAFETY: the snapshot is open, and `entry` is a valid entry that states its size.
    let mut more = unsafe { Thread32First(snapshot.as_raw_handle(), &raw mut entry) };
    while more != 0 {
        if entry.th32OwnerProcessID == process {
            threads.push(entry.th32ThreadID);
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snapshot.as_raw_handle(), &raw mut entry) };
    }
    at_end().map_err(not_listed)?;
    Ok(threads)
}

/// `None` if the thread has ended since the list was made.
fn open(id: u32, process: u32) -> Result<Option<OwnedHandle>, MemoryError> {
    let rights =
        THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION | THREAD_SYNCHRONIZE;
    // SAFETY: takes no pointers.
    let handle = unsafe { OpenThread(rights, 0, id) };
    if handle.is_null() {
        let error = io::Error::last_os_error();
        return if is(&error, ERROR_INVALID_PARAMETER) {
            Ok(None)
        } else {
            Err(not_opened(&error))
        };
    }
    // SAFETY: the handle was just opened and belongs to nobody else.
    let thread = unsafe { OwnedHandle::from_raw_handle(handle) };
    // The system may have given the ID to a thread of another program meanwhile, which must not be stopped.
    // SAFETY: the handle is open with the right to query.
    let owner = unsafe { GetProcessIdOfThread(thread.as_raw_handle()) };
    Ok((owner == process).then_some(thread))
}

fn has_ended(thread: &OwnedHandle) -> bool {
    // SAFETY: the handle is open with the right to wait. With a time of 0 this returns at once.
    unsafe { WaitForSingleObject(thread.as_raw_handle(), 0) == WAIT_OBJECT_0 }
}

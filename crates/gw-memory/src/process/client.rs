//! Game clients on Windows.

use std::ffi::c_void;
use std::io;
use std::ops::Range;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_BAD_LENGTH, ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEMORY_BASIC_INFORMATION, VirtualQueryEx};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_VM_READ,
    WaitForSingleObject,
};

use super::Regions;
use super::regions::{Region, readable_regions, readable_size};
use crate::{Memory, MemoryError};

/// The file name of the game, in any case.
// GWA2_Assembly.au3: ScanAndUpdateGameClients
const PROGRAM: &str = "gw.exe";

/// Milliseconds since Windows started. The game measures recharge times by it.
// GWA2.au3: GetSkillTimer
pub fn tick_count() -> u32 {
    // SAFETY: takes nothing and only reads a clock
    unsafe { GetTickCount() }
}

/// The process IDs of all running game clients.
pub fn list() -> Result<Vec<u32>, MemoryError> {
    let snapshot = snapshot(TH32CS_SNAPPROCESS, 0)
        .map_err(|error| failed("could not list the running programs", &error))?;
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut clients = Vec::new();
    // SAFETY: the snapshot is open, and `entry` is a valid entry that states its size.
    let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle(), &raw mut entry) };
    while more != 0 {
        if is_program(&entry.szExeFile) {
            clients.push(entry.th32ProcessID);
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &raw mut entry) };
    }
    at_end().map_err(|error| failed("could not list the running programs", &error))?;
    Ok(clients)
}

/// An open game client. It can be read, not modified.
#[derive(Debug)]
pub struct Process {
    handle: OwnedHandle,
    id: u32,
    module_base: u32,
}

impl Process {
    /// Opens the client with this process ID, with the right to read only.
    pub fn open(id: u32) -> Result<Self, MemoryError> {
        let rights = PROCESS_VM_READ | PROCESS_QUERY_INFORMATION | PROCESS_SYNCHRONIZE;
        // SAFETY: takes no pointers.
        let handle = unsafe { OpenProcess(rights, 0, id) };
        if handle.is_null() {
            let error = io::Error::last_os_error();
            return Err(if is(&error, ERROR_INVALID_PARAMETER) {
                // There is no process with this ID
                MemoryError::ProcessClosed
            } else {
                not_opened(&error)
            });
        }
        // SAFETY: the handle was just opened and belongs to nobody else.
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        // While the handle is open, the system does not give the ID to another process
        match module_base(id) {
            Ok(module_base) => Ok(Self {
                handle,
                id,
                module_base,
            }),
            Err(_) if !is_running(&handle) => Err(MemoryError::ProcessClosed),
            Err(error) => Err(error),
        }
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    /// Where the program `Gw.exe` was loaded.
    pub fn module_base(&self) -> u32 {
        self.module_base
    }

    pub fn is_running(&self) -> bool {
        is_running(&self.handle)
    }

    /// The region from the page of `address` on.
    fn query(&self, address: u32) -> Option<Region> {
        let mut information = MEMORY_BASIC_INFORMATION::default();
        // SAFETY: the handle is open with the right to query. The address is only looked up, and `information` has the size
        // that is given.
        let size = unsafe {
            VirtualQueryEx(
                self.raw(),
                pointer(address),
                &raw mut information,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        (size != 0).then_some(Region {
            start: information.BaseAddress as usize as u64,
            size: information.RegionSize as u64,
            committed: information.State == MEM_COMMIT,
            protection: information.Protect,
        })
    }

    fn raw(&self) -> HANDLE {
        self.handle.as_raw_handle()
    }
}

impl Memory for Process {
    // `ReadProcessMemory` reads all or nothing, so what can be read is asked first. That also keeps it away from guarded pages.
    fn read_some(&self, address: u32, buffer: &mut [u8]) -> Result<usize, MemoryError> {
        let size = readable_size(address, buffer.len(), |address| self.query(address));
        let part = &mut buffer[..size];
        if part.is_empty() {
            return if self.is_running() {
                Ok(0)
            } else {
                Err(MemoryError::ProcessClosed)
            };
        }
        let mut read = 0;
        // SAFETY: the handle is open with the right to read, and `part` can take `part.len()` bytes.
        let done = unsafe {
            ReadProcessMemory(
                self.raw(),
                pointer(address),
                part.as_mut_ptr().cast(),
                part.len(),
                &raw mut read,
            )
        };
        if done != 0 && read == size {
            Ok(size)
        } else if self.is_running() {
            // The game has just given the memory back
            Err(MemoryError::Read { address, size })
        } else {
            Err(MemoryError::ProcessClosed)
        }
    }

    fn write(&self, address: u32, _data: &[u8]) -> Result<(), MemoryError> {
        Err(MemoryError::Other(format!(
            "could not write at {address:#010x}: the game client was opened for reading only"
        )))
    }
}

impl Regions for Process {
    fn regions(&self) -> Result<Vec<Range<u32>>, MemoryError> {
        let regions = readable_regions(|address| self.query(address));
        if self.is_running() {
            Ok(regions)
        } else {
            Err(MemoryError::ProcessClosed)
        }
    }
}

/// An address in the game. Never used as a pointer in this program.
fn pointer(address: u32) -> *const c_void {
    std::ptr::without_provenance(address as usize)
}

fn is_running(handle: &OwnedHandle) -> bool {
    // SAFETY: the handle is open with the right to wait. With a time of 0 this returns at once.
    unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) == WAIT_TIMEOUT }
}

/// Finds where the game was loaded in a process.
// GWA2_Assembly.au3: GetGameProcessBaseAddressWithPE
fn module_base(id: u32) -> Result<u32, MemoryError> {
    // The game is a 32-bit program. Without SNAPMODULE32 a 64-bit one does not see its modules
    let flags = TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32;
    let mut tries = 0;
    let snapshot = loop {
        match snapshot(flags, id) {
            Ok(snapshot) => break snapshot,
            // The list of modules changed meanwhile. The documentation says to try again
            Err(error) if is(&error, ERROR_BAD_LENGTH) && tries < 20 => tries += 1,
            Err(error) => return Err(not_opened(&error)),
        }
    };
    let mut entry = MODULEENTRY32W {
        dwSize: size_of::<MODULEENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: the snapshot is open, and `entry` is a valid entry that states its size.
    let mut more = unsafe { Module32FirstW(snapshot.as_raw_handle(), &raw mut entry) };
    while more != 0 {
        if is_program(&entry.szModule) {
            return u32::try_from(entry.modBaseAddr as usize).map_err(|_| {
                MemoryError::Other(format!("process {id} is not the 32-bit game client"))
            });
        }
        // SAFETY: as above.
        more = unsafe { Module32NextW(snapshot.as_raw_handle(), &raw mut entry) };
    }
    at_end().map_err(|error| not_opened(&error))?;
    Err(MemoryError::Other(format!(
        "process {id} is not a game client"
    )))
}

fn snapshot(flags: u32, id: u32) -> io::Result<OwnedHandle> {
    // SAFETY: takes no pointers.
    let handle = unsafe { CreateToolhelp32Snapshot(flags, id) };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened and belongs to nobody else.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Called right after a list has ended: whether that was its real end.
fn at_end() -> io::Result<()> {
    let error = io::Error::last_os_error();
    if is(&error, ERROR_NO_MORE_FILES) {
        Ok(())
    } else {
        Err(error)
    }
}

fn is_program(name: &[u16]) -> bool {
    let end = name.iter().position(|unit| *unit == 0);
    let name = String::from_utf16_lossy(&name[..end.unwrap_or(name.len())]);
    name.eq_ignore_ascii_case(PROGRAM)
}

fn is(error: &io::Error, code: u32) -> bool {
    error.raw_os_error() == Some(code as i32)
}

fn not_opened(error: &io::Error) -> MemoryError {
    if is(error, ERROR_ACCESS_DENIED) {
        MemoryError::Other(
            "Windows denied access to the game client: this program may need administrator rights"
                .to_owned(),
        )
    } else {
        failed("could not open the game client", error)
    }
}

fn failed(what: &str, error: &io::Error) -> MemoryError {
    MemoryError::Other(format!("{what}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_is_not_the_game_is_refused() {
        let error = Process::open(std::process::id()).unwrap_err();
        assert!(
            error.to_string().ends_with("is not a game client"),
            "{error}"
        );
    }

    #[test]
    fn a_process_that_does_not_exist_counts_as_closed() {
        // Process IDs are multiples of 4
        assert_eq!(
            Process::open(u32::MAX - 1).unwrap_err(),
            MemoryError::ProcessClosed
        );
    }
}

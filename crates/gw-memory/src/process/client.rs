//! Game clients on Windows.

use std::ffi::c_void;
use std::io;
use std::ops::Range;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_BAD_LENGTH, ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    FlushInstructionCache, ReadProcessMemory, WriteProcessMemory,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, Module32NextW, PROCESSENTRY32W,
    Process32FirstW, Process32NextW, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, VirtualAllocEx, VirtualQueryEx,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE, ReleaseMutex, WaitForSingleObject,
};

use super::Regions;
use super::regions::{Region, readable_regions, readable_size};
use super::threads::PausedThreads;
use crate::inject::{CodeMemory, Paused};
use crate::memory::Turn;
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
    running(PROGRAM)
}

/// The process IDs of everything that runs with this file name.
pub(super) fn running(program: &str) -> Result<Vec<u32>, MemoryError> {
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
        if is_program(&entry.szExeFile, program) {
            clients.push(entry.th32ProcessID);
        }
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot.as_raw_handle(), &raw mut entry) };
    }
    at_end().map_err(|error| failed("could not list the running programs", &error))?;
    Ok(clients)
}

const TO_READ: u32 = PROCESS_VM_READ | PROCESS_QUERY_INFORMATION | PROCESS_SYNCHRONIZE;
/// Also what is needed to read: Windows looks at the memory before it writes there.
const TO_WRITE: u32 = TO_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION;

/// An open game client. Until something is written, this program has no right to change it.
#[derive(Debug)]
pub struct Process {
    handle: OwnedHandle,
    /// With the right to write. Opened by the first write.
    writable: OnceLock<OwnedHandle>,
    id: u32,
    module_base: u32,
}

impl Process {
    /// Opens the client with this process ID, with the right to read only.
    pub fn open(id: u32) -> Result<Self, MemoryError> {
        Self::open_program(id, PROGRAM)
    }

    /// Opens a process that has not run yet. Its programs cannot be listed, so it does not say where the game was loaded.
    pub(super) fn open_new(id: u32) -> Result<Self, MemoryError> {
        Ok(Self {
            handle: open_process(id, TO_READ)?,
            writable: OnceLock::new(),
            id,
            module_base: 0,
        })
    }

    fn open_program(id: u32, program: &str) -> Result<Self, MemoryError> {
        let handle = open_process(id, TO_READ)?;
        // While the handle is open, the system does not give the ID to another process
        match module_base(id, program) {
            Ok(module_base) => Ok(Self {
                handle,
                writable: OnceLock::new(),
                id,
                module_base,
            }),
            Err(_) if !is_running(&handle) => Err(MemoryError::ProcessClosed),
            Err(error) => Err(error),
        }
    }

    /// The handle with the right to write.
    fn writable(&self) -> Result<HANDLE, MemoryError> {
        let handle = match self.writable.get() {
            Some(handle) => handle,
            None => {
                let handle = open_process(self.id, TO_WRITE);
                let handle = handle.map_err(|error| self.unless_closed(error))?;
                self.writable.get_or_init(|| handle)
            }
        };
        Ok(handle.as_raw_handle())
    }

    /// The reason why something failed: that the game has ended, or `error`.
    fn unless_closed(&self, error: MemoryError) -> MemoryError {
        if self.is_running() {
            error
        } else {
            MemoryError::ProcessClosed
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
        } else {
            // The game has just given the memory back
            Err(self.unless_closed(MemoryError::Read { address, size }))
        }
    }

    fn take_turn(&self) -> Result<Box<dyn Turn>, MemoryError> {
        Ok(Box::new(take_turn(self.id)?))
    }

    // Windows makes code writable for the moment of the write, as the original relies on too
    // Utils.au3: WriteBinary, MemoryWrite
    fn write(&self, address: u32, data: &[u8]) -> Result<(), MemoryError> {
        let handle = self.writable()?;
        let mut written = 0;
        // SAFETY: the handle is open with the right to write, and `data` holds `data.len()` bytes. The address is one in the
        // game, so nothing in this program changes.
        let done = unsafe {
            WriteProcessMemory(
                handle,
                pointer(address),
                data.as_ptr().cast(),
                data.len(),
                &raw mut written,
            )
        };
        if done != 0 && written == data.len() {
            Ok(())
        } else {
            let size = data.len();
            Err(self.unless_closed(MemoryError::Write { address, size }))
        }
    }
}

/// A mutex of Windows, so that it also counts for other programs. It belongs to the thread that has waited for it, and the
/// raw pointer keeps this from being sent to another one.
struct Mutex {
    handle: OwnedHandle,
    of_this_thread: std::marker::PhantomData<*const ()>,
}

impl Turn for Mutex {}

impl Drop for Mutex {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and this thread has the mutex: it was given to it when this was made.
        unsafe { ReleaseMutex(self.handle.as_raw_handle()) };
    }
}

/// Sending a command takes far less.
const TURN: u32 = 1000;

fn take_turn(id: u32) -> Result<Mutex, MemoryError> {
    let name = format!("Local\\Rust4GW commands {id}\0");
    let name: Vec<u16> = name.encode_utf16().collect();
    // SAFETY: the name ends with 0, and the usual rights are taken.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        let error = io::Error::last_os_error();
        return Err(failed("could not wait for the other commands", &error));
    }
    // SAFETY: the handle was just opened and belongs to nobody else.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    // SAFETY: the handle is open with all rights. After the time this returns in any case.
    match unsafe { WaitForSingleObject(handle.as_raw_handle(), TURN) } {
        // Abandoned: the other program has ended meanwhile. Now it is ours too
        WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Mutex {
            handle,
            of_this_thread: std::marker::PhantomData,
        }),
        _ => Err(MemoryError::Other(
            "another program keeps the commands of the game to itself".to_owned(),
        )),
    }
}

impl CodeMemory for Process {
    fn allocate_code(&self, size: u32) -> Result<u32, MemoryError> {
        let handle = self.writable()?;
        // SAFETY: the handle is open with the right to change the memory. The place is left to the system, so nothing that is
        // in use changes.
        let place = unsafe {
            VirtualAllocEx(
                handle,
                std::ptr::null(),
                size as usize,
                MEM_COMMIT,
                PAGE_EXECUTE_READWRITE,
            )
        };
        if place.is_null() {
            let error = io::Error::last_os_error();
            return Err(self.unless_closed(failed("could not get memory in the game", &error)));
        }
        // The system gives a 32-bit process no other addresses. Begins of new memory are multiples of 64 KiB
        u32::try_from(place as usize).map_err(|_| {
            MemoryError::Other("the memory in the game is out of its own reach".to_owned())
        })
    }

    fn pause(&self) -> Result<Box<dyn Paused + '_>, MemoryError> {
        match PausedThreads::new(self.id) {
            Ok(paused) => Ok(Box::new(paused)),
            Err(error) => Err(self.unless_closed(error)),
        }
    }

    fn let_run(&self) {
        std::thread::sleep(Duration::from_millis(5));
    }

    fn flush_code(&self, address: u32, size: u32) -> Result<(), MemoryError> {
        let handle = self.writable()?;
        // SAFETY: the handle is open with the right to write. Changes no memory.
        let done = unsafe { FlushInstructionCache(handle, pointer(address), size as usize) };
        if done != 0 {
            Ok(())
        } else {
            let error = io::Error::last_os_error();
            Err(self.unless_closed(failed("could not refresh the code of the game", &error)))
        }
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

fn open_process(id: u32, rights: u32) -> Result<OwnedHandle, MemoryError> {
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
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Finds where the game was loaded in a process.
// GWA2_Assembly.au3: GetGameProcessBaseAddressWithPE
fn module_base(id: u32, program: &str) -> Result<u32, MemoryError> {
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
        if is_program(&entry.szModule, program) {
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

pub(super) fn snapshot(flags: u32, id: u32) -> io::Result<OwnedHandle> {
    // SAFETY: takes no pointers.
    let handle = unsafe { CreateToolhelp32Snapshot(flags, id) };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened and belongs to nobody else.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// Called right after a list has ended: whether that was its real end.
pub(super) fn at_end() -> io::Result<()> {
    let error = io::Error::last_os_error();
    if is(&error, ERROR_NO_MORE_FILES) {
        Ok(())
    } else {
        Err(error)
    }
}

fn is_program(name: &[u16], program: &str) -> bool {
    let end = name.iter().position(|unit| *unit == 0);
    let name = String::from_utf16_lossy(&name[..end.unwrap_or(name.len())]);
    name.eq_ignore_ascii_case(program)
}

pub(super) fn is(error: &io::Error, code: u32) -> bool {
    error.raw_os_error() == Some(code as i32)
}

pub(super) fn not_opened(error: &io::Error) -> MemoryError {
    if is(error, ERROR_ACCESS_DENIED) {
        MemoryError::Other(
            "Windows denied access to the game client: this program may need administrator rights"
                .to_owned(),
        )
    } else {
        failed("could not open the game client", error)
    }
}

pub(super) fn failed(what: &str, error: &io::Error) -> MemoryError {
    MemoryError::Other(format!("{what}: {error}"))
}

#[cfg(test)]
mod tests {
    use std::process::{Child, Command, Stdio};
    use std::time::Instant;

    use super::*;

    /// A harmless 32-bit program that every Windows has. It waits for a line of input.
    struct Program(Child);

    impl Program {
        fn start() -> Self {
            let folder = std::env::var("SystemRoot").unwrap();
            let program = Command::new(format!("{folder}\\SysWOW64\\cmd.exe"))
                .arg("/q")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            Self(program)
        }

        /// Tries again until the program has started.
        fn open(&self) -> Process {
            let start = Instant::now();
            loop {
                match Process::open_program(self.0.id(), "cmd.exe") {
                    Ok(process) => return process,
                    Err(error) => assert!(start.elapsed() < Duration::from_secs(10), "{error}"),
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }

        fn ends_within(&mut self, limit: Duration) -> bool {
            let start = Instant::now();
            loop {
                if self.0.try_wait().unwrap().is_some() {
                    return true;
                }
                if start.elapsed() >= limit {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    impl Drop for Program {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn new_memory_and_code_can_be_written() {
        let program = Program::start();
        let process = program.open();
        assert_eq!(process.read(process.module_base(), &mut [0; 2]), Ok(()));
        assert!(process.writable.get().is_none(), "reading asked for more");

        let block = process.allocate_code(0x5200).unwrap();
        assert_eq!(block % 256, 0);
        process.write(block + 0x51F0, &[7; 16]).unwrap();
        let mut bytes = [0; 16];
        process.read(block + 0x51F0, &mut bytes).unwrap();
        assert_eq!(bytes, [7; 16]);

        // The begin of the code, which the program itself cannot write. It gets the same bytes
        let code = process.module_base() + 0x1000;
        process.read(code, &mut bytes).unwrap();
        let before = bytes;
        process.write(code, &before).unwrap();
        process.flush_code(code, 16).unwrap();
        process.read(code, &mut bytes).unwrap();
        assert_eq!(bytes, before);

        assert!(process.write(0x10, &[1]).is_err());
    }

    #[test]
    fn a_paused_program_stands_still_and_runs_on_afterwards() {
        let mut program = Program::start();
        let process = program.open();
        let paused = process.pause().unwrap();
        let pointers = paused.instruction_pointers().unwrap();
        assert!(!pointers.is_empty() && !pointers.contains(&0));

        // Ends its input, and with it the program
        drop(program.0.stdin.take());
        assert!(!program.ends_within(Duration::from_millis(300)));
        drop(paused);
        assert!(program.ends_within(Duration::from_secs(10)));
        assert_eq!(process.write(0x10, &[1]), Err(MemoryError::ProcessClosed));
        assert_eq!(process.pause().err(), Some(MemoryError::ProcessClosed));
    }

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

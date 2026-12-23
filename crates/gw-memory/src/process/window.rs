//! The window of a game client.

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FLASHW_TIMERNOFG, FLASHW_TRAY, FLASHWINFO, FlashWindowEx, GetForegroundWindow,
    GetWindowThreadProcessId, IsWindowVisible,
};
use windows_sys::core::BOOL;

use crate::MemoryError;

struct Search {
    process: u32,
    found: Option<HWND>,
}

/// Lets the button in the taskbar blink until the user looks at the window. Nothing if that is so already.
// GWA2_Assembly_Chatlog.au3: FlashGWWindow, which does not look whether the window is in front
pub fn flash(process: u32) -> Result<(), MemoryError> {
    let window = window_of(process)
        .ok_or_else(|| MemoryError::Other("the window of the game was not found".to_owned()))?;
    // SAFETY: takes nothing and only reads.
    if unsafe { GetForegroundWindow() } == window {
        return Ok(());
    }
    let info = FLASHWINFO {
        cbSize: size_of::<FLASHWINFO>() as u32,
        hwnd: window,
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
        uCount: 0,
        dwTimeout: 0,
    };
    // SAFETY: `info` is valid and states its size. A window that is gone by now is only an error. The result says how the
    // window looked before, not whether it worked.
    unsafe { FlashWindowEx(&raw const info) };
    Ok(())
}

/// The first one that can be seen.
// Utils.au3: GetWindowHandleForProcess
fn window_of(process: u32) -> Option<HWND> {
    let mut search = Search {
        process,
        found: None,
    };
    // SAFETY: `look` gets the address of `search`, which lives longer than this call and is used by nothing else meanwhile.
    // The result is also 0 when `look` ends the search, so it says nothing.
    unsafe { EnumWindows(Some(look), &raw mut search as LPARAM) };
    search.found
}

/// Gets one window after the other, until it returns 0.
///
/// # Safety
///
/// `search` has to be the address of a [`Search`] that nothing else uses.
unsafe extern "system" fn look(window: HWND, search: LPARAM) -> BOOL {
    // SAFETY: as promised by the caller.
    let search = unsafe { &mut *(search as *mut Search) };
    let mut process = 0;
    // SAFETY: `process` is valid, and a window that is gone only gives 0.
    unsafe { GetWindowThreadProcessId(window, &raw mut process) };
    // SAFETY: only reads, and a window that is gone is not visible.
    if process == search.process && unsafe { IsWindowVisible(window) } != 0 {
        search.found = Some(window);
        return 0;
    }
    1
}

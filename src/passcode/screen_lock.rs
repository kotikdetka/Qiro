//! Whether the computer's screen is locked, for "Lock with the computer"
//! (mokaGram `passguard.lock_screen`).

/// `Some(true)` while the screen is locked, `None` where Qiro cannot tell.
#[cfg(windows)]
pub fn screen_locked() -> Option<bool> {
    use windows_sys::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_SWITCHDESKTOP, OpenInputDesktop,
    };
    // While the lock screen (the secure desktop) has the input, a normal
    // process cannot open the input desktop.
    // SAFETY: plain Win32 calls; a handle we get is closed right away.
    unsafe {
        let desk = OpenInputDesktop(0, 0, DESKTOP_SWITCHDESKTOP);
        if desk.is_null() {
            return Some(true);
        }
        CloseDesktop(desk);
    }
    Some(false)
}

/// shortcut: Windows only; add macOS (`CGSessionCopyCurrentDictionary`) and
/// Linux (logind `LockedHint`) when those builds are checked live.
#[cfg(not(windows))]
pub fn screen_locked() -> Option<bool> {
    None
}

/// Whether the "Lock with the computer" setting can work here.
pub fn screen_lock_known() -> bool {
    screen_locked().is_some()
}

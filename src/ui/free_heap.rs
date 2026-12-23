//! Free heap pages go back to the system once Qiro goes idle.

/// Hand the allocator's free pages back to the system once Qiro goes
/// idle (decoded images and their decode buffers are large, short-lived
/// blocks; without this the freed space stays resident as allocator free
/// lists).
/// - macOS: `malloc_zone_pressure_relief` on every zone. Blocks of 64 KiB
///   and up already went back when freed (`qiro::large_alloc`). Measured
///   as a no-op on macOS 27, which appears to run xzone malloc
///   (docs/decisions/idle-heap-return.md).
/// - Linux (glibc): `malloc_trim`.
/// - Windows: `HeapCompact` on the process heap (every library's `malloc`
///   is in it). Large free ranges go back on their own, but the heap keeps
///   6 to 8 MB of freed blocks cached until asked (measured with the
///   segment heap Qiro's manifest turns on; the call takes 0.03 ms).
/// - Other libcs: nothing.
pub(super) fn release() {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: a null zone means "all zones"; goal 0 means "as much as
        // possible". The call only releases free pages.
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: glibc's `malloc_trim` only returns free heap memory.
        unsafe {
            libc::malloc_trim(0);
        }
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
        // SAFETY: the process heap lives as long as the process, and
        // compacting it moves no live block.
        unsafe {
            HeapCompact(GetProcessHeap(), 0);
        }
    }
}

/// With no window drawn, let Windows take back the pages Qiro is not
/// touching (TDLib's chats and messages mostly); each comes back on its
/// next use. Other systems do this on their own.
pub(super) fn page_out() {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        // SAFETY: the pseudo handle is always valid, and (-1, -1) only
        // empties the working set.
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

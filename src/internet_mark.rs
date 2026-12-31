//! The operating system's "this came from the internet" mark on received
//! files, as Telegram Desktop sets (`Platform::File::PostprocessDownloaded`).
//! With it Windows SmartScreen, Office Protected View and macOS Gatekeeper
//! check the file before it runs. Linux has no such mark.
//!
//! Best effort: a disk that cannot hold the mark (FAT) still gets the file.
#![deny(clippy::indexing_slicing)]

use std::path::{Path, PathBuf};

/// Copy a received file to `dest`, where the user saves it, and mark it.
pub fn save_copy(source: &Path, dest: PathBuf) -> std::io::Result<PathBuf> {
    std::fs::copy(source, &dest)?;
    mark(&dest);
    Ok(dest)
}

/// Mark `path` before the system opens or shows it, if it is in Qiro's own
/// data folder. A file elsewhere was marked when it was saved, or is the
/// user's own (sent from this computer) and is left alone.
pub fn mark_received(path: &Path) {
    if path.is_file() && crate::settings::safe_app_root().is_some_and(|root| path.starts_with(root))
    {
        mark(path);
    }
}

#[cfg(windows)]
pub(crate) fn mark(path: &Path) {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    // TDLib takes a cached file whose time changed for a modified one and
    // downloads it again, and writing the mark changes the time.
    // Writing the mark of a missing file would create an empty one.
    let Ok(modified) = std::fs::metadata(path).and_then(|meta| meta.modified()) else {
        return;
    };
    if std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n").is_ok() {
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .and_then(|file| file.set_modified(modified));
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn mark(path: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return;
    };
    let value = format!("0081;{:x};Qiro;", crate::local_time::now_unix());
    // SAFETY: both names are NUL-terminated and `value` is valid for its
    // length; the call keeps none of the pointers.
    unsafe {
        libc::setxattr(
            path.as_ptr(),
            c"com.apple.quarantine".as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        );
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) fn mark(_path: &Path) {}

#[cfg(test)]
#[cfg(windows)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_copy_is_marked_and_keeps_its_bytes_and_time() {
        let dir = std::env::temp_dir().join(format!("qiro-mark-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("a.exe");
        std::fs::write(&source, b"program").unwrap();
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&source)
            .and_then(|file| file.set_modified(old))
            .unwrap();
        let saved = save_copy(&source, dir.join("b.exe")).unwrap();
        let zone = std::fs::read_to_string(dir.join("b.exe:Zone.Identifier")).unwrap();
        assert!(zone.contains("ZoneId=3"));
        assert_eq!(std::fs::read(&saved).unwrap(), b"program");
        assert_eq!(std::fs::metadata(&saved).unwrap().modified().unwrap(), old);
        // A file outside Qiro's data folder is the user's: not marked.
        mark_received(&source);
        assert!(std::fs::read(dir.join("a.exe:Zone.Identifier")).is_err());
        mark(&dir.join("gone.exe"));
        assert!(!dir.join("gone.exe").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

//! "About Qiro" text and the location of the bundled license notices
//! (docs/decisions/codex-legal-compliance.md).
#![deny(clippy::indexing_slicing)]

use crate::lang::{keys, tr};
use std::path::{Path, PathBuf};

/// One line for the sign-in screen. Telegram's API terms (section 2.2) ask
/// third-party apps to tell users in the in-app intro that the app uses the
/// Telegram API.
pub fn intro_notice() -> &'static str {
    tr(keys::Q_CORE_QIRO_IS_AN_UNOFFICIAL_APP_THAT_USES)
}

/// The short disclaimer shown in Settings next to the version.
pub fn disclaimer() -> &'static str {
    tr(keys::Q_CORE_DISCLAIMER)
}

/// The notices index shipped next to the executable by the package scripts
/// (scripts/stage-licenses.sh, scripts/windows-package.ps1).
pub const NOTICES_FILE: &str = "THIRD_PARTY.md";

/// Where to read the notices when the bundled copy is missing (a `cargo run`
/// build, or a package assembled before the notices were staged).
pub const NOTICES_URL: &str = "https://github.com/kotikdetka/Qiro/blob/main/THIRD_PARTY.md";

/// The Qiro website: what "Share Qiro" copies.
pub const WEBSITE_URL: &str = "https://kotikdetka.github.io/Qiro/";

/// Qiro's source repository.
pub const SOURCE_URL: &str = "https://github.com/kotikdetka/Qiro";

/// mokaGram's author and repository: MOKAGRAM_NOTICE.md (GPLv3 7(b))
/// asks for a visible "based on mokaGram" line in the About window.
pub const MOKAGRAM_AUTHOR: &str = "@ecronx (https://t.me/ecronx)";
pub const MOKAGRAM_AUTHOR_URL: &str = "https://t.me/ecronx";
pub const MOKAGRAM_URL: &str = "https://github.com/mokagram/mokagram";

/// Places a package keeps `THIRD_PARTY.md` for an executable at `exe`:
/// beside it (Linux and Windows packages) and in `Contents/Resources`
/// (macOS app bundle, executable in `Contents/MacOS`).
pub fn notices_candidates(exe: &Path) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    vec![
        dir.join(NOTICES_FILE),
        dir.join("..").join("Resources").join(NOTICES_FILE),
    ]
}

/// The bundled `THIRD_PARTY.md` for the running executable, if present.
pub fn bundled_notices() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    notices_candidates(&exe).into_iter().find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_cover_flat_packages_and_mac_bundles() {
        let flat = notices_candidates(Path::new("/opt/qiro/qiro"));
        assert_eq!(flat[0], Path::new("/opt/qiro/THIRD_PARTY.md"));
        let mac = notices_candidates(Path::new("/Applications/Qiro.app/Contents/MacOS/qiro"));
        assert_eq!(
            mac[1],
            Path::new("/Applications/Qiro.app/Contents/MacOS/../Resources/THIRD_PARTY.md")
        );
    }

    #[test]
    fn bundled_notices_found_beside_executable() {
        let dir = std::env::temp_dir().join(format!("qiro-about-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Contents/MacOS")).unwrap();
        std::fs::create_dir_all(dir.join("Contents/Resources")).unwrap();
        std::fs::write(dir.join("Contents/Resources/THIRD_PARTY.md"), "notices").unwrap();
        let found = notices_candidates(&dir.join("Contents/MacOS/qiro"))
            .into_iter()
            .find(|p| p.is_file());
        assert!(found.is_some_and(|p| p.ends_with("Resources/THIRD_PARTY.md")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

//! The app's version. Release builds are stamped with the release date in
//! Cargo's version format, `YYYY.M.D` (`QIRO_RELEASE_VERSION`, set by
//! `.github/workflows/release.yml`); local and CI builds use `Cargo.toml`'s.
#![deny(clippy::indexing_slicing)]

/// The version this binary reports, compares updates against and shows.
pub const APP: &str = match option_env!("QIRO_RELEASE_VERSION") {
    Some(version) if !version.is_empty() => version,
    _ => env!("CARGO_PKG_VERSION"),
};

/// Whether release.yml built this binary. A build from source (`target\\fast`,
/// `target\\debug`) neither checks for updates nor installs one, so an update
/// never replaces a developer's own build.
pub const RELEASE_BUILD: bool = match option_env!("QIRO_RELEASE_VERSION") {
    Some(version) => !version.is_empty(),
    None => false,
};

#[cfg(test)]
mod tests {
    #[test]
    fn app_version_is_semver() {
        assert!(semver::Version::parse(super::APP).is_ok());
    }
}

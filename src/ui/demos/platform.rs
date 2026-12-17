//! Screenshot demos: platform (connection state, unread badges, tray,
//! updates).
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::demo::{seed_ready_unread_read_session, seed_ready_unread_session};
use crate::ui::screenshot_demo::{DemoSpec, register_demos};

register_demos![
    DemoSpec::chat_list("ready-tray-behavior")
        .tray()
        .setup(|app, _, _| app.appearance.minimize_to_tray = true),
    DemoSpec::ready(
        "ready-unread",
        seed_ready_unread_session,
        "screenshot demo — unread badge (injected updates, no live Telegram)"
    ),
    DemoSpec::ready(
        "ready-unread-read",
        seed_ready_unread_read_session,
        "screenshot demo — after mark-read (injected updates, no live Telegram)"
    ),
    DemoSpec::chat_list("ready-about-share").setup(|app, _, cx| {
        app.open_settings_on(qiro::settings_catalog::Page::About, cx);
    }),
    DemoSpec::chat_list("ready-update-changelog")
        .setup(|app, _, cx| app.demo_update(UpdateDemo::Changelog, cx)),
    DemoSpec::chat_list("ready-update-failure")
        .setup(|app, _, cx| app.demo_update(UpdateDemo::Failure, cx)),
    DemoSpec::chat_list("ready-update-install")
        .setup(|app, _, cx| app.demo_update(UpdateDemo::Install, cx)),
    DemoSpec::chat_list("ready-update-staged")
        .setup(|app, _, cx| app.demo_update(UpdateDemo::Staged, cx)),
    DemoSpec::chat_list("ready-update-downloading")
        .setup(|app, _, cx| app.demo_update(UpdateDemo::Downloading, cx)),
];

/// Notes shaped like a real release's: headings, bold, code and a link.
const DEMO_NOTES: &str = "## What's new

### New

- **Release notes read as formatted text** in Settings, with `code` and [links](https://github.com/kotikdetka/Qiro/releases).
- Improved navigation and video playback.

### Fixes

- Screen readers announce the update status once.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum UpdateDemo {
    Install,
    Downloading,
    Staged,
    Changelog,
    Failure,
}

impl QiroApp {
    /// Settings → Updates with a fake 0.2.0 release (no network).
    fn demo_update(&mut self, demo: UpdateDemo, cx: &mut gpui_kit::Context<Self>) {
        // The demo window is not an installed copy: show the update section
        // as on an install that can replace itself, or with
        // `QIRO_DEMO_SELF_UPDATE=<reason>` (`0`, `translocated`,
        // `disk-image`, `read-only`, `package-manager`, `not-writable`,
        // `owned-by-another`, `checking`) as on one that cannot, for that
        // reason.
        #[cfg(feature = "demo-capture")]
        {
            let availability = match std::env::var("QIRO_DEMO_SELF_UPDATE") {
                Ok(name) => {
                    qiro::update_install::Unavailable::from_demo_name(&name).map_or(Ok(()), Err)
                }
                Err(_) => Ok(()),
            };
            qiro::update_install::force_self_update_available(Some(availability));
        }
        let release = qiro::updater::ReleaseInfo {
            version: "0.2.0".into(),
            notes: DEMO_NOTES.into(),
            url: format!("{}/tag/v0.2.0", qiro::updater::RELEASES_URL),
            asset: Some(qiro::updater::ReleaseAsset {
                url: format!(
                    "{}/download/v0.2.0/{}",
                    qiro::updater::RELEASES_URL,
                    qiro::updater::binary_asset_name()
                ),
                size: 48 * 1024 * 1024,
                sha256: "a".repeat(64),
            }),
        };
        self.preferences.update_state = match demo {
            UpdateDemo::Changelog => {
                qiro::updater::UpdateState::Installed(release, Default::default())
            }
            UpdateDemo::Failure => qiro::updater::UpdateState::DownloadFailed(
                release,
                "Download interrupted. Retry the update.",
            ),
            UpdateDemo::Install => qiro::updater::UpdateState::Available(release),
            UpdateDemo::Downloading => {
                let progress = qiro::updater::DownloadProgress::default();
                progress.add(19 * 1024 * 1024);
                qiro::updater::UpdateState::Downloading(release, progress, Default::default())
            }
            UpdateDemo::Staged => qiro::updater::UpdateState::Staged(
                qiro::updater::ReleaseInfo {
                    notes: "Improved navigation, video playback and accessibility.".into(),
                    ..release
                },
                "update-plan.json".into(),
            ),
        };
        // `QIRO_DEMO_UPDATE_IN=chats`: the chat list with the update in the title bar.
        if std::env::var("QIRO_DEMO_UPDATE_IN").is_ok_and(|v| v == "chats") {
            return;
        }
        self.open_settings_on(qiro::settings_catalog::Page::System, cx);
    }
}

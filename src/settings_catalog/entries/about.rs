//! About Qiro page entries.

use crate::lang::keys;
use crate::settings_catalog::{Entry, Page};

const P: Page = Page::About;

pub(super) const ENTRIES: &[Entry] = &[
    Entry::new("about.version", P, keys::Q_SETTINGS_ABOUT_VERSION).keywords(&["build", "release"]),
    Entry::new("about.about_qiro", P, keys::Q_OPS_ABOUT_QIRO).keywords(&["disclaimer"]),
    Entry::new("about.whats_new", P, keys::Q_PREFS_WHATS_NEW)
        .keywords(&["changelog", "release notes"]),
    Entry::new("about.share", P, keys::Q_SETTINGS_ABOUT_SHARE_QIRO).keywords(&[
        "recommend",
        "invite",
        "website",
        "link",
    ]),
    Entry::new("about.source_code", P, keys::Q_SETTINGS_ABOUT_SOURCE_CODE).keywords(&[
        "github",
        "repository",
        "open source",
    ]),
    Entry::new("about.licenses", P, keys::Q_OPS_OPEN_SOURCE_LICENSES).keywords(&[
        "third party",
        "legal",
        "attribution",
    ]),
    Entry::new("about.faq", P, keys::SETTINGS_FAQ)
        .section(keys::Q_SETTINGS_ABOUT_SEC_HELP)
        .keywords(&["help", "support"]),
    Entry::new("about.features", P, keys::SETTINGS_FEATURES)
        .section(keys::Q_SETTINGS_ABOUT_SEC_HELP)
        .keywords(&["tips", "what can telegram do"]),
    Entry::new("about.ask_question", P, keys::SETTINGS_ASK_QUESTION)
        .section(keys::Q_SETTINGS_ABOUT_SEC_HELP)
        .keywords(&["support", "volunteer", "contact"]),
    Entry::new("about.privacy_policy", P, keys::Q_PREFS_PRIVACY_POLICY)
        .section(keys::Q_SETTINGS_ABOUT_SEC_HELP)
        .keywords(&["legal", "terms"]),
];

//! Screenshot demo of the Accounts dialog: the list with three accounts.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::screenshot_demo::{DemoSpec, register_demos};
use gpui_kit::*;
use qiro::settings::{add_account, safe_app_root};

/// Three accounts in the demo's throwaway data root.
pub(super) fn seed_accounts() {
    if let Some(root) = safe_app_root() {
        for name in ["Work", "Family"] {
            let _ = add_account(&root, name);
        }
    }
}

/// The dialog open over them.
fn open_with_accounts(app: &mut QiroApp, cx: &mut Context<QiroApp>) {
    seed_accounts();
    app.open_accounts(cx);
}

register_demos![
    DemoSpec::chat_list("ready-accounts").setup(|app, _, cx| open_with_accounts(app, cx)),
];

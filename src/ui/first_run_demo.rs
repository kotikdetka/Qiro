//! Screenshot demos of the first-run welcome, page by page.
#![deny(clippy::indexing_slicing)]

use super::connect_ui::ConnectStage;
use super::first_run_state::FirstRun;
use super::screenshot_demo::{DemoSpec, register_demos};
use qiro::telegram::envelope::AuthorizationState;

fn signed_out() -> (ConnectStage, String) {
    (
        ConnectStage::Shown(AuthorizationState::WaitPhoneNumber),
        "screenshot demo — first run (no live Telegram)".into(),
    )
}

register_demos![
    DemoSpec::signed_out("first-run-welcome", signed_out).setup(|app, _, cx| {
        app.first_run = super::first_run_ui::start_first_run(cx);
    }),
    DemoSpec::signed_out("first-run-features", signed_out).setup(|app, _, _| {
        app.first_run = FirstRun::Features;
    }),
    DemoSpec::signed_out("first-run-style", signed_out).setup(|app, _, _| {
        app.first_run = FirstRun::Style;
    }),
];

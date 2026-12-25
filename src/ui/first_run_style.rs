//! The welcome's last page: pick a layout (Classic or Floating) before
//! signing in. The page shows `QiroApp::layout_picker`, the same element
//! Settings › Appearance shows, so a pick here is the pref the Settings card
//! writes (docs/decisions/floating-layout.md).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::component::theme::ActiveTheme;
use gpui_kit::*;
use qiro::lang::{keys, tr};

/// The page's width: two tiles of `ONBOARDING_PREVIEW` and their gap.
const STYLE_CARD_WIDTH: f32 = 580.;

impl QiroApp {
    /// The page: heading, the picker, where to change it later, and
    /// the button that finishes the welcome.
    pub(super) fn first_run_style(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        super::first_run_ui::column()
            // Two large tiles side by side: the previews carry the page.
            .w(px(STYLE_CARD_WIDTH))
            .child(super::first_run_ui::heading(tr(
                keys::Q_FIRST_RUN_STYLE_TITLE,
            )))
            .child(self.layout_picker(super::appearance::ONBOARDING_PREVIEW, cx))
            .children(self.layout_wallpaper_offer(true, cx))
            .child(
                div()
                    .text_sm()
                    .text_center()
                    .text_color(muted)
                    .child(tr(keys::Q_FIRST_RUN_STYLE_LATER)),
            )
            .child(
                div()
                    .w(px(super::signin_welcome::FORM_WIDTH))
                    .max_w_full()
                    .debug_selector(|| "first-run-start".into())
                    .child(
                        super::signin_welcome::primary_action(
                            "first-run-start",
                            tr(keys::START_MSGS),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.finish_first_run(cx))),
                    ),
            )
    }
}

//! The "Other" rows of Settings > Calls: "Accept calls on this device" for
//! the current session (`toggleSessionCanAcceptCalls`) and "Open system
//! sound preferences". Rules in `qiro::call_device_prefs`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_base::Disableable;
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::switch_row::SwitchRowExt as _;
use gpui_kit::*;
use qiro::call_device_prefs::{
    accept_calls_title, current_session_accepts_calls, system_sound_target,
};
use qiro::lang::{keys, tr};

impl QiroApp {
    pub(super) fn call_device_prefs_section(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let settings = self.session().map(|session| &session.settings);
        let current = settings
            .and_then(|settings| settings.sessions.data().map(Vec::as_slice))
            .and_then(current_session_accepts_calls);
        let mutating = settings.is_some_and(|settings| settings.sessions_op.is_mutating());
        // The sessions list is asked for when the Calls page opens
        // (`fetch_call_settings`), not from this render.
        let target = system_sound_target();
        if current.is_none() && target.is_none() {
            return None;
        }
        let mut block = div().flex().flex_col().gap_1().px_2().py_1();
        if let Some((session_id, on)) = current {
            block = block.child(
                self.setting_spot(
                    &["calls.accept_on_device"],
                    div()
                        .id("call-accept-here")
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_sm().child(accept_calls_title())),
                        )
                        .child(
                            Switch::new("call-accept-here-switch")
                                .checked(on)
                                .disabled(mutating)
                                .accessibility_label(accept_calls_title())
                                .on_click(cx.listener(move |this, &requested, _, cx| {
                                    if requested != on {
                                        this.toggle_session_calls(session_id, cx);
                                    }
                                })),
                        )
                        .switch_row(),
                    cx,
                ),
            );
        }
        if let Some(target) = target {
            let ids: &'static [&'static str] = if current.is_some() {
                &["calls.system_sound_prefs"]
            } else {
                &["calls.system_sound_prefs", "calls.accept_on_device"]
            };
            block = block.child(
                self.setting_spot(
                    ids,
                    div().flex().child(
                        Button::new("call-system-sound-prefs")
                            .label(qiro::lang::tr(
                                qiro::lang::keys::Q_SETTINGS_CALLS_SYSTEM_SOUND_PREFS,
                            ))
                            .secondary()
                            .small()
                            .rounded_full()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let failure = tr(keys::Q_OPS_COULDNT_OPEN_THE_SYSTEM_SOUND);
                                this.open_system_settings(target, failure, cx);
                            })),
                    ),
                    cx,
                ),
            );
        }
        Some(block.text_color(cx.theme().foreground).into_any_element())
    }
}

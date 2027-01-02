//! Settings → Connection, also the proxy list box over the sign-in screen.

use super::*;
use crate::ui::pressable::action_row;
use crate::ui::settings_window::rows;
use crate::ui::settings_window::rows::ROW_CAPTION_SIZE;
use gpui_kit::assets::IconName;
use qiro::lang::trn;

/// A radio column in a card starts where the switch titles start.
fn radio_block(radios: RadioGroup) -> AnyElement {
    div()
        .pl(px(rows::ROW_TEXT_X))
        .pr(px(18.))
        .py_3()
        .child(radios)
        .into_any_element()
}

impl QiroApp {
    fn connection_switch(
        id: &'static str,
        on: bool,
        title: &'static str,
        caption: Option<&'static str>,
        cx: &mut Context<Self>,
        set: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        rows::switch_row(
            SharedString::from(format!("{id}-switch")),
            title,
            caption,
            on,
            cx.listener(move |this, &on, _, cx| set(this, on, cx)),
            cx,
        )
    }

    /// Settings → Connection: the proxy mode, IPv6, calls through the
    /// proxy, auto-switch, and the proxy list with add and share, one card
    /// for each.
    pub(crate) fn proxy_settings_body(&mut self, cx: &mut Context<Self>) -> Div {
        let state = self
            .session()
            .map(|s| s.settings.proxy.clone())
            .unwrap_or_default();
        let auto_switch_shown = state.enabled().is_some() && state.entries().len() > 1;
        div()
            .flex()
            .flex_col()
            .gap(px(rows::CARD_GAP))
            .children(state.error.as_ref().map(|error| {
                div()
                    .px_4()
                    .text_size(ROW_CAPTION_SIZE)
                    .text_color(danger())
                    .child(tr_with(
                        keys::Q_PREFS_ERROR_2,
                        &[("error", &error.to_string())],
                    ))
            }))
            .child(rows::group(None, [self.proxy_mode_block(&state, cx)]))
            .child(rows::card_note(tr(keys::Q_PREFS_BYPASS_BLOCKING_ABOUT), cx))
            .child(rows::group(
                None,
                self.proxy_switches(&state, auto_switch_shown, cx),
            ))
            .child(rows::card_note(tr(keys::PROXY_ABOUT), cx))
            .child(rows::group(
                None,
                [self.proxy_list_block(&state, auto_switch_shown, cx)],
            ))
            .child(rows::group(None, [self.proxy_actions(&state, cx)]))
            .children(
                self.settings
                    .proxy
                    .notice
                    .text()
                    .map(|notice| rows::card_note(notice, cx)),
            )
    }

    fn proxy_mode_block(
        &self,
        state: &qiro::proxy::ProxyState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mode = match state.mode() {
            ProxyMode::Disabled => 0,
            ProxyMode::System => 1,
            ProxyMode::WebBridge => 2,
            ProxyMode::Custom => 3,
        };
        let radios = RadioGroup::vertical("proxy-mode")
            .selected_index(Some(mode))
            .children([
                Radio::new("proxy-mode-off").label(tr(keys::PROXY_DISABLE)),
                Radio::new("proxy-mode-system").label(tr(keys::PROXY_USE_SYSTEM_SETTINGS)),
                Radio::new("proxy-mode-bridge").label(tr(keys::Q_PREFS_BYPASS_BLOCKING)),
                Radio::new("proxy-mode-custom").label(tr(keys::PROXY_USE_CUSTOM)),
            ])
            .on_click(cx.listener(|this, &ix, window, cx| match ix {
                0 => this.set_proxy_mode(ManagedProxy::Off, cx),
                1 => this.set_proxy_mode(ManagedProxy::System, cx),
                2 => this.set_proxy_mode(ManagedProxy::WebBridge, cx),
                _ => this.use_custom_proxy(window, cx),
            }));
        self.setting_spot(
            &[
                "connection.mode",
                "connection.proxy_disable",
                "connection.proxy_system",
                "connection.proxy_bridge",
                "connection.proxy_custom",
            ],
            radio_block(radios),
            cx,
        )
    }

    fn proxy_switches(
        &self,
        state: &qiro::proxy::ProxyState,
        auto_switch_shown: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ipv6 = Self::connection_switch(
            "proxy-ipv6",
            state.prefer_ipv6,
            tr(keys::CONNECTION_TRY_IPV6),
            None,
            cx,
            |this, on, cx| {
                let _ = this.proxy_driver(|driver| driver.set_prefer_ipv6(on));
                cx.notify();
            },
        );
        // Without a calls switch, the IPv6 row stands in for it.
        let ipv6 = self.setting_stand_in(
            !state.enabled_supports_calls(),
            &["connection.proxy_for_calls"],
            ipv6,
            cx,
        );
        let mut out = vec![self.setting_spot(&["connection.ipv6"], ipv6, cx)];
        if state.enabled_supports_calls() {
            let use_for_calls = self
                .session()
                .is_some_and(|s| s.calls.prefs.use_proxy_for_calls);
            let row = Self::connection_switch(
                "proxy-calls",
                use_for_calls,
                tr(keys::PROXY_USE_FOR_CALLS),
                Some(tr(keys::Q_PREFS_ONLY_SOCKS5_PROXIES_CAN_CARRY)),
                cx,
                |this, on, cx| this.set_call_pref(|prefs| prefs.use_proxy_for_calls = on, cx),
            );
            out.push(self.setting_spot(&["connection.proxy_for_calls"], row, cx));
        }
        if !auto_switch_shown {
            return out;
        }
        let row = Self::connection_switch(
            "proxy-auto-switch",
            state.prefs.auto_switch,
            tr(keys::PROXY_AUTO_SWITCH),
            None,
            cx,
            |this, on, cx| this.set_proxy_auto_switch(Some(on), None, cx),
        );
        out.push(self.setting_spot(&["connection.auto_switch"], row, cx));
        if state.prefs.auto_switch {
            let current = state.prefs.timeout_secs();
            out.push(radio_block(
                RadioGroup::horizontal("proxy-auto-switch-timeout")
                    .selected_index(AUTO_SWITCH_TIMEOUTS.iter().position(|t| *t == current))
                    .children(AUTO_SWITCH_TIMEOUTS.iter().map(|secs| {
                        Radio::new(format!("proxy-auto-switch-{secs}"))
                            .label(trn(keys::PROXY_AUTO_SWITCH_TIMEOUT, *secs))
                    }))
                    .on_click(cx.listener(|this, &ix, _, cx| {
                        if let Some(&timeout) = AUTO_SWITCH_TIMEOUTS.get(ix) {
                            this.set_proxy_auto_switch(None, Some(timeout), cx);
                        }
                    })),
            ));
            out.push(
                rows::card_note(tr(keys::PROXY_AUTO_SWITCH_ABOUT), cx)
                    .pb_2()
                    .into_any_element(),
            );
        }
        out
    }

    fn proxy_list_block(
        &self,
        state: &qiro::proxy::ProxyState,
        auto_switch_shown: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list_ids: &'static [&'static str] = if auto_switch_shown {
            &["connection.proxy_list"]
        } else {
            &["connection.proxy_list", "connection.auto_switch"]
        };
        if state.entries().is_empty() {
            let line = if state.ops.loading() {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .children(crate::ui::gift_send_ui::waiting_rows(2))
                    .into_any_element()
            } else {
                div()
                    .pl(px(rows::ROW_TEXT_X))
                    .pr(px(18.))
                    .py_3()
                    .text_size(ROW_CAPTION_SIZE)
                    .text_color(text_muted())
                    .child(tr(keys::PROXY_DESCRIPTION))
                    .into_any_element()
            };
            return self.setting_spot(list_ids, line, cx);
        }
        let connected = self.session().is_some_and(|s| {
            matches!(
                s.connection,
                ConnectionState::Ready | ConnectionState::Updating
            )
        });
        let list = div()
            .flex()
            .flex_col()
            .gap_1()
            .p_1()
            .children(state.entries().iter().map(|entry| {
                let ping = state.pings.get(&entry.id).copied();
                let web = (entry.proxy.kind == ProxyKind::Web).then(|| {
                    qiro::proxy_web::WebRowView::for_entry(
                        entry.is_enabled,
                        connected,
                        state.carriers.failed_for(entry.id) || !state.can_enable(entry.proxy.kind),
                    )
                });
                self.proxy_row(entry, ping, web, cx)
            }));
        self.setting_spot(list_ids, list, cx)
    }

    fn proxy_actions(&self, state: &qiro::proxy::ProxyState, cx: &mut Context<Self>) -> AnyElement {
        let shareable = state
            .entries()
            .iter()
            .any(|p| p.proxy.share_link(false).is_some());
        let actions = div()
            .flex()
            .flex_col()
            .p_1()
            .child(
                action_row(
                    "proxy-add",
                    Some(IconName::Plus),
                    tr(keys::PROXY_ADD),
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_proxy_editor(None, false, window, cx);
                })),
            )
            .child(
                action_row(
                    "proxy-add-clipboard",
                    Some(IconName::Link),
                    tr(keys::PROXY_ADD_FROM_CLIPBOARD),
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.add_proxy_from_clipboard(cx))),
            )
            .when(shareable, |this| {
                this.child(
                    action_row(
                        "proxy-share-list",
                        Some(IconName::Copy),
                        tr(keys::PROXY_EDIT_SHARE_LIST_BUTTON),
                        false,
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.share_proxy_list(cx))),
                )
            });
        self.setting_spot(
            &[
                "connection.proxy_add",
                "connection.proxy_add_clipboard",
                "connection.proxy_share_list",
            ],
            actions,
            cx,
        )
    }
}

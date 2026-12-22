//! Proxy settings UI (`parity:proxy-settings`): the proxy list box, the
//! add / edit box, the `tg://proxy` link confirmation, and the shield
//! in the sidebar header / connection strip. Modeled on tdesktop's
//! `ProxiesBox`, `ProxyBox` and `ShowApplyConfirmation`
//! (`boxes/connection_box.cpp`); the data lives in TDLib, so everything
//! here is a view over `Session::proxy` plus driver calls.
#![deny(clippy::indexing_slicing)]
use super::app::QiroApp;
use super::shell::{DialogKind, QiroShell};
use super::*;
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::{Input, InputContentType, InputState};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::theme::ActiveTheme;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::calls::proxy::ProxyKind;
use qiro::lang::{keys, tr, tr_with};
use qiro::proxy::{
    AUTO_SWITCH_TIMEOUTS, PingStatus, ProxyDraft, ProxyEntry, ProxyIssue, ProxyMode, kind_label,
    parse_proxy_link, proxy_link_from_text,
};
use qiro::telegram::envelope::ConnectionState;
use std::rc::Rc;

/// All proxy-related UI state, in one field of [`QiroApp`].
#[derive(Default)]
pub(crate) struct ProxyUi {
    pub(crate) editor: Option<ProxyEditor>,
    /// One-line result of the last list action ("Proxy List copied…"); it
    /// hides itself, its timer being the stage's own task.
    pub(crate) notice: ProxyNotice,
    /// The "this exposes your IP" warning was confirmed for this run on
    /// this account: the field lives in the account's `SettingsUi`, so
    /// another account asks again (the warning is about the proxy this
    /// account's connection would use).
    pub(crate) ip_warning_acked: bool,
}

/// The add / edit box.
pub(crate) struct ProxyEditor {
    id: Option<i32>,
    kind: ProxyKind,
    /// Adding from the "Use custom proxy" radio enables the new proxy.
    enable_on_save: bool,
    http_only: bool,
    comment: String,
    server: Entity<InputState>,
    /// The web proxy's address (host and optional base path).
    web_host: Entity<InputState>,
    port: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    secret: Entity<InputState>,
    error: Option<String>,
    save: ProxySave,
}

/// Where the editor's Save stands: being edited, or sent and waiting for
/// TDLib's answer. The box closes on that request's answer; a refusal (or
/// an answer that never comes) puts it back to `Editing` with its error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProxySave {
    Editing,
    Saving(qiro::ids::RequestId),
}

/// Editor validation message (tdesktop highlights the bad field; Qiro
/// says what is wrong in one line).
pub(crate) fn editor_issue_message(kind: ProxyKind, issue: ProxyIssue) -> String {
    match (issue, kind) {
        (ProxyIssue::Invalid, ProxyKind::Web) => tr(keys::Q_PREFS_ENTER_A_WEB_PROXY_ADDRESS).into(),
        (ProxyIssue::Invalid, ProxyKind::Mtproto) => tr(keys::Q_PREFS_ENTER_A_SERVER_A_PORT).into(),
        (ProxyIssue::Invalid, _) => tr(keys::Q_PREFS_ENTER_A_SERVER_AND_A).into(),
        (other, _) => other.message().into(),
    }
}

fn input(
    window: &mut Window,
    cx: &mut Context<QiroApp>,
    placeholder: &'static str,
    value: &str,
    masked: bool,
) -> Entity<InputState> {
    let value = value.to_string();
    cx.new(|cx| {
        InputState::new(window, cx)
            .masked(masked)
            .placeholder(placeholder)
            .default_value(value)
            .submit_on_enter(false)
    })
}

impl QiroApp {
    /// Settings → Connection, with the proxy list freshly fetched. The
    /// sign-in screen draws no Settings window, so there the list opens
    /// as a box over it.
    pub(crate) fn open_proxy_list(&mut self, cx: &mut Context<Self>) {
        if self.pane_mode() == super::app::PaneMode::Connecting {
            self.auth_ui.proxy_list_open = true;
            self.open_box(DialogKind::ProxyList);
        } else {
            self.open_settings(Some(qiro::settings_catalog::Page::Connection), cx);
        }
        self.fetch_proxy_list();
        cx.notify();
    }

    /// The box is the sign-in screen's: it is drawn only while that
    /// screen is, so a box left open when the account reaches Ready never
    /// lands over the chat list.
    pub(super) fn proxy_list_box_shown(&self) -> bool {
        self.auth_ui.proxy_list_open && self.pane_mode() == super::app::PaneMode::Connecting
    }

    pub(crate) fn fetch_proxy_list(&mut self) {
        self.settings.proxy.notice = ProxyNotice::Hidden;
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.fetch_proxies();
        }
    }

    /// Run a driver call; demo sessions have no driver, so say so.
    fn proxy_driver<R>(
        &mut self,
        f: impl FnOnce(&mut qiro::connect::ConnectDriver<qiro::connect::LiveSender>) -> R,
    ) -> Option<R> {
        match self.live.as_mut() {
            Some(live) => Some(f(&mut live.driver)),
            None => {
                self.set_note(StatusNote::silent(tr(
                    keys::Q_PREFS_DEMO_PROXY_SETTINGS_ARE_NOT,
                )));
                None
            }
        }
    }

    pub(super) fn open_proxy_editor(
        &mut self,
        id: Option<i32>,
        enable_on_save: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = id.and_then(|id| {
            self.session()
                .and_then(|s| s.settings.proxy.find(id).cloned())
        });
        let (kind, draft, comment) = match &existing {
            Some(entry) => (entry.proxy.kind, entry.proxy.clone(), entry.comment.clone()),
            None => (
                ProxyKind::Socks5,
                ProxyDraft::empty(ProxyKind::Socks5),
                String::new(),
            ),
        };
        let port = if draft.port == 0 {
            String::new()
        } else {
            draft.port.to_string()
        };
        self.settings.proxy.editor = Some(ProxyEditor {
            id: existing.as_ref().map(|e| e.id),
            kind,
            enable_on_save,
            http_only: draft.http_only,
            comment,
            server: input(window, cx, tr(keys::Q_PREFS_HOSTNAME), &draft.server, false),
            web_host: input(
                window,
                cx,
                tr(keys::PROXY_WEB_HOST_PH),
                &if kind == ProxyKind::Web {
                    draft.display_address()
                } else {
                    String::new()
                },
                false,
            ),
            port: input(window, cx, tr(keys::PROXY_BOX_PORT), &port, false),
            username: input(
                window,
                cx,
                tr(keys::PROXY_BOX_USERNAME),
                &draft.username,
                false,
            ),
            password: input(
                window,
                cx,
                tr(keys::PROXY_BOX_PASSWORD),
                &draft.password,
                true,
            ),
            secret: input(window, cx, tr(keys::PROXY_BOX_SECRET), &draft.secret, false),
            error: None,
            save: ProxySave::Editing,
        });
        if let Some(editor) = &self.settings.proxy.editor {
            let first = if kind == ProxyKind::Web {
                &editor.web_host
            } else {
                &editor.server
            };
            first.update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    pub(in crate::ui) fn close_proxy_editor(&mut self, cx: &mut Context<Self>) {
        self.forget_proxy_saving();
        self.settings.proxy.editor = None;
        cx.notify();
    }

    /// The editor stops waiting for its request.
    fn forget_proxy_saving(&mut self) {
        let Some(ProxySave::Saving(request)) = self
            .settings
            .proxy
            .editor
            .as_ref()
            .map(|editor| editor.save)
        else {
            return;
        };
        if let Some(live) = self.live.as_mut() {
            live.driver.session.users_state.saves.forget(request);
        }
    }

    /// Each frame of the window that hosts the editor: take the answer of
    /// the saving request. Saved closes the box; a refusal puts it back
    /// with its error.
    pub(in crate::ui) fn proxy_saving_upkeep(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ProxySave::Saving(request)) = self
            .settings
            .proxy
            .editor
            .as_ref()
            .map(|editor| editor.save)
        else {
            return;
        };
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let session = &mut live.driver.session;
        let outcome = session
            .users_state
            .saves
            .take_outcome(request, &session.requests);
        match outcome {
            qiro::state::SaveOutcome::Saving => {}
            qiro::state::SaveOutcome::Saved => {
                self.settings.proxy.editor = None;
                self.close_kit_dialog_if_done(DialogKind::ProxyEdit, window, cx);
                cx.notify();
            }
            qiro::state::SaveOutcome::Failed(_) | qiro::state::SaveOutcome::Unknown => {
                if let Some(editor) = self.settings.proxy.editor.as_mut() {
                    editor.save = ProxySave::Editing;
                    editor.error = Some(tr(keys::Q_PREFS_COULDNT_SAVE_THE_PROXY_TRY).into());
                }
                cx.notify();
            }
        }
    }

    /// Validate the editor and send `addProxy` / `editProxy`.
    fn save_proxy_editor(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.settings.proxy.editor.as_ref() else {
            return;
        };
        if editor.save != ProxySave::Editing {
            return;
        }
        let mut draft = if editor.kind == ProxyKind::Web {
            ProxyDraft::web(
                editor.web_host.read(cx).value().as_ref(),
                editor.secret.read(cx).value().as_ref(),
            )
        } else {
            ProxyDraft::empty(editor.kind)
        };
        if editor.kind != ProxyKind::Web {
            draft.server = editor.server.read(cx).value().to_string();
            draft.port = editor.port.read(cx).value().trim().parse().unwrap_or(0);
        }
        draft.http_only = editor.http_only;
        if editor.kind == ProxyKind::Mtproto {
            draft.secret = editor.secret.read(cx).value().to_string();
        } else if editor.kind != ProxyKind::Web {
            draft.username = editor.username.read(cx).value().to_string();
            draft.password = editor.password.read(cx).value().to_string();
        }
        let (id, enable_on_save, kind, comment) = (
            editor.id,
            editor.enable_on_save,
            editor.kind,
            editor.comment.clone(),
        );
        let fail = |this: &mut Self, message: String| {
            if let Some(editor) = this.settings.proxy.editor.as_mut() {
                editor.error = Some(message);
            }
        };
        let draft = match draft.validated() {
            Ok(draft) => draft,
            Err(issue) => {
                fail(self, editor_issue_message(kind, issue));
                cx.notify();
                return;
            }
        };
        let duplicate = self.session().is_some_and(|s| {
            s.settings
                .proxy
                .entries()
                .iter()
                .any(|p| Some(p.id) != id && p.proxy.same_endpoint(&draft))
        });
        if duplicate {
            fail(
                self,
                tr(keys::PROXY_ADD_FROM_CLIPBOARD_EXISTING_TOAST).into(),
            );
            cx.notify();
            return;
        }
        let was_enabled = id.is_some_and(|id| {
            self.session()
                .and_then(|s| s.settings.proxy.find(id))
                .is_some_and(|p| p.is_enabled)
        });
        if was_enabled && kind == ProxyKind::Web {
            fail(
                self,
                tr(keys::Q_PREFS_SWITCH_THE_PROXY_OFF_BEFORE_WEB).into(),
            );
            cx.notify();
            return;
        }
        let sent = self.proxy_driver(|driver| match id {
            Some(id) => driver.edit_proxy(id, &draft, was_enabled, &comment),
            None => driver.add_proxy(&draft, enable_on_save, &comment),
        });
        match sent {
            Some(Ok(request)) => {
                if let Some(live) = self.live.as_mut() {
                    live.driver.session.users_state.saves.watch(request);
                }
                if let Some(editor) = self.settings.proxy.editor.as_mut() {
                    editor.error = None;
                    editor.save = ProxySave::Saving(request);
                }
            }
            None => self.settings.proxy.editor = None,
            Some(Err(_)) => fail(self, tr(keys::Q_PREFS_COULDNT_SAVE_THE_PROXY_TRY).into()),
        }
        cx.notify();
    }

    fn enable_proxy_entry(&mut self, id: i32, cx: &mut Context<Self>) {
        // Only a build without a carrier host refuses a web proxy.
        let unhostable = self.session().is_some_and(|s| {
            s.settings
                .proxy
                .find(id)
                .is_some_and(|p| !s.settings.proxy.can_enable(p.proxy.kind))
        });
        if unhostable {
            self.proxy_notice(tr(keys::Q_PREFS_WEB_PROXIES_ARENT_SUPPORTED_YET), cx);
            cx.notify();
            return;
        }
        let _ = self.proxy_driver(|driver| driver.enable_proxy(id));
        cx.notify();
    }

    /// Radios "Disable proxy" (`use_system` false) and "Use system proxy
    /// settings" (true).
    fn set_proxy_mode(&mut self, use_system: bool, cx: &mut Context<Self>) {
        let _ = self.proxy_driver(|driver| driver.set_proxy_mode(use_system));
        cx.notify();
    }

    /// Deleting the proxy in use falls back to the system proxy settings,
    /// as tdesktop's `ProxiesBoxController::setDeleted` does.
    /// The removal goes out first; the system-proxy fallback is set only
    /// when it was sent, so a removal that could not go out (no connection)
    /// leaves the saved preference matching the proxy that is still enabled.
    fn delete_proxy_entry(&mut self, id: i32, cx: &mut Context<Self>) {
        let sent = self.proxy_driver(|driver| {
            let was_enabled = driver.session.settings.proxy.enabled().map(|p| p.id) == Some(id);
            let sent = driver.remove_proxy(id);
            if sent.is_ok() && was_enabled {
                driver.session.settings.proxy.prefs.use_system = true;
                let _ = driver.save_proxy_prefs();
            }
            sent
        });
        if let Some(Err(_)) = sent {
            self.proxy_notice(tr(keys::Q_PREFS_COULDNT_SAVE_THE_PROXY_TRY), cx);
        }
        cx.notify();
    }

    fn ping_proxy_entry(&mut self, id: i32, cx: &mut Context<Self>) {
        let _ = self.proxy_driver(|driver| driver.ping_listed_proxy(id));
        cx.notify();
    }

    fn copy_proxy_link(&mut self, id: i32, cx: &mut Context<Self>) {
        let link = self
            .session()
            .and_then(|s| s.settings.proxy.find(id))
            .and_then(|p| p.proxy.share_link(false));
        match link {
            Some(link) => {
                cx.write_to_clipboard(ClipboardItem::new_string(link));
                self.proxy_notice(tr(keys::USERNAME_COPIED), cx);
            }
            None => {
                self.proxy_notice(tr(keys::Q_PREFS_HTTP_PROXIES_CANT_BE_SHARED), cx);
            }
        }
        cx.notify();
    }

    /// tdesktop "Share Proxy List": every shareable link, one per line.
    fn share_proxy_list(&mut self, cx: &mut Context<Self>) {
        let links: Vec<String> = self
            .session()
            .map(|s| {
                s.settings
                    .proxy
                    .entries()
                    .iter()
                    .filter_map(|p| p.proxy.share_link(false))
                    .collect()
            })
            .unwrap_or_default();
        if links.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(links.join("\n")));
        self.proxy_notice(tr(keys::PROXY_EDIT_SHARE_LIST_TOAST), cx);
        cx.notify();
    }

    /// tdesktop "Add proxy from clipboard".
    fn add_proxy_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        let notice = match proxy_link_from_text(&text) {
            None => tr(keys::PROXY_ADD_FROM_CLIPBOARD_FAILED_TOAST).to_string(),
            Some(Err(issue)) => issue.message().to_string(),
            Some(Ok(draft)) => {
                let exists = self.session().is_some_and(|s| {
                    s.settings
                        .proxy
                        .entries()
                        .iter()
                        .any(|p| p.proxy.same_endpoint(&draft))
                });
                if exists {
                    tr(keys::PROXY_ADD_FROM_CLIPBOARD_EXISTING_TOAST).to_string()
                } else {
                    match self.proxy_driver(|driver| driver.add_proxy(&draft, false, "")) {
                        Some(Ok(_)) => tr(keys::PROXY_ADD_FROM_CLIPBOARD_GOOD_TOAST).to_string(),
                        _ => tr(keys::Q_PREFS_COULDNT_ADD_THE_PROXY_TRY).to_string(),
                    }
                }
            }
        };
        self.proxy_notice(notice, cx);
        cx.notify();
    }

    /// Radio "Use custom proxy": enable the most recently used proxy, or
    /// open the add box when the list is empty.
    fn use_custom_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let preferred = self.session().and_then(|s| {
            s.settings
                .proxy
                .entries()
                .iter()
                .filter(|p| s.settings.proxy.can_enable(p.proxy.kind))
                .max_by_key(|p| p.last_used_date)
                .map(|p| p.id)
        });
        match preferred {
            Some(id) => self.enable_proxy_entry(id, cx),
            None => self.open_proxy_editor(None, true, window, cx),
        }
    }

    fn set_proxy_auto_switch(
        &mut self,
        on: Option<bool>,
        secs: Option<u32>,
        cx: &mut Context<Self>,
    ) {
        let _ = self.proxy_driver(|driver| {
            // The clock restarts with the new settings (the state does it).
            driver.session.settings.proxy.set_auto_switch(on, secs);
            driver.save_proxy_prefs()
        });
        cx.notify();
    }

    /// Entry point for a launch / OS link: show the confirmation box (or
    /// the reason the link is unusable). `false` when it is not a proxy
    /// link.
    pub(super) fn handle_proxy_link(&mut self, link: &str, cx: &mut Context<Self>) -> bool {
        let Some(parsed) = parse_proxy_link(link) else {
            return false;
        };
        match parsed {
            Ok(draft) => {
                if let Some(proxy) = self.link_box_state_mut() {
                    proxy.open_link(draft);
                }
                self.open_box(crate::ui::shell::DialogKind::ProxyLink);
                if let Some(live) = self.live.as_mut() {
                    let _ = live.driver.maybe_fetch_proxies();
                }
            }
            Err(issue) => {
                self.message_ui.deep_link_info = Some(issue.message().into());
            }
        }
        cx.notify();
        true
    }

    /// The proxy state that holds the link box: the live session's, or the
    /// demo's.
    fn link_box_state_mut(&mut self) -> Option<&mut qiro::proxy::ProxyState> {
        self.session_mut().map(|s| &mut s.settings.proxy)
    }

    pub(in crate::ui) fn close_proxy_link(&mut self, cx: &mut Context<Self>) {
        if let Some(proxy) = self.link_box_state_mut() {
            proxy.close_link();
        }
        cx.notify();
    }

    /// "Connect Proxy": enable the listed proxy, or add and enable it.
    fn connect_link_proxy(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.link_box_state_mut().and_then(|p| p.take_link()) else {
            return;
        };
        let existing = self.session().and_then(|s| {
            s.settings
                .proxy
                .entries()
                .iter()
                .find(|p| p.proxy.same_endpoint(&draft))
                .map(|p| p.id)
        });
        let switchable = self
            .session()
            .is_none_or(|s| s.settings.proxy.can_enable(draft.kind));
        if existing.is_some() && !switchable {
            // Nothing to add and nothing to switch to: say so.
            self.proxy_notice(tr(keys::PROXY_ADD_FROM_CLIPBOARD_EXISTING_TOAST), cx);
            cx.notify();
            return;
        }
        let _ = self.proxy_driver(|driver| match existing {
            Some(id) => driver.enable_proxy(id),
            None => driver.add_proxy(&draft, true, ""),
        });
        cx.notify();
    }

    fn check_link_proxy(&mut self, cx: &mut Context<Self>) {
        let acked = self.settings.proxy.ip_warning_acked;
        let _ = self.proxy_driver(|driver| {
            if acked {
                let _ = driver.ping_link_proxy();
            } else {
                driver.session.settings.proxy.warn_link();
            }
        });
        cx.notify();
    }

    fn confirm_link_ip_warning(&mut self, cx: &mut Context<Self>) {
        self.settings.proxy.ip_warning_acked = true;
        self.check_link_proxy(cx);
    }

    /// The shield button for the sidebar header: shown while a proxy is
    /// enabled (tdesktop's `proxyButton`); a checked shield once
    /// connected, a plain one while connecting.
    pub(super) fn proxy_shield_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        if !session.settings.proxy.shield() {
            return None;
        }
        let connected = matches!(
            session.connection,
            ConnectionState::Ready | ConnectionState::Updating
        );
        Some(
            Button::new("proxy-shield")
                .icon(if connected {
                    gpui_kit::assets::IconName::ShieldCheck
                } else {
                    gpui_kit::assets::IconName::Shield
                })
                .ghost()
                .with_size(self.control_size())
                .tooltip(if connected {
                    tr(keys::Q_PREFS_PROXY_ENABLED)
                } else {
                    tr(keys::CONNECTION_PROXY_CONNECTING)
                })
                .accessibility_label(tr(keys::PROXY_SETTINGS))
                .on_click(cx.listener(|this, _, _, cx| this.open_proxy_list(cx)))
                .into_any_element(),
        )
    }

    /// "Proxy settings" link for the connection strip while connecting,
    /// with tdesktop's proxy shield (`ProxyIcon` in
    /// `window_connecting_widget.cpp`) in front while a proxy is enabled.
    pub(super) fn proxy_strip_link(&self, cx: &mut Context<Self>) -> AnyElement {
        let shield = self
            .session()
            .is_some_and(|s| s.settings.proxy.shield())
            .then(|| {
                Icon::new(gpui_kit::assets::IconName::Shield)
                    .size(px(16.))
                    .text_color(cx.theme().muted_foreground)
            });
        div()
            .flex()
            .items_center()
            .gap_1()
            .children(shield)
            .child(
                Button::new("proxy-strip-settings")
                    .label(tr(keys::PROXY_SETTINGS))
                    .ghost()
                    .xsmall()
                    .on_click(cx.listener(|this, _, _, cx| this.open_proxy_list(cx))),
            )
            .into_any_element()
    }

    fn editor_field(cx: &mut Context<Self>, label: &'static str, field: impl IntoElement) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(field)
    }
}

crate::ui::shell::register_dialogs! {
    ProxyEdit => DialogSpec::new(
        // The edit / link boxes open over the list, so they rank first.
        3000,
        |app| app.settings.proxy.editor.is_some(),
        QiroApp::build_proxy_edit_dialog,
    )
    .close(|app, _, cx| app.close_proxy_editor(cx)),

    /// The proxy list over the sign-in screen; under the edit and link
    /// boxes it opens.
    ProxyList => DialogSpec::new(
        3200,
        |app| app.proxy_list_box_shown(),
        QiroApp::build_proxy_list_dialog,
    )
    .close(|app, _, cx| app.close_proxy_list_box(cx)),

    ProxyLink => DialogSpec::new(
        3100,
        |app| app.session().is_some_and(|s| s.settings.proxy.link.is_open()),
        QiroApp::build_proxy_link_dialog,
    )
    .close(|app, _, cx| app.close_proxy_link(cx)),
}

mod build_proxy_edit_dialog;
mod notice;
pub(crate) use notice::ProxyNotice;
mod build_proxy_list_dialog;
#[cfg(test)]
mod login_box_tests;
mod proxy_row;
mod settings_body;
mod web_demo;
#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod web_ui_tests;

#[cfg(test)]
mod tests {
    use super::editor_issue_message;
    use super::proxy_row::{row_subtitle, row_title};
    use qiro::calls::proxy::ProxyKind;
    use qiro::proxy::{PingStatus, ProxyDraft, ProxyEntry, ProxyIssue};

    fn entry() -> ProxyEntry {
        let mut proxy = ProxyDraft::empty(ProxyKind::Mtproto);
        proxy.server = "mt.example".into();
        proxy.port = 443;
        ProxyEntry {
            id: 4,
            last_used_date: 0,
            is_enabled: false,
            comment: String::new(),
            proxy,
        }
    }

    #[test]
    fn rows_show_endpoint_type_and_status() {
        let e = entry();
        assert_eq!(row_title(&e), "mt.example:443");
        assert_eq!(row_subtitle(&e, None, None), "MTPROTO · not tested");
        assert_eq!(
            row_subtitle(&e, Some(PingStatus::Available(42)), None),
            "MTPROTO · available (ping: 42 ms)"
        );
        assert_eq!(
            row_subtitle(
                &e,
                Some(PingStatus::Checking(qiro::ids::RequestId(1))),
                None
            ),
            "MTPROTO · checking…"
        );
        assert_eq!(
            row_subtitle(&e, Some(PingStatus::Unavailable), None),
            "MTPROTO · not available"
        );
    }

    #[test]
    fn editor_messages_name_the_missing_field() {
        assert!(editor_issue_message(ProxyKind::Mtproto, ProxyIssue::Invalid).contains("secret"));
        assert!(!editor_issue_message(ProxyKind::Socks5, ProxyIssue::Invalid).contains("secret"));
        assert_eq!(
            editor_issue_message(ProxyKind::Mtproto, ProxyIssue::Unsupported),
            "Qiro doesn't support this proxy type or the proxy link is invalid."
        );
    }
}

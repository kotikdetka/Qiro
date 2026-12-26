//! Screenshot demos: security.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::demo::{demo_sessions, demo_storage_stats};
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use crate::ui::status_note::StatusNote;
use crate::ui::*;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::settings::ThemeChoice;
use qiro::state::fetch::Fetch;
use std::sync::atomic::Ordering;

register_demos![
    DemoSpec::chats(
        "ready-marketplace-gift",
        "screenshot demo — collectible gift quote (no purchase)"
    )
    .setup(QiroApp::demo_ready_marketplace_gift),
    // Slice A3: Active Sessions overlay (injected, no live Telegram) —
    // fixture `getActiveSessions` sessions (current device + two other
    // sessions + one incomplete login attempt), dialog open.
    DemoSpec::chats(
        "ready-sessions",
        "screenshot demo — active sessions (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_ready_sessions),
    // Appearance dialog with the Spelling / Check spelling row visible.
    DemoSpec::chat_list("ready-spellcheck-toggle").setup(QiroApp::demo_appearance),
    // Appearance dialog for the "Open Telegram links with Qiro" row.
    // `QIRO_DEMO_LINK_HANDLER=checking` pins the first-read state;
    // otherwise the real read runs. `QIRO_DEMO_THEME=dark` for dark.
    DemoSpec::chat_list("ready-link-handler-row").setup(QiroApp::demo_link_handler_row),
    // Phase S2: storage-usage overlay (injected, no live Telegram) —
    // fixture `getStorageStatistics` stats with the "Secret media and
    // files" category, dialog open.
    DemoSpec::chats(
        "ready-storage-usage",
        "screenshot demo — data & storage (injected, no live Telegram)"
    )
    .setup(QiroApp::demo_ready_storage_usage),
    // The passcode box over Settings. `QIRO_DEMO_VIEW`: off (default), on,
    // create, change, remove.
    DemoSpec::chat_list("ready-passcode").setup(QiroApp::demo_passcode),
    // The cloud password box over Settings. `QIRO_DEMO_VIEW`: on (default),
    // off, pending, done, enable, change, disable, email, login, login-code,
    // recover, recover-code.
    DemoSpec::chat_list("ready-twofa").setup(QiroApp::demo_twofa),
];

impl QiroApp {
    fn demo_passcode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::passcode::PasscodeView;
        let view = std::env::var("QIRO_DEMO_VIEW").unwrap_or_default();
        self.account.passcode.demo = true;
        self.account.passcode.enabled = !matches!(view.as_str(), "" | "off" | "create");
        self.open_settings(Some(qiro::settings_catalog::Page::Privacy), cx);
        self.open_passcode(cx);
        let view = match view.as_str() {
            "create" => PasscodeView::Create,
            "change" => PasscodeView::Change,
            "remove" => PasscodeView::Remove,
            _ => return,
        };
        self.goto_passcode_view(view, window, cx);
    }

    fn demo_twofa(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::ui::dialogs::TwofaView;
        use qiro::state::{PasswordCache, TwofaFlow, TwofaNotice};
        use qiro::telegram::envelope::{PasswordState, PendingRecoveryEmail};
        let view = std::env::var("QIRO_DEMO_VIEW").unwrap_or_default();
        let (page, flow) = match view.as_str() {
            "enable" => (TwofaView::Enable, TwofaFlow::Idle),
            "change" => (TwofaView::Change, TwofaFlow::Idle),
            "disable" => (TwofaView::Disable, TwofaFlow::Idle),
            "email" => (TwofaView::Email, TwofaFlow::Idle),
            "login" => (TwofaView::LoginEmail, TwofaFlow::Idle),
            "login-code" => (
                TwofaView::LoginEmail,
                TwofaFlow::LoginEmailCode("n***@example.com".into()),
            ),
            "recover" => (TwofaView::Recover, TwofaFlow::Idle),
            "recover-code" => (
                TwofaView::Recover,
                TwofaFlow::RecoveryCode("r***@example.com".into()),
            ),
            "done" => (
                TwofaView::Status,
                TwofaFlow::Done(TwofaNotice::LoginEmailChanged),
            ),
            _ => (TwofaView::Status, TwofaFlow::Idle),
        };
        self.open_settings(Some(qiro::settings_catalog::Page::Privacy), cx);
        self.open_twofa(cx);
        self.goto_twofa_view(page, window, cx);
        if let Some(session) = self.demo_session.as_mut() {
            let has_password = !matches!(view.as_str(), "off" | "pending" | "enable");
            session.auth_state.password_state = PasswordCache::Fresh(PasswordState {
                has_password,
                password_hint: if has_password { "first pet" } else { "" }.into(),
                has_recovery_email_address: has_password,
                has_passport_data: false,
                pending_email: (view == "pending").then(|| PendingRecoveryEmail {
                    pattern: "r***@example.com".into(),
                    code_length: 6,
                }),
                login_email_address_pattern: "l***@example.com".into(),
                pending_reset_date: 0,
            });
            session.auth_state.twofa_flow = flow;
        }
    }

    fn demo_ready_marketplace_gift(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut()
            && let Some(quote) = qiro::marketplace::GiftQuote::parse(
                &serde_json::json!({"name":"PlushPepe-123","title":"Plush Pepe","resale_parameters":{"star_count":25,"gram_cent_count":0,"gram_only":false}}),
            )
        {
            session.payments.gift_text_length_max = Some(128);
            session.payments.marketplace_gift = Some(qiro::marketplace::GiftPurchase {
                chat_id: ChatId(11),
                recipient: qiro::telegram::envelope::MessageSender::User { user_id: 11 },
                recipient_name: "Demo chat A".into(),
                requested_name: quote.name.clone(),
                asked: qiro::ids::RequestId(1),
                stage: qiro::marketplace::GiftPurchaseStage::Quoted {
                    price: quote.stars,
                    quote,
                    note: Some("Injected quote — no purchase is sent in this demo.".into()),
                },
            });
        }
        self.payments
            .marketplace_name_input
            .update(cx, |input, cx| input.set_value("PlushPepe-123", window, cx));
        self.payments
            .marketplace_comment_input
            .update(cx, |input, cx| {
                input.set_value("A little gift for you 🎁", window, cx)
            });
        self.payments.marketplace.open_for(ChatId(11), false);
        self.payments.marketplace.asked(qiro::ids::RequestId(1));
    }

    pub(crate) fn demo_ready_sessions(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        // Slice A3: Active Sessions fixture — fixture sessions (current
        // device, two other sessions, one incomplete login attempt) with
        // the overlay open (injected, no live Telegram).
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            session.settings.sessions = Fetch::Ready(demo_sessions());
        }
        self.open_sessions(cx);
        if std::env::var_os("QIRO_DEMO_DEVICE_LINK").is_some() {
            self.privacy.device_link = crate::ui::device_qr::DeviceLink::Confirm(
                zeroize::Zeroizing::new("tg://login?token=AQID".into()),
            );
        }
        self.set_note(StatusNote::silent("screenshot demo — active sessions"));
    }

    pub(crate) fn demo_ready_storage_usage(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Slice S4: Data & Storage fixture — fixture stats (including the
        // secret category and per-chat rows) plus seeded per-network
        // download settings, with the dialog open (injected, no live
        // Telegram).
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            session.settings.storage_stats.succeed(demo_storage_stats());
            session.settings.data_storage = demo_data_storage_prefs();
            session.settings.storage_clear = qiro::state::StorageClear::Freed(54_525_952);
        }
        self.open_settings(Some(qiro::settings_catalog::Page::DataStorage), cx);
        self.set_note(StatusNote::silent("screenshot demo — data & storage"));
    }

    fn demo_link_handler_row(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.appearance.theme = if std::env::var("QIRO_DEMO_THEME").as_deref() == Ok("dark") {
            ThemeChoice::Dark
        } else {
            ThemeChoice::Light
        };
        let checking = std::env::var("QIRO_DEMO_LINK_HANDLER").as_deref() == Ok("checking");
        qiro::link_handler::demo_pin(if checking {
            qiro::link_handler::DemoPin::Unread
        } else {
            qiro::link_handler::DemoPin::Off
        });
        self.open_settings_on(qiro::settings_catalog::Page::System, cx);
        self.set_note(StatusNote::silent("screenshot demo — default app row"));
    }

    fn demo_appearance(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        // Settings → Appearance: the Appearance page over the
        // ReadyChats fixture (injected, no live Telegram). Non-default
        // values so the screenshot shows the slice live: dark theme,
        // blue accent, dark wallpaper, 16px message text. They are only
        // in-memory for the demo — `apply_appearance` (end of this fn)
        // picks them up; nothing is persisted.
        self.chat_prefs.spellcheck_enabled = true;
        // stories-high-contrast: `QIRO_DEMO_THEME=high-contrast`
        // captures the dialog with the HC theme selected.
        self.appearance.theme = match std::env::var("QIRO_DEMO_THEME").as_deref() {
            Ok("high-contrast") => ThemeChoice::HighContrast,
            Ok("light") => ThemeChoice::Light,
            _ => ThemeChoice::Dark,
        };
        self.appearance.accent_rgb = 0x2f81f7;
        self.appearance.wallpaper = qiro::settings::WallpaperSource::Color(0x0e1621);
        self.appearance.font_size_px = 16;
        self.open_settings_on(qiro::settings_catalog::Page::Appearance, cx);
        self.set_note(StatusNote::silent("screenshot demo — appearance settings"));
    }
}

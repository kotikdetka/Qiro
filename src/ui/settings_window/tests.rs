//! The settings window in the UI (needs the `demo-capture` feature for
//! gpui-kit's test support): it covers the chats, pages switch from the
//! sidebar, boxes open over it, Esc steps back, Log out (on the Account
//! page) asks first, and a narrow window shows the list and a page in turn.

use super::SubPage;
use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::ids::ChatId;
use qiro::settings_catalog::Page;

fn new_app(
    cx: &mut TestAppContext,
    width: f32,
) -> (Entity<QiroApp>, Entity<QiroShell>, VisualTestContext) {
    new_app_sized(cx, width, 800.)
}

fn new_app_sized(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
) -> (Entity<QiroApp>, Entity<QiroShell>, VisualTestContext) {
    let root = qiro::scratch::process_dir("qiro-settings-window");
    let _ = std::fs::create_dir_all(&root);
    qiro::settings::use_isolated_app_root(root);
    cx.update(gpui_kit::init);
    cx.update(crate::ui::bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(width), px(height)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some((view, shell.clone()));
        Root::new(shell, window, cx)
    });
    let (app, shell) = slot.borrow().clone().expect("app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, shell, vcx)
}

/// Where `selector` starts and how wide it is.
fn span(
    vcx: &mut VisualTestContext,
    selector: &'static str,
) -> (gpui_kit::Pixels, gpui_kit::Pixels) {
    let bounds = vcx.debug_bounds(selector).expect(selector);
    (bounds.origin.x, bounds.size.width)
}

fn frames(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    // Past the page slide.
    vcx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    for _ in 0..2 {
        vcx.update(|window, cx| window.render_frame(cx));
    }
}

fn shown(vcx: &mut VisualTestContext, selector: &'static str) -> bool {
    vcx.debug_bounds(selector).is_some()
}

/// Scrolls the page to its end: the card is at most 900 tall.
pub(super) fn to_page_end(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) {
    app.read_with(vcx, |app, _| app.settings.page_scroll.scroll_to_bottom());
    frames(vcx);
}

fn open_dialog(shell: &Entity<QiroShell>, vcx: &mut VisualTestContext) -> Option<DialogKind> {
    vcx.run_until_parked();
    vcx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    vcx.update(|window, cx| window.render_frame(cx));
    shell.read_with(vcx, |shell, _| shell.open_dialog.kind())
}

#[gpui_kit::test]
fn settings_cover_the_chats_and_esc_brings_them_back(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    frames(vcx);
    assert!(!shown(vcx, "settings-window"));
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    assert!(shown(vcx, "settings-window"));
    // The modal is one column: the list until a page is chosen.
    assert!(shown(vcx, "settings-sidebar"));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    app.read_with(vcx, |app, _| assert!(!app.settings.open()));
    assert!(!shown(vcx, "settings-window"));
}

#[gpui_kit::test]
fn pages_switch_and_esc_leaves_a_subpage_first(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    app.update(vcx, |app, cx| app.show_settings_page(Page::Privacy, cx));
    frames(vcx);
    assert!(shown(vcx, "settings-page-privacy"));
    app.update(vcx, |app, cx| {
        app.show_settings_sub(SubPage::AskQuestion, cx)
    });
    frames(vcx);
    assert!(shown(vcx, "settings-page-about"));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    app.read_with(vcx, |app, _| {
        assert!(app.settings.open());
        assert_eq!(app.settings.page(), Some(Page::Privacy));
        assert_eq!(app.settings.sub(), None);
    });
}

/// Back walks the way the user came, not the page's place in the list; a
/// page opened from outside Settings has no arrow and Escape closes it.
#[gpui_kit::test]
fn back_goes_where_the_user_came_from(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        app.show_settings_sub(SubPage::Qiro, cx);
        app.show_settings_page(Page::Privacy, cx);
        app.show_settings_page(Page::Devices, cx);
    });
    frames(vcx);
    for page in ["settings-page-privacy", "settings-page-telegram"] {
        vcx.update(|window, cx| window.click("settings-page-back", cx));
        frames(vcx);
        assert!(shown(vcx, page), "{page}");
    }
    app.read_with(vcx, |app, _| {
        assert_eq!(app.settings.sub(), Some(SubPage::Qiro))
    });
    vcx.update(|window, cx| window.click("settings-page-back", cx));
    frames(vcx);
    assert!(shown(vcx, "settings-sidebar"));
    app.update(vcx, |app, cx| {
        app.close_settings();
        app.open_settings(Some(Page::Privacy), cx);
    });
    frames(vcx);
    assert!(!shown(vcx, "settings-page-back"));
    vcx.simulate_keystrokes("escape");
    app.read_with(vcx, |app, _| assert!(!app.settings.open()));
}

#[gpui_kit::test]
fn a_box_opens_over_settings_and_closing_it_comes_back(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Account), cx);
        cx.notify();
    });
    frames(vcx);
    // Accounts open from the menu now; the box still opens over Settings.
    app.update(vcx, |app, cx| app.open_accounts(cx));
    assert_eq!(open_dialog(&shell, vcx), Some(DialogKind::Accounts));
    app.update(vcx, |app, cx| {
        app.account.accounts.dialog = crate::ui::accounts::AccountsDialog::Closed;
        cx.notify();
    });
    assert_eq!(open_dialog(&shell, vcx), None);
    app.read_with(vcx, |app, _| assert!(app.settings.open()));
    assert!(shown(vcx, "settings-page-account"));
}

#[gpui_kit::test]
fn log_out_asks_before_signing_out(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app_sized(cx, 1100., 1600.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.demo_settings(Page::Account, cx);
        cx.notify();
    });
    frames(vcx);
    to_page_end(&app, vcx);
    vcx.update(|window, cx| window.click("settings-row-log-out", cx));
    assert_eq!(open_dialog(&shell, vcx), Some(DialogKind::LogOut));
    vcx.update(|window, cx| window.click("log-out-cancel", cx));
    assert_eq!(open_dialog(&shell, vcx), None);
    app.read_with(vcx, |app, _| {
        assert!(app.settings.open());
        assert!(
            !app.settings
                .box_open(crate::ui::settings_state::SettingsBox::LogOut)
        );
    });
}

#[gpui_kit::test]
fn opening_a_chat_closes_settings(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Calls), cx);
        cx.notify();
    });
    frames(vcx);
    let chat = app.read_with(vcx, |app, _| {
        app.session()
            .and_then(|s| s.chats.keys().min().copied())
            .map(ChatId)
            .expect("a demo chat")
    });
    app.update_in(vcx, |app, window, cx| {
        app.select_listed_chat(chat, window, cx)
    });
    frames(vcx);
    app.read_with(vcx, |app, _| assert!(!app.settings.open()));
    assert!(!shown(vcx, "settings-window"));
}

#[gpui_kit::test]
fn a_narrow_window_shows_the_list_then_a_page_with_a_way_back(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 600.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    assert!(shown(vcx, "settings-sidebar"));
    assert!(!shown(vcx, "settings-page-account"));
    app.update(vcx, |app, cx| app.show_settings_page(Page::Calls, cx));
    frames(vcx);
    assert!(!shown(vcx, "settings-sidebar"));
    assert!(shown(vcx, "settings-page-calls"));
    vcx.update(|window, cx| window.click("settings-page-back", cx));
    frames(vcx);
    assert!(shown(vcx, "settings-sidebar"));
    app.read_with(vcx, |app, _| {
        assert!(app.settings.open());
        assert_eq!(app.settings.page(), None);
    });
}

fn query(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> String {
    app.read_with(vcx, |app, cx| app.settings.search.query(cx))
}

#[gpui_kit::test]
fn typing_searches_and_enter_opens_the_best_match(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    vcx.update(|window, cx| {
        let focus = app.read(cx).settings.focus.clone();
        window.focus(&focus, cx);
    });
    vcx.simulate_keystrokes("p");
    vcx.simulate_input("roxy");
    frames(vcx);
    assert_eq!(query(&app, vcx), "proxy");
    assert!(shown(vcx, "settings-search-results"));
    assert!(!shown(vcx, "settings-page-account"));
    vcx.simulate_keystrokes("enter");
    frames(vcx);
    assert_eq!(query(&app, vcx), "");
    assert!(shown(vcx, "settings-page-connection"));
    app.read_with(vcx, |app, _| {
        let recent = app.settings.search.recent_ids();
        assert!(
            recent
                .first()
                .is_some_and(|id| id.starts_with("connection")),
            "{recent:?}"
        );
    });
}

#[gpui_kit::test]
fn esc_clears_the_search_before_leaving_settings(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Calls), cx);
        cx.notify();
    });
    frames(vcx);
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    vcx.simulate_input("notif");
    frames(vcx);
    assert!(shown(vcx, "settings-search-results"));
    vcx.simulate_keystrokes("down up down");
    app.read_with(vcx, |app, _| assert_eq!(app.settings.search.selected(), 1));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    assert_eq!(query(&app, vcx), "");
    assert!(shown(vcx, "settings-page-calls"));
    app.read_with(vcx, |app, _| assert!(app.settings.open()));
    // Opened on this page from outside: nothing is behind it.
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    app.read_with(vcx, |app, _| assert!(!app.settings.open()));
}

#[gpui_kit::test]
fn closing_settings_drops_the_search_text_for_the_next_open(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Calls), cx);
        cx.notify();
    });
    frames(vcx);
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    vcx.simulate_input("notif");
    frames(vcx);
    assert_eq!(query(&app, vcx), "notif");
    app.update(vcx, |app, cx| {
        app.close_settings();
        cx.notify();
    });
    frames(vcx);
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    assert_eq!(query(&app, vcx), "");
    assert!(shown(vcx, "settings-sidebar"));
}

#[gpui_kit::test]
fn a_narrow_window_shows_results_in_place_of_the_list(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 600.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    });
    vcx.simulate_input("language");
    frames(vcx);
    assert!(shown(vcx, "settings-search-results"));
    assert!(!shown(vcx, "settings-sidebar"));
    vcx.simulate_keystrokes("enter");
    frames(vcx);
    assert!(shown(vcx, "settings-page-language"));
}

#[gpui_kit::test]
fn account_rows_open_their_editors(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app_sized(cx, 1100., 1600.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.demo_settings(Page::Account, cx);
        cx.notify();
    });
    frames(vcx);
    vcx.update(|window, cx| window.click("settings-row-name", cx));
    assert_eq!(open_dialog(&shell, vcx), Some(DialogKind::EditProfile));
    app.update(vcx, |app, cx| app.close_edit_profile_dialog(cx));
    assert_eq!(open_dialog(&shell, vcx), None);
    vcx.update(|window, cx| window.click("settings-row-name-color", cx));
    assert!(open_dialog(&shell, vcx).is_some());
    app.read_with(vcx, |app, _| assert!(app.settings.open()));
}

#[gpui_kit::test]
fn notifications_live_on_their_page_and_reset_asks_first(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app_sized(cx, 1100., 3000.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.demo_settings(Page::Account, cx);
        cx.notify();
    });
    frames(vcx);
    app.update(vcx, |app, cx| {
        app.show_settings_page(Page::Notifications, cx)
    });
    frames(vcx);
    assert!(shown(vcx, "settings-page-notifications"));
    assert_eq!(open_dialog(&shell, vcx), None, "no box opens over the page");

    to_page_end(&app, vcx);
    vcx.update(|window, cx| window.click("settings-row-reset-notifications", cx));
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.notify.notifications_confirm.is_some()));

    // Leaving the page drops the pending reset.
    app.update(vcx, |app, cx| app.show_settings_page(Page::Account, cx));
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.notify.notifications_confirm.is_none()));
}

#[gpui_kit::test]
fn privacy_rules_open_over_the_page_and_esc_closes_them_first(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.demo_settings(Page::Account, cx);
        app.show_settings_page(Page::Privacy, cx);
    });
    frames(vcx);
    assert!(shown(vcx, "settings-page-privacy"));
    vcx.update(|window, cx| window.click("privacy-rule-userPrivacySettingShowStatus", cx));
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.layer.editor().is_some()));

    vcx.simulate_keystrokes("escape");
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.layer.editor().is_none()));
    assert!(shown(vcx, "settings-page-privacy"), "the page stays");
}

#[gpui_kit::test]
fn auto_download_box_opens_in_the_page_and_leaving_drops_it(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.demo_ready_storage_usage(window, cx)
    });
    frames(vcx);
    assert!(shown(vcx, "settings-page-data"));
    let open = |app: &Entity<QiroApp>, vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| app.settings.auto_download_editor.is_open())
    };
    vcx.update(|window, cx| window.click("auto-download-open-private", cx));
    frames(vcx);
    assert!(open(&app, vcx));
    vcx.update(|window, cx| window.click("auto-download-cancel", cx));
    frames(vcx);
    assert!(!open(&app, vcx), "cancel returns to the overview");

    vcx.update(|window, cx| window.click("auto-download-open-channels", cx));
    frames(vcx);
    assert!(open(&app, vcx));
    app.update(vcx, |app, cx| app.show_settings_page(Page::Connection, cx));
    frames(vcx);
    assert!(!open(&app, vcx), "leaving the page closes the box");
    assert!(shown(vcx, "settings-page-connection"));
}

#[gpui_kit::test]
fn devices_page_esc_leaves_session_details_before_the_page(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| app.demo_ready_sessions(window, cx));
    frames(vcx);
    assert!(shown(vcx, "settings-page-devices"));
    app.update(vcx, |app, cx| {
        let first = app
            .session()
            .and_then(|s| s.settings.sessions.data())
            .and_then(|list| list.first().map(|s| s.id));
        if let Some(id) = first {
            app.privacy.devices.open_details(id);
        }
        cx.notify();
    });
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.devices.details().is_some()));

    vcx.simulate_keystrokes("escape");
    frames(vcx);
    assert!(app.read_with(vcx, |app, _| app.privacy.devices.details().is_none()));
    assert!(shown(vcx, "settings-page-devices"), "the page stays");
}

/// Round 8, 2i: an armed "Press a key" goes with the Calls page. Left
/// armed, the next key typed anywhere became the push-to-talk key.
#[gpui_kit::test]
fn leaving_the_calls_page_disarms_the_push_to_talk_capture(cx: &mut TestAppContext) {
    let (app, _shell, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    let armed = |app: &Entity<QiroApp>, vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| app.preferences.keybinding.ptt_armed())
    };
    app.update(vcx, |app, cx| {
        app.open_settings(Some(Page::Calls), cx);
        app.preferences.keybinding.toggle_ptt_capture();
        app.show_settings_page(Page::Privacy, cx);
    });
    assert!(!armed(&app, vcx), "another page");
    app.update(vcx, |app, cx| {
        app.show_settings_page(Page::Calls, cx);
        app.preferences.keybinding.toggle_ptt_capture();
        app.close_settings();
    });
    assert!(!armed(&app, vcx), "Settings closed");
}

#[gpui_kit::test]
fn the_reset_statistics_confirm_does_not_come_back_with_the_page(cx: &mut TestAppContext) {
    use crate::ui::dialogs::data_extra::NetworkReset;
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.demo_ready_storage_usage(window, cx)
    });
    frames(vcx);
    app.update(vcx, |app, _| {
        app.privacy.extra.network_reset = NetworkReset::Confirming;
    });
    app.update(vcx, |app, cx| app.show_settings_page(Page::Connection, cx));
    frames(vcx);
    app.update(vcx, |app, cx| app.show_settings_page(Page::DataStorage, cx));
    frames(vcx);
    assert_eq!(
        app.read_with(vcx, |app, _| app.privacy.extra.network_reset.clone()),
        NetworkReset::Idle,
        "Reset is not armed again"
    );
}

#[gpui_kit::test]
fn clear_selected_keeps_the_ticks_until_the_clear_went_out(cx: &mut TestAppContext) {
    use crate::ui::dialogs::local_storage::StorageClear;
    let (app, _, mut vcx) = new_app_sized(cx, 1100., 2400.);
    let vcx = &mut vcx;
    app.update_in(vcx, |app, window, cx| {
        app.demo_ready_storage_usage(window, cx)
    });
    frames(vcx);
    app.update(vcx, |app, cx| {
        app.settings.storage_selected.insert("fileTypePhoto");
        app.settings.storage_confirm = Some(StorageClear::Selected);
        app.run_storage_clear(cx);
    });
    // The demo "sends" it: the ticks go with a clear that went out.
    assert!(app.read_with(vcx, |app, _| app.settings.storage_selected.is_empty()));
}

#[gpui_kit::test]
fn a_session_box_whose_session_left_the_list_is_not_a_layer(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    frames(vcx);
    app.update(vcx, |app, _| {
        app.privacy.devices.open_details(i64::MAX);
    });
    assert!(
        !app.read_with(vcx, |app, _| app.sessions_layer_open()),
        "Esc is not spent on an invisible layer"
    );
}

#[gpui_kit::test]
fn qiro_settings_privacy_opens_and_steps_back_to_qiro_settings(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    app.update(vcx, |app, cx| app.show_settings_sub(SubPage::Qiro, cx));
    frames(vcx);
    app.update(vcx, |app, cx| {
        app.show_settings_sub(SubPage::ExtrasPrivacy, cx)
    });
    frames(vcx);
    app.read_with(vcx, |app, _| {
        assert!(app.settings.open());
        assert_eq!(app.settings.sub(), Some(SubPage::ExtrasPrivacy));
    });
    assert!(shown(vcx, "settings-window"));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    app.read_with(vcx, |app, _| {
        assert_eq!(app.settings.sub(), Some(SubPage::Qiro))
    });
}

#[gpui_kit::test]
fn qiro_settings_chats_opens_and_steps_back_to_qiro_settings(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        app.show_settings_sub(SubPage::Qiro, cx);
        app.show_settings_sub(SubPage::ExtrasChats, cx);
        cx.notify();
    });
    frames(vcx);
    app.read_with(vcx, |app, _| {
        assert_eq!(app.settings.sub(), Some(SubPage::ExtrasChats))
    });
    assert!(shown(vcx, "settings-window"));
    vcx.simulate_keystrokes("escape");
    frames(vcx);
    app.read_with(vcx, |app, _| {
        assert_eq!(app.settings.sub(), Some(SubPage::Qiro))
    });
}

#[gpui_kit::test]
fn sections_keep_the_card_and_boxes_stand_inside_it(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    let card = span(vcx, "settings-modal-card");
    let size =
        |vcx: &mut VisualTestContext| vcx.debug_bounds("settings-modal-card").map(|b| b.size);
    app.update(vcx, |app, cx| app.show_settings_sub(SubPage::Qiro, cx));
    frames(vcx);
    let hub = size(vcx);
    assert!(hub.is_some());
    for sub in [
        SubPage::ExtrasPrivacy,
        SubPage::ExtrasChats,
        SubPage::ExtrasDeleted,
        SubPage::ExtrasCommands,
        SubPage::ExtrasTools,
        SubPage::ExtrasStreamer,
        SubPage::ExtrasCustomize,
    ] {
        app.update(vcx, |app, cx| app.show_settings_sub(sub, cx));
        frames(vcx);
        // One card of one size: nothing stands over the hub.
        assert_eq!(size(vcx), hub);
    }
    app.update(vcx, |app, cx| {
        app.privacy
            .layer
            .open_editor(crate::ui::privacy::PrivacyEditorTarget::Rule(
                qiro::telegram::requests_privacy::PrivacySettingKey::ShowStatus,
            ));
        cx.notify();
    });
    frames(vcx);
    let editor = vcx.update(|window, _| window.find("privacy-dialog-editor").bounds());
    // A box stays inside the card by an even margin, so their edges never merge.
    let inset = editor.origin.x - card.0;
    assert!(inset > px(0.));
    assert_eq!(editor.size.width, card.1 - inset * 2.);
    // And in the middle of the window under the title bar, not at the top.
    let (window, bar) = vcx.update(|window, cx| {
        let bar = gpui_kit::component::ActiveTheme::theme(cx).title_bar_height;
        (window.viewport_size(), bar)
    });
    let off = editor.center().y - (window.height + bar) / 2.;
    assert!(off.abs() <= px(1.), "off by {off:?}");
}

#[gpui_kit::test]
fn the_camera_strip_rises_across_the_whole_photo(cx: &mut TestAppContext) {
    let (app, _, mut vcx) = new_app(cx, 1100.);
    let vcx = &mut vcx;
    app.update(vcx, |app, cx| {
        app.open_settings(None, cx);
        cx.notify();
    });
    frames(vcx);
    let bounds =
        |vcx: &mut VisualTestContext, selector| vcx.debug_bounds(selector).expect(selector);
    let photo = bounds(vcx, "settings-profile-avatar");
    let camera = bounds(vcx, "settings-profile-avatar-camera");
    assert_eq!(camera.top(), photo.bottom(), "hidden below the photo");
    vcx.simulate_mouse_move(photo.center(), None, Default::default());
    frames(vcx);
    let camera = bounds(vcx, "settings-profile-avatar-camera");
    assert_eq!(camera.size.width, photo.size.width);
    assert_eq!(camera.bottom(), photo.bottom());
}

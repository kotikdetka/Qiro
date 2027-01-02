//! The profile modal belongs to the chat it opened over and to the info
//! column it found: a chat change drops it without opening the column,
//! and its close gives the column back (needs the `demo-capture` feature
//! for gpui-kit's test support).
use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::ids::ChatId;
use qiro::state::InfoPanelTarget;
use qiro::telegram::envelope::MessageSender;

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-chats")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("the app");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    (app, vcx)
}

fn info_panel(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> Option<InfoPanelTarget> {
    app.read_with(vcx, |app, _| {
        app.session()
            .and_then(|session| session.users_state.open_info_panel)
    })
}

fn open_modal(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) {
    app.update_in(vcx, |app, window, cx| {
        app.open_avatar_profile(MessageSender::User { user_id: 11 }, window, cx);
        assert!(app.profile_modal_active(), "the modal shows");
    });
}

#[gpui_kit::test]
fn a_chat_change_drops_the_modal_and_opens_no_column(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    assert_eq!(info_panel(&app, vcx), None);
    open_modal(&app, vcx);
    app.update_in(vcx, |app, window, cx| {
        app.select_listed_chat(ChatId(12), window, cx);
    });
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        assert!(app.dialogs.profile_modal.is_none(), "the modal went");
    });
    assert_eq!(
        info_panel(&app, vcx),
        None,
        "no column the user never opened"
    );
}

#[gpui_kit::test]
fn closing_the_modal_gives_the_column_back(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let column = app.update_in(vcx, |app, window, cx| {
        app.select_listed_chat(ChatId(12), window, cx);
        let target = app
            .session()
            .and_then(|session| session.chat_info_target(ChatId(12)))
            .expect("chat 12 has info");
        app.open_info_panel_target(target, window, cx);
        target
    });
    open_modal(&app, vcx);
    app.update(vcx, |app, cx| {
        // In the background the fade snaps: no timer to wait on.
        app.frame.window_active.set(false);
        app.close_profile_modal(cx);
    });
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        assert!(app.dialogs.profile_modal.is_none());
    });
    assert_eq!(
        info_panel(&app, vcx),
        Some(column),
        "the chat's column stays"
    );
}

/// A button inside the modal that opens a chat (Message) gives the column
/// back first: the chat opens with the column the user had, here none,
/// not the member's profile.
#[gpui_kit::test]
fn the_message_button_opens_the_chat_without_the_members_column(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    open_modal(&app, vcx);
    app.update_in(vcx, |app, window, cx| {
        // The Message tile's click.
        app.dismiss_profile_modal();
        app.open_user_chat(11, window, cx);
    });
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        assert!(app.dialogs.profile_modal.is_none());
    });
    assert_eq!(
        info_panel(&app, vcx),
        None,
        "no column the user never opened"
    );
}

/// Another profile opened from the modal (a member row) is its next page,
/// Escape returns to the first and then closes; Statistics take the column
/// and end the modal, which would otherwise come back over its old target.
#[gpui_kit::test]
fn a_profile_opened_from_the_modal_steps_back_and_statistics_replace_it(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    open_modal(&app, vcx);
    let other = app.update_in(vcx, |app, window, cx| {
        let target = app
            .session()
            .and_then(|session| session.chat_info_target(ChatId(12)))
            .expect("chat 12 has info");
        app.open_info_panel_target(target, window, cx);
        target
    });
    app.read_with(vcx, |app, _| assert!(app.profile_modal_active()));
    assert_eq!(info_panel(&app, vcx), Some(other));
    app.update_in(vcx, |app, window, cx| app.profile_modal_back(window, cx));
    app.read_with(vcx, |app, _| assert!(app.profile_modal_active()));
    assert_ne!(info_panel(&app, vcx), Some(other));
    let statistics = InfoPanelTarget::Statistics(12);
    app.update_in(vcx, |app, window, cx| {
        app.open_info_panel_target(statistics, window, cx);
    });
    app.read_with(vcx, |app, _| {
        assert!(app.dialogs.profile_modal.is_none(), "the modal went");
    });
    assert_eq!(info_panel(&app, vcx), Some(statistics));
}

/// The groups in common are a page of the profile: the box keeps its way
/// back, and Escape returns to the profile, not out.
#[gpui_kit::test]
fn the_common_groups_are_a_page_of_the_profile(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    open_modal(&app, vcx);
    let page = InfoPanelTarget::CommonGroups(11);
    app.update_in(vcx, |app, window, cx| {
        app.inline_members
            .scroll
            .set_offset(gpui_kit::point(px(0.), px(-40.)));
        app.open_info_panel_target(page, window, cx);
    });
    assert_eq!(info_panel(&app, vcx), Some(page));
    app.read_with(vcx, |app, _| assert!(app.profile_modal_active()));
    app.update_in(vcx, |app, window, cx| {
        app.profile_modal_back(window, cx);
        assert_eq!(app.inline_members.scroll.offset().y, px(-40.));
    });
    assert_eq!(info_panel(&app, vcx), Some(InfoPanelTarget::User(11)));
    app.read_with(vcx, |app, _| assert!(app.profile_modal_active()));
}

/// Going to another account with the modal open gives the session its
/// column back: on return the member's profile is not the info column.
#[gpui_kit::test]
fn leaving_the_account_gives_the_column_back(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    open_modal(&app, vcx);
    app.update_in(vcx, |app, window, cx| {
        let other = qiro::ids::AccountKey("other".into());
        app.switch_account(&other, "", window, cx);
    });
    vcx.run_until_parked();
    assert_eq!(info_panel(&app, vcx), None);
}

/// The avatar inside the modal opens the photos in the viewer, which sits
/// above the modal (tdesktop's viewer is a window over every layer):
/// Escape closes the viewer first and finds the modal still open under it.
#[gpui_kit::test]
fn the_photo_viewer_opens_above_the_modal(cx: &mut TestAppContext) {
    use crate::ui::demos::video_avatar::VIDEO_USER;
    use qiro::state::PhotoOwner;
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(
                window,
                cx,
                None,
                Some(ScreenshotDemo::named("ready-profile-modal-photo")),
            )
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let focus = gpui_kit::Focusable::focus_handle(view.read(cx), cx);
        window.focus(&focus, cx);
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("the app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    let vcx = &mut vcx;
    vcx.run_until_parked();
    let top = |app: &Entity<QiroApp>, vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| {
            app.topmost_esc_layer().map(|layer| layer.name)
        })
    };
    assert_eq!(top(&app, vcx), Some("profile-modal"));
    app.update(vcx, |app, cx| {
        app.frame.window_active.set(false);
        app.open_peer_photos(PhotoOwner::User(VIDEO_USER), cx);
    });
    vcx.run_until_parked();
    assert_eq!(top(&app, vcx), Some("media-viewer"), "the viewer is on top");
    vcx.simulate_keystrokes("escape");
    app.read_with(vcx, |app, _| {
        assert!(!app.viewer.state.is_open(), "Escape closed the viewer");
        assert!(app.profile_modal_active(), "the modal is still there");
    });
    vcx.simulate_keystrokes("escape");
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        assert!(app.dialogs.profile_modal.is_none(), "then the modal closed");
    });
}

#[gpui_kit::test]
fn escape_in_the_column_goes_back_a_page(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let pages = [
        InfoPanelTarget::User(11),
        InfoPanelTarget::CommonGroups(11),
        InfoPanelTarget::User(12),
    ];
    for page in pages {
        app.update_in(vcx, |app, window, cx| {
            app.open_info_panel_target(page, window, cx);
        });
    }
    // A profile box over the column leaves the way back alone.
    open_modal(&app, vcx);
    app.update(vcx, |app, cx| {
        app.frame.window_active.set(false);
        app.close_profile_modal(cx);
    });
    vcx.run_until_parked();
    let [user, groups, last] = pages;
    assert_eq!(info_panel(&app, vcx), Some(last));
    for page in [Some(groups), Some(user), None] {
        app.update_in(vcx, |app, window, cx| {
            app.dismiss_topmost_layer(window, cx);
        });
        assert_eq!(info_panel(&app, vcx), page);
    }
}

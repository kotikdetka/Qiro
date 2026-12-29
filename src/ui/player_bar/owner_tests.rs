//! The player across an account switch: the track goes on, the rows of the
//! next account are not it, and a press there takes the player over.

use crate::ui::app::QiroApp;
use crate::ui::music::is_cloud_message;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::ids::{AccountKey, ChatId, ChatMessage, FileId, MessageId};

const CHAT: ChatId = ChatId(11);
const SONG: MessageId = MessageId(801);
const NEXT_SONG: MessageId = MessageId(802);
const NEXT_FILE: FileId = FileId(103);
const CLOUD_SONG: MessageId = MessageId(i64::MIN + 7);

/// A song of the chat plays, and the account it is of has left the screen.
fn switched(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    qiro::settings::use_isolated_app_root(qiro::scratch::process_dir("qiro-player-owner"));
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named("ready-audio")))
        });
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("the app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    app.update_in(&mut vcx, |app, window, cx| {
        app.close_player(cx);
        app.demo_found_songs();
        app.press_found_song(CHAT, SONG, cx);
        assert!(app.is_playing());
        for message in [SONG, CLOUD_SONG] {
            let key = ChatMessage::new(CHAT, message);
            app.playback.positions.insert(key, 12.);
        }
        app.player_outlives_screen(Some(AccountKey("other".into())), cx);
        app.replace_screen(window, cx);
    });
    (app, vcx)
}

#[gpui_kit::test]
fn a_song_plays_on_after_a_switch_and_no_row_there_is_it(cx: &mut TestAppContext) {
    let (app, vcx) = switched(cx);
    app.read_with(&vcx, |app, _| {
        assert!(app.is_playing());
        assert_eq!(
            app.active_playback_key(),
            Some(ChatMessage::new(CHAT, SONG))
        );
        assert!(!app.playback.player.found.is_empty(), "with its queue");
        assert!(!app.player_is_here());
        // The same ids on the account shown now are another message.
        assert!(!app.seek_bar_view(CHAT, SONG, 214.).is_playing);
    });
}

#[gpui_kit::test]
fn a_press_on_the_next_account_takes_the_player_over(cx: &mut TestAppContext) {
    let (app, mut vcx) = switched(cx);
    app.update(&mut vcx, |app, cx| {
        app.toggle_audio_playback(CHAT, NEXT_SONG, NEXT_FILE, 45., cx);
        assert!(app.player_is_here());
        assert!(app.playback.player.found.is_empty());
        assert!(
            app.playback.positions.keys().all(|key| key.message != SONG),
            "places are kept per account"
        );
        assert_ne!(
            app.active_playback_key(),
            Some(ChatMessage::new(CHAT, SONG))
        );
    });
}

#[gpui_kit::test]
fn a_song_ends_with_the_account_it_is_of(cx: &mut TestAppContext) {
    let (app, mut vcx) = switched(cx);
    app.update(&mut vcx, |app, cx| {
        // No client of "other" runs in the background: it signed out.
        app.tend_player_away(cx);
        assert_eq!(app.active_playback_key(), None);
        assert!(app.player_is_here());
    });
}

#[gpui_kit::test]
fn a_soundcloud_song_outlives_the_account(cx: &mut TestAppContext) {
    assert!(is_cloud_message(CLOUD_SONG));
    let (app, mut vcx) = switched(cx);
    app.update(&mut vcx, |app, cx| {
        if let Some(track) = app.playback.active.track_mut() {
            track.id = CLOUD_SONG;
        }
        app.tend_player_away(cx);
        assert_eq!(app.active_playback_id(), Some(CLOUD_SONG));
        assert!(app.is_playing());
        assert!(app.player_is_here());
        let kept: Vec<_> = app.playback.positions.keys().map(|k| k.message).collect();
        assert_eq!(kept, [CLOUD_SONG]);
    });
}

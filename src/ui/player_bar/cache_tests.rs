//! The player bar's playlist is kept per state of the chat's messages and
//! gives what a fresh scan gives, and the bar's Previous / Next follow
//! it, over the `ready-audio` demo (two music files in chat 11, the
//! first playing). Nothing reaches Telegram.
use super::PlaylistCache;
use crate::ui::app::QiroApp;
use crate::ui::frame_clock::frames_over as frames;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::state::RedrawNeed;
use qiro::telegram::envelope::MessageContent;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

const CHAT: ChatId = ChatId(11);

fn open_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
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
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    (app, vcx)
}

fn apply(app: &Entity<QiroApp>, vcx: &mut VisualTestContext, json: &str) {
    app.update(vcx, |app, _| {
        let session = app.demo_session.as_mut().expect("demo session");
        let seq = AtomicU64::new(session.last_seq + 1);
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let owned = qiro::telegram::client::copy_and_parse(json, &seq, &sink)
            .unwrap_or_else(|| panic!("parses: {json}"));
        session.apply(owned);
    });
}

/// Apply `json` as the poll does an update for a chat not on screen:
/// it redraws the chat list and nothing else, and pokes `wake::CHROME`.
fn apply_off_screen(app: &Entity<QiroApp>, vcx: &mut VisualTestContext, json: &str) {
    app.update(vcx, |app, cx| {
        let session = app.demo_session.as_mut().expect("demo session");
        let seq = AtomicU64::new(session.last_seq + 1);
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let owned = qiro::telegram::client::copy_and_parse(json, &seq, &sink)
            .unwrap_or_else(|| panic!("parses: {json}"));
        let need = qiro::state::redraw_need(session, &owned.envelope);
        assert_eq!(need, RedrawNeed::ChatList, "only the chat list redraws");
        session.apply(owned);
        app.notify_chat_list(cx);
        // The poll pokes the chrome after what it applied.
        qiro::wake::CHROME.poke();
    });
}

fn new_track(id: i64) -> String {
    format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":11,"is_outgoing":false,"content":{{"@type":"messageAudio","audio":{{"@type":"audio","duration":30,"title":"T","performer":"","file_name":"t.mp3","mime_type":"audio/mpeg","album_cover_minithumbnail":null,"album_cover_thumbnail":null,"external_album_covers":[],"audio":{{"@type":"file","id":{id},"size":10,"expected_size":10,"local":{{"@type":"localFile","path":"","can_be_downloaded":true,"can_be_deleted":false,"is_downloading_active":false,"is_downloading_completed":false,"download_offset":0,"downloaded_prefix_size":0,"downloaded_size":0}},"remote":{{"@type":"remoteFile","id":"x","unique_id":"u","is_uploading_active":false,"is_uploading_completed":true,"uploaded_size":10}}}}}},"caption":{{"@type":"formattedText","text":"","entities":[]}}}}}}}}"#
    )
}

/// What the bar shows from the loaded messages, scanned fresh.
fn scanned(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> Vec<i64> {
    app.read_with(vcx, |app, _| {
        app.session()
            .and_then(|s| s.histories.get(&CHAT.0))
            .map(|h| {
                h.ordered()
                    .into_iter()
                    .filter(|m| matches!(m.content, MessageContent::Audio(_)))
                    .map(|m| m.id.0)
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn kept(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> Rc<[i64]> {
    app.read_with(vcx, |app, _| app.playlist_audio_ids(CHAT))
}

#[gpui_kit::test]
fn the_playlist_follows_the_messages_and_is_kept_between(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    let first = kept(&app, vcx);
    assert_eq!(&*first, scanned(&app, vcx).as_slice());
    assert_eq!(&*first, &[801, 802]);
    assert!(
        Rc::ptr_eq(&first, &kept(&app, vcx)),
        "unchanged messages keep the list"
    );
    assert_eq!(
        app.read_with(vcx, |app, _| app.playlist_can_move()),
        (true, true)
    );

    apply(&app, vcx, &new_track(803));
    let grown = kept(&app, vcx);
    assert_eq!(&*grown, &[801, 802, 803]);
    assert_eq!(&*grown, scanned(&app, vcx).as_slice());

    apply(
        &app,
        vcx,
        r#"{"@type":"updateDeleteMessages","chat_id":11,"message_ids":[802,803],"is_permanent":true,"from_cache":false}"#,
    );
    let shrunk = kept(&app, vcx);
    assert_eq!(&*shrunk, &[801]);
    assert_eq!(&*shrunk, scanned(&app, vcx).as_slice());
    assert_eq!(
        app.read_with(vcx, |app, _| app.playlist_can_move()),
        (true, false),
        "one track: only back to its start"
    );
}

#[test]
fn the_cache_recomputes_for_another_chat_or_revision() {
    let cache = PlaylistCache::default();
    let mut computed = 0;
    let mut ids = |chat: i64, revision: u64, value: &[i64]| {
        cache.ids(chat, revision, || {
            computed += 1;
            value.to_vec()
        })
    };
    let a = ids(1, 10, &[1, 2]);
    assert!(Rc::ptr_eq(&a, &ids(1, 10, &[9])), "same chat and revision");
    assert_eq!(&*ids(1, 11, &[1, 2, 3]), &[1, 2, 3], "a new revision");
    assert_eq!(&*ids(2, 11, &[7]), &[7], "another chat");
    assert_eq!(&*ids(1, 11, &[4]), &[4], "back to the first chat");
    assert_eq!(computed, 4);
}

/// Whether the player bar's Next is disabled, from the accessibility tree.
fn next_disabled(vcx: &mut VisualTestContext) -> bool {
    let label = tr(keys::Q_AV_NEXT_TRACK);
    vcx.update(|window, _| {
        let tree = window.a11y_tree_snapshot().expect("a tree");
        let mut next = tree
            .nodes
            .iter()
            .filter(|node| node.label.as_deref() == Some(label));
        let node = next.next().expect("the bar shows Next");
        assert!(next.next().is_none(), "one Next");
        node.disabled
    })
}

/// With the song paused and another chat open, a song arriving in the
/// song's chat turns Next on. That message redraws only the chat list,
/// and a paused song's progress tick no longer redraws the bar.
#[gpui_kit::test]
fn next_turns_on_for_a_song_arriving_off_screen_while_paused(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    vcx.update(|window, _| {
        window.activate_window();
        window.set_a11y_forced(true);
    });
    app.update(vcx, |app, cx| {
        app.toggle_active_playback(cx);
        // Next sits on the hovered island's card.
        app.playback.player.island = super::island::IslandView::Card;
    });
    assert!(app.read_with(vcx, |app, _| !app.is_playing()));
    // One song left, and another chat open.
    apply(
        &app,
        vcx,
        r#"{"@type":"updateDeleteMessages","chat_id":11,"message_ids":[802],"is_permanent":true,"from_cache":false}"#,
    );
    let other = app.read_with(vcx, |app, _| {
        app.session()
            .and_then(|session| {
                session
                    .ordered_chats()
                    .into_iter()
                    .map(|chat| chat.id)
                    .find(|id| *id != CHAT)
            })
            .expect("the demo lists another chat")
    });
    vcx.update(|window, cx| {
        app.update(cx, |app, cx| app.select_listed_chat(other, window, cx));
    });
    let _ = frames(vcx, 1);
    assert!(next_disabled(vcx), "one song: nothing to go to");

    apply_off_screen(&app, vcx, &new_track(803));
    let _ = frames(vcx, 1);
    assert!(!next_disabled(vcx), "the new song is next");
}

/// A profile's saved-music track plays from a chat with music files, but
/// those are not its neighbours: Next stays off, and its end
/// does not start the chat's first song.
#[gpui_kit::test]
fn a_saved_track_has_no_neighbours_in_the_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    let saved = qiro::state::playlist_message_id(qiro::ids::FileId(5));
    app.update(vcx, |app, _| {
        app.playback.active = crate::ui::playback_state::ActiveTrack::Audio(
            crate::ui::playback_state::Track::new(saved).in_chat(CHAT),
        );
    });
    assert_eq!(
        app.read_with(vcx, |app, _| app.playlist_can_move()),
        (true, false)
    );
}

/// With no song before it, Previous starts the song over.
#[gpui_kit::test]
fn previous_on_the_first_song_starts_it_over(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    let start = app.update(vcx, |app, cx| {
        let key = app.active_playback_key().expect("a song plays");
        assert_eq!(key.message.0, 801);
        app.seek_active_to(5.0, cx);
        app.player_step(qiro::playlist::Step::Previous, cx);
        app.playback.positions.get(&key).copied()
    });
    assert_eq!(start, Some(0.0));
    assert_eq!(playing(&app, vcx).0, Some(801));
}

/// User 77's saved music holds file 5, and it is the active track,
/// started from chat 11.
fn give_saved_track(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) {
    app.update(vcx, |app, _| {
        let session = app.demo_session.as_mut().expect("demo session");
        let playlist = session.media.playlists.entry(77).or_default();
        playlist.set_ready(vec![qiro::telegram::envelope::ProfileAudio {
            file_id: qiro::ids::FileId(5),
            title: "Saved".into(),
            performer: String::new(),
            file_name: String::new(),
            duration: 30,
        }]);
        app.playback.active = crate::ui::playback_state::ActiveTrack::Audio(
            crate::ui::playback_state::Track::new(qiro::state::playlist_message_id(
                qiro::ids::FileId(5),
            ))
            .in_chat(CHAT),
        );
    });
}

/// The bar's title on a saved track opens its owner's Playlist page; the
/// open chat is not jumped to a message that does not exist.
#[gpui_kit::test]
fn a_saved_track_title_opens_its_playlist(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    give_saved_track(&app, vcx);
    let before = app.read_with(vcx, |app, _| app.open_chat_id());
    vcx.update(|window, cx| {
        app.update(cx, |app, cx| app.jump_to_playing(window, cx));
    });
    app.read_with(vcx, |app, _| {
        let session = app.demo_session.as_ref().expect("demo session");
        assert_eq!(session.media.shared_media.playlist_user(), Some(77));
        assert_eq!(app.open_chat_id(), before, "the chat shown stays");
    });
}

/// The saved track's row is the active row on its owner's profile opened
/// from any chat: a press there pauses or resumes it, and never starts it
/// again from 0:00 (which, with the file not local, parks a play intent).
#[gpui_kit::test]
fn a_saved_track_row_is_active_from_another_chat(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    give_saved_track(&app, vcx);
    let saved = qiro::state::playlist_message_id(qiro::ids::FileId(5));
    app.update(vcx, |app, cx| {
        app.toggle_audio_playback(ChatId(999), saved, qiro::ids::FileId(5), 30.0, cx);
        assert!(app.playback.intent.is_none(), "not started again");
    });
}

/// The song on screen in the player, and whether the player waits for it.
fn playing(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> (Option<i64>, bool) {
    app.read_with(vcx, |app, _| {
        (
            app.active_playback_id().map(|id| id.0),
            app.waits_for_sound(),
        )
    })
}

/// Skipping over songs that are not here yet: the player shows each at
/// once and waits only for the one it landed on.
#[gpui_kit::test]
fn quick_skips_land_on_the_last_song(cx: &mut TestAppContext) {
    use qiro::playlist::Step;
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    for id in [803, 804, 805] {
        apply(&app, vcx, &new_track(id));
    }
    app.update(vcx, |app, cx| {
        for _ in 0..4 {
            app.player_step(Step::Next, cx);
        }
    });
    assert_eq!(playing(&app, vcx), (Some(805), true));
    let waits_for = app.read_with(vcx, |app, _| {
        app.playback.intent.as_ref().map(|i| i.target.message().0)
    });
    assert_eq!(waits_for, Some(805), "only the last is waited for");
    // After the newest song comes the oldest.
    app.update(vcx, |app, cx| app.player_step(Step::Next, cx));
    assert_eq!(playing(&app, vcx).0, Some(801));
}

/// A song that ran out is followed by the next one, and the newest by the
/// oldest; back where the user started it, the player stays, until the
/// user closes it.
#[gpui_kit::test]
fn the_player_goes_on_by_itself_and_stays_once_all_have_played(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    apply(&app, vcx, &new_track(803));
    app.update(vcx, |app, _| {
        app.playback.active = crate::ui::playback_state::ActiveTrack::Audio(
            crate::ui::playback_state::Track::new(qiro::ids::MessageId(802)).in_chat(CHAT),
        );
    });
    app.update(vcx, |app, cx| app.finish_track(cx));
    assert_eq!(playing(&app, vcx), (Some(803), true));
    ends(&app, vcx);
    assert_eq!(playing(&app, vcx).0, Some(801), "the oldest one next");
    ends(&app, vcx);
    assert_eq!(playing(&app, vcx).0, Some(801), "all have played");
    // Started again there, it goes on again.
    app.update(vcx, |app, _| app.playback.player.run = None);
    ends(&app, vcx);
    assert_eq!(playing(&app, vcx).0, Some(802));
}

/// The track in the player runs out.
fn ends(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) {
    app.update(vcx, |app, cx| {
        app.playback.intent = None;
        app.finish_track(cx);
    });
}

/// A song the player came to by itself and cannot play is passed over; one
/// the user pressed is not.
#[gpui_kit::test]
fn a_song_that_cannot_play_is_passed_over_only_by_itself(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    apply(&app, vcx, &new_track(803));
    assert!(!app.update(vcx, |app, cx| app.skip_unplayable(cx)));
    assert_eq!(playing(&app, vcx).0, Some(801), "the pressed one stays");
    ends(&app, vcx);
    assert_eq!(playing(&app, vcx).0, Some(802));
    assert!(app.update(vcx, |app, cx| app.skip_unplayable(cx)));
    assert_eq!(playing(&app, vcx).0, Some(803));
}

fn new_voice(id: i64) -> String {
    format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":11,"is_outgoing":false,"content":{{"@type":"messageVoiceNote","voice_note":{{"@type":"voiceNote","duration":3,"waveform":"","mime_type":"audio/ogg","voice":{{"@type":"file","id":{id},"size":10,"expected_size":10,"local":{{"@type":"localFile","path":"","can_be_downloaded":true,"can_be_deleted":false,"is_downloading_active":false,"is_downloading_completed":false,"download_offset":0,"downloaded_prefix_size":0,"downloaded_size":0}},"remote":{{"@type":"remoteFile","id":"x","unique_id":"u","is_uploading_active":false,"is_uploading_completed":true,"uploaded_size":10}}}}}},"caption":{{"@type":"formattedText","text":"","entities":[]}},"is_listened":false}}}}}}"#
    )
}

/// Voice notes play one after another up to the newest one; then the
/// player stops.
#[gpui_kit::test]
fn voice_notes_play_on_until_there_are_no_newer_ones(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let vcx = &mut vcx;
    apply(&app, vcx, &new_voice(901));
    apply(&app, vcx, &new_voice(902));
    app.update(vcx, |app, _| {
        app.playback.active = crate::ui::playback_state::ActiveTrack::Voice(
            crate::ui::playback_state::Track::new(qiro::ids::MessageId(901)).in_chat(CHAT),
        );
    });
    ends(&app, vcx);
    assert_eq!(playing(&app, vcx).0, Some(902));
    ends(&app, vcx);
    assert_ne!(playing(&app, vcx).0, Some(901), "nothing newer: it stops");
    // One that comes later is played after it.
    assert!(!app.read_with(vcx, |app, _| app.is_playing()));
}

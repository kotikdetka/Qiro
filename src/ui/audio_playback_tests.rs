use super::AUDIO_BUILT;
use crate::ui::app::QiroApp;
use crate::ui::audio::engine::test_support::{device, track};
use crate::ui::audio::{AudioEngine, EngineView};
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};

const DEMO_CHAT: ChatId = ChatId(11);
const DEMO_SONG: MessageId = MessageId(801);
const DEMO_SONG_SECS: f64 = 214.0;

fn open_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    qiro::settings::use_isolated_app_root(qiro::scratch::process_dir("qiro-audio-start-ui"));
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

/// A song the search found plays from the list, and the player goes on down
/// that list: here to a song of another chat with the same message id, whose
/// history is not loaded, and back. A second press pauses.
#[gpui_kit::test]
fn a_found_song_plays_and_the_found_list_goes_on(cx: &mut TestAppContext) {
    use qiro::ids::ChatMessage;
    use qiro::playlist::Step;
    let (app, mut vcx) = open_app(cx);
    let other = ChatMessage::new(ChatId(12), DEMO_SONG);
    let first = ChatMessage::new(DEMO_CHAT, DEMO_SONG);
    app.update(&mut vcx, |app, cx| {
        app.close_player(cx);
        app.demo_found_songs();
        let before = app.open_chat_id();
        app.press_found_song(DEMO_CHAT, DEMO_SONG, cx);
        assert_eq!(app.active_playback_key(), Some(first));
        assert!(app.is_playing());
        assert_eq!(app.open_chat_id(), before, "the chat shown stays");
        app.player_step(Step::Next, cx);
        assert_eq!(app.active_playback_key(), Some(other));
        let title = |app: &QiroApp| {
            let meta = app.playback.active.track().and_then(|t| t.meta.as_ref());
            meta.map(|meta| meta.title.clone())
        };
        assert_eq!(title(app).as_deref(), Some("Morning Train"));
        app.press_found_song(other.chat, other.message, cx);
        assert!(!app.is_playing(), "a second press pauses");
        app.player_step(Step::Previous, cx);
        assert_eq!(app.active_playback_key(), Some(first));
        // A song pressed in a chat leaves the found list.
        app.toggle_audio_playback(DEMO_CHAT, MessageId(802), qiro::ids::FileId(103), 45., cx);
        assert!(app.playback.player.found.is_empty());
    });
}

/// The real build path, held open: the row shows Pause at the asked
/// position, and nothing on it changes however long the file takes.
#[gpui_kit::test]
fn a_long_start_shows_pause_alone_on_the_row(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let (output, _device) = device();
    let song = track("ui-long-start.wav", 4);
    let (open, clock) = app.update(&mut vcx, |app, _| {
        let clock;
        (app.players.audio, clock) = AudioEngine::new(output).with_manual_clock();
        app.players.audio.set_simulation(None);
        let open = app.players.audio.gate_builds();
        app.players
            .audio
            .start(&song, 2.0, 1.0, 1.0, 214.0)
            .unwrap();
        (open, clock)
    });
    let shown = |app: &QiroApp| {
        let row = app.seek_bar_view(DEMO_CHAT, DEMO_SONG, DEMO_SONG_SECS);
        assert!(row.is_playing, "tdesktop: Pause from the press on");
        assert_eq!(row.display_secs, 2.0);
        app.track_shown((false, false))
    };
    let pressed = app.read_with(&vcx, |app, _| shown(app));
    clock.store(5000, std::sync::atomic::Ordering::Relaxed);
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert_eq!(app.players.audio.state(), EngineView::Loading);
        assert_eq!(shown(app), pressed);
    });
    drop(open);
}

/// The poke stands in for the build thread, which can't touch a test
/// scheduler.
#[gpui_kit::test]
fn a_finished_build_lands_when_it_says_so_and_a_failed_one_tells_the_user(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_app(cx);
    let (output, _device) = device();
    let missing = track("ui-landing.wav", 1).with_file_name("ui-landing-missing.wav");
    app.update(&mut vcx, |app, cx| {
        app.players.audio = AudioEngine::new(output);
        app.players.audio.set_simulation(None);
        app.watch_audio_builds(cx);
        app.players.audio.set_on_built(|| {});
        app.players
            .audio
            .start(&missing, 1.0, 1.0, 1.0, 214.0)
            .unwrap();
        app.players.audio.await_build_done();
        assert_eq!(app.players.audio.state(), EngineView::Loading);
    });
    AUDIO_BUILT.poke();
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert_eq!(app.players.audio.state(), EngineView::Failed);
        assert_eq!(
            app.connection.status_note(),
            tr(keys::Q_AV_AUDIO_CANT_BE_PLAYED)
        );
    });
}

/// A voice note labelled 3 s whose file lasts 2 s: every seek bar takes the
/// file's length, so the line is full when the sound ends. A song far off
/// its label keeps the label (an MP3 without a header guesses).
#[gpui_kit::test]
fn the_seek_bars_take_the_length_of_the_file(cx: &mut TestAppContext) {
    use crate::ui::playback::PlaybackKind;
    use crate::ui::playback_state::ActiveTrack;
    let (app, mut vcx) = open_app(cx);
    let (output, _device) = device();
    let sound = track("ui-real-length.wav", 2);
    let row = app.update_in(&mut vcx, |app, window, cx| {
        app.players.audio = AudioEngine::new(output);
        app.players.audio.set_simulation(None);
        // Not `begin_track_playback`: a demo's own starts are simulated.
        app.players.audio.start(&sound, 0.0, 1.0, 1.0, 3.0).unwrap();
        app.show_track(PlaybackKind::Voice, DEMO_CHAT, DEMO_SONG, 3.0, cx);
        app.players.audio.await_landing();
        app.fit_track_length(cx);
        app.players.audio.pause();
        app.seek_active_to(2.0, cx);
        app.sync_seek_slider(window, cx);
        let bar = app.player_bar_slider(cx);
        let row = app.seek_bar_view(DEMO_CHAT, DEMO_SONG, 3.0);
        for slider in [&bar, row.slider.as_ref().expect("the row's slider")] {
            assert_eq!(slider.read(cx).max_value(), 2.0);
            assert_eq!(slider.read(cx).value().end(), 2.0);
        }
        let same = app.playback.seek_slider().cloned();
        app.fit_track_length(cx);
        assert!(app.playback.seek_slider() == same.as_ref(), "made once");
        row
    });
    assert_eq!(row.fraction(), 1.0);

    let labelled = |secs| {
        ActiveTrack::Audio(crate::ui::playback_state::Track::new(DEMO_SONG).with_length(secs))
    };
    assert_eq!(labelled(214.0).fitted_length(214.6), Some(214.6));
    assert_eq!(labelled(214.0).fitted_length(214.0), None);
    assert_eq!(labelled(214.0).fitted_length(90.0), None);
    assert_eq!(labelled(0.0).fitted_length(90.0), Some(90.0));
}

/// Message ids repeat between chats: a position saved for message 801 of
/// one chat is not the seek position of the same id in another.
#[gpui_kit::test]
fn a_saved_position_belongs_to_its_chat(cx: &mut TestAppContext) {
    use crate::ui::playback_state::ChatMessage;
    let (app, mut vcx) = open_app(cx);
    let song = MessageId(DEMO_SONG.0 + 1000);
    let other = ChatId(DEMO_CHAT.0 + 1);
    app.update(&mut vcx, |app, _| {
        app.playback
            .positions
            .insert(ChatMessage::new(DEMO_CHAT, song), 90.0);
        let here = app.seek_bar_view(DEMO_CHAT, song, DEMO_SONG_SECS);
        let there = app.seek_bar_view(other, song, DEMO_SONG_SECS);
        assert_eq!(here.display_secs, 90.0);
        assert_eq!(there.display_secs, 0.0);
    });
}

/// A drag on the seek slider of a track that is no longer the active one
/// (the track changed under the press) neither previews nor seeks.
#[gpui_kit::test]
fn a_slider_of_the_previous_track_does_not_seek_the_new_one(cx: &mut TestAppContext) {
    use crate::ui::playback::PlaybackKind;
    use gpui_kit::component::slider::{SliderEvent, SliderValue};
    let (app, mut vcx) = open_app(cx);
    let song = track("ui-slider-owner.wav", 4);
    let begin = |app: &mut QiroApp, message: MessageId, cx: &mut gpui_kit::Context<QiroApp>| {
        app.begin_track_playback(
            PlaybackKind::Audio,
            DEMO_CHAT,
            message,
            DEMO_SONG_SECS,
            0.0,
            &song,
            cx,
        );
        app.playback.seek_slider().cloned().expect("its slider")
    };
    let old = app.update(&mut vcx, |app, cx| begin(app, DEMO_SONG, cx));
    let current = app.update(&mut vcx, |app, cx| {
        begin(app, MessageId(DEMO_SONG.0 + 1), cx)
    });
    old.update(&mut vcx, |_, cx| {
        cx.emit(SliderEvent::Change(SliderValue::Single(100.0)));
    });
    app.read_with(&vcx, |app, _| {
        assert_eq!(app.playback.scrub(), crate::ui::playback_state::Scrub::Idle);
    });
    old.update(&mut vcx, |_, cx| {
        cx.emit(SliderEvent::Release(SliderValue::Single(100.0)));
    });
    app.read_with(&vcx, |app, _| {
        assert!(app.players.audio.position_secs() < 50.0);
        assert_eq!(
            app.playback
                .positions
                .get(&crate::ui::playback_state::ChatMessage::new(
                    DEMO_CHAT,
                    MessageId(DEMO_SONG.0 + 1)
                )),
            None
        );
    });
    current.update(&mut vcx, |_, cx| {
        cx.emit(SliderEvent::Change(SliderValue::Single(100.0)));
    });
    app.read_with(&vcx, |app, _| {
        assert_eq!(
            app.playback.scrub(),
            crate::ui::playback_state::Scrub::Dragging(100.0)
        );
    });
}

/// Stopping the voice note while a music file is the active track leaves
/// the music file, its length and its seek slider alone.
#[gpui_kit::test]
fn stopping_the_voice_note_leaves_an_active_music_file(cx: &mut TestAppContext) {
    use crate::ui::playback::PlaybackKind;
    let (app, mut vcx) = open_app(cx);
    let song = track("ui-stop-voice.wav", 4);
    app.update(&mut vcx, |app, cx| {
        app.begin_track_playback(
            PlaybackKind::Audio,
            DEMO_CHAT,
            DEMO_SONG,
            DEMO_SONG_SECS,
            0.0,
            &song,
            cx,
        );
        app.stop_voice_playback();
        assert_eq!(app.playback.active.audio(), Some(DEMO_SONG));
        assert_eq!(app.playback.track_duration(), Some(DEMO_SONG_SECS));
        assert!(app.playback.seek_slider().is_some());
        assert_eq!(app.playback.active.chat(), Some(DEMO_CHAT));
        // Stopping it ends everything that was about the track.
        app.stop_audio_playback();
        assert_eq!(app.playback.active.id(), None);
        assert_eq!(app.playback.track_duration(), None);
        assert!(app.playback.seek_slider().is_none());
        assert_eq!(app.playback.active.chat(), None);
    });
}

/// A song TDLib calls downloaded, moved out of its folder since: the press
/// downloads it again and plays it when it lands, instead of nothing.
#[gpui_kit::test]
fn a_song_moved_away_downloads_again_and_plays(cx: &mut TestAppContext) {
    use qiro::telegram::{LocalFileState, ParsedFile};
    let (app, mut vcx) = open_app(cx);
    let id = qiro::ids::FileId(90_801);
    let song = track("ui-moved-away.wav", 4);
    let moved = song.with_file_name("ui-moved-away-renamed.wav");
    let at = |path: &std::path::Path| ParsedFile {
        id,
        size: 10,
        expected_size: 10,
        remote_unique_id: "moved".into(),
        local: LocalFileState::from_parts(path.to_string_lossy(), true, false, true, 10),
    };
    std::fs::rename(&song, &moved).unwrap();
    app.update(&mut vcx, |app, cx| {
        app.demo_session
            .as_mut()
            .unwrap()
            .media
            .files
            .insert(at(&song));
        assert!(app.file_is_local(id));
        // Another message than the demo song, which is already the active one.
        let message = MessageId(DEMO_SONG.0 + 1000);
        app.toggle_audio_playback(DEMO_CHAT, message, id, DEMO_SONG_SECS, cx);
        assert!(!app.file_is_local(id));
        assert_eq!(app.playback.intent.as_ref().map(|i| i.file), Some(id));
        let session = app.session().unwrap();
        assert!(session.media.downloads.is_user(id.0), "asked for again");
    });
    std::fs::rename(&moved, &song).unwrap();
    app.update(&mut vcx, |app, cx| {
        app.demo_session
            .as_mut()
            .unwrap()
            .media
            .files
            .insert(at(&song));
        app.resume_play_intent(cx);
        assert!(app.playback.intent.is_none(), "it started");
        assert!(app.file_is_local(id), "a file on the disk stays");
    });
}

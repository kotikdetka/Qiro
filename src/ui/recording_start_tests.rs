use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Entity, Focusable, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    VisualTestContext, point, px, size,
};
use qiro::ids::ChatId;
use qiro::voice::VoiceCapture;

use crate::ui::app::QiroApp;
use crate::ui::recording::RecordMode;
use crate::ui::recording_state::CaptureFor;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;

const CHAT: ChatId = ChatId(11);

fn open_chat(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named("ready-chats");
    let handle = cx.open_window(size(px(1100.), px(700.)), move |window, cx| {
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("demo app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    app.update_in(&mut vcx, |app, window, cx| {
        app.select_listed_chat(CHAT, window, cx);
    });
    vcx.update(|window, cx| window.render_frame(cx));
    vcx.run_until_parked();
    (app, vcx)
}

fn fake_microphone(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> Arc<AtomicUsize> {
    let opens = Arc::new(AtomicUsize::new(0));
    let counted = opens.clone();
    app.update(vcx, |app, _| {
        app.recording.open_voice = Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join("qiro-voice-start-test.ogg");
            Ok(VoiceCapture::preview(path, 1, vec![4]))
        });
    });
    opens
}

fn start(app: &Entity<QiroApp>, purpose: CaptureFor, vcx: &mut VisualTestContext) {
    app.update(vcx, |app, cx| app.start_voice_capture(purpose, cx));
}

#[gpui_kit::test]
fn pressing_record_returns_before_the_microphone_is_opened(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    app.read_with(&vcx, |app, _| {
        assert_eq!(opens.load(Ordering::SeqCst), 0, "nothing opened yet");
        assert!(app.recording_busy(), "no second recording may start");
        assert!(!app.recording_active(), "no bar before the device is up");
    });
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert_eq!(opens.load(Ordering::SeqCst), 1);
        assert!(app.recording_active(), "the capture is held");
        assert!(app.recording_here());
    });
}

/// Cancel in the recording bar asks first: «Cancel» goes back to the
/// recording, «Discard» ends it.
#[gpui_kit::test]
fn throwing_a_recording_away_asks_first(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let _opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    vcx.update(|window, cx| window.render_frame(cx));
    app.update(&mut vcx, |app, cx| {
        app.request_discard_recording(cx);
        assert!(app.recording.discard_confirming(), "the box asks");
        app.keep_recording(cx);
        assert!(app.recording_active(), "Cancel keeps the recording");
        assert!(!app.recording.discard_confirming());
        app.request_discard_recording(cx);
        app.confirm_discard_recording(cx);
        assert!(!app.recording_active(), "Discard ends it");
    });
}

#[gpui_kit::test]
fn a_start_cancelled_while_the_microphone_opens_leaves_nothing(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    app.update(&mut vcx, |app, cx| app.cancel_recording_here(cx));
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        // The stage holds the opening: cancelling drops it, so the device
        // that had not started is never opened (and one that had is
        // dropped with its file, `VoiceCapture::drop`).
        assert_eq!(opens.load(Ordering::SeqCst), 0);
        assert!(!app.recording_active(), "nothing was held");
        assert!(!app.recording_busy(), "the next recording may start");
    });
}

#[gpui_kit::test]
fn record_works_again_right_after_a_cancelled_start(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    app.update(&mut vcx, |app, cx| app.cancel_recording_here(cx));
    app.read_with(&vcx, |app, _| {
        assert!(!app.recording_busy(), "the record button answers again");
    });
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        // The cancelled start never ran, so only the second press opened.
        assert_eq!(opens.load(Ordering::SeqCst), 1, "the second press opened");
        assert!(app.recording_active(), "the second press records");
    });
}

#[gpui_kit::test]
fn closing_the_story_reply_cancels_a_start_on_its_way_up(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let _opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::StoryReply, &mut vcx);
    app.update(&mut vcx, |app, cx| app.end_story_reply(cx));
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert!(!app.recording_active());
        assert!(!app.recording_busy());
    });
}

#[gpui_kit::test]
fn a_microphone_that_will_not_open_says_why(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    app.update(&mut vcx, |app, _| {
        app.recording.open_voice = Arc::new(|| Err("No microphone found.".to_string()));
    });
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert!(!app.recording_busy());
        assert_eq!(app.connection.status_note(), "No microphone found.");
    });
}

#[gpui_kit::test]
fn a_cancelled_start_that_failed_says_nothing(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    app.update(&mut vcx, |app, _| {
        app.recording.open_voice = Arc::new(|| Err("No microphone found.".to_string()));
    });
    start(&app, CaptureFor::Message, &mut vcx);
    app.update(&mut vcx, |app, cx| app.cancel_recording_here(cx));
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert!(!app.recording_busy());
        assert_ne!(app.connection.status_note(), "No microphone found.");
    });
}

/// Send is pressed on one account and the file is ready after a switch:
/// the chat id is the old account's, so nothing goes out on the new one.
#[gpui_kit::test]
fn a_recording_finished_after_a_switch_is_not_sent(cx: &mut TestAppContext) {
    use qiro::lang::{keys, tr};
    let (app, mut vcx) = open_chat(cx);
    fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    let count = |app: &QiroApp| {
        app.session()
            .and_then(|session| session.histories.get(&CHAT.0))
            .map_or(0, |history| history.messages.len())
    };
    let before = app.read_with(&vcx, |app, _| count(app));
    app.update_in(&mut vcx, |app, window, cx| {
        app.send_voice_recording(window, cx);
        // The account on screen leaves while the encoder is joined (what
        // `switch_account` does first).
        app.end_account_surfaces(window, cx);
    });
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert_eq!(count(app), before, "nothing sent");
        assert_eq!(
            app.connection.status_note(),
            tr(keys::Q_NOTES_RECORDING_NOT_SENT_ACCOUNT_CHANGED)
        );
    });
}

/// The same for a voice reply to a story: story ids are the poster's, the
/// same on every account, so the new account would reply to the story
/// from its own chat with the poster.
#[gpui_kit::test]
fn a_story_reply_finished_after_a_switch_is_not_sent(cx: &mut TestAppContext) {
    use qiro::lang::{keys, tr};
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let demo = ScreenshotDemo::named("ready-story-viewer");
    let handle = cx.open_window(size(px(1100.), px(900.)), move |window, cx| {
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app: Entity<QiroApp> = slot.borrow().clone().expect("demo app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    vcx.run_until_parked();
    vcx.update(|window, cx| window.render_frame(cx));
    app.update(&mut vcx, |app, _| {
        app.stories.with_viewer_ui(|open| open.open_reply())
    });
    fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::StoryReply, &mut vcx);
    vcx.run_until_parked();
    app.update_in(&mut vcx, |app, window, cx| {
        assert!(app.story_reply_target().is_some(), "a story is on screen");
        assert!(
            app.send_story_reply_voice_recording(cx),
            "the reply took it"
        );
        // The account on screen leaves while the encoder is joined (what
        // `switch_account` does first).
        app.end_account_surfaces(window, cx);
    });
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert_eq!(
            app.connection.status_note(),
            tr(keys::Q_NOTES_RECORDING_NOT_SENT_ACCOUNT_CHANGED)
        );
    });
}

#[gpui_kit::test]
fn play_once_and_lock_end_with_the_recording_whoever_takes_it(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    app.update(&mut vcx, |app, cx| {
        app.toggle_record_once(cx);
        assert!(app.recording.active() && app.recording.held().is_none());
        // A story reply sends the capture without reading "Play once".
        assert!(app.recording.take_voice().is_some());
        assert!(
            !app.recording.play_once(),
            "the next voice message is not view-once"
        );
        assert!(!app.recording.active());
    });
}

#[gpui_kit::test]
fn a_press_that_needs_no_prompt_leaves_an_earlier_prompt_alone(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    app.update(&mut vcx, |app, cx| {
        let ask = app.recording.next_start_id();
        app.recording.begin_asking(ask, gpui_kit::Task::ready(()));
        // Linux reports every device granted, but a prompt is up for the
        // earlier press: this one starts nothing behind it.
        let ran = std::rc::Rc::new(std::cell::Cell::new(false));
        let flag = ran.clone();
        app.with_capture_access(false, move |_, _| flag.set(true), cx);
        assert!(!ran.get(), "nothing starts behind the prompt");
        assert!(
            app.recording.finish_asking(ask),
            "the other press's ask is still the one waiting"
        );
        assert!(!app.recording.starting(), "its answer ends the stage");
    });
}

/// Sweep 08-104: choosing the open chat again keeps its bars, and a
/// recording running in it goes on.
#[gpui_kit::test]
fn choosing_the_open_chat_again_keeps_the_recording(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let _opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| assert!(app.recording_active()));
    app.update_in(&mut vcx, |app, window, cx| {
        app.select_listed_chat(CHAT, window, cx);
    });
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert!(app.recording_active(), "the same chat leaves it running");
        assert!(app.recording_here());
    });
}

/// Sweep r4-10: a start and a recording are one stage, so a press cannot
/// begin a start over a recording that runs, and cancelling a start leaves
/// the recording alone.
#[gpui_kit::test]
fn a_start_cannot_replace_or_cancel_a_running_recording(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let _opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    app.update(&mut vcx, |app, _| {
        assert!(app.recording_active());
        let ask = app.recording.next_start_id();
        app.recording.begin_asking(ask, gpui_kit::Task::ready(()));
        assert!(!app.recording.starting(), "no start behind a recording");
        app.recording.cancel_start();
        assert!(app.recording_active(), "cancelling a start keeps it");
    });
}

/// Sweep r4-10: a camera prompt during a recording would show the system
/// dialog with nobody waiting for its answer, so none is shown.
#[gpui_kit::test]
fn no_device_prompt_is_shown_while_a_recording_runs(cx: &mut TestAppContext) {
    use crate::ui::capture_access::Access;
    let (app, mut vcx) = open_chat(cx);
    let _opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    let prompts = Arc::new(AtomicUsize::new(0));
    let counted = prompts.clone();
    app.update(&mut vcx, |app, cx| {
        app.recording.device_os.access = Arc::new(|_| Access::Undetermined);
        app.recording.device_os.request = Arc::new(move |_, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        assert!(app.recording_active());
        app.with_camera_access(|_, _| {}, cx);
        assert!(app.recording_active(), "the recording is untouched");
        assert!(!app.recording.asking());
    });
    assert_eq!(
        prompts.load(Ordering::SeqCst),
        0,
        "no prompt with nobody waiting"
    );
}

/// An idle press that finds the device undecided does show the prompt.
#[gpui_kit::test]
fn an_undecided_device_prompts_when_nothing_records(cx: &mut TestAppContext) {
    use crate::ui::capture_access::Access;
    let (app, mut vcx) = open_chat(cx);
    let prompts = Arc::new(AtomicUsize::new(0));
    let counted = prompts.clone();
    app.update(&mut vcx, |app, cx| {
        app.recording.device_os.access = Arc::new(|_| Access::Undetermined);
        app.recording.device_os.request = Arc::new(move |_, _| {
            counted.fetch_add(1, Ordering::SeqCst);
        });
        app.with_camera_access(|_, _| {}, cx);
        assert!(app.recording.asking());
    });
    assert_eq!(prompts.load(Ordering::SeqCst), 1);
}

/// Sweep 08-105: a chat change that goes around `enter_chat_ui` (the chat
/// replaced by the reducer, another device) ends what the old chat owed at
/// the next frame like any other: a recording cannot go to the new chat.
#[gpui_kit::test]
fn a_chat_changed_elsewhere_cancels_the_recording(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let _opens = fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| assert!(app.recording_active()));
    app.update(&mut vcx, |app, cx| {
        let other = app
            .session()
            .and_then(|s| s.chats.keys().copied().find(|id| *id != CHAT.0))
            .map(ChatId);
        if let (Some(session), Some(other)) = (app.demo_session.as_mut(), other) {
            session.open_chat(other);
        }
        cx.notify();
    });
    vcx.update(|window, cx| window.render_frame(cx));
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert!(!app.recording_active(), "the old chat's recording ended");
    });
}

/// The record button goes down and stays down for `held`; where it is.
fn hold_record(vcx: &mut VisualTestContext, held: u64) -> Point<Pixels> {
    vcx.update(|window, cx| window.render_frame(cx));
    let at = vcx
        .debug_bounds("record-mode-wrap")
        .expect("the record button")
        .center();
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    vcx.executor().advance_clock(Duration::from_millis(held));
    vcx.run_until_parked();
    vcx.update(|window, cx| window.render_frame(cx));
    at
}

fn let_go(vcx: &mut VisualTestContext, at: Point<Pixels>) {
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    vcx.run_until_parked();
}

#[gpui_kit::test]
fn a_click_on_record_only_switches_voice_and_video(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    let opens = fake_microphone(&app, &mut vcx);
    let at = hold_record(&mut vcx, 40);
    let_go(&mut vcx, at);
    app.read_with(&vcx, |app, _| {
        assert_eq!(app.record_mode(), RecordMode::Video);
        assert!(!app.recording_busy());
    });
    assert_eq!(
        opens.load(Ordering::SeqCst),
        0,
        "the microphone stayed shut"
    );
}

#[gpui_kit::test]
fn a_held_recording_is_dropped_outside_the_field(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    fake_microphone(&app, &mut vcx);
    let at = hold_record(&mut vcx, 400);
    app.read_with(&vcx, |app, _| {
        assert!(app.recording.held().is_some_and(|reach| reach.in_field));
    });
    let away = at - point(px(300.), px(120.));
    vcx.simulate_mouse_move(away, Some(MouseButton::Left), Modifiers::default());
    app.read_with(&vcx, |app, _| {
        assert!(app.recording.held().is_some_and(|reach| !reach.in_field));
    });
    let_go(&mut vcx, away);
    app.read_with(&vcx, |app, _| {
        assert!(!app.recording_busy());
        assert_eq!(app.record_mode(), RecordMode::Audio);
    });
}

#[gpui_kit::test]
fn a_recording_dragged_to_the_lock_goes_on_without_the_hand(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    fake_microphone(&app, &mut vcx);
    let at = hold_record(&mut vcx, 400);
    let lock = at - point(px(0.), px(200.));
    vcx.simulate_mouse_move(lock, Some(MouseButton::Left), Modifiers::default());
    let_go(&mut vcx, lock);
    app.read_with(&vcx, |app, _| {
        assert!(app.recording.active() && app.recording.held().is_none());
    });
}

#[gpui_kit::test]
fn a_held_recording_is_sent_when_let_go_in_the_field(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    fake_microphone(&app, &mut vcx);
    let at = hold_record(&mut vcx, 400);
    assert!(app.read_with(&vcx, |app, _| app.recording.active()));
    let_go(&mut vcx, at);
    assert!(!app.read_with(&vcx, |app, _| app.recording.active()));
}

#[gpui_kit::test]
fn the_words_of_a_recording_take_its_place_in_the_field(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::Message, &mut vcx);
    vcx.run_until_parked();
    app.update_in(&mut vcx, |app, window, cx| {
        app.record_heard(" ".into(), window, cx);
        assert!(app.recording.active(), "no words: the recording stays");
        app.record_heard(" see you at six ".into(), window, cx);
        assert!(!app.recording_busy());
        assert_eq!(app.composer.read(cx).value(), "see you at six");
    });
}

#[gpui_kit::test]
fn a_story_reply_recording_leaves_the_chat_under_it_alone(cx: &mut TestAppContext) {
    let (app, mut vcx) = open_chat(cx);
    fake_microphone(&app, &mut vcx);
    start(&app, CaptureFor::StoryReply, &mut vcx);
    vcx.run_until_parked();
    app.read_with(&vcx, |app, _| {
        assert!(app.recording_here() && !app.composer_records());
    });
}

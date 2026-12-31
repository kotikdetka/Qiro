//! Voice notes, music files, waveforms, seek bars and speech
//! transcription.

use super::scrubber::waveform_canvas;
use super::*;
use crate::ui::playback_state::SeekSite;
use qiro::bubble_layout::{MEDIA_UNREAD_SIZE, MEDIA_UNREAD_SKIP};
use qiro::lang::{keys, tr, tr_with};

/// Round video note. tdesktop paints `history/view/media` round video as a
/// circle (JPEG thumb, duration, play). Qiro uses the same ffmpeg frames as
/// `messageVideo`, clipped to a circle. Diameter on screen is fixed; schema
/// `length` is the sender's pixel size, shown when the file is not local yet.
/// MED2: the transcription row under a voice/video note. When TDLib has
/// delivered a `speechRecognitionResult` (via `updateMessageContent`), the
/// transcript shows; otherwise the row offers a real `recognizeSpeech`
/// request — pending/error states are shown honestly, never faked.
pub(in crate::ui) fn transcription_row(
    chat_id: ChatId,
    message_id: MessageId,
    transcription: &Option<SpeechRecognition>,
    accent: Hsla,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let row = message_id.0 as u64;
    match transcription {
        // Nothing to say until there is text or an error: the row's own
        // [`transcribe_button`] offers and shows the wait.
        None => div().into_any_element(),
        Some(SpeechRecognition::Pending { partial_text }) if partial_text.is_empty() => {
            div().into_any_element()
        }
        Some(SpeechRecognition::Pending { partial_text }) => div()
            .text_xs()
            .opacity(0.7)
            .child(tr_with(
                keys::Q_AV_TRANSCRIBING_2,
                &[("partial_text", partial_text)],
            ))
            .into_any_element(),
        Some(SpeechRecognition::Text { text }) => div()
            .text_sm()
            .child(format!("“{text}”"))
            .into_any_element(),
        // A column, so a long error wraps inside the bubble instead of
        // running past its edge.
        Some(SpeechRecognition::Error { message }) => div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .items_start()
            .gap_1()
            .text_xs()
            .child(div().w_full().opacity(0.7).child(tr(
                // The server's code means nothing to a reader.
                if message.contains("MSG_VOICE_TOO_LONG") {
                    keys::AUDIO_TRANSCRIBE_LONG
                } else {
                    keys::Q_AV_TRANSCRIPTION_FAILED
                },
            )))
            .child(
                inline_link(
                    ("transcribe-retry", row),
                    tr(keys::BOT_DOWNLOAD_RETRY),
                    accent,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.request_transcription(chat_id, message_id, cx);
                })),
            )
            .into_any_element(),
    }
}

/// Telegram Desktop's transcribe button (`historyTranscribeSize`,
/// `historyTranscribeRadius`), right of a voice note's waveform.
const TRANSCRIBE_SIZE: (f32, f32) = (28., 22.);
/// `historyTranscribeSkip`: the gap between the waveform and the button.
const TRANSCRIBE_SKIP: f32 = 10.;

/// Whether [`transcription_row`] draws anything.
pub(in crate::ui) fn transcription_shown(transcription: &Option<SpeechRecognition>) -> bool {
    match transcription {
        None => false,
        Some(SpeechRecognition::Pending { partial_text }) => !partial_text.is_empty(),
        Some(SpeechRecognition::Text { .. } | SpeechRecognition::Error { .. }) => true,
    }
}

/// The width a voice row gives its transcribe button, its skip included.
pub(in crate::ui) fn transcribe_button_width() -> i32 {
    (TRANSCRIBE_SIZE.0 + TRANSCRIBE_SKIP) as i32
}

/// Offers `recognizeSpeech` for a voice note; spins while TDLib works.
pub(super) fn transcribe_button(
    chat_id: ChatId,
    message_id: MessageId,
    pending: bool,
    outgoing: bool,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let accent = bubble_accent(outgoing, cx);
    let fill = if outgoing {
        gpui_kit::white().opacity(0.22)
    } else {
        accent.opacity(0.14)
    };
    div()
        .id(("transcribe", message_id.0 as u64))
        .flex_none()
        .ml(px(TRANSCRIBE_SKIP))
        .w(px(TRANSCRIBE_SIZE.0))
        .h(px(TRANSCRIBE_SIZE.1))
        .rounded(px(6.))
        .bg(fill)
        .flex()
        .items_center()
        .justify_center()
        .text_color(accent)
        .role(gpui_kit::Role::Button)
        .aria_label(tr(keys::Q_AV_TRANSCRIBE))
        .when(pending, |this| {
            this.child(
                gpui_kit::component::spinner::Spinner::new()
                    .xsmall()
                    .color(accent),
            )
        })
        .when(!pending, |this| {
            this.tab_index(0)
                .cursor_pointer()
                .hover(|style| style.opacity(0.8))
                .child(
                    Icon::empty()
                        .path("icons/voice-to-text.svg")
                        .size(px(24.))
                        .text_color(accent),
                )
                .tooltip(|window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tr(keys::Q_AV_TRANSCRIBE))
                        .build(window, cx)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.request_transcription(chat_id, message_id, cx);
                }))
        })
        .into_any_element()
}

/// A voice note's time with both minute digits (`FormatDurationText`).
fn clock(seconds: i32) -> String {
    let seconds = seconds.max(0);
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

pub(in crate::ui) fn voice_note_row(
    chat_id: ChatId,
    message_id: MessageId,
    outgoing: bool,
    note: &qiro::telegram::envelope::VoiceNoteContent,
    files: &qiro::state::FileMap,
    downloading: &qiro::state::DownloadIntents,
    seek: &SeekBarView,
    // The bubble's room (plain bubbles have no padding to take off the
    // row's width) and the time footer's width, 0 when hidden.
    room: crate::ui::history::bubble_width::BubbleRoom,
    info_width: i32,
    // Whether the row may offer the message's text.
    transcribe: bool,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let file_id = note.file_id;
    let downloading_now = waits_to_play(file_id, files, downloading);
    let bars = voice::waveform_bars_from_bytes(&note.waveform);
    let listened = note.is_listened;
    let note_duration = f64::from(note.duration);
    let active = seek.slider.is_some();
    let accent = bubble_accent(outgoing, cx);
    // Phase 4.6: the active row shows elapsed / total (tdesktop-style).
    let total = clock(note.duration);
    // Telegram Desktop's `lng_duration_and_size`, "00:08, 28.3 KB".
    let size = format_bytes(files.get(&file_id.0).map_or(0, |file| file.display_size()));
    let at_rest = if size.is_empty() {
        total.clone()
    } else {
        tr_with(
            keys::DURATION_AND_SIZE,
            &[("duration", &total), ("size", &size)],
        )
    };
    // The widest the status line gets.
    let widest_status = format!("{total} / {total}\n{at_rest}");
    let meta = if downloading_now && !seek.is_playing {
        tr(keys::Q_AV_DOWNLOADING_4).to_string()
    } else if active {
        // Hovering the waveform shows the time under the pointer (tdesktop).
        format!("{} / {total}", clock(seek.label_secs() as i32))
    } else {
        at_rest
    };
    let unheard = !outgoing && !note.is_listened && !active;
    let (icon, label, ring) = if seek.is_playing {
        (
            gpui_kit::assets::IconName::Pause,
            tr(keys::MAC_MENU_PLAYER_PAUSE),
            None,
        )
    } else if downloading_now {
        (
            gpui_kit::assets::IconName::X,
            tr(keys::SR_MESSAGE_DOWNLOADING),
            Some(download_fraction(file_id, files)),
        )
    } else {
        (
            gpui_kit::assets::IconName::Play,
            tr(keys::Q_AV_PLAY_VOICE_MESSAGE),
            None,
        )
    };
    let row_key = message_id.0 as u64;
    // Telegram Desktop: an unplayed incoming note shows its whole
    // waveform in the active color; otherwise the played part does.
    let progress = if unheard { 1. } else { seek.fraction() as f32 };
    // The row is as wide as a full waveform (`Document::countOptimalSize`
    // for a voice note); the status label is the widest it gets.
    let status_width = crate::ui::history::bubble_width::longest_line_width(
        cx,
        &widest_status,
        px(13.),
        FontWeight::NORMAL,
        0,
    );
    let offer = transcribe
        && matches!(
            note.transcription,
            None | Some(SpeechRecognition::Pending { .. })
        );
    let pending = matches!(note.transcription, Some(SpeechRecognition::Pending { .. }));
    let width = crate::ui::history::bubble_width::voice_row_width(
        status_width,
        info_width,
        if offer { transcribe_button_width() } else { 0 },
        room,
    );
    div()
        .id(("voice-note", row_key))
        .mt_1()
        .flex()
        .flex_col()
        .gap_1()
        .w(width)
        .child(
            div()
                .flex()
                .items_start()
                .gap_3()
                .child(
                    action_disc(("voice-play", row_key), outgoing, icon, ring, label, cx).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.press_media(file_id, cx, |this, cx| {
                                this.toggle_voice_playback(
                                    chat_id,
                                    message_id,
                                    file_id,
                                    listened,
                                    note_duration,
                                    cx,
                                );
                            });
                        }),
                    ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(match &seek.slider {
                            // The active note's waveform is its scrubber.
                            Some(slider) => AudioScrubber::new(
                                ("voice-scrubber", row_key),
                                slider,
                                ScrubberFace::Waveform(bars),
                                accent,
                                QiroApp::seek_hover_handler(SeekSite::Row, cx),
                            )
                            .progress(progress)
                            .hover(seek.hover)
                            .dragging(seek.dragging)
                            .into_any_element(),
                            None => waveform_canvas(bars, accent, progress).into_any_element(),
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(MEDIA_UNREAD_SKIP as f32))
                                .text_size(px(13.))
                                .child(div().opacity(0.7).child(meta))
                                // Unheard incoming note: a small accent dot.
                                .when(unheard, |this| {
                                    this.child(
                                        div()
                                            .size(px(MEDIA_UNREAD_SIZE as f32))
                                            .rounded_full()
                                            .bg(accent),
                                    )
                                })
                                .children(row_playback_error(seek)),
                        ),
                )
                .when(offer, |this| {
                    this.child(transcribe_button(
                        chat_id, message_id, pending, outgoing, cx,
                    ))
                }),
        )
        // MED2: transcription (schema 1.8.67 `speechRecognitionResult`
        // on `voiceNote`).
        .when(transcription_shown(&note.transcription), |this| {
            this.child(transcription_row(
                chat_id,
                message_id,
                &note.transcription,
                accent,
                cx,
            ))
        })
        .into_any_element()
}

pub(in crate::ui) fn audio_row(
    // The message the track is in, and whether it is outgoing.
    (chat_id, message_id, outgoing): (ChatId, MessageId, bool),
    audio: &qiro::telegram::envelope::AudioContent,
    files: &qiro::state::FileMap,
    downloading: &qiro::state::DownloadIntents,
    media_roots: &[PathBuf],
    seek: &SeekBarView,
    // The bubble's room: no bubble padding to leave out in the plain look.
    room: crate::ui::history::bubble_width::BubbleRoom,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let file_id = audio.file_id;
    let downloading_now = waits_to_play(file_id, files, downloading);
    let audio_duration = f64::from(audio.duration);
    let active = seek.slider.is_some();
    let accent = bubble_accent(outgoing, cx);
    let title = if !audio.title.is_empty() {
        audio.title.clone()
    } else if !audio.file_name.is_empty() {
        audio.file_name.clone()
    } else {
        tr(keys::Q_AV_AUDIO).to_string()
    };
    // Phase 4.6: the active row shows elapsed / total (tdesktop-style).
    let total = voice::format_voice_duration(audio.duration);
    let duration_label = if active {
        format!(
            "{} / {total}",
            voice::format_voice_duration(seek.label_secs() as i32)
        )
    } else {
        total
    };
    let meta = if downloading_now && !seek.is_playing {
        tr(keys::Q_AV_DOWNLOADING_4).to_string()
    } else if audio.performer.is_empty() {
        duration_label
    } else {
        format!("{} · {duration_label}", audio.performer)
    };
    let (icon, label, ring) = if seek.is_playing {
        (
            gpui_kit::assets::IconName::Pause,
            tr(keys::MAC_MENU_PLAYER_PAUSE),
            None,
        )
    } else if downloading_now {
        (
            gpui_kit::assets::IconName::X,
            tr(keys::SR_MESSAGE_DOWNLOADING),
            Some(download_fraction(file_id, files)),
        )
    } else {
        (gpui_kit::assets::IconName::Play, tr(keys::Q_AV_PLAY), None)
    };
    let row_key = message_id.0 as u64;
    let cover_id = audio.cover_file_id().unwrap_or(FileId(0));
    let cover = files
        .get(&cover_id.0)
        .and_then(|file| file.usable_path())
        .and_then(|path| sandboxed_display_path(path, media_roots));
    let play = cx.listener(move |this, _, _, cx| {
        this.press_media(file_id, cx, |this, cx| {
            this.toggle_audio_playback(chat_id, message_id, file_id, audio_duration, cx);
        });
    });
    // Album art, when there is one, carries the play glyph on a scrim;
    // otherwise the plain accent disc.
    let disc = match cover {
        Some(path) => div()
            .id(("audio-play", row_key))
            .relative()
            .size(px(48.))
            .flex_none()
            .rounded(px(14.))
            .overflow_hidden()
            .role(gpui_kit::Role::Button)
            .aria_label(label)
            .tab_index(0)
            .cursor_pointer()
            .child(
                img(crate::ui::image_budget::sized_media(
                    &path,
                    (px(48.), px(48.)),
                    None,
                    crate::ui::image_budget::Fit::Cover,
                ))
                .id(("audio-cover", row_key))
                .size_full()
                // GPUI does not clip an image to its parent's radius.
                .rounded(px(14.))
                .object_fit(ObjectFit::Cover),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(14.))
                    .bg(gpui_kit::black().opacity(0.35))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new(icon).size(px(20.)).text_color(gpui_kit::white())),
            )
            .on_click(play),
        None => {
            action_disc(("audio-play", row_key), outgoing, icon, ring, label, cx).on_click(play)
        }
    };
    // `msgFileMinWidth` to `msgMaxWidth`; the title widens the row between.
    let (min_width, max_width) = crate::ui::history::bubble_width::file_row_bounds(room);
    div()
        .id(("audio", row_key))
        .mt_1()
        .flex()
        .flex_col()
        .gap_1p5()
        .min_w(min_width)
        .max_w(max_width)
        .child(
            div().flex().items_center().gap_3().child(disc).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_medium()
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .pr(room.time())
                            .text_size(px(13.))
                            .opacity(0.7)
                            .truncate()
                            .child(meta),
                    ),
            ),
        )
        // The playing row: the scrubber under the title.
        .when_some(seek.slider.as_ref(), |this, slider| {
            this.child(
                AudioScrubber::new(
                    ("audio-scrubber", row_key),
                    slider,
                    ScrubberFace::Line,
                    accent,
                    QiroApp::seek_hover_handler(SeekSite::Row, cx),
                )
                .progress(seek.fraction() as f32)
                .hover(seek.hover)
                .dragging(seek.dragging),
            )
        })
        .children(row_playback_error(seek))
        .into_any_element()
}

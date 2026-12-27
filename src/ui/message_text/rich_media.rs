//! Photos, videos, music and files inside a rich message, alone, as a
//! collage or as a slideshow.

use super::*;
use crate::ui::message_media::{
    DocOrigin, MediaCorners, animation_attachment, audio_row, document_chip, photo_attachment,
    single_media_frame, spoiler_cover, video_attachment, voice_note_row,
};
use crate::ui::playback::SeekBarView;
use qiro::rich::ReceivedBlock;

/// The least height of a slideshow (`iv.style`).
const SLIDES_MIN_HEIGHT: f32 = 160.;

/// A key for the pictures of one message, apart from the message's own.
pub(super) fn media_id(look: &RichLook, index: usize, number: usize) -> u64 {
    (look.msg_key.1 << 16) ^ ((index as u64) << 8) ^ number as u64 ^ (1 << 63)
}

/// One media block.
pub(super) fn media(
    index: usize,
    content: &MessageContent,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let session = look.session?;
    let (files, downloads) = (&session.media.files, &session.media.downloads);
    let ids = (look.chat_id, look.message_id);
    let seek = |file: FileId, secs: i32| {
        let duration_secs = f64::from(secs);
        match look
            .track
            .filter(|track| track.file.is_none_or(|own| own == file))
        {
            Some(track) => SeekBarView {
                duration_secs,
                ..track.clone()
            },
            None => SeekBarView::idle(duration_secs),
        }
    };
    let row = match content {
        MessageContent::Audio(audio) => audio_row(
            (ids.0, ids.1, look.outgoing),
            audio,
            files,
            downloads,
            look.media_roots,
            &seek(audio.file_id, audio.duration),
            look.room,
            cx,
        ),
        MessageContent::VoiceNote(note) => voice_note_row(
            ids.0,
            ids.1,
            look.outgoing,
            note,
            files,
            downloads,
            &seek(note.file_id, note.duration),
            look.room,
            0,
            true,
            cx,
        ),
        MessageContent::Document(doc) => document_chip(
            media_id(look, index, 0),
            doc,
            look.outgoing,
            files,
            downloads,
            None,
            look.media_roots,
            downloads
                .is_user(doc.file_id.0)
                .then(|| downloads.is_paused(doc.file_id.0)),
            DocOrigin::Message(ids.0, ids.1),
            look.room,
            cx,
        ),
        _ => {
            let (picture, covered) = picture(media_id(look, index, 0), content, look, cx)?;
            return Some(if covered {
                picture
            } else {
                opens(picture, vec![content], 0, look, cx)
            });
        }
    };
    Some(row)
}

/// A photo with no viewer of its own (an embedded page's poster).
pub(super) fn still(
    index: usize,
    content: &MessageContent,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let (picture, _) = picture(media_id(look, index, 0), content, look, cx)?;
    // A layer over the picture, so the press goes to the block around it.
    Some(
        div()
            .relative()
            .child(picture)
            .child(div().absolute().inset_0())
            .into_any_element(),
    )
}

/// The photo, video or GIF in its own size, and whether a spoiler covers it.
fn picture(
    id: u64,
    content: &MessageContent,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Option<(AnyElement, bool)> {
    let session = look.session?;
    let (files, downloads) = (&session.media.files, &session.media.downloads);
    let corners = MediaCorners::small();
    let width = look.width();
    if covered(content, look) {
        let frame = single_media_frame(content, 0, width)?;
        let (chat, message) = (look.chat_id, look.message_id);
        let cover = spoiler_cover(
            id, chat, message, content, files, downloads, frame, corners, cx,
        );
        return Some((cover, true));
    }
    let shown = qiro::media_spoiler::unveiled(content);
    let row = MessageId(id as i64);
    let roots = look.media_roots;
    let element = match shown.as_ref().unwrap_or(content) {
        MessageContent::Photo(photo) => photo_attachment(
            id, photo, files, downloads, roots, None, None, corners, 0, width, cx,
        ),
        MessageContent::Video(video) => video_attachment(
            row, video, files, downloads, roots, None, None, None, corners, 0, width, cx,
        ),
        // shortcut: a still that plays in the viewer, play it in place when
        // the GIF players are kept per file and not per message.
        MessageContent::Animation(gif) => animation_attachment(
            row, gif, files, downloads, roots, false, None, None, None, None, corners, 0, width, cx,
        ),
        _ => return None,
    };
    Some((element, false))
}

fn covered(content: &MessageContent, look: &RichLook) -> bool {
    qiro::media_spoiler::has_media_spoiler(content)
        && !look
            .revealed
            .spoiler_shown(&crate::ui::spoiler_fx::media_key(
                look.chat_id,
                look.message_id,
            ))
}

/// `picture` under a layer that opens it in the viewer beside its group.
fn opens(
    picture: AnyElement,
    group: Vec<&MessageContent>,
    at: usize,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let mut start = 0;
    let mut items = Vec::new();
    for (number, content) in group.into_iter().enumerate() {
        if number == at {
            start = items.len();
        }
        items.extend(qiro::media_viewer::rich_viewer_item(
            look.chat_id,
            look.message_id,
            content,
        ));
    }
    div()
        .relative()
        .child(picture)
        .child(
            // click-through-ok: opens the picture it covers, dismisses nothing.
            div()
                .id("open-media")
                .absolute()
                .inset_0()
                .role(Role::Button)
                .aria_label(tr(keys::Q_MISC_OPEN))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if !items.is_empty() {
                        this.open_loose_viewer(items.clone(), start, cx);
                    }
                })),
        )
        .into_any_element()
}

fn content_of(block: &RichBlock) -> Option<&MessageContent> {
    match block {
        RichBlock::Received { shown, .. } => match &**shown {
            ReceivedBlock::Media { content, .. } => Some(content),
            _ => None,
        },
        _ => None,
    }
}

/// `pageBlockCollage` or `pageBlockSlideshow`.
pub(super) fn group(
    index: usize,
    slideshow: bool,
    items: &[RichBlock],
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let contents: Vec<&MessageContent> = items.iter().filter_map(content_of).collect();
    let whole = contents.len() == items.len() && !contents.is_empty();
    if whole && slideshow {
        return slides(index, contents, look, cx);
    }
    let pictures = contents
        .iter()
        .all(|content| matches!(content, MessageContent::Photo(_) | MessageContent::Video(_)));
    match look.session {
        Some(session) if whole && pictures => collage(index, contents, session, look, cx),
        _ => rich_stack(items, index + 1, look, cx).into_any_element(),
    }
}

fn collage(
    index: usize,
    contents: Vec<&MessageContent>,
    session: &Session,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    use qiro::album;
    let (files, downloads) = (&session.media.files, &session.media.downloads);
    let sizes: Vec<(i32, i32)> = contents
        .iter()
        .map(|content| album::album_pixel_size(content))
        .collect();
    let layout = album::layout_media_group(
        &sizes,
        album::ALBUM_MAX_WIDTH,
        album::ALBUM_MIN_WIDTH,
        album::ALBUM_SPACING,
    );
    let layout = album::scale_layout(&layout, look.width(), album::ALBUM_SPACING);
    let (width, height) = album::layout_bounds(&layout);
    let mut mosaic = div().relative().w(px(width as f32)).h(px(height as f32));
    for (number, (content, rect)) in contents.iter().zip(&layout).enumerate() {
        let size = (px(rect.width as f32), px(rect.height as f32));
        let id = media_id(look, index, number);
        let corners = MediaCorners::small();
        let tile = if covered(content, look) {
            let (chat, message) = (look.chat_id, look.message_id);
            spoiler_cover(
                id, chat, message, content, files, downloads, size, corners, cx,
            )
        } else {
            let shown = qiro::media_spoiler::unveiled(content);
            let tile = crate::ui::history::plain_tile(
                shown.as_ref().unwrap_or(content),
                id,
                size,
                corners,
                files,
                downloads,
                look.media_roots,
            );
            opens(tile, contents.clone(), number, look, cx)
        };
        mosaic = mosaic.child(
            div()
                .id(("tile", number))
                .absolute()
                .left(px(rect.x as f32))
                .top(px(rect.y as f32))
                .w(size.0)
                .h(size.1)
                .child(tile),
        );
    }
    mosaic.into_any_element()
}

fn slides(
    index: usize,
    contents: Vec<&MessageContent>,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let last = contents.len().saturating_sub(1);
    let key = {
        let run = RichPart {
            block: index,
            part: 0,
        };
        (
            look.msg_key.0,
            look.msg_key.1,
            run.first_run() as u64,
            false,
        )
    };
    let at = look.revealed.slide(&key).min(last);
    let frames: Vec<(Pixels, Pixels)> = contents
        .iter()
        .filter_map(|content| single_media_frame(content, 0, look.width()))
        .collect();
    let width = frames.iter().map(|size| size.0).fold(px(0.), Pixels::max);
    let height = frames
        .iter()
        .map(|size| size.1)
        .fold(px(SLIDES_MIN_HEIGHT), Pixels::max);
    let shown = contents.get(at).and_then(|content| {
        let (element, covered) = picture(media_id(look, index, at), content, look, cx)?;
        Some(if covered {
            element
        } else {
            opens(element, contents.clone(), at, look, cx)
        })
    });
    let arrow = |to: usize, next: bool, cx: &mut Context<QiroApp>| {
        let label = tr(if next {
            keys::MAC_MENU_PLAYER_NEXT
        } else {
            keys::MAC_MENU_PLAYER_PREVIOUS
        });
        div()
            .id(if next { "slide-next" } else { "slide-previous" })
            .absolute()
            .top((height - px(28.)) / 2.)
            .map(|this| {
                if next {
                    this.right(px(8.))
                } else {
                    this.left(px(8.))
                }
            })
            .size(px(28.))
            .rounded_full()
            .bg(cx.theme().background)
            .hover(|this| this.bg(cx.theme().secondary))
            .flex()
            .items_center()
            .justify_center()
            .role(Role::Button)
            .aria_label(label)
            .tab_index(0)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.message_ui.revealed.show_slide(key, to);
                cx.notify();
            }))
            .child(
                Icon::new(if next {
                    gpui_kit::assets::IconName::ChevronRight
                } else {
                    gpui_kit::assets::IconName::ChevronLeft
                })
                .size(px(16.))
                .text_color(cx.theme().foreground),
            )
    };
    let back = (at > 0).then(|| arrow(at - 1, false, cx));
    let forward = (at < last).then(|| arrow(at + 1, true, cx));
    // More dots than fit would run over the picture: the number says it.
    let dots = (last > 0).then(|| {
        div()
            .absolute()
            .bottom(px(8.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded_full()
                    .bg(gpui_kit::black().opacity(0.34))
                    .flex()
                    .gap(px(8.))
                    .map(|this| {
                        if last < 12 {
                            this.children((0..=last).map(|dot| {
                                let shade = if dot == at { 1. } else { 0.5 };
                                div()
                                    .size(px(6.))
                                    .rounded_full()
                                    .bg(gpui_kit::white().opacity(shade))
                            }))
                        } else {
                            this.text_size(px(12.))
                                .text_color(gpui_kit::white())
                                .child(format!("{} / {}", at + 1, last + 1))
                        }
                    }),
            )
    });
    div()
        .relative()
        .w(width)
        .h(height)
        .flex()
        .items_center()
        .justify_center()
        .child(div().id(("slide", at)).children(shown))
        .children(dots)
        .children(back)
        .children(forward)
        .into_any_element()
}

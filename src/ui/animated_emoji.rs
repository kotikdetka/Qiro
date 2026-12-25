//! Messages of only emoji drawn as stickers, without a bubble (tdesktop
//! `UnwrappedMedia` around a `Sticker` or a `CustomEmoji`): a lone animated
//! emoji at 112 pt in its skin tone, which plays once the first time it
//! shows and again when tapped or when the other side's tap effect plays
//! on it, and any number of custom emoji, in even touching cells. Which
//! message gets which, and the sizes: `qiro::animated_emoji`.
//!
//! The lone emoji's view is on a play head per message and replay
//! (`EmojiPlays::generation`), keyed by the id the message was sent with
//! (`EmojiInteractions::play_key`), so a message sent from here keeps
//! playing when it gets its final id. Once played, a view whose head the
//! player forgot shows the first frame without playing again until the
//! chat is left (`leave_sticker_chat` clears its part of the set).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::emoji_ink;
use super::sticker_player::{HeadId, Part, StickerView, ViewAsk};
use gpui_kit::*;
use qiro::animated_emoji::{EmojiMedia, EmojiPlay, MessageKey, STICKER_SIDE};
use qiro::ids::{ChatId, FileId, MessageId};
use qiro::local_path::sandboxed_display_path;
use qiro::power_saving;
use qiro::state::{FileMap, HistoryMessage, Session};
use qiro::sticker_playback::player::{PlayMode, Rest};
use qiro::telegram::envelope::{AnimatedEmoji, MessageContent};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// How `message`'s text is drawn big ("Large emoji" on), if it is.
pub(super) fn message_emoji_media(
    message: &HistoryMessage,
    session: Option<&Session>,
) -> Option<EmojiMedia> {
    let MessageContent::Text(text) = &message.content else {
        return None;
    };
    qiro::animated_emoji::emoji_media(
        text,
        session.is_none_or(|s| s.settings.media_prefs.big_emoji),
    )
}

fn play_head(key: MessageKey, generation: u32) -> HeadId {
    HeadId::of(Part::Chat, ("animated-emoji", key.0, key.1, generation))
}

/// The head of a lone emoji that rests on its first frame.
fn rest_head(key: MessageKey) -> HeadId {
    HeadId::of(Part::Chat, ("animated-emoji-rest", key.0, key.1))
}

const FIRST_FRAME: PlayMode = PlayMode::At(Duration::ZERO);

/// The block of a message drawn as emoji stickers: the lone animated
/// emoji (`lone`, its view) or the custom emoji (`custom`, views by id).
/// `None` for other messages, which draw their text.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn message_block(
    message: &HistoryMessage,
    media: Option<&EmojiMedia>,
    lone: Option<&StickerView>,
    custom: &HashMap<i64, StickerView>,
    files: &FileMap,
    media_roots: &[PathBuf],
    session: Option<&Session>,
    room: super::history::bubble_width::BubbleRoom,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let MessageContent::Text(text) = &message.content else {
        return None;
    };
    let msg_key = (message.chat_id.0, message.id.0 as u64);
    let media = media?;
    let block = match media {
        EmojiMedia::Sticker => {
            let animated = text.animated.as_ref()?;
            lone_emoji_block(msg_key, &text.text, animated, lone, files, media_roots)
        }
        EmojiMedia::CustomEmoji { lines } => {
            let side = media.side();
            let per_row = (room.unwrapped() / side).max(1) as usize;
            let still = |id: i64| {
                custom_emoji_still(id, text.animated.as_ref(), session, files, media_roots)
            };
            custom_emoji_block(msg_key, lines, px(side as f32), per_row, custom, still)
        }
        EmojiMedia::Glyphs => return None,
    };
    Some(if media.is_single(text) {
        super::emoji_effect::tappable(block, msg_key, None, cx)
    } else {
        block.into_any_element()
    })
}

/// The lone emoji, 112 pt square: its animation, else its thumbnail, else
/// the emoji itself while the sticker downloads.
fn lone_emoji_block(
    msg_key: (i64, u64),
    emoji: &str,
    animated: &AnimatedEmoji,
    view: Option<&StickerView>,
    files: &FileMap,
    media_roots: &[PathBuf],
) -> Stateful<Div> {
    let side = px(STICKER_SIDE as f32);
    let block = div()
        .id(("animated-emoji", msg_key.1))
        .mt_2()
        .flex_none()
        .w(side)
        .h(side);
    if let Some(view) = view {
        return block.child(super::anim_layer::frames(view.clone()).size_full());
    }
    let glyph = emoji.to_string();
    let fallback = move || {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(crate::ui::emoji_sprites::drawn(
                &glyph,
                px(qiro::bubble_layout::LARGE_EMOJI_SIZE as f32),
            ))
            .into_any_element()
    };
    let still = animated
        .sticker
        .display_file_id()
        .and_then(|id| files.get(&id.0))
        .and_then(|file| file.usable_path())
        .and_then(|path| sandboxed_display_path(path, media_roots));
    match still {
        Some(path) => block.child(
            img(path)
                .size_full()
                .object_fit(ObjectFit::Contain)
                .with_fallback(fallback),
        ),
        None => block.child(fallback()),
    }
}

/// The still of custom emoji `id`: the emoji panel's cache, else the
/// sticker a lone custom emoji came with.
fn custom_emoji_still(
    id: i64,
    animated: Option<&AnimatedEmoji>,
    session: Option<&Session>,
    files: &FileMap,
    media_roots: &[PathBuf],
) -> Option<ImageSource> {
    let cached = session
        .and_then(|s| s.stickers.emoji.custom_emoji_stickers.lookup(id))
        .filter(|item| item.display_file_id().is_some());
    let own = animated
        .map(|a| &a.sticker)
        .filter(|item| item.custom_emoji_id == Some(id));
    let item = cached.or(own)?;
    let path = files.get(&item.display_file_id()?.0)?.usable_path()?;
    let path = sandboxed_display_path(path, media_roots)?;
    Some(super::emoji_ink::still(item, path))
}

/// Custom emoji by line, each `side` square and touching the next: animated,
/// else still, else an empty cell while it resolves. A line past `per_row`
/// goes on in the next row.
fn custom_emoji_block(
    msg_key: (i64, u64),
    lines: &[Vec<i64>],
    side: Pixels,
    per_row: usize,
    views: &HashMap<i64, StickerView>,
    still: impl Fn(i64) -> Option<ImageSource>,
) -> Stateful<Div> {
    div()
        .id(("big-custom-emoji", msg_key.1))
        .mt_2()
        .flex_none()
        .flex()
        .flex_col()
        .children(
            lines
                .iter()
                .flat_map(|line| line.chunks(per_row))
                .map(|line| {
                    div().flex().children(line.iter().map(|id| {
                        let cell = div().flex_none().w(side).h(side);
                        if let Some(view) = views.get(id) {
                            cell.child(super::anim_layer::frames(view.clone()).size_full())
                        } else if let Some(source) = still(*id) {
                            cell.child(img(source).size_full().object_fit(ObjectFit::Contain))
                        } else {
                            cell
                        }
                    }))
                }),
        )
}

impl QiroApp {
    /// The key `message`'s lone emoji plays under.
    fn emoji_play_key(&self, chat_id: ChatId, message_id: MessageId) -> MessageKey {
        let key = (chat_id.0, message_id.0);
        self.session()
            .map_or(key, |s| s.stickers.interactions.play_key(key))
    }

    /// The view of `message`'s lone animated emoji, in its skin tone. Power
    /// saving ("Animated emoji" in chats off) shows its first frame.
    pub(in crate::ui) fn lone_emoji_view(
        &self,
        message: &HistoryMessage,
        cx: &mut Context<QiroApp>,
    ) -> Option<StickerView> {
        if message_emoji_media(message, self.session()) != Some(EmojiMedia::Sticker) {
            return None;
        }
        let MessageContent::Text(text) = &message.content else {
            return None;
        };
        let animated = text.animated.as_ref()?;
        let key = self.emoji_play_key(message.chat_id, message.id);
        let file = animated.sticker.file_id;
        let (head, mode) = if power_saving::on(power_saving::Flag::EmojiChat) {
            (rest_head(key), FIRST_FRAME)
        } else {
            self.lone_emoji_play(key, file)
        };
        let side = STICKER_SIDE as f32;
        let ask = ViewAsk {
            fitz: animated.fitz,
            ..ViewAsk::sticker(file, animated.sticker.format, head, mode, side)
        };
        self.sticker_view(ask, cx)
    }

    /// Which head `key`'s view plays on, and how: once from the start until
    /// it played, then its first frame.
    fn lone_emoji_play(&self, key: MessageKey, file: FileId) -> (HeadId, PlayMode) {
        let Ok(mut owned) = self.players.emoji_plays.try_borrow_mut() else {
            return (rest_head(key), FIRST_FRAME);
        };
        let Some(account) = self.session().map(|session| &session.account) else {
            return (rest_head(key), FIRST_FRAME);
        };
        let plays = owned.for_owner(account);
        let head = play_head(key, plays.generation(key));
        let known = self.players.stickers.head_known(head, file.0);
        if known == Some(true) {
            plays.started(key);
        }
        match plays.play(key, known.is_some()) {
            EmojiPlay::Play { generation } => {
                (play_head(key, generation), PlayMode::Once(Rest::First))
            }
            EmojiPlay::Rest => (rest_head(key), FIRST_FRAME),
        }
    }

    /// Play a lone animated emoji again (a tap, or the other side's tap
    /// effect starting on it), unless it is playing now.
    pub(in crate::ui) fn replay_lone_emoji(&self, chat_id: ChatId, message_id: MessageId) {
        let Some(file) = self
            .session()
            .and_then(|s| s.histories.get(&chat_id.0))
            .and_then(|history| history.messages.get(&message_id.0))
            .and_then(|message| match &message.content {
                MessageContent::Text(text) => text.animated.as_ref(),
                _ => None,
            })
            .map(|animated| animated.sticker.file_id)
        else {
            return;
        };
        let key = self.emoji_play_key(chat_id, message_id);
        let Ok(mut owned) = self.players.emoji_plays.try_borrow_mut() else {
            return;
        };
        let Some(account) = self.session().map(|session| &session.account) else {
            return;
        };
        let plays = owned.for_owner(account);
        let head = play_head(key, plays.generation(key));
        let playing = self
            .players
            .stickers
            .head_progress(head, file.0)
            .is_some_and(|(pos, total)| pos < total);
        if !playing {
            plays.replay(key);
        }
    }

    /// Views of a message of only custom emoji, by custom emoji id, each at
    /// the size the message's emoji take. `None` for other messages. Power
    /// saving leaves them still: up to three go by "Animated stickers" in
    /// chats, more by "Animated emoji", as in tdesktop.
    pub(in crate::ui) fn big_custom_emoji_views(
        &self,
        message: &HistoryMessage,
        cx: &mut Context<QiroApp>,
    ) -> Option<HashMap<i64, StickerView>> {
        let media = message_emoji_media(message, self.session())?;
        let EmojiMedia::CustomEmoji { lines } = &media else {
            return None;
        };
        let mut out = HashMap::new();
        let saving = if media.is_stickers() {
            power_saving::Flag::StickersChat
        } else {
            power_saving::Flag::EmojiChat
        };
        if power_saving::on(saving) {
            return Some(out);
        }
        let MessageContent::Text(text) = &message.content else {
            return Some(out);
        };
        // On the wallpaper, not in a bubble.
        let ink = super::chat_theme::text_primary().into();
        let side = media.side() as f32;
        let mode = self.sticker_mode();
        for id in lines.iter().flatten() {
            if out.contains_key(id) {
                continue;
            }
            let cached = self
                .session()
                .and_then(|s| s.stickers.emoji.custom_emoji_stickers.lookup(*id))
                .map(|item| (item.file_id, item.format, emoji_ink::tint(item, ink)));
            let own = text
                .animated
                .as_ref()
                .filter(|a| a.sticker.custom_emoji_id == Some(*id))
                .map(|a| {
                    let item = &a.sticker;
                    (item.file_id, item.format, emoji_ink::tint(item, ink))
                });
            let Some((file, format, tint)) = cached.or(own) else {
                continue;
            };
            let head = HeadId::of(
                Part::Chat,
                ("big-custom-emoji", message.chat_id.0, message.id.0, *id),
            );
            let ask = ViewAsk::sticker(file, format, head, mode, side).tinted(tint);
            if let Some(view) = self.sticker_view(ask, cx) {
                out.insert(*id, view);
            }
        }
        Some(out)
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "animated_emoji_tests.rs"]
mod tests;

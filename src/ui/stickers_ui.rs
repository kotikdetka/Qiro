//! Sticker collection picker and set management.
#![deny(clippy::indexing_slicing)]
use super::app::QiroApp;
use super::business::{INTRO_STICKER, intro_bubble};
use super::pressable::PressableDiv;
use super::sticker_outline::{PICTURE_IN, silhouette, waiting_silhouette};
use super::sticker_player::{HeadId, Part, panel_sticker_head};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::local_path::sandboxed_display_path;
use qiro::sticker_suggest::suggest_emoji_for;

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "sticker_suggest_send_tests.rs"]
mod send_tests;

impl QiroApp {
    pub(super) fn sync_sticker_suggestions(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut()
            && live.driver.update_sticker_suggestions(text).is_err()
        {
            self.set_note(StatusNote::error(tr(
                keys::Q_MEDIA_COULD_NOT_LOAD_STICKER_SUGGESTIONS,
            )));
            cx.notify();
        }
        // The suggestions row is part of the composer.
        self.notify_composer(cx);
    }

    /// A keystroke's sticker and animated-emoji suggestions: the driver is
    /// asked only when the text is one emoji or something is still held
    /// to clear, and the composer is notified once.
    pub(super) fn sync_composer_suggestions(&mut self, text: &str, cx: &mut Context<Self>) {
        if !self.stickers_dismissed_for(text) {
            self.composer_ui.suggest.stickers_dismissed = None;
        }
        if let Some(live) = self.live.as_mut()
            && !live.driver.composer_suggestions_idle(text)
        {
            if live.driver.update_sticker_suggestions(text).is_err() {
                self.set_note(StatusNote::error(tr(
                    keys::Q_MEDIA_COULD_NOT_LOAD_STICKER_SUGGESTIONS,
                )));
                cx.notify();
            }
            if let Some(live) = self.live.as_mut()
                && live.driver.update_animated_emoji_suggestion(text).is_err()
            {
                self.set_note(StatusNote::error(tr(
                    keys::Q_MEDIA_COULD_NOT_LOAD_ANIMATED_EMOJI,
                )));
                cx.notify();
            }
        }
        self.notify_composer(cx);
    }

    /// Whether suggestions held for `emoji` belong to the composer's text
    /// now. Suggestions follow the field (tdesktop `updateStickersByEmoji`
    /// runs on every field change, a clear included), and a clear such as
    /// the one after Send sets the field without a change event. The emoji
    /// panel over the composer stands where they would.
    fn composer_suggests(&self, emoji: Option<&str>, cx: &Context<Self>) -> bool {
        let text = self.composer.read(cx).value();
        emoji.is_some()
            && suggest_emoji_for(&text) == emoji
            && !self.stickers_dismissed_for(&text)
            && !self.media_panel_over_composer()
    }

    /// Whether the user closed the sticker suggestions of `text` in the
    /// open chat.
    fn stickers_dismissed_for(&self, text: &str) -> bool {
        self.composer_ui
            .suggest
            .stickers_dismissed
            .as_ref()
            .is_some_and(|(chat, closed)| *chat == self.open_chat_id() && closed == text)
    }

    /// Close the suggestion rows for the text in the field.
    fn close_sticker_suggestions(&mut self, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().to_string();
        self.composer_ui.suggest.stickers_dismissed = Some((self.open_chat_id(), text));
        self.notify_composer(cx);
    }

    /// Esc in the composer while a suggestion row shows. True when consumed.
    pub(super) fn dismiss_sticker_suggestions(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.suggestion_rows_shown(cx)
            || !self.composer.read(cx).focus_handle(cx).is_focused(window)
        {
            return false;
        }
        self.close_sticker_suggestions(cx);
        true
    }

    pub(super) fn animated_emoji_suggestion(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let emoji = &session.stickers.emoji;
        if !self.composer_suggests(emoji.animated.emoji_for(), cx) {
            return None;
        }
        let sticker = emoji.animated.sticker()?;
        let row = div()
            .id("animated-emoji-suggestion")
            .flex()
            .gap_2()
            .child(self.sticker_cell(
                sticker,
                "animated-emoji",
                panel_sticker_head(sticker.file_id),
                72.,
                cx,
            ));
        Some(row.into_any_element())
    }

    pub(super) fn set_sticker_suggest_mode(
        &mut self,
        mode: qiro::sticker_suggest::StickerSuggestMode,
        cx: &mut Context<Self>,
    ) {
        self.set_media_pref(|prefs| prefs.sticker_suggest_mode = mode, cx);
        if let Some(live) = self.live.as_mut() {
            live.driver.session.cancel_sticker_suggestions();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.clear_sticker_suggestions();
        }
        let text = self.composer.read(cx).value().to_string();
        self.sync_sticker_suggestions(&text, cx);
    }

    /// Whether the sticker or animated-emoji suggestion row shows.
    fn suggestion_rows_shown(&self, cx: &Context<Self>) -> bool {
        self.sticker_suggestions_shown(cx)
            || self.session().is_some_and(|session| {
                let emoji = &session.stickers.emoji;
                emoji.animated.sticker().is_some()
                    && self.composer_suggests(emoji.animated.emoji_for(), cx)
            })
    }

    /// Whether the sticker suggestions row shows above the composer.
    fn sticker_suggestions_shown(&self, cx: &Context<Self>) -> bool {
        self.session().is_some_and(|session| {
            let stickers = &session.stickers.stickers;
            !stickers.suggestions.is_empty()
                && self.composer_suggests(stickers.suggest_for.emoji(), cx)
        })
    }

    /// Drop the emoji the sticker suggestions were for: tdesktop
    /// `sendExistingDocument` clears the field when `stickersShown()`.
    fn clear_suggested_emoji(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().to_string();
        if suggest_emoji_for(&text).is_some() {
            self.replace_composer_text(0..text.len(), "", window, cx);
        }
    }

    /// The suggestions for the emoji in the field, in the panel the `@` and
    /// `/` lists stand in.
    pub(super) fn sticker_suggestions_dropdown(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let animated = self.animated_emoji_suggestion(cx);
        let stickers = self.sticker_suggestions_row(cx);
        if animated.is_none() && stickers.is_none() {
            return None;
        }
        Some(super::composer_ui::suggest_surface(
            "sticker-suggestions-panel",
            div()
                .flex()
                .flex_col()
                .gap_2()
                .children(animated)
                .children(stickers),
            cx,
        ))
    }

    pub(super) fn sticker_suggestions_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.sticker_suggestions_shown(cx) {
            return None;
        }
        let session = self.session()?;
        let row = div()
            .id("sticker-suggestions")
            .flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .overflow_x_scroll()
            .children(session.stickers.stickers.suggestions.iter().map(|sticker| {
                self.sticker_cell(
                    sticker,
                    "suggest",
                    panel_sticker_head(sticker.file_id),
                    72.,
                    cx,
                )
            }));
        let close = Button::new("sticker-suggestions-close")
            .icon(IconName::Close)
            .xsmall()
            .ghost()
            .accessibility_label(tr(keys::Q_CHAT_STICKER_SUGGESTIONS_CLOSE))
            .tooltip(tr(keys::Q_CHAT_STICKER_SUGGESTIONS_CLOSE))
            .on_click(cx.listener(|this, _, _, cx| this.close_sticker_suggestions(cx)));
        Some(
            div()
                .occlude()
                .flex()
                .items_start()
                .gap_1()
                .child(row)
                .child(close)
                .into_any_element(),
        )
    }

    /// A sticker's cell, animated on `head` (a panel's, a suggestion's, or
    /// one of the open chat's).
    pub(super) fn sticker_cell(
        &self,
        sticker: &qiro::telegram::envelope::StickerItem,
        prefix: &str,
        head: HeadId,
        size: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let roots = self.media_display_roots();
        let metrics = self.chrome_metrics();
        let file_id = sticker.file_id;
        let emoji = sticker.emoji.clone();
        let display_id = sticker.display_file_id();
        let path = [display_id, sticker.thumb_file_id]
            .into_iter()
            .flatten()
            .filter_map(|id| self.session()?.media.files.get(&id.0)?.usable_path())
            .find_map(|path| sandboxed_display_path(path, &roots));
        let cell_id = format!("sticker-{prefix}-{}-{}", sticker.set_id, sticker.id);
        let animated = self.sticker_image(file_id, sticker.format, head, size, cx);
        let source = animated
            .map(ImageSource::Render)
            .or_else(|| path.map(ImageSource::from));
        let outline = self
            .session()
            .and_then(|s| s.stickers.outlines.get(file_id))
            .cloned();
        let own = (sticker.width, sticker.height);
        let box_size = (px(size), px(size));
        let cell = if let Some(source) = source {
            let picture = img(source)
                .id(SharedString::from(cell_id.clone()))
                .size_full()
                .object_fit(ObjectFit::Contain);
            div()
                .relative()
                .size(px(size))
                .map(|this| crate::ui::chrome::dropdown::sticker_tile(this, metrics))
                // The silhouette gives way to the picture.
                .children(outline.map(|outline| {
                    silhouette(outline, own, box_size)
                        .absolute()
                        .top_0()
                        .left_0()
                        .with_animation(
                            SharedString::from(format!("{cell_id}-outline")),
                            Animation::new(PICTURE_IN),
                            |this, delta| this.opacity(1. - delta),
                        )
                }))
                .child(div().size_full().child(picture).with_animation(
                    SharedString::from(format!("{cell_id}-in")),
                    Animation::new(PICTURE_IN).with_easing(ease_out_quint()),
                    |this, delta| this.opacity(delta),
                ))
                .into_any_element()
        } else if let Some(outline) = outline {
            waiting_silhouette(SharedString::from(cell_id), outline, own, box_size)
        } else {
            gpui_kit::component::skeleton::Skeleton::new()
                .size(px(size))
                .rounded(px(16.))
                .into_any_element()
        };
        let premium_mark = self
            .session()
            .filter(|s| sticker.requires_premium() && s.premium_badges_shown())
            .map(|s| crate::ui::premium_mark::premium_mark(s.my_is_premium()));
        let cell = div()
            .id(SharedString::from(format!(
                "sticker-button-{prefix}-{}-{}",
                sticker.set_id, sticker.id
            )))
            .relative()
            .w(px(size))
            .h(px(size))
            .map(|this| crate::ui::chrome::dropdown::sticker_tile(this, metrics))
            .pressable(cx.theme())
            .role(gpui_kit::Role::Button)
            .aria_label(tr_with(
                keys::Q_MEDIA_SEND_STICKER,
                &[("emoji", &emoji.to_string())],
            ))
            .tab_index(0)
            .cursor_pointer()
            .on_click({
                let sticker = sticker.clone();
                cx.listener(move |this, _, window, cx| this.send_sticker_cell(&sticker, window, cx))
            })
            .child(cell)
            .children(premium_mark);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(cell)
            .into_any_element()
    }

    /// A sticker cell's click. A sticker sent while suggestions show (a
    /// suggested sticker or the animated emoji) takes the emoji's place.
    pub(super) fn send_sticker_cell(
        &mut self,
        sticker: &qiro::telegram::envelope::StickerItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let thumb = sticker
            .thumb_file_id
            .filter(|id| id.0 != 0)
            .map(|id| (id, sticker.thumb_width, sticker.thumb_height));
        let suggested = self.suggestion_rows_shown(cx);
        let sent = self.send_sticker_pick(
            sticker.file_id,
            sticker.emoji.clone(),
            sticker.width,
            sticker.height,
            thumb,
            cx,
        );
        if sent && suggested {
            self.clear_suggested_emoji(window, cx);
        }
    }

    /// Telegram Desktop's start page of an empty private chat: "No
    /// messages here yet..." with a random hello sticker
    /// (`getGreetingStickers`) that sends itself when clicked
    /// (`history_view_about_view.cpp`, `GenerateChatIntro`). `None` for
    /// groups, bots, Saved Messages and while no greeting is known.
    pub(super) fn greeting_intro(
        &mut self,
        chat: Option<&qiro::state::ChatSummary>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let chat = chat?;
        let qiro::telegram::envelope::ChatKind::Private { user_id } = chat.kind else {
            return None;
        };
        let session = self.session()?;
        if session.my_user_id == Some(user_id.0) || session.is_bot_user(user_id.0) {
            return None;
        }
        if let Some(intro) = self.business_start_page_intro(user_id.0, cx) {
            return Some(intro);
        }
        let session = self.session()?;
        if session.stickers.stickers.greeting.is_idle() {
            self.defer_screen(cx, move |this, cx| {
                if let Some(live) = this.live.as_mut() {
                    let _ = live.driver.fetch_greeting_stickers();
                    cx.notify();
                }
            });
        }
        let sticker = greeting_pick(session.stickers.stickers.greeting.data()?, chat.id.0)?.clone();
        if let Some(file) = sticker.display_file_id()
            && let Some(live) = self.live.as_mut()
        {
            let _ = live.driver.ensure_media_files(&[file]);
            let _ = live
                .driver
                .ensure_sticker_outlines(std::slice::from_ref(&sticker));
        }
        let head = greeting_head(chat.id, sticker.file_id);
        let cell = self.sticker_cell(&sticker, "greeting", head, INTRO_STICKER, cx);
        Some(
            div()
                .id("greeting-intro")
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .child(intro_bubble(
                    tr(keys::CHAT_INTRO_DEFAULT_TITLE),
                    tr(keys::CHAT_INTRO_DEFAULT_MESSAGE),
                    Some(cell),
                    cx,
                ))
                .into_any_element(),
        )
    }

    pub(super) fn install_sticker_set(&mut self, set_id: i64, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            self.screen.connection.set_note_for(
                &self.screen.windows,
                match live.driver.manage_sticker_set(set_id, true, false) {
                    Ok(Some(_)) => StatusNote::silent(tr(keys::Q_MEDIA_INSTALLING_STICKER_SET)),
                    Ok(None) => StatusNote::silent(tr(keys::Q_MEDIA_STICKER_SET_UPDATE_ALREADY_IN)),
                    Err(_) => StatusNote::error(tr(keys::Q_MEDIA_COULD_NOT_INSTALL_STICKER_SET)),
                },
            );
        }
        cx.notify();
    }
}

/// The head of an empty chat's greeting sticker: the chat's own, so it
/// plays again when the chat opens again (tdesktop builds its empty-history
/// greeting for each visit).
pub(super) fn greeting_head(chat: qiro::ids::ChatId, file: qiro::ids::FileId) -> HeadId {
    HeadId::of(Part::Chat, ("greeting", chat.0, file.0))
}

/// The greeting a chat shows: stable per chat (tdesktop picks at random
/// once per intro; keeping it by chat id avoids flicker on re-render).
fn greeting_pick(
    list: &[qiro::telegram::envelope::StickerItem],
    chat_id: i64,
) -> Option<&qiro::telegram::envelope::StickerItem> {
    if list.is_empty() {
        return None;
    }
    list.get(chat_id.unsigned_abs() as usize % list.len())
}

#[cfg(test)]
mod greeting_tests {
    use super::greeting_pick;

    #[test]
    fn no_greeting_without_stickers() {
        assert!(greeting_pick(&[], 5).is_none());
    }
}

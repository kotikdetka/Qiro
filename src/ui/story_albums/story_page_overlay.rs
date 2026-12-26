//! Methods moved out of `story_albums.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::dismiss_layer::DismissLayer;
use crate::ui::profile_stories::TileMenu;
use crate::ui::scroll_load::{loading_row, watch_scroll};
use gpui_kit::TestSupportExt;
use qiro::lang::{keys, tr, tr_with};

/// The tallest a section of the story page grows before it scrolls.
const SECTION_MAX_HEIGHT: f32 = 420.;

impl QiroApp {
    /// Phase 9.7: the chat story page overlay — the archive, the new album
    /// form or an opened album. The status line renders the honest
    /// `Session::story_page_ops` state (Sending / Succeeded / Failed).
    pub(in crate::ui) fn story_page_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(page) = self.stories.page.as_ref() else {
            return div().into_any_element();
        };
        let chat_id = page.chat_id;
        let open_album = page.view.open_album();
        let view = page.view;
        let new_album_name = page.new_album_name.clone();
        // One mutation of the page at a time (`story_page_mutate`): its
        // buttons are off while one is in flight, not silently ignored.
        let busy = self
            .session()
            .is_some_and(|s| s.stories.page_ops.mutating(chat_id));
        let rename_input = page.rename_input.clone();
        // Honest operation state: Checking shows as `Sending` (the load
        // already fired), mutations label their action, failures carry
        // the TDLib reason.
        let op_status = self
            .session()
            .and_then(|s| s.stories.page_ops.status_for(Some(chat_id)).cloned())
            .map(|op| match op.state {
                StoryPageOpState::Checking { .. } => format!("{}…", op.kind.label()),
                StoryPageOpState::Sending { .. } => format!("{}…", op.kind.label()),
                StoryPageOpState::Succeeded { .. } => {
                    tr_with(keys::Q_MEDIA_DONE, &[("label", op.kind.label())])
                }
                StoryPageOpState::Failed { reason, .. } => tr_with(
                    keys::Q_MEDIA_FAILED,
                    &[("label", op.kind.label()), ("reason", &reason.to_string())],
                ),
            });
        let mut body = div().flex().flex_col().gap_3();
        if page.picker.is_some() {
            body = body.child(self.album_picker_view(cx));
        } else if let Some(album_id) = open_album {
            // ---- Opened album: rename, delete, stories, add. ----
            let story_ids: Vec<i32> = self
                .session()
                .and_then(|s| s.stories.album_stories.get(&(chat_id.0, album_id)))
                .cloned()
                .unwrap_or_default();
            let mut detail = div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Textarea::new(&rename_input)
                                .aria_label(tr(keys::Q_MEDIA_STORY_ALBUM_NAME))
                                .h(px(36.))
                                .flex_1(),
                        )
                        .child(
                            Button::new("story-page-rename")
                                .secondary()
                                .rounded_full()
                                .disabled(busy)
                                .label(tr(keys::Q_MEDIA_RENAME))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rename_story_album(cx);
                                })),
                        ),
                )
                .child(
                    Button::new("story-page-delete")
                        .secondary()
                        .rounded_full()
                        .text_color(cx.theme().danger)
                        .disabled(busy)
                        .label(if view.delete_armed(album_id) {
                            tr(keys::Q_MEDIA_CONFIRM_DELETE)
                        } else {
                            tr(keys::STORIES_ALBUM_DELETE)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.delete_story_album(album_id, cx);
                        })),
                );
            if !story_ids.is_empty() {
                detail = detail.child(
                    div()
                        .id("story-page-album")
                        .max_h(px(SECTION_MAX_HEIGHT))
                        .overflow_y_scroll()
                        .child(self.story_grid(chat_id, story_ids, TileMenu::Album(album_id), cx)),
                );
            }
            detail = detail.child(
                div().flex().items_center().gap_2().child(
                    Button::new("story-page-add-stories")
                        .secondary()
                        .rounded_full()
                        .label(tr(keys::Q_MEDIA_ALBUM_ADD_STORIES))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_album_picker(AlbumPickerTarget::Album(album_id), cx);
                        })),
                ),
            );
            body = body.child(detail);
        } else if view == AlbumView::New {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .pb_2()
                            .text_sm()
                            .text_center()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::STORIES_ALBUM_NEW_TEXT)),
                    )
                    .child(
                        Textarea::new(&new_album_name)
                            .aria_label(tr(keys::Q_MEDIA_NEW_STORY_ALBUM_NAME))
                            .h(px(40.)),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                Button::new("story-page-choose-stories")
                                    .label(tr(keys::Q_MEDIA_ALBUM_CHOOSE_STORIES))
                                    .secondary()
                                    .rounded_full()
                                    .h(px(44.))
                                    .flex_1()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_album_picker(AlbumPickerTarget::NewAlbum, cx);
                                    })),
                            )
                            .child(
                                Button::new("story-page-create")
                                    .disabled(busy)
                                    .label(tr(keys::Q_MEDIA_CREATE_ALBUM))
                                    .primary()
                                    .rounded_full()
                                    .h(px(44.))
                                    .flex_1()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.create_story_album(cx);
                                    })),
                            ),
                    ),
            );
        } else {
            // ---- Archive. ----
            let archived_ids: Vec<i32> = self
                .session()
                .and_then(|s| s.stories.archived_stories.get(&chat_id.0))
                .map(|state| state.story_ids.clone())
                .unwrap_or_default();
            let mut archive = div()
                .id("story-page-archive")
                .max_h(px(SECTION_MAX_HEIGHT))
                .overflow_y_scroll()
                .track_scroll(&page.archive_scroll)
                .on_scroll(watch_scroll(cx, Self::story_archive_more))
                .child(self.story_grid(chat_id, archived_ids, TileMenu::None, cx));
            if self.archived_loading() && self.picker_has_more() {
                archive = archive.child(loading_row("story-page-archive-loading", cx));
            }
            body = body
                .child(
                    div()
                        .px(px(22.))
                        .text_center()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(if chat_id.0 > 0 {
                            keys::STORIES_ARCHIVE_ABOUT
                        } else {
                            keys::STORIES_CHANNEL_ARCHIVE_ABOUT
                        })),
                )
                .child(archive);
        }

        let picking = self
            .stories
            .page
            .as_ref()
            .is_some_and(|page| page.picker.is_some());
        let heading = if picking {
            tr(keys::Q_MEDIA_ALBUM_ADD_STORIES_TITLE).to_string()
        } else {
            match open_album {
                Some(album_id) => self
                    .session()
                    .and_then(|s| s.stories.albums.get(&chat_id.0))
                    .and_then(|albums| albums.iter().find(|a| a.id == album_id))
                    .map(|a| a.name.clone())
                    .unwrap_or_default(),
                None if view == AlbumView::New => tr(keys::STORIES_ALBUM_NEW_TITLE).to_string(),
                None => tr(keys::STORIES_ARCHIVE_BUTTON).to_string(),
            }
        };
        DismissLayer::new(
            "story-page-overlay",
            cx.listener(|this, _, _, cx| this.close_story_page(cx)),
        )
        .layer(|layer| {
            layer
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui_kit::black().opacity(0.45))
        })
        .content(
            div()
                .id("story-page-panel")
                .test_support()
                .flex()
                .flex_col()
                .gap_4()
                .p_5()
                .w(px(440.))
                .max_h(relative(0.88))
                .overflow_y_scroll()
                .rounded(px(28.))
                .bg(cx.theme().background)
                .shadow_lg()
                .child(
                    div()
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(px(36.))
                        .px(px(44.))
                        .child(
                            div()
                                .truncate()
                                .text_lg()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(heading),
                        )
                        .children(picking.then(|| {
                            div().absolute().left_0().top_0().child(
                                Button::new("story-album-picker-back")
                                    .icon(gpui_kit::assets::IconName::ArrowLeft)
                                    .tooltip(tr(keys::Q_CHAT_BACK))
                                    .accessibility_label(tr(keys::Q_CHAT_BACK))
                                    .ghost()
                                    .bg(cx.theme().secondary)
                                    .rounded_full()
                                    .size(px(36.))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_album_picker(cx);
                                    })),
                            )
                        }))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                // A page with a back arrow has its cross on the right.
                                .map(|this| {
                                    if picking {
                                        this.right_0()
                                    } else {
                                        this.left_0()
                                    }
                                })
                                .child(
                                    Button::new("story-page-close")
                                        .icon(gpui_kit::assets::IconName::Close)
                                        .tooltip(tr(keys::CLOSE))
                                        .accessibility_label(tr(keys::CLOSE))
                                        .ghost()
                                        .bg(cx.theme().secondary)
                                        .rounded_full()
                                        .size(px(36.))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_story_page(cx);
                                        })),
                                ),
                        ),
                )
                .when_some(op_status, |this, status| {
                    this.child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(status),
                    )
                })
                .child(body),
        )
        .into_any_element()
    }
}

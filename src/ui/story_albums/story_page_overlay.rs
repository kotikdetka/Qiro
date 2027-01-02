//! The page over the profile: the story archive, or the stories to pick for
//! an album (Telegram Desktop `Info::Stories` with its archive and album
//! edit wraps).

use super::*;
use crate::ui::dismiss_layer::DismissLayer;
use crate::ui::profile_modal::MODAL_WIDTH;
use crate::ui::profile_stories::TileMenu;
use crate::ui::scroll_load::{loading_row, watch_scroll};
use gpui_kit::TestSupportExt;

impl QiroApp {
    /// The page in the profile's place. The status line renders the honest
    /// `Session::story_page_ops` state (Sending / Succeeded / Failed).
    pub(in crate::ui) fn story_page_overlay(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(page) = self.stories.page.as_ref() else {
            return div().into_any_element();
        };
        let chat_id = page.chat_id;
        // Checking shows as `Sending` (the load already fired), failures
        // carry the TDLib reason.
        let op_status = self
            .session()
            .and_then(|s| s.stories.page_ops.status_for(Some(chat_id)).cloned())
            .map(|op| match op.state {
                StoryPageOpState::Checking { .. } | StoryPageOpState::Sending { .. } => {
                    format!("{}…", op.kind.label())
                }
                StoryPageOpState::Succeeded { .. } => {
                    tr_with(keys::Q_MEDIA_DONE, &[("label", op.kind.label())])
                }
                StoryPageOpState::Failed { reason, .. } => tr_with(
                    keys::Q_MEDIA_FAILED,
                    &[("label", op.kind.label()), ("reason", &reason.to_string())],
                ),
            });
        let (title, body) = if page.picker.is_some() {
            (
                keys::STORIES_ALBUM_ADD_TITLE,
                self.album_picker_view(cx).into_any_element(),
            )
        } else {
            (
                keys::STORIES_ARCHIVE_TITLE,
                self.story_archive_view(page, cx),
            )
        };
        let (top, max_height) = crate::ui::settings_window::window_place(window, cx);
        // Over the profile the dim is already there.
        let dim = if self.profile_modal_active() {
            0.
        } else {
            0.45
        };
        let width = MODAL_WIDTH.min(f32::from(window.viewport_size().width) - 32.);
        DismissLayer::new(
            "story-page-overlay",
            cx.listener(|this, _, _, cx| this.close_story_page(cx)),
        )
        .layer(|layer| {
            layer
                .flex()
                .items_start()
                .justify_center()
                .pt(top)
                .bg(gpui_kit::black().opacity(dim))
        })
        .content(
            div()
                .id("story-page-panel")
                .test_support()
                .relative()
                .flex()
                .flex_col()
                .w(px(width))
                .h(max_height)
                .rounded(px(28.))
                .bg(cx.theme().background)
                .shadow_lg()
                .clip_rounded()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_1()
                        .h(px(56.))
                        .pl(px(16.))
                        .pr(px(54.))
                        .child(
                            Button::new("story-page-back")
                                .icon(gpui_kit::assets::IconName::ArrowLeft)
                                .ghost()
                                .accessibility_label(tr(keys::Q_CHAT_BACK))
                                .on_click(cx.listener(|this, _, _, cx| this.close_story_page(cx))),
                        )
                        .child(div().flex_1().font_semibold().truncate().child(tr(title))),
                )
                .when_some(op_status, |this, status| {
                    this.child(
                        div()
                            .flex_none()
                            .px(px(22.))
                            .pb_2()
                            .text_center()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(status),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .child(body)
                        .with_animation(
                            "story-page-in",
                            Animation::new(std::time::Duration::from_millis(200))
                                .with_easing(ease_out_quint()),
                            |page, t| page.opacity(t),
                        ),
                )
                .child(
                    div().absolute().top(px(10.)).right(px(12.)).child(
                        Button::new("story-page-close")
                            .icon(gpui_kit::assets::IconName::Close)
                            .accessibility_label(tr(keys::CLOSE))
                            .ghost()
                            .bg(cx.theme().secondary)
                            .rounded_full()
                            .size(px(36.))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.close_story_page(cx);
                                this.close_profile_modal(cx);
                            })),
                    ),
                ),
        )
        .into_any_element()
    }

    /// The archive: what it is, then every story of the chat.
    fn story_archive_view(
        &self,
        page: &crate::ui::story_page::StoryPage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chat_id = page.chat_id;
        let ids: Vec<i32> = self
            .session()
            .and_then(|s| s.stories.archived_stories.get(&chat_id.0))
            .map(|state| state.story_ids.clone())
            .unwrap_or_default();
        let loading = self.archived_loading() && (self.picker_has_more() || ids.is_empty());
        div()
            .id("story-page-archive")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&page.archive_scroll)
            .on_scroll(watch_scroll(cx, Self::story_archive_more))
            .child(
                div()
                    .px(px(22.))
                    .py(px(12.))
                    .text_center()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(if chat_id.0 > 0 {
                        keys::STORIES_ARCHIVE_ABOUT
                    } else {
                        keys::STORIES_CHANNEL_ARCHIVE_ABOUT
                    })),
            )
            .child(self.story_grid(chat_id, ids, TileMenu::Edit, cx))
            .when(loading, |this| {
                this.child(loading_row("story-page-archive-loading", cx))
            })
            .into_any_element()
    }
}

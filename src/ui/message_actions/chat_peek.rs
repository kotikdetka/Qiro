//! The mini chat a long press on a chat opens: who it is, the messages on
//! the chat's own wallpaper and "Mark as Read" (Telegram Desktop's chat
//! preview, `history_view_chat_preview.cpp`). Its rows are in
//! `conversation::peek_rows`.

use super::*;
use crate::ui::chat_row::{chat_avatar, saved_messages_avatar, title_badge_element};
use crate::ui::chrome::menu_shape::menu_shadow;
use crate::ui::glass::{GlassRole, glass_button, lens};
use crate::ui::search_ui::peer_status;
use crate::ui::status_emoji::StatusSurface;
use crate::ui::surface_reveal;
use crate::ui::wallpaper::paint_wallpaper;
use crate::ui::wallpaper_cache::Slot;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::spinner::Spinner;
use qiro::peer_badge::TitleBadge;

/// `chat.style` `previewMenu`: its width and greatest height.
const WIDTH: f32 = 380.;
const HEIGHT: f32 = 420.;
/// What stays free between the panel and the window's edges.
const EDGE: f32 = 8.;
/// The round "to the bottom" button shows this far from the end.
const JUMP_AFTER: f32 = 480.;

/// The panel's top left corner for a press at `anchor`: beside the row,
/// moved in where the window ends.
fn panel_at(anchor: Point<Pixels>, window: gpui_kit::Size<Pixels>, height: f32) -> Point<Pixels> {
    let fit = |at: f32, size: f32, room: f32| at.min(room - size - EDGE).max(EDGE);
    point(
        px(fit(
            f32::from(anchor.x) + 12.,
            WIDTH,
            f32::from(window.width),
        )),
        px(fit(
            f32::from(anchor.y) - 40.,
            height,
            f32::from(window.height),
        )),
    )
}

impl QiroApp {
    /// The open mini chat over the window. A press outside it closes it;
    /// the release that ends the long press leaves it open.
    pub(in crate::ui) fn chat_preview_overlay(
        &self,
        preview: &ChatPreviewState,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chat_id = preview.chat_id;
        let room = window.viewport_size();
        let height = HEIGHT.min((f32::from(room.height) - 2. * EDGE).max(0.));
        let at = panel_at(preview.anchor, room, height);
        let line = cx.theme().border;
        let look = self.chat_look(Some(chat_id.0), cx);
        let body = paint_wallpaper(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .w_full()
                .bg(cx.theme().background),
            look.wallpaper.as_ref(),
            look.dimming,
            Slot::Preview,
        )
        .child(self.chat_peek_body(preview, cx));
        // The peek shows the chat's messages: the UI driver cuts it
        // wherever it cuts that chat's row (a secret chat with All chats
        // on included).
        let panel = div()
            .id("chat-preview-panel")
            .debug_selector(|| "chat-preview-panel".into())
            .role(gpui_kit::Role::Group)
            .absolute()
            .left(at.x)
            .top(at.y)
            .w(px(WIDTH))
            .h(px(height))
            .flex()
            .flex_col()
            .rounded(px(26.))
            .clip_rounded()
            .shadow(menu_shadow(cx.theme().is_dark()))
            .bg(cx.theme().popover)
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .child(
                self.chat_peek_header(chat_id, cx)
                    .border_b_1()
                    .border_color(line),
            )
            .child(body)
            .children(
                self.chat_peek_footer(chat_id, cx)
                    .map(|footer| footer.border_t_1().border_color(line)),
            );
        let panel = if surface_reveal::animate(cx) {
            panel
                .with_animation(
                    ("chat-preview-in", chat_id.0 as u64),
                    Animation::new(surface_reveal::ENTER),
                    |panel, shown| panel.opacity(shown),
                )
                .into_any_element()
        } else {
            panel.into_any_element()
        };
        // click-through-ok: it occludes, and closes on the press: the click
        // that ends the opening long press must not close it.
        div()
            .id("chat-preview-overlay")
            .occlude()
            .absolute()
            .inset_0()
            .on_any_mouse_down(cx.listener(|this, _, _, cx| {
                this.close_chat_preview(cx);
                cx.stop_propagation();
            }))
            // The release that ends the long press lands here: without this
            // the row behind, still pressed, would open the chat.
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // Nor does the held press drag that row.
            .on_mouse_move(|event, _, cx| {
                if event.pressed_button.is_some() {
                    cx.stop_propagation();
                }
            })
            .child(panel)
            .into_any_element()
    }

    /// Photo, name and status; a click opens the profile.
    fn chat_peek_header(&self, chat_id: ChatId, cx: &mut Context<Self>) -> Stateful<Div> {
        let session = self.session();
        let chat = session.and_then(|session| session.chats.get(&chat_id.0));
        let saved = session.is_some_and(|session| session.is_saved_messages(chat_id));
        let title = match chat {
            _ if saved => tr(keys::SAVED_MESSAGES).to_string(),
            Some(chat) => chat.title.clone(),
            None => tr(keys::Q_CHAT_CHAT).to_string(),
        };
        let (status, live) = match (
            session.zip(chat),
            chat.and_then(|c| c.peer_activity_label()),
        ) {
            (_, Some(typing)) => (typing, true),
            (Some((session, chat)), None) => peer_status(session, chat),
            (None, None) => (String::new(), false),
        };
        let badges = session
            .zip(chat)
            .map(|(session, chat)| session.chat_header_badges(chat))
            .unwrap_or_default();
        let badges: Vec<AnyElement> = badges
            .into_iter()
            .map(|badge| {
                let emoji = match badge {
                    TitleBadge::EmojiStatus(id) => {
                        self.status_glyph(StatusSurface::ListRow, chat_id.0, id, cx)
                    }
                    _ => None,
                };
                title_badge_element(badge, emoji, None, cx)
            })
            .collect();
        let avatar = if saved {
            saved_messages_avatar(40.)
        } else {
            let photo = self.chat_photo_for_row(chat_id);
            chat_avatar(&title, photo.as_deref(), 40.).into_any_element()
        };
        let theme = cx.theme();
        let status_color = if live {
            theme.primary
        } else {
            theme.muted_foreground
        };
        div()
            .id("chat-preview-header")
            .debug_selector(|| "chat-preview-header".into())
            .flex_none()
            .h(px(53.))
            .w_full()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded_t(px(26.))
            .cursor_pointer()
            .hover(|this| this.bg(theme.accent))
            .child(avatar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .min_w_0()
                            .text_sm()
                            .child(
                                div()
                                    .min_w_0()
                                    .font_semibold()
                                    .truncate()
                                    .child(crate::ui::bidi_line::name_line(title)),
                            )
                            .children(self.list_qiro_badge(chat_id, cx))
                            .children(badges),
                    )
                    .when(!status.is_empty(), |this| {
                        this.child(
                            div()
                                .text_size(px(13.))
                                .text_color(status_color)
                                .truncate()
                                .child(status),
                        )
                    }),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                let target = this
                    .session()
                    .and_then(|session| session.chat_info_target(chat_id));
                this.close_chat_preview(cx);
                if let Some(target) = target {
                    this.open_profile_modal_target(target, window, cx);
                }
            }))
    }

    /// The messages, or what stands in for them, with what floats over them.
    fn chat_peek_body(&self, preview: &ChatPreviewState, cx: &mut Context<Self>) -> Div {
        let chat_id = preview.chat_id;
        let fetch = self
            .session()
            .and_then(|session| session.chat_list.chat_preview_fetch.get(&chat_id));
        let loading = fetch.is_some_and(|fetch| fetch.is_loading());
        let failed = fetch.and_then(|fetch| fetch.error().map(str::to_owned));
        let body = div().size_full().relative();
        if preview.list.is_empty() {
            let centered = body.flex().items_center().justify_center().p(px(16.));
            return if let Some(line) = failed {
                centered.child(self.chat_peek_retry(chat_id, line, cx))
            } else if loading {
                centered.items_end().child(peek_skeleton())
            } else {
                centered.child(peek_pill(cx).child(tr(keys::Q_CHAT_NO_MESSAGES_YET_2)))
            };
        }
        let top = if let Some(line) = failed {
            Some(self.chat_peek_retry(chat_id, line, cx))
        } else {
            loading.then(|| {
                peek_pill(cx)
                    .child(Spinner::new().xsmall())
                    .child(tr(keys::Q_ADMIN_LOG_LOADING_OLDER))
            })
        };
        let jump = (preview.list.below() > px(JUMP_AFTER)).then(|| {
            div().absolute().right(px(10.)).bottom(px(10.)).child(
                glass_button(
                    Button::new("chat-preview-jump").secondary(),
                    lens(GlassRole::Control, cx),
                )
                .rounded_full()
                .size(px(40.))
                .icon(Lucide::ChevronDown)
                .accessibility_label(tr(keys::Q_CHAT_JUMP_TO_BOTTOM_2))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(peek) = this.message_ui.menu.peek() {
                        peek.list.scroll_to_end();
                    }
                    cx.notify();
                })),
            )
        });
        body.child(self.chat_peek_rows(chat_id, &preview.list, WIDTH, cx))
            .children(top.map(|top| {
                div()
                    .absolute()
                    .top(px(8.))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(top)
            }))
            .children(jump)
    }

    /// A page was refused: why, and Retry.
    fn chat_peek_retry(&self, chat_id: ChatId, line: String, cx: &mut Context<Self>) -> Div {
        peek_pill(cx).child(line).child(
            Button::new("chat-preview-retry")
                .label(tr(keys::BOT_DOWNLOAD_RETRY))
                .secondary()
                .rounded_full()
                .small()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.load_older_chat_peek(chat_id, cx);
                })),
        )
    }

    /// "Mark as Read" / "Mark as Unread"; a forum has none.
    fn chat_peek_footer(&self, chat_id: ChatId, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let chat = self.session()?.chats.get(&chat_id.0)?;
        if chat.is_forum_chat() {
            return None;
        }
        let (icon, label) = if chat.is_unread() {
            (Lucide::CircleCheck, tr(keys::CONTEXT_MARK_READ))
        } else {
            (Lucide::MessageSquareDot, tr(keys::Q_CHAT_MARK_AS_UNREAD))
        };
        let hover = cx.theme().accent;
        Some(
            div()
                .id("chat-preview-mark")
                .debug_selector(|| "chat-preview-mark".into())
                .role(gpui_kit::Role::Button)
                .flex_none()
                .h(px(40.))
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .rounded_b(px(26.))
                .cursor_pointer()
                .hover(move |this| this.bg(hover))
                .text_sm()
                .font_semibold()
                .text_color(cx.theme().primary)
                .child(Icon::new(icon).size(px(16.)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_chat_marked_as_unread(chat_id, cx);
                    this.close_chat_preview(cx);
                })),
        )
    }
}

fn peek_pill(cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px(px(12.))
        .py(px(5.))
        .rounded_full()
        .bg(cx.theme().popover)
        .text_xs()
        .text_color(cx.theme().muted_foreground)
}

/// Bubbles in place of the first page.
fn peek_skeleton() -> Div {
    let bubble = |width: f32, height: f32, own: bool| {
        div()
            .flex()
            .when(own, |row| row.justify_end())
            .child(Skeleton::new().w(px(width)).h(px(height)).rounded(px(16.)))
    };
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_2()
        .child(bubble(220., 40., false))
        .child(bubble(160., 40., false))
        .child(bubble(200., 58., true))
        .child(bubble(250., 40., false))
}

#[cfg(test)]
mod place_tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn the_panel_stays_inside_the_window() {
        let window = size(px(1000.), px(700.));
        let beside = panel_at(point(px(100.), px(100.)), window, HEIGHT);
        assert_eq!(beside, point(px(112.), px(60.)));
        let corner = panel_at(point(px(990.), px(690.)), window, HEIGHT);
        assert_eq!(corner, point(px(612.), px(272.)));
        let tight = panel_at(point(px(0.), px(0.)), size(px(200.), px(100.)), 84.);
        assert_eq!(tight, point(px(EDGE), px(EDGE)));
    }
}

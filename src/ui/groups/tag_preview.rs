//! The message example over the «Изменение тега» field (tdesktop
//! `EditTagControl::PreviewWidget`): the member's photo, a bubble with
//! their name and the tag as it is typed, and four grey lines of text.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::chat_theme::{bg_bubble_incoming, peer_name_color, text_bright};
use crate::ui::wallpaper::paint_wallpaper;
use crate::ui::wallpaper_cache::Slot;
use qiro::inline_members::{MemberBadge, admin_badge, plain_badge};
use qiro::lang::{keys, tr, tr_with};

/// The lines' share of the bubble (`TextLinesPart`).
const LINES: [f32; 4] = [1., 0.85, 0.65, 0.4];

/// The badge a member shows with `tag` typed: an empty one falls back to
/// their role (`applyBadge`).
pub(super) fn preview_badge(owner: Option<bool>, tag: &str) -> Option<MemberBadge> {
    match owner {
        Some(owner) => Some(admin_badge(owner, tag)),
        None => plain_badge(tag),
    }
}

impl QiroApp {
    /// `Some(true)` for the group's owner, `Some(false)` for an administrator.
    pub(super) fn member_role(&self, chat_id: ChatId, user_id: i64) -> Option<bool> {
        match self.session()?.groups.admin_lists.get(&chat_id.0)? {
            qiro::state::AdminListFetch::Loaded(list) => list
                .iter()
                .find(|admin| admin.user_id == user_id)
                .map(|admin| admin.is_owner),
            _ => None,
        }
    }

    /// The line under the field: whose tag it is and who sees it.
    pub(super) fn tag_about(&self, user_id: i64) -> String {
        let session = self.session();
        if session.is_some_and(|session| session.my_user_id == Some(user_id)) {
            return tr(keys::RIGHTS_TAG_ABOUT_SELF).to_string();
        }
        let name = session
            .and_then(|session| session.user(user_id))
            .map(|user| user.display_name())
            .unwrap_or_default();
        tr_with(keys::RIGHTS_TAG_ABOUT, &[("name", &name)])
    }

    pub(super) fn tag_preview(
        &self,
        chat_id: ChatId,
        user_id: i64,
        tag: &str,
        cx: &App,
    ) -> AnyElement {
        let user = self.session().and_then(|session| session.user(user_id));
        let name = user.map(|user| user.display_name()).unwrap_or_default();
        let color = peer_name_color(user.map_or(0, |user| user.accent_color_id));
        let badge = preview_badge(self.member_role(chat_id, user_id), tag);
        let muted = crate::ui::message_text::message_muted();
        let line = Hsla::from(text_bright()).opacity(0.1);
        let look = self.chat_look(Some(chat_id.0), cx);
        paint_wallpaper(
            div()
                .id("tag-preview")
                .debug_selector(|| "tag-preview".into())
                .relative()
                .w_full()
                .rounded(px(22.))
                .overflow_hidden()
                .clip_rounded()
                .bg(cx.theme().background),
            look.wallpaper.as_ref(),
            look.dimming,
            Slot::Preview,
        )
        .child(
            div()
                .relative()
                .flex()
                .items_end()
                .gap_2()
                .p_3()
                .child(self.user_avatar(user_id, &name, 32.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .max_w(px(300.))
                        .px_3()
                        .py_2()
                        .rounded(px(crate::ui::bubble_theme::BUBBLE_RADIUS))
                        .bg(bg_bubble_incoming())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .pb_1p5()
                                .text_sm()
                                .font_semibold()
                                .text_color(color)
                                .child(div().min_w_0().flex_1().truncate().child(name.clone()))
                                .children(badge.map(|badge| {
                                    crate::ui::chrome::person_row::member_tag(&badge, 0.15, muted)
                                })),
                        )
                        .child(div().flex().flex_col().gap_1().pb_1().children(LINES.map(
                            |share| div().w(relative(share)).h(px(8.)).rounded_full().bg(line),
                        ))),
                ),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::preview_badge;

    #[test]
    fn an_empty_tag_shows_the_role_and_a_typed_one_replaces_it() {
        let text = |owner, tag| preview_badge(owner, tag).map(|badge| badge.text);
        assert_eq!(text(Some(false), "").as_deref(), Some("admin"));
        assert_eq!(text(Some(false), "chef").as_deref(), Some("chef"));
        assert_eq!(text(None, ""), None);
        assert_eq!(text(None, "chef").as_deref(), Some("chef"));
    }
}

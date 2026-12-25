//! The lists a profile opens as pages of their own (Telegram Desktop's
//! `Info::Section::Type::SimilarPeers` and `CommonGroups`): the profile
//! shows one counted row, the page has a back arrow and the chats.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::pressable::{hover_fill, panel_card};
use gpui_kit::TestSupportExt;
use qiro::state::InfoPanelTarget;

/// How a page draws its chats.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ListRow {
    /// `infoCommonGroupsList`-sized: a photo of 40 and the name.
    Group,
    /// `defaultPeerListItem`: a photo of 46, the name over the count.
    Channel,
}

/// Whether the target is a list page of a profile.
pub(in crate::ui) fn is_list_page(target: InfoPanelTarget) -> bool {
    matches!(
        target,
        InfoPanelTarget::SimilarChannels(_)
            | InfoPanelTarget::CommonGroups(_)
            | InfoPanelTarget::BotPreviews(_)
    )
}

/// The page's own scroll: kept apart from the profile's, so Back finds the
/// profile where it was left.
pub(in crate::ui) fn list_page_body(target: InfoPanelTarget, content: AnyElement) -> AnyElement {
    let id = match target {
        InfoPanelTarget::SimilarChannels(chat_id) => ("info-similar-page", chat_id.unsigned_abs()),
        InfoPanelTarget::CommonGroups(user_id) => ("info-common-page", user_id.unsigned_abs()),
        InfoPanelTarget::BotPreviews(bot) => ("info-previews-page", bot.unsigned_abs()),
        _ => ("info-page", 0),
    };
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .pb_2()
        .child(content)
        .into_any_element()
}

impl QiroApp {
    /// "42 similar channels" on a channel's profile, a card of its own;
    /// out until the list arrives, and while there are none.
    pub(in crate::ui) fn similar_channels_section(
        &self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let users = &self.session()?.users_state;
        let kind = ProfileChatsKind::SimilarChats;
        let row = match users.profile_chat_lists.get(&(kind, chat_id.0))? {
            ProfileChatsFetch::Loaded { ids, .. } if !ids.is_empty() => {
                let listed = i32::try_from(ids.len()).unwrap_or(i32::MAX);
                let total = users.similar_chat_totals.get(&chat_id.0).copied();
                profile_row(
                    "info-similar-channels",
                    IconName::Megaphone,
                    trn(
                        keys::PROFILE_SIMILAR_CHANNELS,
                        listed.max(total.unwrap_or(0)),
                    ),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_info_panel_target(
                        InfoPanelTarget::SimilarChannels(chat_id.0),
                        window,
                        cx,
                    );
                }))
                .test_support()
                .into_any_element()
            }
            ProfileChatsFetch::Failed(_) => {
                self.list_retry_row(kind, chat_id.0, "info-similar-channels-retry", cx)
            }
            ProfileChatsFetch::Loaded { .. } | ProfileChatsFetch::Loading(_) => return None,
        };
        Some(panel_card(cx).child(row).into_any_element())
    }

    /// The «Similar channels» page.
    pub(in crate::ui) fn similar_channels_page(
        &self,
        chat_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kind = ProfileChatsKind::SimilarChats;
        let ids: Vec<i64> = self
            .session()
            .map(|session| session.profile_chat_list(kind, chat_id).to_vec())
            .unwrap_or_default();
        if ids.is_empty() {
            return self.list_page_unloaded(kind, chat_id, "info-similar-channels-retry", cx);
        }
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(
                ids.into_iter()
                    .filter_map(|id| self.profile_chat_row(ListRow::Channel, id, cx)),
            )
            .children(self.similar_unlock(ChatId(chat_id), cx))
            .into_any_element()
    }

    /// A page before its list: Retry after a failure, else blank rows.
    pub(super) fn list_page_unloaded(
        &self,
        kind: ProfileChatsKind,
        key: i64,
        retry_id: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let failed = self.session().is_some_and(|session| {
            matches!(
                session.users_state.profile_chat_lists.get(&(kind, key)),
                Some(ProfileChatsFetch::Failed(_))
            )
        });
        let content = if failed {
            self.list_retry_row(kind, key, retry_id, cx)
        } else {
            crate::ui::scroll_load::waiting_block("info-list-waiting").into_any_element()
        };
        div().w_full().px_2().child(content).into_any_element()
    }

    fn list_retry_row(
        &self,
        kind: ProfileChatsKind,
        key: i64,
        retry_id: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        profile_row(
            retry_id,
            IconName::RotateCw,
            tr(keys::Q_PEOPLE_COULDNT_LOAD_RETRY),
            false,
            cx,
        )
        .on_click(cx.listener(move |this, _, _, cx| this.retry_profile_chats(kind, key, cx)))
        .into_any_element()
    }

    /// A chat of a page; a click leaves the profile for the chat.
    pub(super) fn profile_chat_row(
        &self,
        look: ListRow,
        chat_id: i64,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let chat = session.chats.get(&chat_id)?;
        let title = chat.title.clone();
        let roots = self.media_display_roots();
        let photo = session
            .chat_photo_path(ChatId(chat_id))
            .and_then(|path| sandboxed_display_path(path, &roots));
        // (row height, photo, photo's left less the 8 margin, gap, text size)
        let (id, height, side, left, gap, text) = match look {
            ListRow::Group => ("info-common-group", 52., 40., 8., 15., 14.),
            ListRow::Channel => ("info-similar-channel", 58., 46., 10., 15., 13.),
        };
        let status = (look == ListRow::Channel)
            .then(|| session.group_member_counts(chat))
            .flatten()
            .filter(|(members, _)| *members > 1)
            .map(|(members, online)| {
                qiro::inline_members::member_status_line(members, true, online)
            });
        let (hover, muted) = (hover_fill(cx.theme()), cx.theme().muted_foreground);
        Some(
            div()
                .id((id, chat_id.unsigned_abs()))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(gap))
                .mx(px(8.))
                .pl(px(left))
                .pr(px(10.))
                .h(px(height))
                .rounded(px(18.))
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .aria_label(title.clone())
                .tab_index(0)
                .hover(move |style| style.bg(hover))
                .child(chat_avatar(&title, photo.as_deref(), side))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(3.))
                        .text_size(px(text))
                        .line_height(px(17.))
                        .child(
                            div()
                                .font_semibold()
                                .truncate()
                                .child(crate::ui::bidi_line::name_line(title)),
                        )
                        .children(
                            status.map(|status| div().text_color(muted).truncate().child(status)),
                        ),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.dismiss_profile_modal();
                    this.select_listed_chat(ChatId(chat_id), window, cx);
                }))
                .into_any_element(),
        )
    }

    /// The side column's back arrow on a list page.
    pub(in crate::ui) fn list_page_back(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let parent = session.info_list_page_parent(self.shown_info_target()?)?;
        Some(
            Button::new("info-panel-back")
                .icon(IconName::ArrowLeft)
                .ghost()
                .accessibility_label(tr(keys::Q_CHAT_BACK))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_info_panel_target(parent, window, cx);
                }))
                .into_any_element(),
        )
    }
}

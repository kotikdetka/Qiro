//! The community section of a group, channel or bot manage screen
//! (tdesktop `Controller::fillCommunitySection`): the linked community
//! and "Remove … from Community", or "Add … to a Community" with its
//! explanation.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::edit_peer_parts::EditItem;
use crate::ui::group_edit_box::management_row;
use gpui_kit::assets::IconName;
use gpui_kit::component::*;
use qiro::state::InfoPanelTarget;

impl QiroApp {
    /// The section's rows; none where tdesktop shows none (not the owner,
    /// a basic group, a channel's direct messages).
    pub(in crate::ui) fn community_manage_items(
        &self,
        chat_id: i64,
        cx: &mut Context<Self>,
    ) -> Vec<EditItem> {
        let Some(session) = self.session() else {
            return Vec::new();
        };
        if !session.chat_offers_community_section(chat_id) {
            return Vec::new();
        }
        let kind = self.community_chat_kind(chat_id);
        let muted = cx.theme().muted_foreground;
        let linked = session
            .chat_community_id(chat_id)
            .filter(|id| session.groups.communities.contains_key(id));
        let Some(community_id) = linked else {
            return vec![
                EditItem::Gap,
                management_row(
                    "community-manage-add",
                    IconName::Users,
                    by_kind(
                        kind,
                        keys::COMMUNITY_ADD_BUTTON,
                        keys::COMMUNITY_ADD_BUTTON_CHANNEL,
                        keys::COMMUNITY_ADD_BUTTON_BOT,
                    ),
                    false,
                    cx.listener(move |this, _, _, cx| this.open_add_to_community(chat_id, cx)),
                    cx,
                ),
                EditItem::Note(
                    by_kind(
                        kind,
                        keys::COMMUNITY_ADD_ABOUT,
                        keys::COMMUNITY_ADD_ABOUT_CHANNEL,
                        keys::COMMUNITY_ADD_ABOUT_BOT,
                    )
                    .into_any_element(),
                ),
            ];
        };
        let name = self.community_name(community_id);
        let userpic = self.community_userpic(community_id, 40., cx);
        vec![
            EditItem::Gap,
            EditItem::row(
                div()
                    .id("community-manage-linked")
                    .flex()
                    .items_center()
                    .gap_3()
                    .mx(px(4.))
                    .px(px(12.))
                    .py_1p5()
                    .rounded(px(18.))
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(name.clone())
                    .hover(|row| row.bg(cx.theme().list_hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_profile_modal_target(
                            InfoPanelTarget::Community(community_id),
                            window,
                            cx,
                        );
                    }))
                    .child(userpic)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().font_semibold().truncate().child(name))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(tr(keys::COMMUNITY_TITLE)),
                            ),
                    ),
            ),
            management_row(
                "community-manage-remove",
                IconName::CircleMinus,
                by_kind(
                    kind,
                    keys::COMMUNITY_REMOVE_BUTTON,
                    keys::COMMUNITY_REMOVE_BUTTON_CHANNEL,
                    keys::COMMUNITY_REMOVE_BUTTON_BOT,
                ),
                true,
                cx.listener(move |this, _, _, cx| {
                    this.ask_remove_from_community(community_id, chat_id, cx);
                }),
                cx,
            ),
        ]
    }
}

//! Methods moved out of `group_moderation.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::chrome::person_row::{PERSON_AVATAR, person_row, waiting_people};
use crate::ui::pressable::PressableDiv;
use crate::ui::settings_window::rows;
use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use qiro::lang::{keys, tr, tr_with};

impl QiroApp {
    /// Phase D3b: the promote member picker — search field, member rows
    /// (click to select; already-admin members are excluded), rights
    /// checkboxes, Promote / Cancel.
    pub(in crate::ui) fn promote_dialog_panel(
        &self,
        chat_id: ChatId,
        search_input: &Entity<TextareaState>,
        searched: &str,
        rights: &ChatAdminRights,
        selected_user: Option<i64>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let admin_ids: std::collections::HashSet<i64> = self
            .session()
            .and_then(|session| session.groups.admin_lists.get(&chat_id.0))
            .and_then(|fetch| match fetch {
                AdminListFetch::Loaded(list) => Some(list),
                _ => None,
            })
            .map(|list| list.iter().map(|entry| entry.user_id).collect())
            .unwrap_or_default();
        let members = self.session().and_then(|session| {
            // Slice G1: the promote picker browses Recent / Search
            // pages; show the page of the query last sent, not the text
            // being typed (round-7's member dialog rule).
            let filter = if searched.is_empty() {
                MemberListFilter::Recent
            } else {
                MemberListFilter::Search
            };
            // Only the page asked with this query: an older search's
            // rows never show under the new text.
            (session.groups.member_query((chat_id.0, filter)) == searched)
                .then(|| session.groups.member_fetch((chat_id.0, filter)).cloned())
                .flatten()
        });
        let mut panel = div()
            .id("admin-promote-dialog")
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div().flex_1().child(
                            Textarea::new(search_input)
                                .aria_label(tr(keys::Q_PEOPLE_SEARCH))
                                .h(px(40.)),
                        ),
                    )
                    .child(
                        Button::new("admin-promote-search")
                            .icon(IconName::Search)
                            .custom(crate::ui::composer_ui::still_icon_button(cx))
                            .rounded_full()
                            .size(px(40.))
                            .accessibility_label(tr(keys::Q_PEOPLE_SEARCH))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.search_promote_members(cx);
                            })),
                    ),
            );
        match members {
            None
            | Some(SupergroupMembersFetch::Loading { .. } | SupergroupMembersFetch::Stale { .. }) =>
            {
                panel = panel.children(waiting_people(4));
            }
            Some(
                SupergroupMembersFetch::Failed(message) | SupergroupMembersFetch::NotSent(message),
            ) => {
                panel = panel.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(message),
                        )
                        .child(
                            Button::new("admin-promote-retry")
                                .label(tr(keys::BOT_DOWNLOAD_RETRY))
                                .secondary()
                                .small()
                                .rounded_full()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.search_promote_members(cx);
                                })),
                        ),
                );
            }
            Some(SupergroupMembersFetch::Loaded { members, .. }) => {
                let candidates: Vec<(i64, String)> = members
                    .iter()
                    .filter_map(|member| match member.member_id {
                        MessageSender::User { user_id } => Some(user_id),
                        _ => None,
                    })
                    .filter(|user_id| !admin_ids.contains(user_id))
                    .take(30)
                    .map(|user_id| {
                        let name = self
                            .session()
                            .and_then(|session| session.user(user_id))
                            .map(|user| user.display_name())
                            .unwrap_or_else(|| {
                                tr_with(keys::Q_PEOPLE_USER, &[("user_id", &user_id.to_string())])
                            });
                        (user_id, name)
                    })
                    .collect();
                if candidates.is_empty() {
                    panel = panel.child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::Q_PEOPLE_NO_MEMBERS_FOUND)),
                    );
                } else {
                    let mut list = div()
                        .id("admin-promote-member")
                        .flex()
                        .flex_col()
                        .max_h(px(260.))
                        .overflow_y_scroll();
                    for (user_id, name) in candidates {
                        let picked = selected_user == Some(user_id);
                        list = list.child(
                            person_row(
                                format!("admin-promote-member-{user_id}"),
                                self.user_avatar(user_id, &name, PERSON_AVATAR),
                                name.clone(),
                                "",
                                cx,
                            )
                            .cursor_pointer()
                            .role(Role::RadioButton)
                            .aria_label(name)
                            .aria_selected(picked)
                            .tab_index(0)
                            .pressable(cx.theme())
                            .when(picked, |row| {
                                row.child(
                                    Icon::new(IconName::Check)
                                        .size(px(20.))
                                        .text_color(cx.theme().primary),
                                )
                            })
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let Some(dialog) = this.admin.admin_dialog.as_mut()
                                        && let AdminDialogKind::Promote { selected_user, .. } =
                                            &mut dialog.kind
                                    {
                                        *selected_user = Some(user_id);
                                    }
                                    cx.notify();
                                },
                            )),
                        );
                    }
                    panel = panel.child(rows::card(cx).p_1().child(list));
                }
            }
        }
        let summary = admin_rights_summary(rights);
        panel = panel
            .child(rows::section_heading(
                &tr_with(keys::Q_PEOPLE_RIGHTS, &[("summary", &summary.to_string())]),
                cx,
            ))
            .child(self.rights_checkboxes(rights, "admin-right", cx));
        panel.into_any_element()
    }

    /// Phase D3b: the rights editor for one administrator. While the
    /// `getChatMember` lookup is in flight the dialog shows a loading
    /// row; once rights land (cached or staged in the dialog) the 18
    /// checkboxes bind to the dialog's staged copy and Save sends
    /// `setChatMemberStatus`.
    pub(in crate::ui) fn rights_editor_panel(
        &self,
        chat_id: ChatId,
        user_id: i64,
        staged: Option<ChatAdminRights>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fetch = self
            .session()
            .and_then(|session| session.groups.admin_rights.get(&(chat_id.0, user_id)));
        let cached = fetch.and_then(|fetch| match fetch {
            AdminRightsFetch::Loaded(rights) => Some(*rights),
            _ => None,
        });
        // A failed fetch says so (reopening the editor asks again); it is
        // not drawn as still loading.
        let failed = matches!(fetch, Some(AdminRightsFetch::Failed(_)));
        let rights = staged.or(cached);
        let mut panel = div().id("admin-rights-dialog").flex().flex_col().gap_3();
        match rights {
            None if failed => {
                panel = panel.child(
                    div()
                        .id("admin-rights-failed")
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(tr(keys::Q_PEOPLE_COULD_NOT_LOAD_ADMIN_RIGHTS)),
                );
            }
            None => {
                panel = panel.children(crate::ui::gift_send_ui::waiting_rows(6));
            }
            Some(rights) => {
                panel = panel
                    .child(rows::card_note(
                        &admin_rights_summary(&rights).to_string(),
                        cx,
                    ))
                    .child(self.rights_checkboxes(&rights, "admin-edit-right", cx));
            }
        }
        panel.into_any_element()
    }
}

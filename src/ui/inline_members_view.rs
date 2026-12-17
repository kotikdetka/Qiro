//! Drawing of the members block in the group info panel: header with the
//! count, search and add buttons, then the rows (online first, with owner
//! and admin ranks) in a list that pages as it scrolls.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chat_row::chat_avatar;
use super::inline_members::GroupShape;
use crate::ui::lean_buttons::{ghost_icon_button_untitled, ghost_text_button};
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::inline_members::{
    member_badge, members_title, online_sort_value, search_available, sort_online_first,
    sorts_by_online,
};
use qiro::lang::{keys, tr, tr_with};
use qiro::local_path::sandboxed_display_path;
use qiro::state::{InfoPanelTarget, MemberListFilter, SupergroupMembersFetch};
use qiro::telegram::envelope::{ChatKind, MessageSender, ParsedChatMember, UserStatusKind};

/// One member with what the list needs from the user cache.
struct MemberRow {
    member: ParsedChatMember,
    user_id: Option<i64>,
    name: String,
    status: UserStatusKind,
    is_bot: bool,
}

/// What the list draws, derived each frame from the session's
/// `SupergroupMembersFetch` (which holds the request and is settled by its
/// `RequestId`). `Fetching` keeps the last page up while a membership change
/// refetches it; `Failed` holds no rows.
enum MembersFetchView {
    Fetching,
    Ready,
    Failed(String),
}

/// The rows of the list and where they stand.
struct MembersView {
    rows: Vec<MemberRow>,
    total: i32,
    stage: MembersFetchView,
    /// The members are hidden from the viewer: this is the admin list.
    admins_only: bool,
}

impl QiroApp {
    /// The members block for the open group info panel, `None` when the
    /// group has no member list to show (a channel that hides it).
    pub(in crate::ui) fn inline_members_section(
        &self,
        shape: GroupShape,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let chat_id = shape.chat;
        let view = self.inline_members_view(shape);
        if matches!(view.stage, MembersFetchView::Failed(_))
            && shape.is_channel
            && view.rows.is_empty()
        {
            return None;
        }
        let group_total = if shape.is_basic {
            view.total
        } else {
            match target_member_count(self, chat_id) {
                Some(count) if count > 0 => count,
                _ => view.total,
            }
        };
        let admins_only = view.admins_only;
        let can_add = session.chat_can_add_members(chat_id);
        let roots = self.media_display_roots();

        let mut header = div().flex().items_center().justify_between().px_2().child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(cx.theme().muted_foreground)
                .child(if admins_only {
                    tr(keys::Q_MEDIA_ADMINISTRATORS).to_string()
                } else {
                    members_title(group_total, shape.is_channel)
                }),
        );
        let mut buttons = div().flex().items_center().gap_1();
        if search_available(group_total) && !admins_only {
            buttons = buttons.child(ghost_icon_button_untitled(
                "inline-members-search",
                IconName::Search,
                tr(keys::Q_MEDIA_SEARCH_MEMBERS),
                cx.listener(move |this, _, window, cx| {
                    this.inline_members_search(chat_id, window, cx);
                }),
            ));
        }
        if can_add {
            buttons = buttons.child(ghost_icon_button_untitled(
                "inline-members-add",
                IconName::UserPlus,
                tr(keys::CHANNEL_ADD_MEMBERS),
                cx.listener(move |this, _, window, cx| {
                    this.inline_members_add(chat_id, window, cx);
                }),
            ));
        }
        header = header.child(buttons);

        let mut block = div()
            .flex()
            .flex_col()
            .w_full()
            .gap_1()
            .pt_1()
            .child(header);

        let shown = self.inline_members.shown;
        let mut list = div()
            .id("inline-members-list")
            .flex()
            .flex_col()
            // No scroll of its own: it grows in the profile's one scroll
            // (`profile_scroll_body`), which loads the next page.
            .w_full();
        let muted = cx.theme().muted_foreground;
        let hint = move |text: String| {
            div()
                .px_2()
                .py_1()
                .text_sm()
                .text_color(muted)
                .child(text)
                .into_any_element()
        };
        if let (MembersFetchView::Failed(message), true) = (&view.stage, view.rows.is_empty()) {
            let message = message.clone();
            list = list.child(hint(message)).child(ghost_text_button(
                "inline-members-retry",
                tr(keys::Q_MEDIA_RETRY),
                cx.listener(move |this, _, _, cx| {
                    this.inline_members_retry(cx);
                }),
            ));
        } else if view.rows.is_empty() {
            list = list.child(hint(if matches!(view.stage, MembersFetchView::Fetching) {
                tr(keys::Q_MEDIA_LOADING_MEMBERS).to_string()
            } else {
                tr(keys::Q_MEDIA_NO_MEMBERS).to_string()
            }));
        }
        for row in view.rows.iter().take(shown) {
            list = list.child(self.inline_member_row(chat_id, row, &roots, cx));
        }
        if matches!(view.stage, MembersFetchView::Fetching) && !view.rows.is_empty() {
            list = list.child(hint(tr(keys::Q_MEDIA_LOADING).to_string()));
        }
        block = block.child(list);

        // Look again once this frame is laid out: a short list or a
        // page that arrived may leave the end in view.
        self.defer_screen(cx, move |this, cx| {
            this.maybe_load_more_inline(false, cx);
        });
        Some(block.into_any_element())
    }

    /// The rows for the group, from the cache; the last page stays up
    /// while a membership change refetches it.
    fn inline_members_view(&self, shape: GroupShape) -> MembersView {
        let empty = MembersView {
            rows: Vec::new(),
            total: 0,
            stage: MembersFetchView::Fetching,
            admins_only: false,
        };
        let Some(session) = self.session() else {
            return empty;
        };
        let filter = self.inline_members_filter(shape);
        let admins_only = filter == MemberListFilter::Administrators;
        let fetch = if shape.is_basic {
            session.groups.basic_group_members.get(&shape.chat.0)
        } else {
            session.groups.member_fetch((shape.chat.0, filter))
        };
        let (members, total, stage) = match fetch {
            Some(SupergroupMembersFetch::Loaded {
                members,
                total_count,
            }) => (members.clone(), *total_count, MembersFetchView::Ready),
            Some(
                SupergroupMembersFetch::Failed(message) | SupergroupMembersFetch::NotSent(message),
            ) => (Vec::new(), 0, MembersFetchView::Failed(message.clone())),
            // The page a membership change dropped stays up while its
            // refetch runs.
            Some(SupergroupMembersFetch::Loading {
                last: Some(last), ..
            }) if !admins_only => (
                last.members.clone(),
                last.total_count,
                MembersFetchView::Fetching,
            ),
            // A stale list keeps its last page up; whoever shows it (the
            // poll, for the one on screen) asks again.
            Some(SupergroupMembersFetch::Stale { last: Some(last) }) if !admins_only => (
                last.members.clone(),
                last.total_count,
                MembersFetchView::Fetching,
            ),
            Some(SupergroupMembersFetch::Loading { .. } | SupergroupMembersFetch::Stale { .. }) => {
                (Vec::new(), 0, MembersFetchView::Fetching)
            }
            None => (Vec::new(), 0, MembersFetchView::Fetching),
        };
        let mut rows: Vec<MemberRow> = members
            .into_iter()
            .map(|member| {
                let user_id = match member.member_id {
                    MessageSender::User { user_id } => Some(user_id),
                    MessageSender::Chat { .. } => None,
                };
                let user = user_id.and_then(|id| session.user(id));
                let name = match (user, member.member_id) {
                    (Some(user), _) => user.display_name(),
                    (None, MessageSender::User { user_id }) => {
                        tr_with(keys::Q_MEDIA_USER, &[("user_id", &user_id.to_string())])
                    }
                    (None, MessageSender::Chat { chat_id }) => {
                        tr_with(keys::Q_MEDIA_CHANNEL, &[("chat_id", &chat_id.to_string())])
                    }
                };
                MemberRow {
                    user_id,
                    status: user.map(|u| u.status).unwrap_or_default(),
                    is_bot: user.is_some_and(|u| u.is_bot),
                    name,
                    member,
                }
            })
            .collect();
        let count = if shape.is_basic {
            total
        } else {
            target_member_count(self, shape.chat).unwrap_or(total)
        };
        if sorts_by_online(shape.is_basic, shape.is_channel, count) {
            let now = qiro::local_time::now_unix();
            sort_online_first(&mut rows, |row| {
                online_sort_value(&row.status, row.is_bot, now)
            });
        }
        MembersView {
            rows,
            total,
            stage,
            admins_only,
        }
    }

    /// One row: avatar, name, presence line and the owner/admin rank.
    /// Click opens the member's profile; the context menu is the one of
    /// the member dialog (mention, tag, promote, restrict, remove).
    fn inline_member_row(
        &self,
        chat_id: qiro::ids::ChatId,
        row: &MemberRow,
        roots: &[std::path::PathBuf],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let session = self.session();
        let photo = row.user_id.and_then(|id| {
            session
                .and_then(|s| s.user_photo_path(id))
                .and_then(|path| sandboxed_display_path(path, roots))
        });
        let (status_text, online) = if row.is_bot {
            ("bot".to_string(), false)
        } else {
            (row.status.display(), row.status.is_online())
        };
        let badge = member_badge(row.member.status(), &row.member.tag);
        let id = row.user_id.unwrap_or_default();
        let mut line = div()
            .id(format!("inline-member-{id}"))
            .flex()
            .items_center()
            .gap_3()
            .w_full()
            .px_2()
            .py(px(7.))
            .rounded(px(12.))
            .hover(|style| style.bg(cx.theme().secondary))
            .child(chat_avatar(&row.name, photo.as_deref(), 44.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_medium()
                            .truncate()
                            .child(super::bidi_line::name_line(row.name.clone())),
                    )
                    .when(!status_text.is_empty(), |this| {
                        this.child(
                            div()
                                .text_size(px(13.))
                                .truncate()
                                .text_color(if online {
                                    cx.theme().primary
                                } else {
                                    cx.theme().muted_foreground
                                })
                                .child(status_text),
                        )
                    }),
            )
            // Qiro: the rank is plain muted text at the right.
            .when_some(badge, |this, badge| {
                this.child(
                    div()
                        .flex_none()
                        .text_size(px(13.))
                        .text_color(cx.theme().muted_foreground)
                        .child(super::bidi_line::one_line_plain(badge.text)),
                )
            });
        if let Some(user_id) = row.user_id {
            line = line
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .aria_label(row.name.clone())
                .tab_index(0)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_info_panel_target(InfoPanelTarget::User(user_id), window, cx);
                }));
        }
        match self.member_menu_build(chat_id, &row.member, cx) {
            Some(build) => line
                .context_menu(move |menu, window, cx| build(menu, window, cx))
                .into_any_element(),
            None => line.into_any_element(),
        }
    }
}

/// The group's member count from `supergroupFullInfo`, when known.
fn target_member_count(app: &QiroApp, chat_id: qiro::ids::ChatId) -> Option<i32> {
    let session = app.session()?;
    match session.chats.get(&chat_id.0)?.kind {
        ChatKind::Supergroup { supergroup_id, .. } => session
            .groups
            .supergroup_full_infos
            .get(&supergroup_id)
            .map(|info| info.member_count),
        _ => None,
    }
}

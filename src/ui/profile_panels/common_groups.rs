//! "N groups in common" on a user profile: the list loads a page at a time
//! (`getGroupsInCommon` with `offset_chat_id`), gets a search field once it
//! is longer than a screenful, and shows a Load more row while the server
//! has more (tdesktop pages it as you scroll, `info_common_groups`).
#![deny(clippy::indexing_slicing)]

use super::list_pages::ListRow;
use super::*;
use gpui_kit::TestSupportExt;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use qiro::state::{GROUPS_IN_COMMON_SEARCH_MIN, MorePage};

/// The search field above the list, made when the page opens.
#[derive(Default)]
pub(in crate::ui) struct CommonGroupsUi {
    search: Option<CommonGroupsSearch>,
}

impl crate::ui::on_screen::Farewell for CommonGroupsUi {}

struct CommonGroupsSearch {
    user_id: i64,
    input: Entity<TextareaState>,
    _subscription: Subscription,
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
impl CommonGroupsUi {
    /// The search field, for tests that type into it.
    pub(super) fn search_input(&self) -> Option<&Entity<TextareaState>> {
        self.search.as_ref().map(|search| &search.input)
    }
}

impl CommonGroupsUi {
    /// The page closed: its search field goes with it (opening the page
    /// makes a fresh, empty one).
    pub(in crate::ui) fn close(&mut self) {
        self.search = None;
    }
}

impl QiroApp {
    /// A fresh, empty search field for `user_id`'s groups in common.
    pub(in crate::ui) fn reset_common_groups_search(
        &mut self,
        user_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(tr(keys::PARTICIPANT_FILTER))
                .auto_grow(1, 1)
                .submit_on_enter(false)
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |_this, _state, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            },
        );
        self.common_groups.search = Some(CommonGroupsSearch {
            user_id,
            input,
            _subscription: subscription,
        });
    }

    /// The «Groups in common» page: rows, the search field and the Load
    /// more row.
    pub(in crate::ui) fn common_groups_page(
        &self,
        user_id: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = ProfileChatsKind::GroupsInCommon;
        let Some(session) = self
            .session()
            .filter(|session| !session.profile_chat_list(key, user_id).is_empty())
        else {
            return self.list_page_unloaded(key, user_id, "info-common-groups-retry", cx);
        };
        let ids = session.profile_chat_list(key, user_id);
        let more_page = session.common_groups_more(user_id);
        let search =
            self.common_groups.search.as_ref().filter(|search| {
                search.user_id == user_id && ids.len() > GROUPS_IN_COMMON_SEARCH_MIN
            });
        let query = search
            .map(|search| search.input.read(cx).value().to_string())
            .unwrap_or_default();
        let rows: Vec<AnyElement> = ids
            .iter()
            .filter(|id| {
                query.trim().is_empty()
                    || session
                        .chats
                        .get(id)
                        .is_some_and(|chat| qiro::lang::search::matches(&query, &[&chat.title]))
            })
            .filter_map(|id| self.profile_chat_row(ListRow::Group, *id, cx))
            .collect();
        let empty_search = rows.is_empty() && !query.trim().is_empty();
        let more = (more_page != MorePage::Exhausted).then(|| {
            if more_page.loading() {
                crate::ui::scroll_load::loading_row("info-common-groups-loading", cx)
                    .into_any_element()
            } else {
                profile_row(
                    "info-common-groups-more",
                    IconName::ChevronDown,
                    tr(keys::Q_PEOPLE_LOAD_MORE),
                    false,
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.load_more_common_groups(user_id, cx);
                }))
                .test_support()
                .into_any_element()
            }
        });
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(search.map(|search| {
                div()
                    .id("info-common-groups-search")
                    .px_3()
                    .pt_2()
                    .pb_1()
                    .child(
                        Textarea::new(&search.input)
                            .aria_label(tr(keys::PARTICIPANT_FILTER))
                            .h(px(40.)),
                    )
                    .test_support()
            }))
            .children(rows)
            .when(empty_search, |column| {
                column.child(
                    div()
                        .id("info-common-groups-empty")
                        .aria_label(tr(keys::BOT_GROUPS_NOT_FOUND))
                        .test_support()
                        .px(px(18.))
                        .py_2()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::BOT_GROUPS_NOT_FOUND)),
                )
            })
            .children(more.map(|more| div().px_2().child(more)))
            .into_any_element()
    }

    /// Ask for the next page of groups in common.
    fn load_more_common_groups(&mut self, user_id: i64, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.fetch_more_groups_in_common(user_id);
        }
        cx.notify();
    }
}

//! "Set as Main Tab" on the rows of a profile's media card, and the main
//! tab's place at the top of it (Telegram Desktop's
//! `info_profile_tabs_host.cpp`: `refreshOrder`, `showTabMenu`).
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use gpui_kit::TestSupportExt;
use gpui_kit::component::Icon;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};
use qiro::profile_tab::ProfileTab;
use qiro::state::InfoPanelTarget;

/// A row of the media card and the profile tab it stands for.
pub(in crate::ui) type TabRow = (Option<ProfileTab>, Stateful<Div>);

/// `rows` with those of the main tab first, the rest in their order.
fn main_first<T>(rows: &mut [(Option<ProfileTab>, T)], main: Option<ProfileTab>) {
    if main.is_some() {
        rows.sort_by_key(|(tab, _)| *tab != main);
    }
}

impl QiroApp {
    /// The rows in the order they show, each with its right-click menu.
    pub(super) fn main_tab_rows(
        &self,
        mut rows: Vec<TabRow>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let chat = self.shown_info_target().and_then(|target| match target {
            InfoPanelTarget::SavedMessages => None,
            target => self.session()?.info_target_chat(target),
        });
        let main = chat.and_then(|chat| self.session()?.main_profile_tab(chat));
        main_first(&mut rows, main);
        // Your own stories lie below the card: Posts lead until you say
        // otherwise.
        let first = if self.profile_stories_chat().is_some() {
            main.or(Some(ProfileTab::Posts))
        } else {
            rows.first().and_then(|(tab, _)| *tab)
        };
        rows.into_iter()
            .map(|(tab, row)| match (chat, tab) {
                (Some(chat), Some(tab)) if Some(tab) != first => {
                    self.with_main_tab_menu(row, chat, tab, cx)
                }
                _ => row.test_support().into_any_element(),
            })
            .collect()
    }

    /// `row` with "Set as Main Tab" on a right click, where that is yours
    /// to choose.
    pub(in crate::ui) fn with_main_tab_menu(
        &self,
        row: Stateful<Div>,
        chat: ChatId,
        tab: ProfileTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self
            .session()
            .is_some_and(|session| session.can_set_main_profile_tab(chat, tab))
        {
            return row.test_support().into_any_element();
        }
        let app = cx.weak_entity();
        row.test_support()
            .context_menu(move |menu, _, _| {
                let app = app.clone();
                menu.item(
                    PopupMenuItem::new(tr(keys::PROFILE_TAB_SET_AS_MAIN))
                        .icon(Icon::empty().path("icons/reorder.svg"))
                        .on_click(move |_, _, cx| {
                            let _ = app.update(cx, |this, cx| {
                                this.quick_edit(|driver| driver.set_main_profile_tab(chat, tab), cx)
                            });
                        }),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn the_main_tab_leads_and_the_rest_keep_their_order() {
        let mut rows = vec![
            (Some(ProfileTab::Gifts), 1),
            (Some(ProfileTab::Media), 2),
            (Some(ProfileTab::Media), 3),
            (None, 4),
            (Some(ProfileTab::Links), 5),
        ];
        main_first(&mut rows, None);
        assert_eq!(
            rows.iter().map(|row| row.1).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5]
        );
        main_first(&mut rows, Some(ProfileTab::Media));
        assert_eq!(
            rows.iter().map(|row| row.1).collect::<Vec<_>>(),
            [2, 3, 1, 4, 5]
        );
    }
}

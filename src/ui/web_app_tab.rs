//! The Apps tab of the global search (tdesktop `dialogs_suggestions.cpp`:
//! "Apps you use" from `getTopChats`, then "Grossing apps" from
//! `getGrossingWebAppBots`). A query lists the matching apps you use and the
//! mini apps the public search found.
#![deny(clippy::indexing_slicing)]

use super::ai_compose::marked_link;
use super::app::QiroApp;
use super::menu_states::ChatMenuState;
use super::os_open::open_link_in;
use super::search_ui::{search_section_heading, search_section_link};
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{InfoPanelTarget, SearchStateView};
use qiro::telegram::envelope::ParsedUser;

/// tdesktop `kCollapsedAppsCount`.
const COLLAPSED_APPS: usize = 5;

/// A list of the tab: the apps you use open, the others show their profile.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AppList {
    Used,
    Found,
    Grossing,
}

/// What a row says under the name: its monthly users, else its public name.
fn app_status(user: &ParsedUser) -> String {
    if user.bot_active_users > 0 || user.username.is_empty() {
        qiro::profile_cover::status_line(user)
    } else {
        format!("@{}", user.username)
    }
}

/// "Which apps are included here?": the text, its bold parts and its two
/// links (@BotFather and the mini app docs), in the order they stand.
fn grossing_info() -> (String, Vec<std::ops::Range<usize>>, Vec<LinkSpan>) {
    use qiro::lang::format::split_bold;
    let bot = tr(keys::POPULAR_APPS_INFO_BOT);
    let here = tr(keys::POPULAR_APPS_INFO_HERE);
    let template = tr(keys::POPULAR_APPS_INFO_TEXT);
    let fill = |text: &str| split_bold(&text.replace("{bot}", bot).replace("{link}", here));
    let (text, bold) = fill(template);
    let mut links: Vec<LinkSpan> = [
        ("{bot}", bot, "https://t.me/botfather"),
        ("{link}", here, tr(keys::POPULAR_APPS_INFO_URL)),
    ]
    .into_iter()
    .filter_map(|(tag, label, url)| {
        let start = fill(template.split_once(tag)?.0).0.len();
        Some((start..start + label.len(), url))
    })
    .collect();
    links.sort_by_key(|(range, _)| range.start);
    (text, bold, links)
}

type LinkSpan = (std::ops::Range<usize>, &'static str);

impl QiroApp {
    /// A bot of the lists, found by its chat: a bot's chat id is its user id.
    fn app_bot(&self, chat_id: ChatId) -> Option<&ParsedUser> {
        self.session()?
            .users
            .get(&chat_id.0)
            .filter(|user| user.is_bot)
    }

    /// Retry of the failed Apps list.
    fn retry_grossing_apps(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.fetch_grossing_web_app_bots();
        }
        cx.notify();
    }

    fn app_section(
        &self,
        list: AppList,
        apps: &[ChatId],
        link: Option<Button>,
        cx: &mut Context<Self>,
    ) -> Div {
        let (prefix, heading) = match list {
            AppList::Used => ("search-app-used", tr(keys::BOT_APPS_YOUR)),
            AppList::Found => ("search-app-found", tr(keys::SEARCH_GLOBAL_RESULTS)),
            AppList::Grossing => ("search-app-top", tr(keys::BOT_APPS_POPULAR)),
        };
        let mut section = div()
            .flex()
            .flex_col()
            .mx(-px(self.density().sidebar_inset_x))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(search_section_heading(heading, cx))
                    .children(link),
            );
        for chat_id in apps.iter().copied() {
            let Some(user) = self.app_bot(chat_id) else {
                continue;
            };
            let bot_id = user.id;
            let has_app = user.has_main_web_app;
            let status = if self.mini_app_open_for(bot_id) {
                tr(keys::Q_MEDIA_OPEN_NOW).to_string()
            } else {
                app_status(user)
            };
            let row = self.search_peer_row(
                (prefix, bot_id as u64),
                chat_id,
                user.display_name(),
                Some(status),
                cx,
                move |this, window, cx| match list {
                    AppList::Used if has_app => this.open_main_web_app(bot_id, "", cx),
                    AppList::Used => {
                        this.select_search_chat(chat_id, window, cx);
                        this.focus_clicked_chat(chat_id, window, cx);
                    }
                    AppList::Found | AppList::Grossing => {
                        this.open_info_panel_target(InfoPanelTarget::User(bot_id), window, cx)
                    }
                },
            );
            section = section.child(if list == AppList::Used {
                row.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        this.message_ui
                            .menu
                            .open_row(ChatMenuState::recent_app(chat_id, event.position));
                        cx.notify();
                    }),
                )
            } else {
                row
            });
        }
        section
    }

    /// The tab's body.
    pub(super) fn apps_tab_block(&self, query: &str, cx: &mut Context<Self>) -> AnyElement {
        let query = query.trim();
        let used: Vec<ChatId> = self
            .session()
            .and_then(|session| session.search.search.tabs.recent_apps.data())
            .into_iter()
            .flatten()
            .copied()
            .filter(|id| self.app_bot(*id).is_some())
            .collect();
        let block = div().id("search-apps").flex().flex_col();
        if query.is_empty() {
            self.apps_idle(block, used, cx).into_any_element()
        } else {
            self.apps_found(block, query, used, cx).into_any_element()
        }
    }

    /// The apps you use (five, then "Show more") and the grossing ones.
    fn apps_idle(
        &self,
        mut block: Stateful<Div>,
        mut used: Vec<ChatId>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let grossing = self.session().map(|s| s.bots.web_apps.grossing.clone());
        let grossing = grossing.unwrap_or_default();
        let top: Vec<ChatId> = grossing
            .data()
            .into_iter()
            .flatten()
            .map(|id| ChatId(*id))
            .filter(|id| self.app_bot(*id).is_some())
            .collect();
        if !used.is_empty() {
            let expanded = self.search_ui.apps_expanded;
            let link = (used.len() > COLLAPSED_APPS).then(|| {
                search_section_link(
                    "search-apps-more",
                    tr(if expanded {
                        keys::Q_CHAT_SHOW_LESS
                    } else {
                        keys::Q_CHAT_SHOW_MORE
                    }),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.search_ui.apps_expanded = !this.search_ui.apps_expanded;
                    cx.notify();
                }))
            });
            if !expanded {
                used.truncate(COLLAPSED_APPS);
            }
            block = block.child(self.app_section(AppList::Used, &used, link, cx));
        }
        if !top.is_empty() {
            return block
                .child(self.app_section(AppList::Grossing, &top, None, cx))
                .child(self.which_apps_line(cx));
        }
        if grossing.error().is_some() {
            return block
                .child(apps_note(
                    tr(keys::Q_MEDIA_COULD_NOT_LOAD_APPS).to_string(),
                    cx,
                ))
                .child(
                    div().flex().justify_center().child(
                        Button::new("search-apps-retry")
                            .label(tr(keys::BOT_DOWNLOAD_RETRY))
                            .secondary()
                            .rounded_full()
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| this.retry_grossing_apps(cx))),
                    ),
                );
        }
        if grossing.data().is_none() || grossing.is_loading() {
            return block.child(crate::ui::scroll_load::waiting_block("search-apps-loading"));
        }
        block.when(used.is_empty(), |block| {
            block.child(apps_note(
                tr(keys::Q_MEDIA_NO_APPS_TO_SHOW_RIGHT).to_string(),
                cx,
            ))
        })
    }

    /// The mini apps a query finds: yours by name, then the public ones.
    fn apps_found(
        &self,
        mut block: Stateful<Div>,
        query: &str,
        mut used: Vec<ChatId>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(search) = self.session().map(|session| &session.search.search) else {
            return block;
        };
        let has_app = |id: &ChatId| self.app_bot(*id).is_some_and(|bot| bot.has_main_web_app);
        let needle = query.to_lowercase();
        used.retain(|id| {
            self.app_bot(*id).is_some_and(|bot| {
                bot.display_name().to_lowercase().contains(&needle)
                    || bot.username.to_lowercase().contains(&needle)
            })
        });
        for id in search.merged_chat_ids() {
            if has_app(&id) && !used.contains(&id) {
                used.push(id);
            }
        }
        let mut found = search.public_only_chat_ids();
        found.retain(|id| has_app(id) && !used.contains(id));
        let status = search.status();
        let nothing = used.is_empty() && found.is_empty();
        if !used.is_empty() {
            block = block.child(self.app_section(AppList::Used, &used, None, cx));
        }
        if !found.is_empty() {
            block = block.child(self.app_section(AppList::Found, &found, None, cx));
        }
        if !nothing {
            return block;
        }
        match status {
            SearchStateView::Idle | SearchStateView::Searching => {
                block.child(crate::ui::scroll_load::waiting_block("search-apps-loading"))
            }
            SearchStateView::Failed => {
                block.child(apps_note(tr(keys::Q_CHAT_SEARCH_FAILED).to_string(), cx))
            }
            SearchStateView::Closed | SearchStateView::Ready | SearchStateView::Empty => block
                .child(apps_note(
                    tr_with(keys::Q_MEDIA_NO_APPS_MATCH, &[("trim", query)]),
                    cx,
                )),
        }
    }

    /// "Which apps are included here? Learn >" under the grossing apps.
    fn which_apps_line(&self, cx: &mut Context<Self>) -> Div {
        let line = marked_link(
            tr(keys::BOT_APPS_WHICH),
            "link",
            tr(keys::BOT_APPS_WHICH_LINK),
        );
        let link: Vec<_> = line.link.into_iter().collect();
        let ink = HighlightStyle {
            color: Some(cx.theme().primary),
            ..Default::default()
        };
        let app = cx.entity().downgrade();
        div()
            .px(px(4.))
            .py(px(8.))
            .text_size(px(13.))
            .text_color(cx.theme().muted_foreground)
            .child(
                InteractiveText::new(
                    "search-apps-which",
                    StyledText::new(line.text).with_highlights(
                        link.iter()
                            .cloned()
                            .map(|range| (range, ink))
                            .collect::<Vec<_>>(),
                    ),
                )
                .on_click(link, move |_, window, cx| {
                    let _ = app.update(cx, |this, cx| this.open_which_apps_box(window, cx));
                }),
            )
    }

    fn open_which_apps_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, cx| {
            let (text, bold, links) = grossing_info();
            let strong = HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            };
            let linked = HighlightStyle {
                color: Some(cx.theme().primary),
                ..Default::default()
            };
            let mut marks: Vec<_> = bold
                .into_iter()
                .map(|range| (range, strong))
                .chain(links.iter().map(|(range, _)| (range.clone(), linked)))
                .collect();
            marks.sort_by_key(|(range, _)| range.start);
            let app = app.clone();
            let (ranges, urls): (Vec<_>, Vec<_>) = links.into_iter().unzip();
            alert
                .title(tr(keys::POPULAR_APPS_INFO_TITLE))
                .child(
                    InteractiveText::new(
                        "search-apps-info",
                        StyledText::new(text).with_highlights(marks),
                    )
                    .on_click(ranges, move |index, _, cx| {
                        if let Some(url) = urls.get(index) {
                            open_link_in(&app, url, cx);
                        }
                    }),
                )
                .ok_text(tr(keys::POPULAR_APPS_INFO_CONFIRM))
        });
    }
}

/// The tab's note, centred like the other tabs' (`search_results`).
fn apps_note(text: String, cx: &App) -> Div {
    div()
        .px(px(8.))
        .py(px(12.))
        .text_center()
        .text_size(px(13.))
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::string_slice, reason = "test code slices known-good literals")]

    #[test]
    fn the_info_text_links_stand_on_their_words() {
        let (text, bold, links) = super::grossing_info();
        let words: Vec<&str> = links
            .iter()
            .map(|(range, _)| &text[range.clone()])
            .collect();
        assert_eq!(words, ["@BotFather", "here"]);
        assert!(bold.iter().all(|range| &text[range.clone()] == "1,000"));
        assert_eq!(bold.len(), 2);
    }
}

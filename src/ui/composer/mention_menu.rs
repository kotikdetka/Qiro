//! The composer's `@` suggestions: group members, recent inline bots and
//! whoever has exactly the name typed.

use crate::ui::app::QiroApp;
use gpui_kit::*;

impl QiroApp {
    /// The composer's `@` suggestions as `(user_id, name, username)`:
    /// group members matching the `@query` being typed, and whoever has
    /// exactly that username.
    pub(in crate::ui) fn mention_menu_items(
        &self,
        cx: &Context<Self>,
    ) -> Vec<(i64, String, String)> {
        let text = self.composer.read(cx).value().to_string();
        let Some((_, query)) = self.mention_trigger(cx) else {
            return Vec::new();
        };
        let Some(session) = self.session() else {
            return Vec::new();
        };
        // A lone "@" in an empty message offers the recent inline bots
        // first (tdesktop `FieldAutocomplete`, `getRecentInlineBots`).
        let mut items: Vec<(i64, String, String)> = Vec::new();
        if text.trim() == "@" {
            items.extend(
                session
                    .recent_inline_bots()
                    .iter()
                    .filter_map(|id| session.user(*id))
                    .filter(|user| !user.username.is_empty())
                    .map(|user| (user.id, user.display_name(), user.username.clone())),
            );
        }
        if let Some(search) = session
            .messages
            .mention_search
            .as_ref()
            .filter(|search| Some(search.chat_id) == session.open_chat_id())
        {
            for user in search.user_ids().iter().filter_map(|id| session.user(*id)) {
                if !items.iter().any(|(id, _, _)| *id == user.id) {
                    items.push((user.id, user.display_name(), user.username.clone()));
                }
            }
        }
        if let Some(user) = self.mentioned_by_name(&query)
            && !items.iter().any(|(id, _, _)| *id == user.id)
        {
            items.insert(0, (user.id, user.display_name(), query));
        }
        items.truncate(8);
        items
    }

    /// The person or bot whose whole `@name` is typed, in any chat. An
    /// inline bot at the start of the field shows its results instead.
    fn mentioned_by_name(&self, name: &str) -> Option<&qiro::telegram::envelope::ParsedUser> {
        if name.is_empty() || self.composer_ui.mention_closed.as_deref() == Some(name) {
            return None;
        }
        if self.chat_ui.inline.is_open()
            && matches!(
                self.inline_bot_for(name),
                Some(qiro::state::InlineBotResolve::Resolved { .. })
            )
        {
            return None;
        }
        self.session()?
            .users
            .values()
            .find(|user| user.has_username(name))
    }

    /// The `@name` token before the caret: its byte range and the name
    /// typed after the `@`. Not over a selection.
    pub(in crate::ui) fn mention_trigger(
        &self,
        cx: &App,
    ) -> Option<(std::ops::Range<usize>, String)> {
        let input = self.composer.read(cx);
        let caret = input.selected_range();
        if !caret.is_empty() {
            return None;
        }
        let text = input.value();
        let token = qiro::composer::mention_trigger(&text, caret.start)?;
        Some((token.range, token.query.to_string()))
    }

    /// Track the `@query` before the caret: search the open group's
    /// members for it, or drop the suggestions when there is none.
    pub(in crate::ui) fn sync_mention_menu(&mut self, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value();
        let query = self.mention_trigger(cx).map(|(_, query)| query);
        self.composer_ui.mention_closed = None;
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let before = live
            .driver
            .session
            .messages
            .mention_search
            .as_ref()
            .map(|s| s.query.clone());
        let _ = live.driver.search_mentions(query.as_deref());
        if text.trim() == "@" {
            let _ = live.driver.maybe_fetch_recent_inline_bots();
        }
        if before != query {
            self.composer_ui.mention_selected = 0;
            self.composer_ui.list_scroll.set_offset(Default::default());
            cx.notify();
        }
    }

    /// Esc / blur: drop the suggestions. True when they were showing.
    pub(in crate::ui) fn close_mention_menu(&mut self, cx: &mut Context<Self>) -> bool {
        let showing = !self.mention_menu_items(cx).is_empty();
        self.composer_ui.mention_closed = self.mention_trigger(cx).map(|(_, query)| query);
        if let Some(live) = self.live.as_mut() {
            live.driver.end_mention_search();
        }
        if showing {
            cx.notify();
        }
        showing
    }

    /// Up/Down through the suggestions (wrapping). True when consumed.
    pub(in crate::ui) fn step_mention_menu(&mut self, delta: i32, cx: &mut Context<Self>) -> bool {
        let rows = self.mention_menu_items(cx).len();
        if rows == 0 {
            return false;
        }
        self.composer_ui.mention_selected =
            (self.composer_ui.mention_selected as i32 + delta).rem_euclid(rows as i32) as usize;
        self.composer_ui
            .list_scroll
            .scroll_to_item(self.composer_ui.mention_selected);
        cx.notify();
        true
    }

    /// Enter / Tab: complete the highlighted suggestion. True when consumed.
    pub(in crate::ui) fn pick_mention_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let items = self.mention_menu_items(cx);
        if items.is_empty() {
            return false;
        }
        let index = self.composer_ui.mention_selected.min(items.len() - 1);
        self.pick_mention_index(index, window, cx);
        true
    }

    pub(in crate::ui) fn pick_mention_index(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((user_id, name, username)) = self.mention_menu_items(cx).into_iter().nth(index)
        else {
            return;
        };
        // A user without a username becomes a mention tag over their first
        // name (codex:composer-input), sent as a mention-name entity.
        let first = self
            .session()
            .and_then(|s| s.user(user_id))
            .map(|user| user.first_name.clone())
            .unwrap_or_default();
        let shown = crate::ui::composer_field::mention_name(&first, &name);
        self.insert_composer_mention(user_id, &shown, &username, window, cx);
        self.composer
            .update(cx, |input, cx| input.focus(window, cx));
        if let Some(live) = self.live.as_mut() {
            live.driver.end_mention_search();
        }
        let completed = self.composer.read(cx).value().to_string();
        self.sync_composer_typing(&completed);
        self.composer_ui.mention_selected = 0;
        cx.notify();
    }
}

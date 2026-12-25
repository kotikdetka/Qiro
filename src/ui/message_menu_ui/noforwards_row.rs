//! Why a protected message can't be copied or forwarded, said on the
//! message menu (`AddSelectRestrictionAction`).
#![deny(clippy::indexing_slicing)]

use super::{MenuRow, info_row, order};
use crate::ui::app::QiroApp;
use qiro::telegram::envelope::{ChatKind, MessageActions};

impl QiroApp {
    pub(in crate::ui) fn menu_noforwards_row(
        &self,
        chat_kind: Option<&ChatKind>,
        is_channel_post: bool,
        actions: Option<MessageActions>,
    ) -> Option<MenuRow> {
        let is_group = matches!(
            chat_kind,
            Some(ChatKind::Supergroup { .. } | ChatKind::BasicGroup { .. })
        );
        // A private chat names the peer, or says it is a bot.
        let peer = match chat_kind {
            Some(ChatKind::Private { user_id }) => self
                .session()
                .map(|s| (s.is_bot_user(user_id.0), s.user(user_id.0))),
            _ => None,
        };
        let is_bot = peer.is_some_and(|(bot, _)| bot);
        let peer_name = peer
            .and_then(|(_, user)| user)
            .map(|user| user.first_name.trim().to_string())
            .filter(|name| !name.is_empty());
        let protected_by_me = actions.map(|a| a.has_protected_content_by_current_user);
        (peer.is_none() || is_bot || protected_by_me.is_some()).then(|| {
            info_row(
                order::SELECT,
                "menu-noforwards",
                None,
                qiro::message_menu::noforwards_text(
                    is_channel_post,
                    is_group && !is_channel_post,
                    is_bot,
                    protected_by_me.unwrap_or(false),
                    peer_name.as_deref(),
                ),
            )
        })
    }
}

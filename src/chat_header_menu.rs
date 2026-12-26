//! Which entries the open chat's header menu (the vertical ellipsis) offers,
//! in Telegram Desktop's order. `Filler::fillHistoryActions` in
//! `window/window_peer_menu.cpp` runs, for the chat history: mute, new topic,
//! info, view as topics, manage, boost, create poll, set wallpaper, discussion,
//! export, report. The profile section adds statistics, auto-delete and gifts.
//! Qiro's own entries (archive, folders, shared media, new window, close
//! secret chat) follow.
#![deny(clippy::indexing_slicing)]

use crate::lang::{keys, tr};
use crate::telegram::envelope::ChatKind;

/// One header-menu entry. The UI maps each to a label and a handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderEntry {
    Mute,
    NewTopic,
    /// `lng_context_view_profile` / `_group` / `_channel`.
    ViewProfile(&'static str),
    /// mokaGram `addMokagramToStart`: jump to the chat's first message.
    ToStart,
    ViewAsTopics,
    /// tdesktop `addManageChat`: the group or channel's Edit box.
    Manage,
    /// tdesktop `addPostStory`: a story of a channel one manages, or one's own.
    PostStory,
    /// `lng_boost_group_button` / `lng_boost_channel_button`.
    Boost(&'static str),
    CreatePoll,
    /// `lng_chat_theme_wallpaper`.
    Wallpaper,
    ViewDiscussion,
    Export,
    /// mokaGram `addMokagramHistory`: the chat's kept deleted messages and
    /// earlier versions.
    KeptHistory,
    /// mokaGram `addMokagramGhost`: read this chat as usual while Ghost
    /// hides reading, or hide it again.
    GhostRead,
    /// `lng_context_translate`: brings back a hidden translate bar.
    Translate,
    Report,
    Archive,
    Folders,
    SharedMedia,
    Statistics,
    /// `lng_channel_earn_title`: the channel's revenue page.
    Monetization,
    AutoDelete,
    ReceivedGifts,
    Gift,
    /// `lng_wallet_profile_send_money`: opens the shared wallet notice.
    SendMoney,
    NewWindow,
    CloseSecretChat,
}

/// What the open chat looks like to the menu.
#[derive(Debug, Clone, Copy)]
pub struct HeaderFacts<'a> {
    pub kind: &'a ChatKind,
    /// The private chat is the user's own (Saved Messages) chat.
    pub is_self: bool,
    pub is_bot: bool,
    pub live: bool,
    /// The composer is shown (the user may post here).
    pub can_post: bool,
    /// `chatPermissions.can_send_polls` is not false.
    pub polls_allowed: bool,
    pub can_be_reported: bool,
    /// `supergroupFullInfo.can_get_statistics`.
    pub can_get_statistics: bool,
    /// `can_get_revenue_statistics` or `can_get_star_revenue_statistics`
    /// (tdesktop `CanViewRevenue` / `CanViewCreditsRevenue`).
    pub can_view_revenue: bool,
    pub exportable: bool,
    /// tdesktop `addTranslate`: the user hid the translate bar of a chat
    /// whose messages are in a language to translate (Premium, "Translate
    /// Entire Chats" on).
    pub can_translate: bool,
    pub has_view_toggle: bool,
    pub can_create_topic: bool,
    pub has_discussion: bool,
    pub auto_delete_ready: bool,
    pub gifts_ok: bool,
    /// The wallet is on and this user has a known public wallet address
    /// (tdesktop `CanOfferSendMoney`; never for bots).
    pub can_send_money: bool,
    pub new_window: bool,
    /// A forum topic is open: mokaGram skips "Go to start" there.
    pub in_topic: bool,
    /// tdesktop `EditPeerInfoBox::Available` for an admin or the owner.
    pub can_manage: bool,
    pub can_post_story: bool,
    /// Deleted messages or earlier versions are kept (`HistoryPrefs`).
    pub keeps_history: bool,
    /// Ghost mode hides read receipts (`GhostPrefs::may_hide_read`).
    pub ghost_hides_read: bool,
    /// A channel's direct messages: tdesktop's `isMonoforum` drops Boost,
    /// statistics and auto-delete.
    pub is_direct_messages: bool,
}

/// tdesktop `canCreatePolls`: users only for oneself and bots, secret chats
/// never, groups and channels by the send permission.
pub fn can_create_poll(facts: &HeaderFacts<'_>) -> bool {
    match facts.kind {
        ChatKind::Private { .. } => facts.is_self || facts.is_bot,
        ChatKind::Secret { .. } | ChatKind::Unknown => false,
        ChatKind::BasicGroup { .. } | ChatKind::Supergroup { .. } => {
            facts.can_post && facts.polls_allowed
        }
    }
}

/// tdesktop `addThemeEdit`: a private chat with another user.
pub fn can_set_wallpaper(facts: &HeaderFacts<'_>) -> bool {
    matches!(facts.kind, ChatKind::Private { .. }) && !facts.is_self
}

pub fn header_entries(facts: &HeaderFacts<'_>) -> Vec<HeaderEntry> {
    let mut out = vec![HeaderEntry::Mute];
    if facts.can_create_topic {
        out.push(HeaderEntry::NewTopic);
    }
    if let Some(label) = crate::chatlist_menu::profile_label(facts.kind, facts.is_self) {
        out.push(HeaderEntry::ViewProfile(label));
    }
    if facts.live && !facts.in_topic {
        out.push(HeaderEntry::ToStart);
    }
    if facts.has_view_toggle {
        out.push(HeaderEntry::ViewAsTopics);
    }
    if facts.can_manage {
        out.push(HeaderEntry::Manage);
    }
    if facts.can_post_story && !facts.in_topic && !facts.is_direct_messages {
        out.push(HeaderEntry::PostStory);
    }
    if let ChatKind::Supergroup { is_channel, .. } = facts.kind
        && !facts.is_direct_messages
    {
        out.push(HeaderEntry::Boost(if *is_channel {
            tr(keys::BOOST_CHANNEL_BUTTON)
        } else {
            tr(keys::BOOST_GROUP_BUTTON)
        }));
    }
    if can_create_poll(facts) {
        out.push(HeaderEntry::CreatePoll);
    }
    if can_set_wallpaper(facts) {
        out.push(HeaderEntry::Wallpaper);
    }
    if facts.has_discussion {
        out.push(HeaderEntry::ViewDiscussion);
    }
    if facts.exportable {
        out.push(HeaderEntry::Export);
    }
    if facts.keeps_history && !facts.in_topic {
        out.push(HeaderEntry::KeptHistory);
    }
    if facts.ghost_hides_read && !facts.in_topic {
        out.push(HeaderEntry::GhostRead);
    }
    if facts.can_translate {
        out.push(HeaderEntry::Translate);
    }
    if facts.can_be_reported {
        out.push(HeaderEntry::Report);
    }
    out.push(HeaderEntry::Archive);
    out.push(HeaderEntry::Folders);
    if facts.live {
        out.push(HeaderEntry::SharedMedia);
    }
    let stats = matches!(facts.kind, ChatKind::Supergroup { .. }) && !facts.is_direct_messages;
    if stats && facts.can_get_statistics {
        out.push(HeaderEntry::Statistics);
    }
    // tdesktop `addViewStatistics`: "Monetization" after the statistics.
    if stats && facts.can_view_revenue {
        out.push(HeaderEntry::Monetization);
    }
    if facts.auto_delete_ready && !facts.is_direct_messages {
        out.push(HeaderEntry::AutoDelete);
    }
    if facts.gifts_ok {
        out.push(HeaderEntry::ReceivedGifts);
    }
    out.push(HeaderEntry::Gift);
    if facts.can_send_money && matches!(facts.kind, ChatKind::Private { .. }) && !facts.is_bot {
        out.push(HeaderEntry::SendMoney);
    }
    if facts.new_window {
        out.push(HeaderEntry::NewWindow);
    }
    if matches!(facts.kind, ChatKind::Secret { .. }) {
        out.push(HeaderEntry::CloseSecretChat);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{
        HeaderEntry as E, HeaderFacts, can_create_poll, can_set_wallpaper, header_entries,
    };
    use crate::ids::UserId;
    use crate::telegram::envelope::ChatKind;

    fn facts(kind: &ChatKind) -> HeaderFacts<'_> {
        HeaderFacts {
            kind,
            is_self: false,
            is_bot: false,
            live: true,
            can_post: true,
            polls_allowed: true,
            can_be_reported: false,
            can_get_statistics: false,
            can_view_revenue: false,
            exportable: false,
            can_translate: false,
            has_view_toggle: false,
            can_create_topic: false,
            has_discussion: false,
            auto_delete_ready: false,
            gifts_ok: false,
            can_send_money: false,
            new_window: false,
            in_topic: false,
            can_manage: false,
            can_post_story: false,
            keeps_history: false,
            ghost_hides_read: false,
            is_direct_messages: false,
        }
    }

    fn user() -> ChatKind {
        ChatKind::Private { user_id: UserId(5) }
    }

    fn supergroup(is_channel: bool) -> ChatKind {
        ChatKind::Supergroup {
            supergroup_id: 9,
            is_channel,
        }
    }

    #[test]
    fn direct_messages_have_no_boost_statistics_or_auto_delete() {
        let group = supergroup(false);
        let mut f = facts(&group);
        f.can_get_statistics = true;
        f.can_view_revenue = true;
        f.auto_delete_ready = true;
        f.is_direct_messages = true;
        let entries = header_entries(&f);
        assert!(!entries.iter().any(|e| matches!(
            e,
            E::Boost(_) | E::Statistics | E::Monetization | E::AutoDelete
        )));
    }

    #[test]
    fn private_chat_gets_wallpaper_but_no_poll_or_boost() {
        let kind = user();
        let entries = header_entries(&facts(&kind));
        assert!(entries.contains(&E::Wallpaper));
        assert!(entries.contains(&E::ViewProfile("View profile")));
        assert!(!entries.contains(&E::CreatePoll));
        assert!(!entries.iter().any(|e| matches!(e, E::Boost(_))));
    }

    #[test]
    fn send_money_follows_gift_for_a_user_with_a_wallet_address() {
        let kind = user();
        let mut f = facts(&kind);
        assert!(!header_entries(&f).contains(&E::SendMoney));
        f.can_send_money = true;
        let entries = header_entries(&f);
        let gift = entries.iter().position(|e| *e == E::Gift);
        let send = entries.iter().position(|e| *e == E::SendMoney);
        assert_eq!(send, gift.map(|at| at + 1));
        f.is_bot = true;
        assert!(!header_entries(&f).contains(&E::SendMoney));
    }

    #[test]
    fn bots_and_saved_messages_can_create_polls() {
        let kind = user();
        let mut f = facts(&kind);
        f.is_bot = true;
        assert!(can_create_poll(&f));
        f.is_bot = false;
        f.is_self = true;
        assert!(can_create_poll(&f));
        assert!(!can_set_wallpaper(&f));
    }

    #[test]
    fn groups_follow_the_poll_permission() {
        let kind = supergroup(false);
        let mut f = facts(&kind);
        assert!(can_create_poll(&f));
        f.polls_allowed = false;
        assert!(!can_create_poll(&f));
        f.polls_allowed = true;
        f.can_post = false;
        assert!(!can_create_poll(&f));
    }

    #[test]
    fn secret_chats_never_get_polls_or_wallpaper() {
        let kind = ChatKind::Secret {
            secret_chat_id: 3,
            user_id: UserId(5),
        };
        let f = facts(&kind);
        assert!(!can_create_poll(&f));
        assert!(!can_set_wallpaper(&f));
        assert!(header_entries(&f).contains(&E::CloseSecretChat));
    }

    #[test]
    fn boost_label_follows_the_supergroup_kind() {
        let channel = supergroup(true);
        let group = supergroup(false);
        assert!(header_entries(&facts(&channel)).contains(&E::Boost("Boost Channel")));
        assert!(header_entries(&facts(&group)).contains(&E::Boost("Boost Group")));
    }

    #[test]
    fn statistics_need_the_server_flag() {
        let kind = supergroup(true);
        let mut f = facts(&kind);
        assert!(!header_entries(&f).contains(&E::Statistics));
        f.can_get_statistics = true;
        assert!(header_entries(&f).contains(&E::Statistics));
        let basic = ChatKind::BasicGroup { basic_group_id: 1 };
        let mut f = facts(&basic);
        f.can_get_statistics = true;
        assert!(!header_entries(&f).contains(&E::Statistics));
    }

    #[test]
    fn monetization_follows_statistics() {
        let kind = supergroup(true);
        let mut f = facts(&kind);
        assert!(!header_entries(&f).contains(&E::Monetization));
        f.can_get_statistics = true;
        f.can_view_revenue = true;
        let entries = header_entries(&f);
        let stats = entries.iter().position(|e| *e == E::Statistics);
        let earn = entries.iter().position(|e| *e == E::Monetization);
        assert!(stats.is_some() && earn.is_some() && stats < earn);
    }

    #[test]
    fn order_follows_tdesktop() {
        let kind = supergroup(false);
        let mut f = facts(&kind);
        f.can_create_topic = true;
        f.has_view_toggle = true;
        f.has_discussion = true;
        f.exportable = true;
        f.can_translate = true;
        f.can_be_reported = true;
        f.can_get_statistics = true;
        f.auto_delete_ready = true;
        f.new_window = true;
        f.can_manage = true;
        f.can_post_story = true;
        f.keeps_history = true;
        assert_eq!(
            header_entries(&f),
            vec![
                E::Mute,
                E::NewTopic,
                E::ViewProfile("View group info"),
                E::ToStart,
                E::ViewAsTopics,
                E::Manage,
                E::PostStory,
                E::Boost("Boost Group"),
                E::CreatePoll,
                E::ViewDiscussion,
                E::Export,
                E::KeptHistory,
                E::Translate,
                E::Report,
                E::Archive,
                E::Folders,
                E::SharedMedia,
                E::Statistics,
                E::AutoDelete,
                E::Gift,
                E::NewWindow,
            ]
        );
    }

    #[test]
    fn ghost_entry_follows_export_while_reads_are_hidden() {
        let kind = user();
        let mut f = facts(&kind);
        f.exportable = true;
        assert!(!header_entries(&f).contains(&E::GhostRead));
        f.ghost_hides_read = true;
        let entries = header_entries(&f);
        let export = entries.iter().position(|e| *e == E::Export);
        let ghost = entries.iter().position(|e| *e == E::GhostRead);
        assert_eq!(ghost, export.map(|at| at + 1));
    }

    #[test]
    fn start_story_and_kept_history_are_not_offered_in_a_topic() {
        let kind = supergroup(false);
        let mut f = facts(&kind);
        assert!(header_entries(&f).contains(&E::ToStart));
        f.in_topic = true;
        f.can_post_story = true;
        f.keeps_history = true;
        let entries = header_entries(&f);
        for entry in [E::ToStart, E::PostStory, E::KeptHistory] {
            assert!(!entries.contains(&entry), "{entry:?}");
        }
    }

    #[test]
    fn report_and_shared_media_follow_their_facts() {
        let kind = user();
        let mut f = facts(&kind);
        f.live = false;
        let entries = header_entries(&f);
        assert!(!entries.contains(&E::Report));
        assert!(!entries.contains(&E::SharedMedia));
        f.can_be_reported = true;
        assert!(header_entries(&f).contains(&E::Report));
    }
}

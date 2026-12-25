//! `tg://settings/<section>/<subsection>`: the row of the settings window a
//! subsection stands for (Telegram Desktop's `deep_links_settings.cpp`).

/// The catalog id (`settings_catalog`) of the row or page behind a
/// `settingsSection*` subsection. A deeper path with no row of its own
/// (`last-seen/never`) goes to its parent's row.
pub(super) fn settings_row(section: &str, subsection: &str) -> Option<&'static str> {
    let mut path = subsection;
    loop {
        if let Some(row) = exact_row(section, path) {
            return Some(row);
        }
        path = path.rsplit_once('/')?.0;
    }
}

fn exact_row(section: &str, path: &str) -> Option<&'static str> {
    Some(match (section, path) {
        ("settingsSectionAppearance", "themes") => "appearance.themes",
        ("settingsSectionAppearance", "themes/create") => "appearance.create_theme",
        ("settingsSectionAppearance", "themes/edit") => "appearance.custom_themes",
        ("settingsSectionAppearance", "wallpapers") => "appearance.wallpaper",
        ("settingsSectionAppearance", "night-mode") => "appearance.night_mode",
        ("settingsSectionAppearance", "auto-night-mode") => "appearance.auto_night",
        ("settingsSectionAppearance", "text-size") => "appearance.text_size",
        ("settingsSectionAppearance", "animations") => "power",
        ("settingsSectionAppearance", "stickers-and-emoji") => "chats.emoji_packs",
        ("settingsSectionAppearance", "stickers-and-emoji/archived") => "chats.archived_stickers",
        ("settingsSectionAppearance", "stickers-and-emoji/emoji/suggest") => "chats.suggest_emoji",
        ("settingsSectionAppearance", "stickers-and-emoji/emoji/quick-reaction") => {
            "chats.quick_reaction"
        }
        ("settingsSectionAppearance", "stickers-and-emoji/suggest-by-emoji") => {
            "chats.sticker_suggestions"
        }
        ("settingsSectionAppearance", "stickers-and-emoji/large-emoji") => "chats.large_emoji",
        ("settingsSectionAskQuestion", _) => "about.ask_question",
        ("settingsSectionFaq", _) => "about.faq",
        ("settingsSectionFeatures", _) => "about.features",
        ("settingsSectionInAppBrowser", _) => "system.open_links",
        ("settingsSectionChatFolders", "create") => "folders.new_folder",
        ("settingsSectionChatFolders", "add-recommended") => "folders.recommended",
        ("settingsSectionChatFolders", "show-tags") => "folders.folder_tags",
        ("settingsSectionChatFolders", "tab-view") => "folders.tabs_view",
        ("settingsSectionDataAndStorage", "storage") => "data.storage_usage",
        ("settingsSectionDataAndStorage", "storage/auto-remove") => "data.clear_older",
        ("settingsSectionDataAndStorage", "storage/clear-cache") => "data.clear_cache",
        ("settingsSectionDataAndStorage", "storage/max-cache") => "data.size_limit",
        ("settingsSectionDataAndStorage", "usage") => "data.network_usage",
        ("settingsSectionDataAndStorage", _) if path.starts_with("auto-download/") => {
            "data.auto_download"
        }
        ("settingsSectionDataAndStorage", "less-data-calls") => "calls.less_data",
        ("settingsSectionDataAndStorage", "open-links") => "system.open_links",
        ("settingsSectionDataAndStorage", "show-18-content") => "privacy.sensitive_content",
        ("settingsSectionDataAndStorage", "proxy") => "connection.proxy_list",
        ("settingsSectionDataAndStorage", "proxy/use-proxy") => "connection.mode",
        ("settingsSectionDataAndStorage", "proxy/add-proxy") => "connection.proxy_add",
        ("settingsSectionDataAndStorage", "proxy/share-list") => "connection.proxy_share_list",
        ("settingsSectionDataAndStorage", "proxy/use-for-calls") => "connection.proxy_for_calls",
        ("settingsSectionDevices", "link-desktop") => "devices.link_device",
        ("settingsSectionDevices", "terminate-sessions") => "devices.terminate_others",
        ("settingsSectionDevices", "auto-terminate") => "devices.terminate_old",
        ("settingsSectionEditProfile", "set-photo" | "profile-photo") => "account.photo",
        ("settingsSectionEditProfile", "first-name") => "account.first_name",
        ("settingsSectionEditProfile", "last-name") => "account.last_name",
        ("settingsSectionEditProfile", "bio") => "account.bio",
        ("settingsSectionEditProfile", "birthday") => "account.birthday",
        ("settingsSectionEditProfile", "username") => "account.username",
        ("settingsSectionEditProfile", "channel") => "account.personal_channel",
        ("settingsSectionEditProfile", "add-account") => "account.add_account",
        ("settingsSectionEditProfile", "log-out") => "account.log_out",
        ("settingsSectionLanguage", "show-button") => "language.translate_button",
        ("settingsSectionLanguage", "translate-chats") => "language.translate_chats",
        ("settingsSectionLanguage", "do-not-translate") => "language.do_not_translate",
        ("settingsSectionNotifications", "accounts") => "notifications.all_accounts",
        ("settingsSectionNotifications", "private-chats" | "groups" | "channels") => {
            "notifications.mute"
        }
        (
            "settingsSectionNotifications",
            "private-chats/preview" | "groups/preview" | "channels/preview",
        ) => "notifications.preview",
        (
            "settingsSectionNotifications",
            "private-chats/sound" | "groups/sound" | "channels/sound",
        ) => "notifications.sound",
        (
            "settingsSectionNotifications",
            "private-chats/add-exception"
            | "private-chats/delete-exceptions"
            | "groups/add-exception"
            | "groups/delete-exceptions"
            | "channels/add-exception"
            | "channels/delete-exceptions",
        ) => "notifications.exceptions",
        ("settingsSectionNotifications", "stories") => "notifications.story_mute",
        ("settingsSectionNotifications", "stories/show-sender") => "notifications.story_poster",
        ("settingsSectionNotifications", "reactions") => "notifications.message_reactions",
        ("settingsSectionNotifications", "reactions/stories") => "notifications.story_reactions",
        ("settingsSectionNotifications", "reactions/show-sender") => {
            "notifications.reaction_sender"
        }
        ("settingsSectionNotifications", "reactions/sound") => "notifications.reaction_sound",
        ("settingsSectionNotifications", "in-app-sounds" | "in-chat-sounds") => {
            "notifications.in_app_sounds"
        }
        ("settingsSectionNotifications", "in-app-preview" | "in-app-popup") => {
            "notifications.desktop"
        }
        ("settingsSectionNotifications", "lock-screen-names") => "notifications.sender_name",
        ("settingsSectionNotifications", "include-muted-chats" | "include-channels") => {
            "notifications.badge_muted"
        }
        ("settingsSectionNotifications", "count-unread-messages") => {
            "notifications.badge_count_messages"
        }
        ("settingsSectionNotifications", "new-contacts") => "notifications.contact_joined",
        ("settingsSectionNotifications", "pinned-messages") => "notifications.pinned",
        ("settingsSectionNotifications", "reset") => "notifications.reset_all",
        ("settingsSectionPowerSaving", "stickers") => "power.stickers_panel",
        ("settingsSectionPowerSaving", "emoji") => "power.emoji_panel",
        ("settingsSectionPowerSaving", "effects" | "particles") => "power.message_effects",
        ("settingsSectionPowerSaving", "background") => "power.wallpaper_rotation",
        ("settingsSectionPowerSaving", "call-animations") => "power.calls",
        ("settingsSectionPowerSaving", "transitions") => "power.interface",
        ("settingsSectionPowerSaving", "gifs") => "chats.autoplay_gifs",
        ("settingsSectionPowerSaving", "videos") => "chats.autoplay_videos",
        ("settingsSectionPowerSaving", _) => "power",
        ("settingsSectionPrivacyAndSecurity", "blocked") => "privacy.blocked",
        ("settingsSectionPrivacyAndSecurity", "active-websites") => "privacy.websites",
        ("settingsSectionPrivacyAndSecurity", "passcode") => "privacy.passcode",
        ("settingsSectionPrivacyAndSecurity", "passcode/auto-lock") => "privacy.auto_lock",
        ("settingsSectionPrivacyAndSecurity", "passcode/face-id" | "passcode/fingerprint") => {
            "privacy.system_unlock"
        }
        ("settingsSectionPrivacyAndSecurity", "2sv" | "login-email") => "privacy.two_step",
        ("settingsSectionPrivacyAndSecurity", "passkey") => "privacy.passkeys",
        ("settingsSectionPrivacyAndSecurity", "auto-delete") => "account.auto_delete",
        ("settingsSectionPrivacyAndSecurity", "phone-number") => "privacy.phone_number",
        ("settingsSectionPrivacyAndSecurity", "last-seen") => "privacy.last_seen",
        ("settingsSectionPrivacyAndSecurity", "last-seen/hide-read-time") => "privacy.read_time",
        ("settingsSectionPrivacyAndSecurity", "profile-photos") => "privacy.profile_photo",
        ("settingsSectionPrivacyAndSecurity", "bio") => "privacy.bio",
        ("settingsSectionPrivacyAndSecurity", "gifts") => "privacy.gifts",
        ("settingsSectionPrivacyAndSecurity", "gifts/show-icon") => "privacy.gift_icon",
        ("settingsSectionPrivacyAndSecurity", "gifts/accepted-types") => "privacy.gift_types",
        ("settingsSectionPrivacyAndSecurity", "birthday") => "privacy.birthdate",
        ("settingsSectionPrivacyAndSecurity", "birthday/add") => "account.birthday",
        ("settingsSectionPrivacyAndSecurity", "saved-music") => "privacy.saved_music",
        ("settingsSectionPrivacyAndSecurity", "forwards") => "privacy.forwarded",
        ("settingsSectionPrivacyAndSecurity", "calls") => "privacy.calls",
        ("settingsSectionPrivacyAndSecurity", "calls/p2p") => "privacy.peer_to_peer",
        ("settingsSectionPrivacyAndSecurity", "voice") => "privacy.voice_messages",
        ("settingsSectionPrivacyAndSecurity", "messages") => "privacy.messages",
        ("settingsSectionPrivacyAndSecurity", "messages/set-price") => "privacy.paid_messages",
        ("settingsSectionPrivacyAndSecurity", "invites") => "privacy.group_invites",
        ("settingsSectionPrivacyAndSecurity", "self-destruct") => "account.account_ttl",
        ("settingsSectionPrivacyAndSecurity", "data-settings/sync-contacts") => {
            "privacy.sync_contacts"
        }
        ("settingsSectionPrivacyAndSecurity", "data-settings/delete-synced") => {
            "privacy.delete_synced_contacts"
        }
        ("settingsSectionPrivacyAndSecurity", "data-settings/suggest-contacts") => {
            "privacy.frequent_contacts"
        }
        ("settingsSectionPrivacyAndSecurity", "data-settings/clear-payment-info") => {
            "privacy.clear_payment"
        }
        ("settingsSectionPrivacyAndSecurity", "archive-and-mute") => "privacy.archive_unknown",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::settings_row;

    /// Every quoted id above names a row that exists.
    #[test]
    fn every_linked_row_is_in_the_settings_catalog() {
        let source = include_str!("settings_rows.rs");
        let table = source.split("#[cfg(test)]").next().unwrap();
        let ids: Vec<&str> = table
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|id| *id == "power" || id.contains('.'))
            .collect();
        assert!(ids.len() > 90);
        for id in ids {
            assert!(crate::settings_catalog::target(id).is_some(), "{id}");
        }
    }

    #[test]
    fn a_deeper_path_goes_to_the_nearest_row() {
        let privacy = "settingsSectionPrivacyAndSecurity";
        assert_eq!(
            settings_row(privacy, "last-seen/never"),
            Some("privacy.last_seen")
        );
        assert_eq!(
            settings_row(privacy, "calls/p2p/always"),
            Some("privacy.peer_to_peer")
        );
        assert_eq!(settings_row(privacy, ""), None);
        assert_eq!(settings_row(privacy, "data-settings"), None);
        assert_eq!(
            settings_row("settingsSectionPowerSaving", ""),
            Some("power")
        );
        assert_eq!(settings_row("settingsSectionFaq", ""), Some("about.faq"));
    }
}

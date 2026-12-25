//! The tab a profile opens on (`main_profile_tab` of a person's or a
//! channel's full info).
use super::*;
use crate::profile_tab::ProfileTab;

impl Session {
    /// The tab `chat_id`'s profile opens on, when its owner chose one.
    pub fn main_profile_tab(&self, chat_id: ChatId) -> Option<ProfileTab> {
        match self.private_chat_user_id(chat_id) {
            Some(user_id) => self.user_full_info(user_id)?.extras.main_profile_tab,
            None => {
                self.supergroup_full_info(self.chat_supergroup(chat_id)?)?
                    .profile
                    .main_profile_tab
            }
        }
    }

    /// The shared-media tab a profile's gallery opens on: its main profile
    /// tab, else Media.
    pub fn main_profile_gallery_tab(&self, chat_id: ChatId) -> SharedMediaTab {
        self.main_profile_tab(chat_id)
            .and_then(|tab| tab.shared_media_tab())
            .unwrap_or_default()
    }

    /// Whether you may make `tab` the main one (`TabsHost::canSetMainTab`):
    /// any tab of a channel whose info you edit, Posts or Gifts of your own
    /// profile.
    pub fn can_set_main_profile_tab(&self, chat_id: ChatId, tab: ProfileTab) -> bool {
        if self.my_user_id == Some(chat_id.0) {
            return matches!(tab, ProfileTab::Posts | ProfileTab::Gifts);
        }
        self.chats
            .get(&chat_id.0)
            .is_some_and(|chat| chat.kind.is_channel())
            && self.chat_can_change_info(chat_id)
    }
}

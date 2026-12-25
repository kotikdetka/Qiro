//! Connect driver: choose the tab a profile opens on.
use super::*;
use crate::ids::{ChatId, RequestId};
use crate::profile_tab::ProfileTab;
use crate::state::RequestPurpose;
use crate::telegram::requests::{set_main_profile_tab, set_supergroup_main_profile_tab};

impl<S: JsonSender> ConnectDriver<S> {
    /// Your own tab, or a channel's (`TabsHost::setMainTab`). Refused where
    /// [`Session::can_set_main_profile_tab`] says no. The new value arrives
    /// with the full info update.
    pub fn set_main_profile_tab(
        &mut self,
        chat_id: ChatId,
        tab: ProfileTab,
    ) -> Result<RequestId, ConnectSendError> {
        if !self.chats_path_active() || !self.session.can_set_main_profile_tab(chat_id, tab) {
            return Err(ConnectSendError::InvalidRequest);
        }
        let channel = self.session.chat_supergroup(chat_id);
        let extra = self
            .session
            .request(RequestPurpose::SetMainProfileTab, Some(chat_id));
        let json = match channel {
            Some(channel) => set_supergroup_main_profile_tab(extra, channel, tab),
            None => set_main_profile_tab(extra, tab),
        };
        self.send_json_request(extra, &json)
    }
}

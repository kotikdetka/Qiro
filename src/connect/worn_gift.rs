//! Connect driver: the collectible worn as an emoji status
//! (`crate::premium_hub::worn_gift`). Sends only the read `getUpgradedGift`.
use super::*;
use crate::ids::RequestId;
use crate::premium_hub::worn_gift::WornGiftLookup;
use crate::state::RequestPurpose;
use crate::telegram::requests_payments::get_marketplace_gift;

impl<S: JsonSender> ConnectDriver<S> {
    /// Asks for the gift `name`; its box opens with the answer. A later
    /// click replaces the lookup, so an older answer is dropped.
    pub fn request_worn_gift(&mut self, name: &str) -> Result<RequestId, ConnectSendError> {
        if name.is_empty() || !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let extra = self.session.request(RequestPurpose::GetWornGift, None);
        self.session.payments.hub.worn_gift = WornGiftLookup::Loading(extra);
        if let Err(err) = self.send_json_request(extra, &get_marketplace_gift(extra, name)) {
            self.session.payments.hub.worn_gift = WornGiftLookup::Idle;
            return Err(err);
        }
        Ok(extra)
    }
}

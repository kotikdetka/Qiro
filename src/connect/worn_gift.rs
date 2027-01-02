//! Connect driver: the collectible worn as an emoji status
//! (`crate::premium_hub::worn_gift`) and the gift of a chat message. Sends
//! only the reads `getUpgradedGift` and `getReceivedGift`.
use super::*;
use crate::ids::RequestId;
use crate::premium_hub::ReceivedGift;
use crate::premium_hub::lists::{GiftsFrom, ReceivedGifts};
use crate::premium_hub::worn_gift::WornGiftLookup;
use crate::state::RequestPurpose;
use crate::telegram::envelope::MessageSender;
use crate::telegram::requests_gifts::get_received_gift;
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

    /// The View button of a gift message: `gift` is what the message says.
    /// A gift without an id (sent to someone else) shows at once; the rest
    /// open with the server's answer, a later click replacing an earlier.
    pub fn request_message_gift(&mut self, gift: Box<ReceivedGift>) {
        if gift.receiver.is_some() && gift.receiver == self.own_sender() {
            // Prices of the owner's actions.
            self.ensure_gift_limits();
        }
        if gift.id.is_empty() || !self.chats_path_active() {
            self.session.show_message_gift(gift);
            return;
        }
        let extra = self.session.request(RequestPurpose::GetMessageGift, None);
        let json = get_received_gift(extra, &gift.id);
        self.session.payments.hub.worn_gift = WornGiftLookup::Message {
            request: extra,
            gift,
        };
        if self.send_json_request(extra, &json).is_err() {
            self.session.message_gift_answered(extra, None);
        }
    }

    /// The box of the account's own gift `id` from its profile's Gifts tab,
    /// whose tiles are `rows`.
    pub fn open_own_gift(&mut self, rows: Vec<ReceivedGift>, id: String) -> bool {
        let Some(me) = self.own_sender().filter(|_| !id.is_empty()) else {
            return false;
        };
        self.ensure_gift_limits();
        let received = &mut self.session.payments.hub.received;
        *received = ReceivedGifts::one_gift(GiftsFrom::Profile, me, rows, id, received.op);
        true
    }

    pub(super) fn own_sender(&self) -> Option<MessageSender> {
        self.session
            .my_user_id
            .map(|user_id| MessageSender::User { user_id })
    }
}

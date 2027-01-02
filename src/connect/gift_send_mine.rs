//! The "My" tab of the send-gift dialog: the viewer's own collectibles, page
//! by page, and giving one of them to the dialog's recipient (tdesktop
//! `boxes/star_gift_box.cpp`, `MyGiftsDescriptor`).
use super::*;
use crate::gift_manage::{GiftTab, OwnCollectiblesPage, SendStep, TransferGate};
use crate::ids::RequestId;
use crate::local_time::now_unix;
use crate::premium_hub::lists::GiftFilter;
use crate::state::{PaymentsPurpose, RequestPurpose};
use crate::telegram::requests_gifts as rq;

const PAGE: i32 = 50;

impl<S: JsonSender> ConnectDriver<S> {
    pub(super) fn ask_my_collectibles(&mut self, offset: &str) {
        let Some(me) = self.own_sender() else {
            return;
        };
        let extra = self.session.request(
            RequestPurpose::Payments(PaymentsPurpose::GetMyCollectibles),
            None,
        );
        let json = rq::get_received_gifts_in(extra, me, 0, GiftFilter::only_unique(), offset, PAGE);
        let sent = self.send_json_request(extra, &json).is_ok();
        if let Some(mine) = self.session.payments.gifts_manage.send.mine_mut() {
            mine.next = if sent {
                OwnCollectiblesPage::Asking(extra)
            } else {
                OwnCollectiblesPage::End
            };
        }
    }

    /// The next page, while the "My" tab is on screen.
    pub fn load_my_collectibles(&mut self) {
        let send = &mut self.session.payments.gifts_manage.send;
        if send.tab() != GiftTab::My {
            return;
        }
        if let Some(OwnCollectiblesPage::At(offset)) = send.mine_mut().map(|mine| mine.next.clone())
        {
            self.ask_my_collectibles(&offset);
        }
    }

    /// `transferGift` of an own collectible to the dialog's recipient, for
    /// the price its confirmation named.
    pub fn give_my_collectible(&mut self, id: &str) -> Result<RequestId, ConnectSendError> {
        let send = &self.session.payments.gifts_manage.send;
        let gate = send
            .mine()
            .iter()
            .find(|gift| gift.id == id)
            .map(|gift| gift.transfer_gate(true, now_unix()));
        let (Some(recipient), Some(TransferGate::Ready { star_count })) = (send.recipient(), gate)
        else {
            return Err(ConnectSendError::InvalidRequest);
        };
        let to = recipient.sender;
        if !self.chats_path_active()
            || !send.is_open()
            || send.sending()
            || !self.can_pay(star_count)
        {
            return Err(ConnectSendError::InvalidRequest);
        }
        let extra = self
            .session
            .request_for_subject(RequestPurpose::Payments(PaymentsPurpose::SendStarGift), id);
        self.send_json_request(extra, &rq::transfer_gift(extra, id, to, star_count))?;
        self.session
            .payments
            .gifts_manage
            .send
            .set_step(SendStep::Sending(extra));
        Ok(extra)
    }
}

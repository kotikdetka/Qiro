//! Reducer for received-gift management and the send-gift dialog
//! (`crate::gift_manage`). Nothing here is optimistic: a success marks the
//! lists stale and the connect driver refetches them from the server.
use crate::earn::EarnErrorHint;
use crate::gift_manage::{
    ExportError, ExportSend, GiftEvent, GiftListFetch, GiftManagePayload, GiftManageState,
    OwnCollectiblesPage, ProbeOutcome, SendStage, SendStep, TransferStage,
};
use crate::lang::{keys, tr, tr_with};
use crate::state::*;
use crate::telegram::envelope::ParsedFile;

impl Session {
    /// A `getOption` answer for one of the gift limits.
    pub(crate) fn apply_gift_option(&mut self, value: i64, pending: Option<&PendingRequest>) {
        if let Some(RequestPurpose::Payments(PaymentsPurpose::GetGiftOption(option))) =
            pending.map(|p| p.purpose)
        {
            self.payments.gifts_manage.limits.set(option, value);
            self.payments
                .gifts_manage
                .limits_ask
                .settle(pending.map(|p| p.id));
        }
    }

    pub(crate) fn apply_gift_manage(
        &mut self,
        payload: GiftManagePayload,
        pending: Option<&PendingRequest>,
    ) {
        let Some(RequestPurpose::Payments(purpose)) = pending.map(|p| p.purpose) else {
            return;
        };
        match (payload, purpose) {
            (
                GiftManagePayload::Collections(list),
                PaymentsPurpose::GetGiftCollections { owner },
            ) => {
                if self.payments.hub.received.owner != Some(owner)
                    || !self
                        .payments
                        .gifts_manage
                        .collections_fetch
                        .waits_for(pending.map(|p| p.id))
                {
                    return;
                }
                let files: Vec<ParsedFile> =
                    list.iter().flat_map(|c| c.files.iter().cloned()).collect();
                self.remember_files(&files);
                let manage = &mut self.payments.gifts_manage;
                manage
                    .collections_fetch
                    .answered(pending.map(|p| p.id), list);
                if manage.active_collection != 0
                    && manage.collection(manage.active_collection).is_none()
                {
                    manage.active_collection = 0;
                    self.payments.hub.received.op.mark_stale();
                }
            }
            (
                GiftManagePayload::Collection(created),
                PaymentsPurpose::CreateGiftCollection { owner },
            ) => {
                let received = &mut self.payments.hub.received;
                if let Some(created) = created.filter(|_| received.owner == Some(owner)) {
                    let manage = &mut self.payments.gifts_manage;
                    manage.active_collection = created.id;
                    manage.collections_fetch.add(created);
                    manage.collections_fetch.mark_stale();
                    received.restart();
                }
                received.op.changed(pending.map(|p| p.id));
            }
            (
                GiftManagePayload::Collection(_),
                PaymentsPurpose::ChangeGiftCollection | PaymentsPurpose::ReorderGiftCollectionGifts,
            ) => {
                self.payments.gifts_manage.collections_fetch.mark_stale();
                self.payments.hub.received.op.changed(pending.map(|p| p.id));
                self.payments.hub.received.notice = None;
            }
            (GiftManagePayload::Upgraded(summary), PaymentsPurpose::UpgradeGift) => {
                let hub = &mut self.payments.hub;
                hub.received.op.changed(pending.map(|p| p.id));
                hub.received.notice = None;
                hub.received.view.select(None);
                hub.stars.page.invalidate();
                let manage = &mut self.payments.gifts_manage;
                manage.note = Some(if summary.title.is_empty() {
                    tr(keys::Q_CORE_GIFT_UPGRADED).to_string()
                } else {
                    tr_with(
                        keys::Q_CORE_UPGRADED_TO,
                        &[
                            ("title", &summary.title.to_string()),
                            ("number", &summary.number.to_string()),
                        ],
                    )
                });
            }
            (GiftManagePayload::Available(gifts), PaymentsPurpose::GetAvailableGifts) => {
                let files: Vec<ParsedFile> =
                    gifts.iter().flat_map(|g| g.files.iter().cloned()).collect();
                self.remember_files(&files);
                let send = &mut self.payments.gifts_manage.send;
                if !send.asked_gifts(pending) {
                    return;
                }
                send.set_gifts_fetch(GiftListFetch::Answered(gifts));
            }
            (
                GiftManagePayload::PremiumOptions(options),
                PaymentsPurpose::GetPremiumGiftOptions,
            ) => {
                let files: Vec<ParsedFile> = options
                    .iter()
                    .flat_map(|option| option.files.iter().cloned())
                    .collect();
                self.remember_files(&files);
                let send = &mut self.payments.gifts_manage.send;
                if !send.asked_premium(pending) {
                    return;
                }
                send.set_premium_fetch(GiftListFetch::Answered(options));
            }
            (GiftManagePayload::CanSend(reason), PaymentsPurpose::CanSendGift) => {
                let manage = &mut self.payments.gifts_manage;
                if manage.send.checked(pending, reason.is_none())
                    && let Some(reason) = reason
                {
                    manage.events.push(GiftEvent::Locked(reason));
                }
            }
            (
                GiftManagePayload::TemporaryPassword { has_password },
                PaymentsPurpose::GiftExportTempPassword,
            ) => self.apply_gift_export_temp_password(has_password, pending.map(|p| p.id)),
            _ => {}
        }
    }

    /// An `ok` for one of the gift management requests.
    pub(crate) fn apply_gift_manage_ok(&mut self, pending: Option<&PendingRequest>) {
        let Some(RequestPurpose::Payments(purpose)) = pending.map(|p| p.purpose) else {
            return;
        };
        let request = pending.map(|p| p.id);
        let hub = &mut self.payments.hub;
        let manage = &mut self.payments.gifts_manage;
        match purpose {
            PaymentsPurpose::SetPinnedGifts => {
                hub.received.op.changed(pending.map(|p| p.id));
                hub.received.notice = None;
                manage.note = Some(tr(keys::Q_CORE_PINNED_GIFTS_UPDATED).into());
            }
            PaymentsPurpose::TransferGift => {
                hub.received.op.changed(pending.map(|p| p.id));
                hub.received.notice = None;
                hub.stars.page.invalidate();
                // tdesktop `ShowGiftTransferredToast`, then the recipient's
                // chat (`showPeerHistory`). Only the picker that sent this
                // transfer closes and names its recipient; another flow
                // open by now stays.
                let sent_by = match (manage.transfer(), pending.map(|p| p.id)) {
                    (Some(picker), Some(request)) => picker
                        .transferred_by(request)
                        .map(|done| (done, picker.id.clone())),
                    _ => None,
                };
                if let Some((done, gift_id)) = sent_by {
                    manage.events.push(GiftEvent::Transferred(done));
                    manage.flow = None;
                    hub.received.view.close_if_selected(Some(gift_id.as_str()));
                }
                manage.note = Some(tr(keys::Q_CORE_GIFT_TRANSFERRED).into());
            }
            PaymentsPurpose::SetGiftResalePrice => {
                hub.received.op.changed(pending.map(|p| p.id));
                hub.received.notice = None;
                hub.received
                    .view
                    .close_form_answered_by(pending.map(|p| p.id));
                manage.note = Some(tr(keys::Q_CORE_RESALE_PRICE_UPDATED).into());
            }
            PaymentsPurpose::DeleteGiftCollection { id } => {
                if manage.active_collection == id {
                    manage.active_collection = 0;
                    hub.received.restart();
                }
                hub.received.op.changed(pending.map(|p| p.id));
                hub.received.notice = None;
                manage.collections_fetch.mark_stale();
                manage.note = Some(tr(keys::Q_CORE_COLLECTION_DELETED).into());
            }
            PaymentsPurpose::ReorderGiftCollections => {
                hub.received.op.changed(request);
                hub.received.notice = None;
                manage.collections_fetch.mark_stale();
            }
            PaymentsPurpose::DropGiftDetails => {
                hub.received.op.changed(request);
                hub.received.notice = None;
                hub.stars.page.invalidate();
                let id = pending.and_then(|p| p.subject_id());
                if let Some(gift) = hub
                    .received
                    .rows
                    .iter_mut()
                    .find(|gift| Some(gift.id.as_str()) == id)
                {
                    gift.manage.original = None;
                    manage.note = Some(tr_with(
                        keys::GIFT_UNIQUE_INFO_REMOVED,
                        &[("name", &gift.headline())],
                    ));
                }
            }
            PaymentsPurpose::BuyGiftUpgrade => {
                hub.stars.page.invalidate();
                self.finish_gifted_upgrade(pending);
            }
            PaymentsPurpose::DeleteGift => self.finish_gift_delete(
                pending.and_then(|p| p.subject_id().map(str::to_owned)),
                request,
            ),
            PaymentsPurpose::SendStarGift => {
                // Stars were spent whichever dialog asked.
                hub.stars.page.invalidate();
                // An own collectible was given away: it left the profile.
                if let Some(given) = pending.and_then(|p| p.subject_id()) {
                    let before = hub.received.rows.len();
                    hub.received.rows.retain(|gift| gift.id != given);
                    if hub.received.rows.len() < before {
                        hub.received.total = hub.received.total.saturating_sub(1);
                    }
                    manage.collections_fetch.mark_stale();
                }
                let ours = manage.send.waits_for(pending);
                if ours {
                    if let (Some(SendStep::Sending(_)), Some(recipient)) =
                        (manage.send.step(), manage.send.recipient().cloned())
                    {
                        manage.events.push(GiftEvent::Sent(recipient));
                    }
                    manage.send.stage = SendStage::Closed;
                }
                self.payments.notices.push(PaymentNotice::new(
                    NoticeKind::Info,
                    crate::lang::tr(crate::lang::keys::Q_MONEY_GIFT_SENT),
                ));
            }
            _ => {}
        }
    }

    /// A page of the "My" tab's collectibles, for the box that asked.
    pub(crate) fn apply_my_collectibles(
        &mut self,
        page: crate::premium_hub::GiftsPage,
        request: RequestId,
    ) {
        let Some(mine) = self.payments.gifts_manage.send.mine_mut() else {
            return;
        };
        if mine.next != OwnCollectiblesPage::Asking(request) {
            return;
        }
        mine.next = if page.next_offset.is_empty() {
            OwnCollectiblesPage::End
        } else {
            OwnCollectiblesPage::At(page.next_offset)
        };
        let files: Vec<_> = page
            .gifts
            .iter()
            .flat_map(|gift| gift.gift.files.iter().cloned())
            .collect();
        mine.items.extend(
            page.gifts
                .into_iter()
                .filter(|gift| gift.gift.collectible.is_some() && !gift.id.is_empty()),
        );
        self.remember_files(&files);
    }

    /// Whether the open gifts list is one the viewer may delete from:
    /// their own, or a channel they created (tdesktop `canTransferGifts`).
    pub fn gifts_deletable(&self) -> bool {
        let hub = &self.payments.hub;
        match hub.received.owner {
            Some(crate::telegram::envelope::MessageSender::Chat { chat_id }) => {
                self.chats.get(&chat_id).is_some_and(|chat| {
                    chat.is_channel()
                        && chat.member_status()
                            == Some(crate::telegram::envelope::ChannelMemberStatus::Creator)
                })
            }
            _ => hub.gifts_are_mine(self.my_user_id),
        }
    }

    /// `getReceivedGift` answered (or failed) for the View button of a gift
    /// message: its box opens with the gift, or with what the message says.
    pub(crate) fn message_gift_answered(
        &mut self,
        request: RequestId,
        found: Option<Box<crate::premium_hub::ReceivedGift>>,
    ) {
        let Some(mut told) = self.payments.hub.worn_gift.take_message(request) else {
            return;
        };
        match found {
            Some(mut gift) => {
                gift.receiver = told.receiver;
                self.show_message_gift(gift);
            }
            None => {
                // Nothing the server does not know can be managed.
                told.id.clear();
                self.show_message_gift(told);
            }
        }
    }

    /// The box of a message's gift: with the owner's actions for a gift of
    /// the account's own, as it is for any other.
    pub fn show_message_gift(&mut self, gift: Box<crate::premium_hub::ReceivedGift>) {
        self.remember_files(&gift.gift.files);
        let me = self
            .my_user_id
            .map(|user_id| MessageSender::User { user_id });
        let hub = &mut self.payments.hub;
        match me.filter(|_| gift.receiver == me && !gift.id.is_empty()) {
            Some(me) => {
                let id = gift.id.clone();
                hub.received = crate::premium_hub::ReceivedGifts::one_gift(
                    crate::premium_hub::lists::GiftsFrom::Message,
                    me,
                    vec![*gift],
                    id,
                    hub.received.op,
                );
            }
            None => hub.worn_gift = crate::premium_hub::worn_gift::WornGiftLookup::Open(gift),
        }
    }

    /// `deleteGift` succeeded. tdesktop `DeleteStarGift`:
    /// `notifyGiftUpdate(Delete)` drops the gift from the grid and the
    /// box, then the toast.
    pub fn finish_gift_delete(&mut self, gift_id: Option<String>, request: Option<RequestId>) {
        let hub = &mut self.payments.hub;
        let manage = &mut self.payments.gifts_manage;
        hub.received.op.changed(request);
        hub.received.notice = None;
        if let Some(id) = gift_id {
            let before = hub.received.rows.len();
            hub.received.rows.retain(|g| g.id != id);
            if hub.received.rows.len() < before {
                hub.received.total = hub.received.total.saturating_sub(1);
            }
            hub.received.view.close_if_selected(Some(id.as_str()));
        }
        manage.collections_fetch.mark_stale();
        manage.events.push(GiftEvent::Deleted);
    }

    /// The `httpUrl` of `getGiftMintingUrl`: tdesktop opens it
    /// and closes the picker (`ExportOnBlockchain`).
    pub(crate) fn apply_gift_export_url(&mut self, url: String, request: Option<RequestId>) {
        let manage = &mut self.payments.gifts_manage;
        if !manage
            .transfer()
            .is_some_and(|picker| picker.export_waits_for(request))
        {
            return;
        }
        manage.flow = None;
        if !url.is_empty() {
            manage.events.push(GiftEvent::ExportUrl(url));
        }
    }

    /// The temporary password for "Send via Blockchain" exists: the driver
    /// asks for the URL next. Without one (TDLib should not answer that
    /// way) the box says the server failed.
    fn apply_gift_export_temp_password(&mut self, has_password: bool, request: Option<RequestId>) {
        let manage = &mut self.payments.gifts_manage;
        if !manage
            .transfer()
            .is_some_and(|picker| picker.export_waits_for(request))
        {
            return;
        }
        if has_password {
            if let Some(picker) = manage.transfer_mut() {
                picker.stage = TransferStage::Password {
                    send: ExportSend::Unlocked,
                    error: None,
                };
            }
        } else if let Some(picker) = manage.transfer_mut() {
            picker.stage = TransferStage::Password {
                send: ExportSend::Idle,
                error: Some(ExportError::ServerError),
            };
        }
        manage.password_ready();
    }

    /// The password-less probe returned a URL. It is never opened: the
    /// password box opens as after any other answer.
    pub(crate) fn apply_gift_export_probe_answer(&mut self, request: Option<RequestId>) {
        if let Some(picker) = self.payments.gifts_manage.transfer_mut() {
            picker.probe_answered(request);
        }
        self.payments.gifts_manage.password_ready();
    }

    /// A fresh `passwordState` arrived: the export step routes on it, since
    /// TDLib answers the empty-password probe itself.
    pub(crate) fn route_gift_export_on_password(&mut self, has_password: bool) {
        if let Some(picker) = self.payments.gifts_manage.transfer_mut() {
            picker.password_state_known(has_password);
        }
    }

    /// tdesktop `ExportOnBlockchain`'s probe failure: `PrePasswordErrorBox`
    /// or the password box.
    fn apply_gift_export_probe_error(&mut self, err: &TdError, request: Option<RequestId>) {
        let outcome = match err.earn_hint {
            Some(EarnErrorHint::PasswordMissing) => ProbeOutcome::NoPassword,
            Some(EarnErrorHint::TooFresh) => ProbeOutcome::TooFresh,
            _ => ProbeOutcome::Other,
        };
        // Only a state that is not being reloaded counts; the reload sent
        // with the probe routes when it lands.
        let has_password = (!self.auth_state.password_state_loading())
            .then(|| self.auth_state.password_state.get().map(|s| s.has_password))
            .flatten();
        if let Some(picker) = self.payments.gifts_manage.transfer_mut() {
            picker.probe_failed(request, outcome, has_password);
        }
        self.payments.gifts_manage.password_ready();
    }

    /// tdesktop `ExportOnBlockchain`'s failures: the password box shows a
    /// wrong password, a changed password, an expired check or a flood
    /// wait under the field (`handleCustomCheckError`); a missing or too
    /// fresh password opens the security check (`PrePasswordErrorBox`);
    /// anything else, which tdesktop toasts, also shows under the field so
    /// it is not hidden behind the picker.
    fn apply_gift_export_error(
        manage: &mut GiftManageState,
        err: &TdError,
        reason: &str,
        request: Option<RequestId>,
    ) {
        if !manage
            .transfer()
            .is_some_and(|picker| picker.export_waits_for(request))
        {
            return;
        }
        let stage = match password_check_failure(err, reason) {
            PasswordCheckFailure::Field(error) => TransferStage::Password {
                send: ExportSend::Idle,
                error: Some(error),
            },
            PasswordCheckFailure::SecurityCheck { later } => TransferStage::SecurityCheck { later },
        };
        if let Some(picker) = manage.transfer_mut() {
            picker.stage = stage;
        }
        manage.password_ready();
    }

    /// Someone else's gift can now be upgraded by them: say so, and take the
    /// offer to pay away from every place that shows the gift.
    fn finish_gifted_upgrade(&mut self, pending: Option<&PendingRequest>) {
        use crate::telegram::envelope::MessageSender;
        let Some(chat) = pending.and_then(|p| p.chat_id) else {
            return;
        };
        let (owner, about) = if chat.0 > 0 {
            let owner = MessageSender::User { user_id: chat.0 };
            (owner, keys::GIFT_UPGRADE_GIFTED_ABOUT)
        } else {
            let owner = MessageSender::Chat { chat_id: chat.0 };
            (owner, keys::GIFT_UPGRADE_GIFTED_ABOUT_CHANNEL)
        };
        let name = self.sender_label(owner);
        self.payments.notices.push(PaymentNotice::new(
            NoticeKind::Info,
            format!(
                "{}. {}",
                tr(keys::GIFT_UPGRADE_GIFTED_TITLE),
                tr_with(about, &[("name", &name)])
            ),
        ));
        let Some(hash) = pending.and_then(|p| p.subject_id()) else {
            return;
        };
        let tiles = self
            .media
            .shared_media
            .tab_state(SharedMediaTab::Gifts)
            .items
            .iter_mut()
            .filter_map(|item| match &mut item.visual {
                SharedMediaVisual::Gift(gift) => Some(gift.as_mut()),
                _ => None,
            });
        for gift in self.payments.hub.received.rows.iter_mut().chain(tiles) {
            if gift.manage.prepaid_upgrade_hash == hash {
                gift.manage.prepaid_upgrade_hash.clear();
            }
        }
    }

    /// The channel whose open gifts list has "Notify About New Gifts":
    /// one you post in.
    pub fn gift_notifications_chat(&self) -> Option<ChatId> {
        match self.payments.hub.received.owner? {
            crate::telegram::envelope::MessageSender::Chat { chat_id } => self
                .chats
                .get(&chat_id)
                .is_some_and(|chat| chat.is_channel() && chat.can_post())
                .then_some(ChatId(chat_id)),
            _ => None,
        }
    }

    /// A failed gift management request: release the lock and say why.
    pub(crate) fn apply_gift_manage_error(
        &mut self,
        err: &TdError,
        purpose: PaymentsPurpose,
        pending: Option<&PendingRequest>,
    ) {
        let reason = error_reason(err);
        let manage = &mut self.payments.gifts_manage;
        self.payments
            .hub
            .received
            .view
            .form_refused(pending.map(|p| p.id));
        match purpose {
            PaymentsPurpose::GetGiftOption(_) => manage.limits_ask.fail(pending.map(|p| p.id)),
            PaymentsPurpose::GetGiftCollections { owner } => {
                if self.payments.hub.received.owner == Some(owner) {
                    manage.collections_fetch.failed(pending.map(|p| p.id));
                }
            }
            PaymentsPurpose::GetAvailableGifts if !manage.send.asked_gifts(pending) => {}
            PaymentsPurpose::GetPremiumGiftOptions if !manage.send.asked_premium(pending) => {}
            PaymentsPurpose::GetAvailableGifts => {
                manage.send.set_gifts_fetch(GiftListFetch::Failed(tr_with(
                    keys::Q_CORE_COULDNT_LOAD_THE_GIFTS,
                    &[("reason", &reason.to_string())],
                )));
            }
            PaymentsPurpose::GetPremiumGiftOptions => {
                manage.send.set_premium_fetch(GiftListFetch::Failed(tr_with(
                    keys::Q_CORE_COULDNT_LOAD_THE_PREMIUM_OPTIONS,
                    &[("reason", &reason.to_string())],
                )));
            }
            PaymentsPurpose::TransferGift => {
                if let (Some(picker), Some(request)) =
                    (manage.transfer_mut(), pending.map(|p| p.id))
                {
                    picker.transfer_failed(
                        request,
                        tr_with(
                            keys::Q_CORE_COULDNT_TRANSFER_THE_GIFT,
                            &[("reason", &reason.to_string())],
                        ),
                    );
                }
                self.payments.hub.received.op.failed(pending.map(|p| p.id));
            }
            PaymentsPurpose::DeleteGift => {
                self.payments.hub.received.op.failed(pending.map(|p| p.id));
                manage.note = Some(tr_with(
                    keys::Q_MONEY_COULD_NOT_DELETE_THE_GIFT,
                    &[("reason", &reason)],
                ));
            }
            // Its box is closed by now, and no list is locked for it.
            PaymentsPurpose::BuyGiftUpgrade => self.payments.notify(
                NoticeKind::Error,
                tr_with(
                    keys::Q_CORE_COULDNT_UPDATE_THE_GIFT_2,
                    &[("reason", &reason.to_string())],
                ),
            ),
            PaymentsPurpose::GiftExportTempPassword | PaymentsPurpose::GiftExportUrl => {
                Self::apply_gift_export_error(manage, err, &reason, pending.map(|p| p.id))
            }
            PaymentsPurpose::GiftExportProbe => {
                self.apply_gift_export_probe_error(err, pending.map(|p| p.id))
            }
            PaymentsPurpose::CanSendGift => {
                if manage.send.checked(pending, false) {
                    manage.send.set_step(SendStep::Failed(tr_with(
                        keys::Q_CORE_COULDNT_SEND_THE_GIFT_THE_GIFT_MAY,
                        &[("reason", &reason.to_string())],
                    )));
                }
            }
            PaymentsPurpose::GetMyCollectibles => {
                if let Some(mine) = manage.send.mine_mut()
                    && pending.is_some_and(|p| mine.next == OwnCollectiblesPage::Asking(p.id))
                {
                    mine.next = OwnCollectiblesPage::End;
                }
            }
            PaymentsPurpose::SendStarGift => {
                let ours = manage.send.waits_for(pending);
                let shown = ours && matches!(manage.send.step(), Some(SendStep::Sending(_)));
                if ours && !shown {
                    manage.send.stage = SendStage::Closed;
                }
                let text = tr_with(
                    keys::Q_CORE_COULDNT_SEND_THE_GIFT_THE_GIFT_MAY,
                    &[("reason", &reason.to_string())],
                );
                if shown {
                    manage.send.set_step(SendStep::Failed(text));
                } else {
                    self.payments
                        .notices
                        .push(PaymentNotice::new(NoticeKind::Error, text));
                }
            }
            _ => {
                if purpose == PaymentsPurpose::ReorderGiftCollections {
                    manage.collections_fetch.mark_stale();
                }
                self.payments.hub.received.op.failed(pending.map(|p| p.id));
                // The gifts were already shown where they were dropped.
                if matches!(
                    purpose,
                    PaymentsPurpose::ReorderGiftCollectionGifts | PaymentsPurpose::SetPinnedGifts
                ) {
                    self.payments.hub.received.op.mark_stale();
                }
                self.payments.hub.received.notice = Some(tr_with(
                    keys::Q_CORE_COULDNT_UPDATE_THE_GIFT_2,
                    &[("reason", &reason.to_string())],
                ));
            }
        }
    }
}

/// Where a failed request sent from a password box lands (gift export,
/// Gram withdrawal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PasswordCheckFailure {
    /// Under the password field; the box stays open.
    Field(ExportError),
    /// tdesktop `PrePasswordErrorBox`: no password or a too fresh one.
    SecurityCheck { later: bool },
}

/// tdesktop `PasscodeBox::handleCustomCheckError` and
/// `PrePasswordErrorBox`: a wrong or changed password, an expired check or
/// a flood wait show under the field; a missing or too fresh password
/// opens the security check; anything else, which tdesktop toasts, also
/// shows under the field so it is not hidden behind the box.
pub(crate) fn password_check_failure(err: &TdError, reason: &str) -> PasswordCheckFailure {
    use PasswordCheckFailure::{Field, SecurityCheck};
    match (err.earn_hint, err.class) {
        (Some(EarnErrorHint::PasswordInvalid | EarnErrorHint::SrpPasswordChanged), _) => {
            Field(ExportError::WrongPassword)
        }
        (Some(EarnErrorHint::SrpIdInvalid), _) => Field(ExportError::ServerError),
        (Some(EarnErrorHint::PasswordMissing), _) => SecurityCheck { later: false },
        (Some(EarnErrorHint::TooFresh), _) => SecurityCheck { later: true },
        (_, ErrorClass::Flood) => Field(ExportError::Flood),
        _ => Field(ExportError::Other(reason.to_string())),
    }
}

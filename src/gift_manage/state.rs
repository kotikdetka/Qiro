//! State of the gift management and send-gift dialogs. Lives in
//! `PaymentsState::gifts_manage`, so the poll loop and reducer own every
//! transition.

use super::{
    AvailableGift, GiftCollection, GiftLimits, GiftRecipient, PremiumGiftOption, TransferPicker,
};

/// Whether the form's request is out: the box that sent it is the one its
/// answer closes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FlowAsk {
    /// The form is being filled in.
    #[default]
    Editing,
    /// The request went out; only its answer closes this form.
    Sent(crate::ids::RequestId),
}

/// One list the send-gift dialog asks for when it opens. The dialog is
/// rebuilt for each recipient, so only the answer (or failure) of the
/// request named here lands; an earlier box's is dropped. The list is the
/// answer: it exists only in `Answered`.
#[derive(Debug, Clone, PartialEq)]
pub enum GiftListFetch<T> {
    /// Not asked (the demo, or Premium options for yourself or a channel).
    NotAsked,
    /// The request in flight.
    Asking(crate::ids::RequestId),
    /// The answer landed.
    Answered(Vec<T>),
    /// The request failed or could not be sent; the line the box shows.
    /// Apart from `SendStage`, so a list failure never overwrites a
    /// `sendGift` in flight.
    Failed(String),
}

#[allow(
    clippy::derivable_impls,
    reason = "a derive would need `T: Default`, which a list of gifts does not"
)]
impl<T> Default for GiftListFetch<T> {
    fn default() -> Self {
        Self::NotAsked
    }
}

impl<T> GiftListFetch<T> {
    /// Whether `pending` is the request this list waits for.
    pub(crate) fn asked_by(&self, pending: Option<&crate::state::PendingRequest>) -> bool {
        matches!((self, pending), (Self::Asking(id), Some(pending)) if *id == pending.id)
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Asking(_))
    }

    /// The list, once answered; empty before.
    pub fn items(&self) -> &[T] {
        match self {
            Self::Answered(items) => items,
            _ => &[],
        }
    }

    /// The list is answered, with nothing in it.
    pub fn answered_empty(&self) -> bool {
        matches!(self, Self::Answered(items) if items.is_empty())
    }
}

/// What the open send-gift dialog is doing with its `sendGift`.
/// The dialog is rebuilt for each recipient, so only the answer of the
/// sending step's own request leaves it; picking another gift, closing the
/// box or sending again leaves `Failed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendStep {
    /// The dialog is open and nothing is out.
    Idle,
    /// `canSendGift` in flight for `gift`, whose sending is held back: it
    /// is picked once the answer allows it.
    Checking {
        request: crate::ids::RequestId,
        gift: i64,
    },
    /// The `sendGift` in flight, its dialog open.
    Sending(crate::ids::RequestId),
    /// The `sendGift` in flight, its dialog closed: the answer is told as a
    /// notice. Opening the dialog again for the same recipient returns to
    /// `Sending`.
    SendingClosed(crate::ids::RequestId),
    /// The send failed; the line the box shows.
    Failed(String),
}

/// What is picked in the send-gift dialog: the box shows its send page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendPick {
    /// An `availableGift` by id.
    Gift(i64),
    /// A Premium option by its months.
    Premium(i32),
}

/// The tabs over the gifts (tdesktop `MakeGiftsSendList`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GiftTab {
    #[default]
    All,
    /// The viewer's own collectibles, to give away.
    My,
    Collectibles,
}

/// Where the list of the viewer's own collectibles goes on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OwnCollectiblesPage {
    /// `getReceivedGifts` in flight.
    Asking(crate::ids::RequestId),
    /// More from this offset.
    At(String),
    /// Nothing more, or the last page failed.
    #[default]
    End,
}

/// The viewer's own collectibles, page by page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnCollectibles {
    pub items: Vec<crate::premium_hub::ReceivedGift>,
    pub next: OwnCollectiblesPage,
}

/// Where the send-gift dialog stands, open or not. What belongs to the open
/// dialog (the recipient, the two lists it asks for, the gift picked) lives
/// in the open stage: a closed dialog has none.
// One per account, never moved in bulk: a box would buy nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Default, PartialEq)]
pub enum SendStage {
    /// No dialog: nothing open, nothing out.
    #[default]
    Closed,
    /// A dialog for `recipient`, or its `sendGift` still out after it closed.
    Open {
        recipient: GiftRecipient,
        step: SendStep,
        /// `getAvailableGifts`, and its answer.
        gifts_fetch: GiftListFetch<AvailableGift>,
        /// `getPremiumGiftPaymentOptions`, and its answer.
        premium_fetch: GiftListFetch<PremiumGiftOption>,
        pick: Option<SendPick>,
        tab: GiftTab,
        mine: OwnCollectibles,
    },
}

/// The send-gift dialog (`GiftBox` in tdesktop).
#[derive(Debug, Clone, Default)]
pub struct SendGiftState {
    pub stage: SendStage,
}

impl SendGiftState {
    /// A dialog open for `recipient`, nothing asked yet.
    pub fn opened_for(recipient: GiftRecipient) -> Self {
        Self {
            stage: SendStage::Open {
                recipient,
                step: SendStep::Idle,
                gifts_fetch: GiftListFetch::NotAsked,
                premium_fetch: GiftListFetch::NotAsked,
                pick: None,
                tab: GiftTab::All,
                mine: OwnCollectibles::default(),
            },
        }
    }

    /// Who the dialog (open, or closed over its send) is for.
    pub fn recipient(&self) -> Option<&GiftRecipient> {
        match &self.stage {
            SendStage::Open { recipient, .. } => Some(recipient),
            SendStage::Closed => None,
        }
    }

    pub fn step(&self) -> Option<&SendStep> {
        match &self.stage {
            SendStage::Open { step, .. } => Some(step),
            SendStage::Closed => None,
        }
    }

    /// Moves the open stage to `next`; a closed dialog stays closed.
    pub fn set_step(&mut self, next: SendStep) {
        if let SendStage::Open { step, .. } = &mut self.stage {
            *step = next;
        }
    }

    fn gifts_fetch(&self) -> Option<&GiftListFetch<AvailableGift>> {
        match &self.stage {
            SendStage::Open { gifts_fetch, .. } => Some(gifts_fetch),
            SendStage::Closed => None,
        }
    }

    pub(crate) fn premium_fetch(&self) -> Option<&GiftListFetch<PremiumGiftOption>> {
        match &self.stage {
            SendStage::Open { premium_fetch, .. } => Some(premium_fetch),
            SendStage::Closed => None,
        }
    }

    /// The gift list is now `fetch`; a closed dialog has none to set.
    pub fn set_gifts_fetch(&mut self, fetch: GiftListFetch<AvailableGift>) {
        if let SendStage::Open { gifts_fetch, .. } = &mut self.stage {
            *gifts_fetch = fetch;
        }
    }

    /// The Premium options are now `fetch`; a closed dialog has none to set.
    pub fn set_premium_fetch(&mut self, fetch: GiftListFetch<PremiumGiftOption>) {
        if let SendStage::Open { premium_fetch, .. } = &mut self.stage {
            *premium_fetch = fetch;
        }
    }

    /// What is picked (or nothing); a closed dialog picks nothing.
    pub fn set_pick(&mut self, next: Option<SendPick>) {
        if let SendStage::Open { pick, .. } = &mut self.stage {
            *pick = next;
        }
    }

    pub fn pick(&self) -> Option<SendPick> {
        match &self.stage {
            SendStage::Open { pick, .. } => *pick,
            SendStage::Closed => None,
        }
    }

    pub fn set_tab(&mut self, next: GiftTab) {
        if let SendStage::Open { tab, .. } = &mut self.stage {
            *tab = next;
        }
    }

    /// The tabs with something in them; none when "All" would be alone.
    pub fn tabs(&self) -> Vec<GiftTab> {
        let mine = !self.gifts().is_empty() && !self.mine().is_empty();
        let collectibles = self.gifts().iter().any(AvailableGift::for_collectors);
        let mut tabs = Vec::new();
        if mine || collectibles {
            tabs.push(GiftTab::All);
        }
        if mine {
            tabs.push(GiftTab::My);
        }
        if collectibles {
            tabs.push(GiftTab::Collectibles);
        }
        tabs
    }

    /// The tab on screen: the chosen one while it has something in it.
    pub fn tab(&self) -> GiftTab {
        match &self.stage {
            SendStage::Open { tab, .. } if self.tabs().contains(tab) => *tab,
            _ => GiftTab::All,
        }
    }

    /// The tiles of `tab` (not "My"): each gift, and after it a second tile
    /// (`true`) for its collectibles on resale.
    pub fn tiles(&self, tab: GiftTab) -> Vec<(&AvailableGift, bool)> {
        self.gifts()
            .iter()
            .flat_map(|gift| {
                let resale = gift.resale_count > 0;
                let original = match tab {
                    GiftTab::All => !(resale && gift.sold_out()),
                    GiftTab::My => false,
                    GiftTab::Collectibles => {
                        gift.is_limited() && gift.upgrade_star_count > 0 && !gift.sold_out()
                    }
                };
                [
                    original.then_some((gift, false)),
                    (resale && tab != GiftTab::My).then_some((gift, true)),
                ]
            })
            .flatten()
            .collect()
    }

    /// The viewer's own collectibles, as far as they are loaded.
    pub fn mine(&self) -> &[crate::premium_hub::ReceivedGift] {
        match &self.stage {
            SendStage::Open { mine, .. } => &mine.items,
            SendStage::Closed => &[],
        }
    }

    pub fn mine_mut(&mut self) -> Option<&mut OwnCollectibles> {
        match &mut self.stage {
            SendStage::Open { mine, .. } => Some(mine),
            SendStage::Closed => None,
        }
    }

    /// The gifts `getAvailableGifts` listed.
    pub fn gifts(&self) -> &[AvailableGift] {
        self.gifts_fetch().map_or(&[], GiftListFetch::items)
    }

    /// The Premium options `getPremiumGiftPaymentOptions` listed.
    pub fn premium_options(&self) -> &[PremiumGiftOption] {
        self.premium_fetch().map_or(&[], GiftListFetch::items)
    }

    pub fn gifts_loading(&self) -> bool {
        self.gifts_fetch().is_some_and(GiftListFetch::is_loading)
    }

    pub fn premium_loading(&self) -> bool {
        self.premium_fetch().is_some_and(GiftListFetch::is_loading)
    }

    pub fn gifts_answered_empty(&self) -> bool {
        self.gifts_fetch()
            .is_some_and(GiftListFetch::answered_empty)
    }

    /// The dialog is open.
    pub fn is_open(&self) -> bool {
        matches!(self.step(), Some(step) if !matches!(step, SendStep::SendingClosed(_)))
    }

    /// A `sendGift` is in flight, with the dialog open or closed.
    pub fn sending(&self) -> bool {
        matches!(
            self.step(),
            Some(SendStep::Sending(_) | SendStep::SendingClosed(_))
        )
    }

    /// Whether `pending` is the `sendGift` this dialog waits for.
    pub(crate) fn waits_for(&self, pending: Option<&crate::state::PendingRequest>) -> bool {
        pending.is_some_and(|pending| {
            matches!(self.step(), Some(SendStep::Sending(id) | SendStep::SendingClosed(id)) if *id == pending.id)
        })
    }

    /// The `canSendGift` answer for `pending`: an allowed gift is picked, a
    /// refused one is not. False when the box moved on meanwhile.
    pub(crate) fn checked(
        &mut self,
        pending: Option<&crate::state::PendingRequest>,
        allowed: bool,
    ) -> bool {
        let SendStage::Open {
            step,
            gifts_fetch,
            pick,
            ..
        } = &mut self.stage
        else {
            return false;
        };
        let gift = match step {
            SendStep::Checking { request, gift } if pending.is_some_and(|p| p.id == *request) => {
                *gift
            }
            _ => return false,
        };
        *step = SendStep::Idle;
        if allowed
            && let GiftListFetch::Answered(gifts) = gifts_fetch
            && let Some(found) = gifts.iter_mut().find(|found| found.id == gift)
        {
            found.next_send_date = 0;
            *pick = Some(SendPick::Gift(gift));
        }
        true
    }

    /// The dialog is closed: a `sendGift` in flight carries on without it.
    pub fn close(&mut self) {
        self.set_pick(None);
        match self.step().cloned() {
            Some(SendStep::Sending(request) | SendStep::SendingClosed(request)) => {
                self.set_step(SendStep::SendingClosed(request));
            }
            _ => self.stage = SendStage::Closed,
        }
    }

    /// The dialog is shown again over the `sendGift` it closed on.
    pub fn reopen(&mut self) {
        if let Some(&SendStep::SendingClosed(request)) = self.step() {
            self.set_step(SendStep::Sending(request));
        }
    }

    /// The line after a failed send, gift list or Premium options list.
    pub fn error_line(&self) -> Option<&str> {
        match (self.step(), self.gifts_fetch(), self.premium_fetch()) {
            (Some(SendStep::Failed(line)), _, _)
            | (_, Some(GiftListFetch::Failed(line)), _)
            | (_, _, Some(GiftListFetch::Failed(line))) => Some(line),
            _ => None,
        }
    }

    /// A list the box shows failed: Retry asks it again.
    pub fn lists_failed(&self) -> bool {
        matches!(self.gifts_fetch(), Some(GiftListFetch::Failed(_)))
            || matches!(self.premium_fetch(), Some(GiftListFetch::Failed(_)))
    }

    /// Which of the two lists failed: (gifts, Premium options).
    pub fn failed_lists(&self) -> (bool, bool) {
        (
            matches!(self.gifts_fetch(), Some(GiftListFetch::Failed(_))),
            matches!(self.premium_fetch(), Some(GiftListFetch::Failed(_))),
        )
    }

    /// Whether `pending` is the gift list request of this dialog.
    pub(crate) fn asked_gifts(&self, pending: Option<&crate::state::PendingRequest>) -> bool {
        self.gifts_fetch()
            .is_some_and(|fetch| fetch.asked_by(pending))
    }

    /// Whether `pending` is the Premium options request of this dialog.
    pub(crate) fn asked_premium(&self, pending: Option<&crate::state::PendingRequest>) -> bool {
        self.premium_fetch()
            .is_some_and(|fetch| fetch.asked_by(pending))
    }

    pub fn selected_gift(&self) -> Option<&AvailableGift> {
        let SendPick::Gift(id) = self.pick()? else {
            return None;
        };
        self.gifts().iter().find(|g| g.id == id)
    }
}

#[derive(Debug, Clone, Default)]
pub struct GiftManageState {
    pub limits: GiftLimits,
    /// The `getOption` batch behind `limits`: a failed one is asked again
    /// at the next gifts open.
    pub limits_ask: crate::state::fetch::BatchAsk,
    /// The owner's collections list, and where it stands.
    pub collections_fetch: CollectionsFetch,
    /// The collection tab that is open; 0 = all gifts.
    pub active_collection: i32,
    /// The transfer picker: a contact, or the export through Fragment. Its
    /// own box with a request of its own.
    pub flow: Option<TransferPicker>,
    /// A one-line result of the last action ("Pinned", "Upgraded to ...").
    pub note: Option<String>,
    pub send: SendGiftState,
    /// What finished that the UI shows once: the window that hosts the
    /// gifts drains them (`take_events`); a list that closes drops them.
    pub events: Vec<GiftEvent>,
}

/// The collections list of the open gifts owner, with where it stands:
/// current, on its way under a request, out of date because a collection
/// changed (the next look asks again), or failed. A list that is on its way
/// or failed keeps the one it had in `held`, so the tabs do not blink out.
/// A change while a request is out leaves it `LoadingStale`, so that answer
/// is taken but the list is asked for once more. Only the answer of the
/// request named here settles it: an earlier owner's does not.
#[derive(Debug, Clone, PartialEq)]
pub enum CollectionsFetch {
    /// The list is current.
    Ready(Vec<GiftCollection>),
    Loading {
        held: Vec<GiftCollection>,
        request: crate::ids::RequestId,
    },
    LoadingStale {
        held: Vec<GiftCollection>,
        request: crate::ids::RequestId,
    },
    Stale(Vec<GiftCollection>),
    /// The ask failed or could not be sent: the tabs say so and offer Retry.
    Failed(Vec<GiftCollection>),
}

impl Default for CollectionsFetch {
    fn default() -> Self {
        Self::Ready(Vec::new())
    }
}

impl CollectionsFetch {
    /// The collections shown: the current list, or the one held meanwhile.
    pub fn list(&self) -> &[GiftCollection] {
        match self {
            Self::Ready(list) | Self::Stale(list) | Self::Failed(list) => list,
            Self::Loading { held, .. } | Self::LoadingStale { held, .. } => held,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading { .. } | Self::LoadingStale { .. })
    }

    pub fn is_stale(&self) -> bool {
        matches!(self, Self::Stale(_))
    }

    pub fn is_failed(&self) -> bool {
        matches!(self, Self::Failed(_))
    }

    pub fn set_order(&mut self, order: &[i32]) {
        let (Self::Ready(list)
        | Self::Stale(list)
        | Self::Failed(list)
        | Self::Loading { held: list, .. }
        | Self::LoadingStale { held: list, .. }) = self;
        list.sort_by_key(|c| order.iter().position(|id| *id == c.id));
    }

    /// A collection just created goes last, until the list is read again.
    pub fn add(&mut self, collection: GiftCollection) {
        let (Self::Ready(list)
        | Self::Stale(list)
        | Self::Failed(list)
        | Self::Loading { held: list, .. }
        | Self::LoadingStale { held: list, .. }) = self;
        list.push(collection);
    }

    fn take_list(&mut self) -> Vec<GiftCollection> {
        match std::mem::take(self) {
            Self::Ready(list) | Self::Stale(list) | Self::Failed(list) => list,
            Self::Loading { held, .. } | Self::LoadingStale { held, .. } => held,
        }
    }

    /// The ask went out as `request`.
    pub fn begin(&mut self, request: crate::ids::RequestId) {
        let held = self.take_list();
        *self = Self::Loading { held, request };
    }

    /// A collection changed: the list is asked again once the answer in
    /// flight, if any, has landed.
    pub fn mark_stale(&mut self) {
        *self = match std::mem::take(self) {
            Self::Loading { held, request } | Self::LoadingStale { held, request } => {
                Self::LoadingStale { held, request }
            }
            Self::Ready(list) | Self::Stale(list) | Self::Failed(list) => Self::Stale(list),
        };
    }

    /// The ask could not be sent: the wish stays, so the next look asks again.
    pub fn unsent(&mut self) {
        let list = self.take_list();
        *self = Self::Stale(list);
    }

    /// `request` is the ask this list waits for.
    pub fn waits_for(&self, request: Option<crate::ids::RequestId>) -> bool {
        matches!(self, Self::Loading { request: asked, .. } | Self::LoadingStale { request: asked, .. } if Some(*asked) == request)
    }

    /// The answer of `request`: the list is `list`; one marked stale
    /// meanwhile stays so. Any other request's changes nothing.
    pub fn answered(&mut self, request: Option<crate::ids::RequestId>, list: Vec<GiftCollection>) {
        if !self.waits_for(request) {
            return;
        }
        *self = match self {
            Self::LoadingStale { .. } => Self::Stale(list),
            _ => Self::Ready(list),
        };
    }

    /// The error of `request`: the list held stays, marked failed (or stale
    /// when a change came meanwhile, which asks again anyway). Any other
    /// request's changes nothing.
    pub fn failed(&mut self, request: Option<crate::ids::RequestId>) {
        if !self.waits_for(request) {
            return;
        }
        let stale = matches!(self, Self::LoadingStale { .. });
        let held = self.take_list();
        *self = if stale {
            Self::Stale(held)
        } else {
            Self::Failed(held)
        };
    }
}

/// A result the UI shows once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GiftEvent {
    /// `canSendGift` refused: why the gift cannot be sent now.
    Locked(String),
    /// A gift was deleted: the "Gift Deleted" toast.
    Deleted,
    /// A finished transfer: the toast and the recipient's chat.
    Transferred(GiftTransferred),
    /// A gift went out from the send-gift box, which closed.
    Sent(GiftRecipient),
    /// Fragment's export page from `getGiftMintingUrl`, to open.
    ExportUrl(String),
    /// The password box of "Send via Blockchain" is ready for a password
    /// (it opened, or a try was refused or failed): the field takes the
    /// keyboard.
    PasswordReady,
}

/// tdesktop `ShowGiftTransferredToast` and `showPeerHistory` after
/// `transferGift`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftTransferred {
    pub gift_name: String,
    pub recipient: String,
    pub user_id: i64,
}

impl GiftManageState {
    /// The open transfer picker.
    pub fn transfer(&self) -> Option<&TransferPicker> {
        self.flow.as_ref()
    }

    pub fn transfer_mut(&mut self) -> Option<&mut TransferPicker> {
        self.flow.as_mut()
    }

    /// Take what finished since the last call.
    pub fn take_events(&mut self) -> Vec<GiftEvent> {
        std::mem::take(&mut self.events)
    }

    /// The picker's password box is idle (ready for a password): queue the
    /// event that gives its field the keyboard. Called by the code that
    /// puts the box in that stage, after every answer that returns to it.
    pub fn password_ready(&mut self) {
        let idle = self.transfer().is_some_and(|picker| {
            matches!(
                picker.stage,
                super::TransferStage::Password {
                    send: super::ExportSend::Idle,
                    ..
                }
            )
        });
        if idle {
            self.events.push(GiftEvent::PasswordReady);
        }
    }

    /// The finished transfer waiting to be shown.
    pub fn transferred(&self) -> Option<&GiftTransferred> {
        self.events.iter().find_map(|event| match event {
            GiftEvent::Transferred(done) => Some(done),
            _ => None,
        })
    }

    /// The export page waiting to be opened.
    pub fn export_url(&self) -> Option<&str> {
        self.events.iter().find_map(|event| match event {
            GiftEvent::ExportUrl(url) => Some(url.as_str()),
            _ => None,
        })
    }

    /// A deleted gift's toast is waiting.
    pub fn deleted(&self) -> bool {
        self.events.contains(&GiftEvent::Deleted)
    }

    /// The collections shown (the list held while a fetch is out or failed).
    pub fn collections(&self) -> &[GiftCollection] {
        self.collections_fetch.list()
    }

    /// Whether the tabs row is drawn: the owner always has it (for "New"),
    /// someone else's only when there is a collection to pick. A failed fetch
    /// says nothing, like Telegram Desktop; reopening the list asks again.
    pub fn shows_collection_tabs(&self, mine: bool) -> bool {
        mine || !self.collections().is_empty()
    }

    pub fn collection(&self, id: i32) -> Option<&GiftCollection> {
        self.collections().iter().find(|c| c.id == id)
    }

    /// Forget the per-owner state when another gifts list opens.
    pub fn reset_for_owner(&mut self) {
        self.collections_fetch = CollectionsFetch::default();
        self.active_collection = 0;
        self.flow = None;
        self.note = None;
        // A result nobody took belongs to the list that was closed.
        self.events.clear();
    }
}

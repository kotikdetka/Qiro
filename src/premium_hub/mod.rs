//! Premium, Stars and received gifts — the read-only parity slice.
//!
//! Mirrors Telegram Desktop's `settings_credits*`, `settings_premium*`,
//! `info/peer_gifts/*` and `boxes/gift_premium_box*`: the Stars balance and
//! transaction history, the gifts shown on a profile, and the Premium
//! features explainer. Nothing here buys, sends or transfers anything: the
//! only mutations are `toggleGiftIsSaved` ("show on profile") and
//! `sellGift` ("convert to Stars"), both for the user's own gifts and both
//! behind an explicit confirmation in the UI.
#![deny(clippy::indexing_slicing)]

use crate::lang::{Key, keys, tr, trn_decimal};
use crate::state::fetch::Fetch;
use crate::telegram::envelope::{MessageSender, StickerContent, parse_sticker_value};
pub use feature::{BusinessFeature, PremiumFeature};
pub use lists::{
    GiftFilter, GiftKind, GiftPick, PacksView, ReceivedGifts, StarsHistory, StarsView,
};
use serde_json::Value;

pub(super) fn int(value: Option<&Value>) -> i64 {
    value
        .and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()))
        .unwrap_or(0)
}

pub(super) fn text_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn formatted(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(|t| t.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

pub(crate) fn sender_of(value: Option<&Value>) -> Option<MessageSender> {
    let value = value?;
    match value.get("@type")?.as_str()? {
        "messageSenderUser" => Some(MessageSender::User {
            user_id: int(value.get("user_id")),
        }),
        "messageSenderChat" => Some(MessageSender::Chat {
            chat_id: int(value.get("chat_id")),
        }),
        _ => None,
    }
}

/// `1234567` grouped in threes with the language's own separator.
pub fn group_digits(n: i64) -> String {
    crate::lang::format::group_digits(n)
}

/// `starAmount`: whole Stars plus nanostars (1e-9 Star).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StarAmount {
    pub stars: i64,
    pub nanos: i32,
}

impl StarAmount {
    pub fn parse(value: Option<&Value>) -> Self {
        let Some(value) = value else {
            return Self::default();
        };
        Self {
            stars: int(value.get("star_count")),
            nanos: int(value.get("nanostar_count")) as i32,
        }
    }

    /// Negative when Stars left the account.
    pub fn is_negative(&self) -> bool {
        self.stars < 0 || (self.stars == 0 && self.nanos < 0)
    }

    /// `1,234` or `12.5`; fractional part only when there are nanostars.
    pub fn label(&self) -> String {
        let grouped = group_digits(self.stars);
        let whole = grouped.trim_start_matches('-');
        let sign = if self.is_negative() { "-" } else { "" };
        if self.nanos == 0 {
            return format!("{sign}{whole}");
        }
        let frac = format!("{:09}", self.nanos.unsigned_abs());
        let frac = frac.trim_end_matches('0');
        format!("{sign}{whole}.{frac}")
    }

    /// Signed label for a history row: `+100` / `-50`.
    pub fn signed_label(&self) -> String {
        let label = self.label();
        if self.is_negative() {
            label
        } else {
            format!("+{label}")
        }
    }
}

/// Which side of the history the list shows (tdesktop's All / Incoming /
/// Outgoing tabs).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TxFilter {
    #[default]
    All,
    Incoming,
    Outgoing,
}

impl TxFilter {
    pub const ALL: [TxFilter; 3] = [TxFilter::All, TxFilter::Incoming, TxFilter::Outgoing];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => tr(keys::Q_MONEY_TX_ALL),
            Self::Incoming => tr(keys::CREDITS_SUMMARY_HISTORY_TAB_IN),
            Self::Outgoing => tr(keys::CREDITS_SUMMARY_HISTORY_TAB_OUT),
        }
    }

    /// `transactionDirection` argument of `getStarTransactions`; `None` =
    /// both directions (the argument is omitted).
    pub fn direction_type(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Incoming => Some("transactionDirectionIncoming"),
            Self::Outgoing => Some("transactionDirectionOutgoing"),
        }
    }
}

/// One `starTransaction`, reduced to what a history row and the details box
/// show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarTx {
    pub id: String,
    pub amount: StarAmount,
    pub is_refund: bool,
    pub date: i32,
    /// Row headline ("Gift", "Telegram Premium", the product name…).
    pub title: String,
    /// Secondary line ("From Dana", "Via Premium Bot"…); may be empty.
    pub detail: String,
    /// The user or chat on the other side, resolved to a name by the UI.
    pub peer: Option<MessageSender>,
    /// `starTransactionType*` constructor name, for diagnostics and tests.
    pub kind: String,
    /// The gift's sticker, for a transaction about a gift (the receipt
    /// shows it over the amount, tdesktop `creditsHistoryEntryStarGiftSize`).
    pub gift_sticker: Option<StickerContent>,
}

impl StarTx {
    pub fn is_incoming(&self) -> bool {
        !self.amount.is_negative()
    }
}

pub fn parse_star_tx(value: &Value) -> Option<StarTx> {
    let ty = value.get("type")?;
    let (title, detail, peer) = describe_tx_type(ty);
    Some(StarTx {
        id: text_of(value, "id"),
        amount: StarAmount::parse(value.get("star_amount")),
        is_refund: flag(value, "is_refund"),
        date: int(value.get("date")) as i32,
        title,
        detail,
        peer,
        kind: text_of(ty, "@type"),
        gift_sticker: ty
            .get("gift")
            .and_then(|gift| parse_gift_info(gift).sticker),
    })
}

/// `starTransactions` — one page of the history.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StarTxPage {
    pub balance: StarAmount,
    pub transactions: Vec<StarTx>,
    pub next_offset: String,
    /// The gift stickers' files, for the downloader.
    pub files: Vec<crate::telegram::envelope::ParsedFile>,
}

pub fn parse_star_transactions(value: &Value) -> StarTxPage {
    let rows = value.get("transactions").and_then(Value::as_array);
    StarTxPage {
        files: rows
            .into_iter()
            .flatten()
            .filter_map(|row| row.get("type")?.get("gift"))
            .flat_map(|gift| parse_gift_info(gift).files)
            .collect(),
        balance: StarAmount::parse(value.get("star_amount")),
        transactions: value
            .get("transactions")
            .and_then(Value::as_array)
            .map(|rows| rows.iter().filter_map(parse_star_tx).collect())
            .unwrap_or_default(),
        next_offset: text_of(value, "next_offset"),
    }
}

/// What a received gift looks like in the grid and the details box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftInfo {
    /// "Plush Pepe #123" for a collectible, empty for a regular gift.
    pub title: String,
    pub upgraded: bool,
    /// Star price of a regular gift (0 for collectibles).
    pub star_count: i64,
    /// Collectible number, 0 for a regular gift.
    pub number: i32,
    /// Backdrop of a collectible as 0xRRGGBB (center, edge).
    pub backdrop: Option<(u32, u32)>,
    pub sticker: Option<StickerContent>,
    /// Files of the sticker, for the downloader.
    pub files: Vec<crate::telegram::envelope::ParsedFile>,
    /// `upgradedGift.colors`: the scheme the gift lends to its wearer.
    pub colors: Option<crate::gift_colors::UpgradedGiftColors>,
    /// Model, symbol, backdrop, craft chance and listing of a collectible.
    pub collectible: Option<Box<upgraded::Collectible>>,
    /// A limited-supply or auction gift (tdesktop `limitedCount` / `auction()`).
    pub limited: bool,
    /// How many of a limited plain gift there are, and how many are left.
    pub supply: Option<(i64, i64)>,
    /// The chat that released a plain gift; 0 = Telegram.
    pub publisher_chat_id: i64,
}

fn sticker_content(
    value: Option<&Value>,
) -> (
    Option<StickerContent>,
    Vec<crate::telegram::envelope::ParsedFile>,
) {
    let (item, mut files) = parse_sticker_value(value);
    files.retain(|file| file.id.0 != 0);
    let sticker = item.map(|item| StickerContent {
        emoji: item.emoji,
        width: item.width,
        height: item.height,
        format: item.format,
        file_id: item.file_id,
        thumb_file_id: item.thumb_file_id,
        thumb_width: item.thumb_width,
        thumb_height: item.thumb_height,
        is_premium: false,
        premium: None,
        set_id: item.set_id,
    });
    (sticker, files)
}

/// Parse the sticker JSON of a gift (public so chat cards reuse it).
pub fn parse_gift_sticker(
    value: Option<&Value>,
) -> (
    Option<StickerContent>,
    Vec<crate::telegram::envelope::ParsedFile>,
) {
    sticker_content(value)
}

fn rgb(value: &Value, key: &str) -> u32 {
    (int(value.get(key)) as u32) & 0x00FF_FFFF
}

/// Parse a `gift` / `upgradedGift` JSON (the `SentGift` payload).
pub fn parse_gift_info(gift: &Value) -> GiftInfo {
    if gift.get("@type").and_then(Value::as_str) == Some("upgradedGift") {
        let number = int(gift.get("number")) as i32;
        let title = text_of(gift, "title");
        let (sticker, mut files) =
            sticker_content(gift.get("model").and_then(|m| m.get("sticker")));
        let collectible = upgraded::parse_collectible(gift).map(Box::new);
        // The symbol is drawn as the backdrop's pattern.
        files.extend(
            collectible
                .iter()
                .flat_map(|collectible| collectible.symbol.files.iter().cloned()),
        );
        let backdrop = gift
            .get("backdrop")
            .and_then(|b| b.get("colors"))
            .map(|c| (rgb(c, "center_color"), rgb(c, "edge_color")));
        return GiftInfo {
            title: if number > 0 {
                format!("{title} #{}", group_digits(number as i64))
            } else {
                title
            },
            upgraded: true,
            star_count: 0,
            number,
            backdrop,
            sticker,
            files,
            colors: gift
                .get("colors")
                .and_then(crate::gift_colors::parse_upgraded_gift_colors),
            collectible,
            limited: false,
            supply: None,
            publisher_chat_id: 0,
        };
    }
    let (sticker, files) = sticker_content(gift.get("sticker"));
    GiftInfo {
        title: String::new(),
        upgraded: false,
        star_count: int(gift.get("star_count")),
        number: 0,
        backdrop: None,
        sticker,
        files,
        colors: None,
        collectible: None,
        limited: int(gift
            .get("overall_limits")
            .and_then(|l| l.get("total_count")))
            > 0
            || gift.get("auction_info").is_some_and(|a| !a.is_null()),
        supply: gift
            .get("overall_limits")
            .map(|l| (int(l.get("total_count")), int(l.get("remaining_count"))))
            .filter(|(total, _)| *total > 0),
        publisher_chat_id: int(gift.get("publisher_chat_id")),
    }
}

/// One `receivedGift`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedGift {
    pub id: String,
    pub sender: Option<MessageSender>,
    pub text: String,
    pub is_private: bool,
    pub is_saved: bool,
    pub is_pinned: bool,
    pub can_be_upgraded: bool,
    pub was_refunded: bool,
    /// The receiver turned it into Stars. Only a chat message says so.
    pub was_converted: bool,
    /// Who got it, when a chat message named them (`None` in gift lists).
    pub receiver: Option<MessageSender>,
    pub date: i32,
    pub gift: GiftInfo,
    /// Stars the gift converts to (`sellGift`); 0 = not convertible.
    pub sell_star_count: i64,
    /// Fields the owner actions need (`crate::gift_manage`).
    pub manage: crate::gift_manage::GiftManageInfo,
}

impl ReceivedGift {
    /// "Convert to Stars" is offered for a regular gift with a conversion
    /// price that has not been refunded.
    pub fn can_convert(&self) -> bool {
        !self.gift.upgraded && self.sell_star_count > 0 && !self.was_refunded && !self.was_converted
    }

    /// Its owner can show it on their profile or hide it there.
    pub fn can_toggle(&self) -> bool {
        !self.id.is_empty() && !self.was_refunded && !self.was_converted
    }

    /// Row/card heading: collectible name, or the star price.
    pub fn headline(&self) -> String {
        if self.gift.upgraded {
            self.gift.title.clone()
        } else {
            trn_decimal(keys::ACTION_GIFT_FOR_STARS, self.gift.star_count)
        }
    }
}

/// `received_gift_id` is empty on another user's gifts (only the receiver
/// gets one), so such a gift is kept, shown but not managed.
pub fn parse_received_gift(value: &Value) -> Option<ReceivedGift> {
    Some(received_gift(value, value.get("gift")?.get("gift")?))
}

/// The gift a `messageGift` or `messageUpgradedGift` tells about: nearly
/// the same fields, with the gift itself one level higher. The message's
/// date is not in there.
pub fn parse_message_gift(value: &Value) -> Option<ReceivedGift> {
    Some(received_gift(value, value.get("gift")?))
}

fn received_gift(value: &Value, gift: &Value) -> ReceivedGift {
    ReceivedGift {
        id: text_of(value, "received_gift_id"),
        sender: sender_of(value.get("sender_id")),
        text: formatted(value, "text"),
        is_private: flag(value, "is_private"),
        is_saved: flag(value, "is_saved"),
        is_pinned: flag(value, "is_pinned"),
        can_be_upgraded: flag(value, "can_be_upgraded"),
        was_refunded: flag(value, "was_refunded"),
        was_converted: flag(value, "was_converted"),
        receiver: sender_of(value.get("receiver_id")),
        date: int(value.get("date")) as i32,
        gift: parse_gift_info(gift),
        sell_star_count: int(value.get("sell_star_count")),
        manage: crate::gift_manage::GiftManageInfo::parse(value, gift),
    }
}

/// `receivedGifts` — one page.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GiftsPage {
    pub total_count: i32,
    pub gifts: Vec<ReceivedGift>,
    pub next_offset: String,
    /// The channel's admins hear about new gifts.
    pub notifications: bool,
}

pub fn parse_received_gifts(value: &Value) -> GiftsPage {
    GiftsPage {
        total_count: int(value.get("total_count")) as i32,
        gifts: value
            .get("gifts")
            .and_then(Value::as_array)
            .map(|rows| rows.iter().filter_map(parse_received_gift).collect())
            .unwrap_or_default(),
        next_offset: text_of(value, "next_offset"),
        notifications: flag(value, "are_notifications_enabled"),
    }
}

/// One `premiumLimit`, shown as "default → Premium" when it has a title;
/// the untitled ones only feed the limit boxes and toasts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PremiumLimitRow {
    pub type_name: String,
    pub title: Option<Key>,
    pub default_value: i64,
    pub premium_value: i64,
}

fn limit_title(constructor: &str) -> Option<Key> {
    Some(match constructor {
        "premiumLimitTypeSupergroupCount" => keys::Q_MONEY_PREMIUM_LIMIT_CHANNELS,
        "premiumLimitTypePinnedChatCount" => keys::Q_MONEY_PREMIUM_LIMIT_PINS,
        "premiumLimitTypeCreatedPublicChatCount" => keys::MANAGE_PEER_BOT_PUBLIC_LINKS,
        "premiumLimitTypeSavedAnimationCount" => keys::Q_MONEY_PREMIUM_LIMIT_SAVED_GIFS,
        "premiumLimitTypeFavoriteStickerCount" => keys::Q_MONEY_PREMIUM_LIMIT_FAVORITE_STICKERS,
        "premiumLimitTypeChatFolderCount" => keys::Q_MONEY_PREMIUM_LIMIT_FOLDERS,
        "premiumLimitTypeChatFolderChosenChatCount" => keys::Q_MONEY_PREMIUM_LIMIT_CHATS_PER_FOLDER,
        "premiumLimitTypePinnedArchivedChatCount" => keys::Q_MONEY_PREMIUM_LIMIT_PINS_ARCHIVE,
        "premiumLimitTypeMessageTextLength" => keys::Q_MONEY_PREMIUM_LIMIT_MESSAGE_LENGTH,
        "premiumLimitTypeCaptionLength" => keys::Q_MONEY_PREMIUM_LIMIT_CAPTION,
        "premiumLimitTypeBioLength" => keys::Q_MONEY_PREMIUM_LIMIT_BIO_LENGTH,
        "premiumLimitTypeChatFolderInviteLinkCount" => {
            keys::Q_MONEY_PREMIUM_LIMIT_FOLDER_INVITE_LINKS
        }
        "premiumLimitTypeShareableChatFolderCount" => keys::Q_MONEY_PREMIUM_LIMIT_SHAREABLE_FOLDERS,
        "premiumLimitTypeActiveStoryCount" => keys::Q_MONEY_PREMIUM_LIMIT_ACTIVE_STORIES,
        "premiumLimitTypeSimilarChatCount" => keys::SIMILAR_CHANNELS_TITLE,
        _ => return None,
    })
}

pub mod feature;
pub mod fragment;
pub mod gift_value;
pub mod gift_view;
pub mod limit_notice;
pub mod lists;
pub mod page_stage;
pub mod premium_box;
pub mod promo;
pub mod worn_gift;

/// A Premium preview the session asks the UI to open, and the chat whose
/// ad the user acted on: the preview shows in the window showing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PromoRequest {
    pub feature: promo::PromoFeature,
    pub chat_id: crate::ids::ChatId,
}
pub mod purchase;
pub mod spending;
pub mod tx_type;
pub use tx_type::describe_tx_type;
pub mod ton;
pub mod upgraded;

/// `premiumFeatures`: the feature rows and limits Telegram reports, plus the
/// Premium Bot link the "Get Premium" button opens.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PremiumInfo {
    pub features: Vec<PremiumFeature>,
    pub limits: Vec<PremiumLimitRow>,
}

pub fn parse_premium_features(value: &Value) -> PremiumInfo {
    let features = value
        .get("features")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|f| PremiumFeature::from_td(f.get("@type")?.as_str()?))
                .collect()
        })
        .unwrap_or_default();
    let limits = value
        .get("limits")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|l| {
                    Some(PremiumLimitRow {
                        type_name: l.get("type")?.get("@type")?.as_str()?.to_string(),
                        title: limit_title(l.get("type")?.get("@type")?.as_str()?),
                        default_value: int(l.get("default_value")),
                        premium_value: int(l.get("premium_value")),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    PremiumInfo { features, limits }
}

/// `premiumState`: the localized state text and whether a subscription is
/// current (any payment option flagged `is_current`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PremiumStateInfo {
    pub text: String,
    pub is_subscribed: bool,
    /// The plans Telegram offers, cheapest per month last (see `promo`).
    pub options: Vec<promo::PremiumPlan>,
    /// Promotion clips per feature (`premiumFeaturePromotionAnimation`).
    pub animations: Vec<promo::PremiumAnimation>,
}

pub fn parse_premium_state(value: &Value) -> PremiumStateInfo {
    PremiumStateInfo {
        text: formatted(value, "state"),
        is_subscribed: value
            .get("payment_options")
            .and_then(Value::as_array)
            .is_some_and(|rows| rows.iter().any(|o| flag(o, "is_current"))),
        options: promo::parse_plans(value),
        animations: promo::parse_animations(value),
    }
}

/// The `/start` the Premium subscribe button queued for the bot's chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PremiumAutoStart {
    /// Lowercase username of the bot.
    pub username: String,
    pub start_ref: String,
    /// The request of the deep-link flow resolving the bot
    /// ([`DeepLinkState::request`]); its error drops this.
    pub request: crate::ids::RequestId,
}

impl PremiumAutoStart {
    /// Whether the chat a flow resolved is the one this start was queued
    /// for: the same bot, reached by the flow that resolved it. Another
    /// link to the same bot is another flow, and sends nothing.
    pub fn is_for(&self, domain: &str, flow: Option<crate::ids::RequestId>) -> bool {
        self.username.eq_ignore_ascii_case(domain) && flow == Some(self.request)
    }
}

/// Per-surface state of the hub dialogs. Lives in `Session` so the poll loop
/// and reducer own every transition (the Subscriptions-dialog pattern).
#[derive(Debug, Clone, Default)]
pub struct PremiumHub {
    // Stars.
    pub balance: Option<StarAmount>,
    /// The Stars box and the history of its filter ([`lists::StarsHistory`]).
    pub stars: lists::StarsHistory,
    // Gifts.
    /// The received gifts box and the list of its owner
    /// ([`lists::ReceivedGifts`]).
    pub received: lists::ReceivedGifts,
    // Premium.
    /// The Premium dialog, while it is open.
    pub premium_box: Option<premium_box::PremiumBox>,
    /// `premium_bot_username` / `premium_invoice_slug` from the app config.
    pub purchase: purchase::PremiumPurchase,
    /// Where Qiro links out to Fragment (`fragment_prefixes`, `whitelisted_domains`).
    pub fragment: fragment::FragmentConfig,
    /// The collectible username or phone number whose box is open.
    pub collectible: Option<crate::collectible_info::CollectibleLookup>,
    /// The Premium bot the subscribe button opened; opening that chat sends
    /// `/start <ref>` by itself. Tied to the link's resolve (`generation`):
    /// that resolve failing drops it.
    pub auto_start: Option<PremiumAutoStart>,
    /// `getPremiumFeatures`: asked again after a failure, not while it is
    /// out or answered.
    pub premium: Fetch<PremiumInfo>,
    /// `getPremiumState`: the state text, the plans and the clips; asked
    /// again after a failure, and only its own request's answer counts.
    pub premium_state: Fetch<PremiumStateInfo>,
    /// `getPremiumStickerExamples`: the stickers the stickers feature
    /// preview shows; asked again after a failure.
    pub premium_stickers: Fetch<Vec<crate::telegram::envelope::StickerItem>>,
    /// A preview a reducer asked the UI to open (tdesktop opens the No Ads
    /// preview when a sponsored report needs Premium).
    pub promo_request: Option<PromoRequest>,
    /// `getBusinessFeatures`: the Business screen's rows in the server's
    /// order; asked again after a failure.
    pub business_features: Fetch<Vec<BusinessFeature>>,
    /// The limit box that is open or the limit toast waiting for the next
    /// frame.
    pub limit_notice: Option<limit_notice::LimitNotice>,
    pub limits: crate::premium_limits::LimitStore,
    /// Settings → My Grams (`ton`).
    pub grams: ton::GramsHub,
    /// The upgraded gift whose value is asked for or shown (`gift_value`).
    pub gift_value: Option<gift_value::GiftValueLookup>,
    /// The gift behind a clicked emoji status or a chat message
    /// (`worn_gift`).
    pub worn_gift: worn_gift::WornGiftLookup,
}

impl PremiumHub {
    /// A chat of `domain` opened by `flow`: the queued `/start`, when it is
    /// this flow's. Any other chat opening ends the Premium link's flow, so
    /// its `/start` is dropped here and cannot wait for a later visit.
    pub fn take_auto_start(
        &mut self,
        domain: &str,
        flow: Option<crate::ids::RequestId>,
    ) -> Option<PremiumAutoStart> {
        if self
            .auto_start
            .as_ref()
            .is_some_and(|auto| auto.is_for(domain, flow))
        {
            self.auto_start.take()
        } else {
            self.auto_start = None;
            None
        }
    }

    pub fn apply_transactions(&mut self, page: StarTxPage, append: bool) {
        self.stars.page = page_stage::PageStage::Ready;
        self.balance = Some(page.balance);
        self.stars.offset = page.next_offset;
        if append {
            self.stars.rows.extend(page.transactions);
        } else {
            self.stars.rows = page.transactions;
        }
    }

    pub fn apply_gifts(&mut self, page: GiftsPage, append: bool) {
        let list = &mut self.received;
        list.page = page_stage::PageStage::Ready;
        list.notice = None;
        // Only a first page answers a refetch; an appended page of the old
        // list leaves the list stale.
        if !append {
            list.op.refetched();
        }
        list.total = page.total_count;
        list.notifications = page.notifications;
        list.offset = page.next_offset;
        if append {
            list.rows.extend(page.gifts);
        } else {
            list.rows = page.gifts;
        }
    }

    /// Whether the Premium dialog is open.
    pub fn premium_open(&self) -> bool {
        self.premium_box.is_some()
    }

    /// The page of the Premium dialog (the overview while it is closed).
    pub fn promo_page(&self) -> promo::PromoPage {
        self.premium_box
            .as_ref()
            .map(|open| open.page)
            .unwrap_or_default()
    }

    /// The ref the Premium dialog was opened with.
    pub fn premium_ref(&self) -> &str {
        self.premium_box
            .as_ref()
            .map_or("", |open| open.start_ref.as_str())
    }

    /// The sticker whose click opened the stickers preview.
    pub fn premium_requested(&self) -> Option<&crate::telegram::envelope::StickerItem> {
        self.premium_box.as_ref()?.requested.as_ref()
    }

    /// Whose status the Premium dialog was opened from.
    pub fn premium_status(&self) -> Option<&premium_box::StatusOf> {
        self.premium_box.as_ref()?.status_of.as_ref()
    }

    /// Open the Premium dialog on `page` with the ref it was opened with.
    pub fn open_premium_box(&mut self, page: promo::PromoPage, start_ref: &str) {
        self.premium_box = Some(premium_box::PremiumBox {
            page,
            start_ref: start_ref.to_string(),
            requested: None,
            status_of: None,
        });
    }

    pub fn close_premium_box(&mut self) {
        self.premium_box = None;
    }

    /// Move the open dialog to `page`.
    pub fn set_promo_page(&mut self, page: promo::PromoPage) {
        if let Some(open) = self.premium_box.as_mut() {
            open.page = page;
        }
    }

    /// The open limit box and how far over the limit the action went.
    pub fn limit_box(&self) -> Option<(crate::premium_limits::PremiumLimitKind, i64)> {
        self.limit_notice.and_then(|notice| notice.open_box())
    }

    /// The limit toast waiting to be shown.
    pub fn limit_toast(&self) -> Option<crate::premium_limits::PremiumLimitKind> {
        self.limit_notice.and_then(|notice| notice.toast())
    }

    /// The limit toast to show now; the window takes it once. An open box
    /// stays.
    pub fn take_limit_toast(&mut self) -> Option<crate::premium_limits::PremiumLimitKind> {
        let notice = self.limit_notice?;
        let kind = notice.toast()?;
        self.limit_notice = notice.without_toast();
        Some(kind)
    }

    /// Close the limit box (a toast waiting stays).
    pub fn close_limit_box(&mut self) {
        if let Some(limit_notice::LimitNotice::Box { toast, .. }) = self.limit_notice {
            self.limit_notice = toast.map(limit_notice::LimitNotice::Toast);
        }
    }

    pub fn selected_tx(&self) -> Option<&StarTx> {
        let id = self.stars.selected()?;
        self.stars.rows.iter().find(|tx| tx.id == id)
    }

    pub fn selected_gift(&self) -> Option<&ReceivedGift> {
        let id = self.received.view.selected()?;
        self.received.rows.iter().find(|g| g.id == id)
    }

    /// Whether the open gifts list belongs to the signed-in user (the only
    /// case where visibility toggles and conversion are offered).
    pub fn gifts_are_mine(&self, my_user_id: Option<i64>) -> bool {
        matches!(
            (self.received.owner, my_user_id),
            (Some(MessageSender::User { user_id }), Some(me)) if user_id == me
        )
    }

    /// Flip `is_saved` after the server confirmed `toggleGiftIsSaved`.
    pub fn set_gift_saved(&mut self, id: &str, saved: bool) {
        if let Some(gift) = self.received.rows.iter_mut().find(|g| g.id == id) {
            gift.is_saved = saved;
        }
    }
}

#[cfg(test)]
mod tests;

//! What the chat list says above its rows: a login nobody confirmed, a gift
//! auction with a bid of the user, a birthday or another suggestion, the
//! frozen account, a running live location and "Updated to".
//!
//! Telegram Desktop shows these inside the chat list's column
//! (`Dialogs::TopBarSuggestionContent`, `CreateTopBarSuggestion`,
//! `UnconfirmedAuthWrap`), one suggestion at a time by priority, and only
//! over the main list: a folder, the archive and the search have none.
//! Each place here slides open and shut (`surface_reveal`), and the card
//! that just went is still drawn while it leaves.
#![deny(clippy::indexing_slicing)]

use super::app::{ChatListFilter, QiroApp};
use super::chat_theme::{accent, danger};
use super::surface_reveal::{self, Attached, Measured, Presence, slide_open};
use crate::ui::status_note::StatusNote;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::chatlist_suggestions::Suggestion;
use qiro::ids::{ChatId, MessageId};
use qiro::lang::{keys, tr};

/// A pill's height until it was laid out once: two lines of text.
const PILL_GUESS: Pixels = px(48.);
/// tdesktop `dialogsTopBarSuggestion…`: the pill's corner.
const PILL_RADIUS: Pixels = px(22.);
/// Photos and icons at a pill's start.
const LEADING: f32 = 32.;
/// Overlapping photos of several birthdays, and how far each shifts.
const STACKED: f32 = 25.;
const STACKED_SHIFT: f32 = 17.;

/// The new-login card's words.
#[derive(Clone, Debug)]
pub(in crate::ui) struct LoginCard {
    pub(in crate::ui) title: String,
    pub(in crate::ui) message: String,
    pub(in crate::ui) review: qiro::state::ReviewStage,
}

/// The gift auction card, with the auction a click opens (`None`: the list
/// of several).
#[derive(Clone, Debug)]
pub(in crate::ui) struct AuctionCard {
    pub(in crate::ui) bar: qiro::gift_market::AuctionBar,
    pub(in crate::ui) gift: Option<i64>,
}

/// A suggestion with its words and the people it is about.
#[derive(Clone, Debug)]
pub(in crate::ui) struct SuggestionCard {
    pub(in crate::ui) suggestion: Suggestion,
    pub(in crate::ui) title: String,
    pub(in crate::ui) about: String,
    pub(in crate::ui) people: Vec<(i64, String)>,
}

/// One running live location.
#[derive(Clone, Debug)]
pub(in crate::ui) struct LiveRow {
    pub(in crate::ui) title: String,
    pub(in crate::ui) detail: String,
    pub(in crate::ui) chat: ChatId,
    pub(in crate::ui) message: MessageId,
}

#[derive(Clone, Debug)]
pub(in crate::ui) struct LiveCard {
    pub(in crate::ui) label: String,
    pub(in crate::ui) rows: Vec<LiveRow>,
    pub(in crate::ui) more: Option<String>,
}

/// What one place above the rows shows.
#[derive(Clone, Debug)]
pub(in crate::ui) enum ListNotice {
    Frozen,
    Live(LiveCard),
    Updated(String),
    Login(LoginCard),
    Auction(AuctionCard),
    Suggestion(SuggestionCard),
}

/// The same card, whatever its words say now: a countdown ticking on is
/// not another card, so nothing swaps for it.
impl PartialEq for ListNotice {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Suggestion(a), Self::Suggestion(b)) => a.suggestion == b.suggestion,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// A place above the rows, with the size its card was last laid out at.
pub(crate) struct NoticePlace {
    card: std::cell::RefCell<Presence<ListNotice>>,
    size: Measured,
}

impl NoticePlace {
    pub(crate) fn new(now: std::time::Instant) -> Self {
        Self {
            card: std::cell::RefCell::new(Presence::new(
                surface_reveal::SLIDE,
                surface_reveal::EXIT,
                super::motion::linear,
                now,
            )),
            size: Measured::default(),
        }
    }
}

/// A one-line-high pill: title over a grey line, something before and
/// after them.
struct Pill {
    id: &'static str,
    leading: Option<AnyElement>,
    title: String,
    about: String,
    about_color: Hsla,
    trailing: Option<AnyElement>,
}

/// The pill's surface (`dialogsTopBarSuggestion`): the list's own fill with
/// a faint outline and a soft shadow.
fn pill_surface<E: Styled>(this: E, theme: &Theme) -> E {
    let outline = if theme.is_dark() {
        gpui_kit::white().opacity(0.1)
    } else {
        gpui_kit::black().opacity(0.08)
    };
    this.flex_none()
        .rounded(PILL_RADIUS)
        .bg(theme.sidebar)
        .border_1()
        .border_color(outline)
        .shadow(vec![BoxShadow {
            color: gpui_kit::black().opacity(0.09),
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }])
}

/// A pill clickable as a whole.
fn pill(
    pill: Pill,
    theme: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover = theme.sidebar.blend(super::pressable::hover_fill(theme));
    let id = pill.id;
    pill_surface(div().id(id), theme)
        .debug_selector(move || id.into())
        .min_h(px(43.))
        .flex()
        .items_center()
        .gap(px(12.))
        .pl(px(if pill.leading.is_some() { 12. } else { 18. }))
        .pr(px(6.))
        .py(px(6.))
        .cursor_pointer()
        // square: `pill_surface` rounds it.
        .hover(move |style| style.bg(hover))
        .role(Role::Button)
        .tab_index(0)
        .aria_label(format!("{}. {}", pill.title, pill.about))
        .on_click(on_click)
        .children(pill.leading)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_semibold()
                        .line_clamp(2)
                        .child(crate::ui::earn::star_text(pill.title)),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(15.))
                        .text_color(pill.about_color)
                        .child(pill.about),
                ),
        )
        .children(pill.trailing)
        .into_any_element()
}

/// The round cross at a pill's end. The pill under it is clickable, so the
/// click stops here.
fn pill_cross(
    id: &'static str,
    label: &'static str,
    cx: &mut Context<QiroApp>,
    on_click: impl Fn(&mut QiroApp, &mut Context<QiroApp>) + 'static,
) -> AnyElement {
    Button::new(id)
        .icon(IconName::X)
        .ghost()
        .with_size(px(34.))
        .rounded(ButtonRounded::Size(px(17.)))
        .tooltip(tr(keys::Q_MISC_HIDE))
        .accessibility_label(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            on_click(this, cx);
        }))
        .into_any_element()
}

/// A button's words: the kit has no size of its own this small.
fn words(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(size))
        .child(text.into())
}

/// One of the two answers of a card that asks something: text of its own
/// colour on nothing, filled while pointed at.
fn answer(id: &'static str, label: &'static str, ink: Hsla, busy: bool, cx: &App) -> Button {
    Button::new(id)
        .child(words(label, 11.))
        .accessibility_label(label)
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(ink)
                .hover_foreground(ink)
                .hover(ink.opacity(0.1))
                .active(ink.opacity(0.16)),
        )
        .font_semibold()
        .h(px(26.))
        .px(px(8.))
        .flex_1()
        .min_w_0()
        .rounded(ButtonRounded::Size(px(10.)))
        .disabled(busy)
}

/// The card that asks: centred words over the two answers.
fn asking_card(
    id: &'static str,
    title: String,
    about: String,
    error: Option<String>,
    yes: AnyElement,
    no: AnyElement,
    theme: &Theme,
) -> AnyElement {
    pill_surface(div().id(id), theme)
        .debug_selector(move || id.into())
        .role(Role::Group)
        .aria_label(title.clone())
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.))
        .px(px(18.))
        .py(px(10.))
        .child(
            div()
                .w_full()
                .text_center()
                .text_size(px(12.))
                .line_height(px(16.))
                .child(title),
        )
        .child(
            div()
                .w_full()
                .text_center()
                .text_size(px(11.))
                .line_height(px(15.))
                .text_color(theme.muted_foreground)
                .child(about),
        )
        .children(error.map(|error| {
            div()
                .w_full()
                .text_center()
                .text_size(px(11.))
                .text_color(danger())
                .child(error)
        }))
        .child(div().w_full().flex().gap(px(8.)).child(yes).child(no))
        .into_any_element()
}

impl QiroApp {
    /// Whether a login waits for the user's answer.
    pub(in crate::ui) fn login_to_review(&self) -> bool {
        self.session()
            .is_some_and(|s| !s.settings.notices.unconfirmed_entries().is_empty())
    }

    /// Follows `state` in `place` and draws its card, sliding open or shut.
    fn notice_in(
        &self,
        place: &NoticePlace,
        state: Option<ListNotice>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        // Another account's notices are not a change of this one's.
        let scope = self.session().and_then(|s| s.my_user_id).unwrap_or(0) as u64;
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let (drawn, moving) = {
            let mut card = place.card.try_borrow_mut().ok()?;
            let drawn = card.follow(state.clone(), scope, animate, now);
            (drawn, card.moving(now))
        };
        if moving {
            self.request_animation_tick_to_end(60, cx);
        }
        let drawn = drawn?;
        let card = self.notice_card(state.unwrap_or(drawn.value), cx);
        let card = if drawn.swap < 1. {
            div().opacity(drawn.swap).child(card).into_any_element()
        } else {
            card
        };
        Some(slide_open(
            card,
            drawn.shown,
            place.size.height.clone(),
            PILL_GUESS,
            px(self.density().sidebar_gap),
            Attached::Top,
        ))
    }

    /// The frozen account's bar, right under the search field.
    pub(in crate::ui) fn frozen_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let shown = matches!(
            self.chat_list.view.filter(),
            ChatListFilter::All | ChatListFilter::Unread
        ) && self.session().is_some_and(|s| s.sync.freeze.is_some());
        self.notice_in(
            &self.frame.surfaces.frozen_notice,
            shown.then_some(ListNotice::Frozen),
            cx,
        )
    }

    /// The frozen account in the column of photos: only the red mark.
    pub(in crate::ui) fn frozen_mark(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.session()?.sync.freeze.as_ref()?;
        Some(
            div()
                .flex()
                .justify_center()
                .child(
                    Button::new("frozen-account-mark")
                        .icon(Icon::new(IconName::CircleAlert).text_color(danger()))
                        .ghost()
                        .tooltip(tr(keys::FROZEN_BAR_TITLE))
                        .accessibility_label(tr(keys::Q_OPS_YOUR_ACCOUNT_IS_FROZEN_VIEW))
                        .on_click(cx.listener(|this, _, _, cx| this.open_frozen_notice(cx))),
                )
                .into_any_element(),
        )
    }

    /// The cards between the folder tabs and the rows: what this device is
    /// doing, and Telegram's own suggestion.
    pub(in crate::ui) fn list_notices(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let own = self
            .live_card()
            .map(ListNotice::Live)
            .or_else(|| self.updated_label().map(ListNotice::Updated));
        let view = self.chat_list.view;
        let main = view.filter() == ChatListFilter::All && view.folder().is_none();
        let asked = main.then(|| self.asked_notice(cx)).flatten();
        let surfaces = &self.frame.surfaces;
        self.notice_in(&surfaces.own_notice, own, cx)
            .into_iter()
            .chain(self.notice_in(&surfaces.asked_notice, asked, cx))
            .collect()
    }

    /// tdesktop's `Priority`: the unreviewed login, the gift auctions, then
    /// the suggestions in their own order.
    pub(in crate::ui) fn asked_notice(&self, cx: &mut Context<Self>) -> Option<ListNotice> {
        if let Some(login) = self.login_card() {
            return Some(ListNotice::Login(login));
        }
        if let Some(auction) = self.auction_card() {
            // The countdown on the button.
            self.request_animation_tick(1, cx);
            return Some(ListNotice::Auction(auction));
        }
        self.suggestion_card().map(ListNotice::Suggestion)
    }

    #[inline(never)]
    fn notice_card(&self, notice: ListNotice, cx: &mut Context<Self>) -> AnyElement {
        match notice {
            ListNotice::Frozen => frozen_card(cx),
            ListNotice::Live(card) => live_card(card, cx),
            ListNotice::Updated(label) => updated_card(label, cx),
            ListNotice::Login(card) => login_card(card, cx),
            ListNotice::Auction(card) => auction_card(card, cx),
            ListNotice::Suggestion(card) if card.suggestion == Suggestion::CheckPhone => {
                phone_card(card, cx)
            }
            ListNotice::Suggestion(card) => self.suggestion_pill(card, cx),
        }
    }

    #[inline(never)]
    fn suggestion_pill(&self, card: SuggestionCard, cx: &mut Context<Self>) -> AnyElement {
        let (tap, dismiss) = (card.suggestion.clone(), card.suggestion.clone());
        let can_hide = !matches!(card.suggestion, Suggestion::LoginEmail { can_hide: false });
        let leading = match (&card.suggestion, card.people.as_slice()) {
            (Suggestion::SetProfilePhoto, _) => Some(photo_mark()),
            (_, []) => None,
            (_, [(id, name)]) => Some(self.user_avatar(*id, name, LEADING)),
            (_, people) => Some(self.stacked_people(people, cx)),
        };
        let trailing = can_hide.then(|| {
            pill_cross(
                "suggestion-dismiss",
                tr(keys::Q_MISC_HIDE_SUGGESTION),
                cx,
                move |this, cx| this.dismiss_suggestion(&dismiss, cx),
            )
        });
        pill(
            Pill {
                id: "suggestion-body",
                leading,
                title: card.title,
                about: card.about,
                about_color: cx.theme().muted_foreground,
                trailing,
            },
            cx.theme(),
            cx.listener(move |this, _, window, cx| this.open_suggestion(&tap, window, cx)),
        )
    }

    /// Up to three photos over each other, the first in front.
    fn stacked_people(&self, people: &[(i64, String)], cx: &App) -> AnyElement {
        let count = people.len().min(3);
        let ring = cx.theme().sidebar;
        let width = STACKED + STACKED_SHIFT * count.saturating_sub(1) as f32;
        let photos = people.iter().take(count).enumerate().rev();
        div()
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(STACKED))
            .children(photos.map(|(ix, (id, name))| {
                div()
                    .absolute()
                    .top(px(-2.))
                    .left(px(STACKED_SHIFT * ix as f32 - 2.))
                    .rounded_full()
                    .border_2()
                    .border_color(ring)
                    .bg(ring)
                    .child(self.user_avatar(*id, name, STACKED))
            }))
            .into_any_element()
    }
}

/// "Add a photo": a camera on the accent.
fn photo_mark() -> AnyElement {
    div()
        .flex_none()
        .size(px(LEADING))
        .rounded_full()
        .bg(accent())
        .flex()
        .items_center()
        .justify_center()
        .child(
            Icon::new(IconName::Camera)
                .size(px(18.))
                .text_color(gpui_kit::white()),
        )
        .into_any_element()
}

#[inline(never)]
fn frozen_card(cx: &mut Context<QiroApp>) -> AnyElement {
    let theme = cx.theme();
    let hover = super::pressable::hover_fill(theme);
    let (muted, line) = (theme.muted_foreground, theme.border);
    div()
        .flex_none()
        .pb(px(4.))
        .border_b_1()
        .border_color(line)
        .child(
            div()
                .id("frozen-account-banner")
                .debug_selector(|| "frozen-account-banner".into())
                .role(Role::Button)
                .aria_label(tr(keys::Q_OPS_YOUR_ACCOUNT_IS_FROZEN_VIEW))
                .tab_index(0)
                .cursor_pointer()
                .rounded(px(16.))
                .px(px(10.))
                .py(px(6.))
                .hover(move |style| style.bg(hover))
                .on_click(cx.listener(|this, _, _, cx| this.open_frozen_notice(cx)))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_semibold()
                        .text_color(danger())
                        .child(tr(keys::FROZEN_BAR_TITLE)),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(tr(keys::Q_OPS_CLICK_TO_VIEW_DETAILS)),
                ),
        )
        .into_any_element()
}

#[inline(never)]
fn live_card(card: LiveCard, cx: &mut Context<QiroApp>) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let ink: Hsla = accent().into();
    let rows: Vec<AnyElement> = card
        .rows
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            let (chat, message) = (row.chat, row.message);
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_size(px(12.)).truncate().child(row.title))
                        .child(
                            div()
                                .text_size(px(11.))
                                .truncate()
                                .text_color(muted)
                                .child(row.detail),
                        ),
                )
                .child(
                    Button::new(("live-share-stop", index as u64))
                        .child(words(tr(keys::Q_OPS_STOP), 11.))
                        .custom(
                            ButtonCustomVariant::new(cx)
                                .foreground(ink)
                                .hover_foreground(ink)
                                .hover(ink.opacity(0.1))
                                .active(ink.opacity(0.16)),
                        )
                        .font_semibold()
                        .h(px(26.))
                        .px(px(8.))
                        .rounded(ButtonRounded::Size(px(10.)))
                        .accessibility_label(tr(keys::Q_OPS_STOP_SHARING_LIVE_LOCATION))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.stop_live_location(chat, message, cx);
                        })),
                )
                .into_any_element()
        })
        .collect();
    pill_surface(div().id("live-share-strip"), cx.theme())
        .debug_selector(|| "live-share-strip".into())
        .role(Role::Group)
        .aria_label(tr(keys::Q_OPS_LIVE_LOCATION_SHARING))
        .flex()
        .flex_col()
        .gap(px(4.))
        .pl(px(18.))
        .pr(px(10.))
        .py(px(8.))
        .child(div().text_size(px(12.)).font_semibold().child(card.label))
        .children(rows)
        .children(
            card.more
                .map(|more| div().text_size(px(11.)).text_color(muted).child(more)),
        )
        .into_any_element()
}

#[inline(never)]
fn updated_card(label: String, cx: &mut Context<QiroApp>) -> AnyElement {
    let trailing = pill_cross(
        "dismiss-update-banner",
        tr(keys::Q_OPS_DISMISS),
        cx,
        |this, cx| this.dismiss_updated_note(cx),
    );
    pill(
        Pill {
            id: "show-release-notes",
            leading: None,
            title: label,
            about: tr(keys::Q_OPS_RELEASE_NOTES).into(),
            about_color: cx.theme().muted_foreground,
            trailing: Some(trailing),
        },
        cx.theme(),
        cx.listener(|this, _, _, cx| this.open_whats_new(cx)),
    )
}

#[inline(never)]
fn login_card(card: LoginCard, cx: &mut Context<QiroApp>) -> AnyElement {
    let busy = card.review.busy();
    let yes = if busy {
        tr(keys::CONTACTS_LOADING)
    } else {
        tr(keys::UNCONFIRMED_AUTH_CONFIRM)
    };
    let yes = answer("unconfirmed-login-yes", yes, accent().into(), busy, cx)
        .on_click(cx.listener(|this, _, _, cx| this.review_new_login(true, cx)))
        .into_any_element();
    let no = answer(
        "unconfirmed-login-no",
        tr(keys::UNCONFIRMED_AUTH_DENY),
        danger().into(),
        busy,
        cx,
    )
    .on_click(cx.listener(|this, _, _, cx| this.review_new_login(false, cx)))
    .into_any_element();
    asking_card(
        "unconfirmed-login-card",
        card.title,
        card.message,
        card.review.error().map(str::to_owned),
        yes,
        no,
        cx.theme(),
    )
}

/// "Is this still your number?": yes hides the question, no says where to
/// change it.
#[inline(never)]
fn phone_card(card: SuggestionCard, cx: &mut Context<QiroApp>) -> AnyElement {
    let keep = card.suggestion;
    let yes = answer(
        "suggestion-phone-yes",
        tr(keys::BOX_YES),
        accent().into(),
        false,
        cx,
    )
    .on_click(cx.listener(move |this, _, _, cx| this.dismiss_suggestion(&keep, cx)))
    .into_any_element();
    let no = answer(
        "suggestion-phone-no",
        tr(keys::BOX_NO),
        accent().into(),
        false,
        cx,
    )
    .on_click(cx.listener(|this, _, _, cx| {
        this.set_note(StatusNote::silent(qiro::phone_suggestion::change_note()));
        cx.notify();
    }))
    .into_any_element();
    asking_card(
        "suggestion-phone",
        card.title,
        card.about,
        None,
        yes,
        no,
        cx.theme(),
    )
}

#[inline(never)]
fn auction_card(card: AuctionCard, cx: &mut Context<QiroApp>) -> AnyElement {
    let theme = cx.theme();
    let about_color = if card.bar.outbid {
        danger().into()
    } else {
        theme.muted_foreground
    };
    let gift = card.gift;
    let button = Button::new("gift-auction-bar-button")
        .accessibility_label(card.bar.button.clone())
        .child(words(card.bar.button, 13.))
        .primary()
        .font_semibold()
        .h(px(22.))
        .px(px(8.))
        .mr(px(6.))
        .rounded(ButtonRounded::Size(px(11.)))
        // The card's own click would open it a second time.
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.open_auction_card(gift, cx);
        }))
        .into_any_element();
    pill(
        Pill {
            id: "gift-auction-bar",
            leading: None,
            title: card.bar.title,
            about: card.bar.text,
            about_color,
            trailing: Some(button),
        },
        cx.theme(),
        cx.listener(move |this, _, _, cx| this.open_auction_card(gift, cx)),
    )
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "list_notices_tests.rs"]
mod tests;

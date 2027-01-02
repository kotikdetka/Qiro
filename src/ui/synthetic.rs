#![deny(clippy::indexing_slicing)]
use super::chat_theme::*;
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use std::time::Duration;
#[derive(Clone)]
pub enum SyntheticKind {
    Text,
    Rtl,
    Emoji,
    /// A photo still "loading": the row owns the timer that ends it, so
    /// dropping the row cancels it.
    ImageLoading(std::rc::Rc<Task<()>>),
    ImageLoaded,
}

#[derive(Clone)]
pub struct SyntheticRow {
    pub chat: qiro::ids::ChatId,
    pub id: u64,
    pub sender: SharedString,
    pub body: SharedString,
    pub kind: SyntheticKind,
    pub outgoing: bool,
}

pub struct SyntheticChat {
    rows: Vec<SyntheticRow>,
    scroller: Entity<MessageScrollerState>,
    next_id: u64,
}

impl SyntheticChat {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let loading = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(900))
                .await;
            this.update(cx, |this, cx| this.finish_image(cx)).ok();
        });
        let rows = vec![
            row(
                qiro::ids::ChatId(0),
                1,
                tr(keys::Q_MISC_ADA),
                tr(keys::Q_MISC_SHORT_LINE),
                SyntheticKind::Text,
                false,
            ),
            row(
                qiro::ids::ChatId(0),
                2,
                tr(keys::Q_MISC_ADA),
                tr(keys::Q_MISC_A_LONGER_PARAGRAPH_USED_TO),
                SyntheticKind::Text,
                false,
            ),
            row(
                qiro::ids::ChatId(0),
                3,
                "نورة",
                "مرحبا — العربية مع English digits 123 ورابط https://example.com",
                SyntheticKind::Rtl,
                false,
            ),
            row(
                qiro::ids::ChatId(0),
                4,
                tr(keys::FROM_YOU),
                tr(keys::Q_MISC_HEBREW_WITH_LATIN_OK_AND),
                SyntheticKind::Emoji,
                true,
            ),
            row(
                qiro::ids::ChatId(0),
                5,
                tr(keys::Q_MISC_ADA),
                tr(keys::Q_MISC_PHOTO_PENDING),
                SyntheticKind::ImageLoading(std::rc::Rc::new(loading)),
                false,
            ),
        ];
        let scroller = cx.new(|cx| {
            let mut state = MessageScrollerState::new(rows.len(), cx);
            state.scroll_to_item(0, cx);
            state
        });
        Self {
            next_id: 6,
            rows,
            scroller,
        }
    }

    pub fn send_text(&mut self, text: String, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        self.rows.push(row(
            qiro::ids::ChatId(0),
            id,
            tr(keys::FROM_YOU),
            text,
            SyntheticKind::Text,
            true,
        ));
        self.scroller.update(cx, |state, cx| {
            state.append(1, cx);
        });
        cx.notify();
    }

    pub fn prepend_older(&mut self, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        self.rows.insert(
            0,
            row(
                qiro::ids::ChatId(0),
                id,
                tr(keys::Q_MISC_ARCHIVE),
                tr(keys::Q_MISC_OLDER_MESSAGE_PREPENDED_THE_VISIBLE),
                SyntheticKind::Text,
                false,
            ),
        );
        self.scroller.update(cx, |state, cx| {
            state.prepend(1, cx);
        });
        cx.notify();
    }

    fn finish_image(&mut self, cx: &mut Context<Self>) {
        if let Some(row) = self
            .rows
            .iter_mut()
            .find(|row| matches!(row.kind, SyntheticKind::ImageLoading(_)))
        {
            // The timer is the task running this: it is let go, not
            // cancelled from inside itself.
            if let SyntheticKind::ImageLoading(timer) =
                std::mem::replace(&mut row.kind, SyntheticKind::ImageLoaded)
                && let Ok(timer) = std::rc::Rc::try_unwrap(timer)
            {
                timer.detach();
            }
            row.body = tr(keys::Q_MISC_PHOTO_LOADED_HEIGHT_CHANGED).into();
        }
        let len = self.rows.len();
        self.scroller.update(cx, |state, cx| {
            let _ = state.remeasure_items(0..len, cx);
        });
        cx.notify();
    }
}

/// Settings → Appearance: bubble look for history message rows (font
/// size + bubble/plain style). Bubble fill colors stay fixed
/// (Telegram-style colored bubbles); `text` is white in bubble mode and
/// the theme foreground in plain mode (computed at the call site, which
/// owns `cx`).
#[derive(Clone, Copy)]
pub(crate) struct BubbleLook {
    pub font: Pixels,
    pub plain: bool,
    pub text: Hsla,
    /// The bubble continues the previous bubble of the same sender
    /// (Telegram Desktop's grouping): its top corner on the avatar side is
    /// small.
    pub joined_above: bool,
    /// The next bubble is the same sender's: the bottom corner on the
    /// avatar side is small (Qiro draws no tail).
    pub joined_below: bool,
    /// The chat's emoji theme: fill of outgoing bubbles.
    pub out_fill: Option<super::bubble_theme::OutgoingFill>,
    /// How selected the row is, `0..=1` (the check's progress): the
    /// bubble fades to its selected colour (tdesktop `msg*BgSelected`).
    pub selected: f32,
    /// "Adaptive layout for wide screens" is in effect (`chat_wide`):
    /// outgoing bubbles sit on the left like incoming ones.
    pub wide: bool,
    /// The history's width at the last paint: a narrow history narrows
    /// the bubbles (`bubble_width::BubbleRoom`).
    pub history: qiro::bubble_layout::HistoryWidth,
}

impl BubbleLook {
    /// Fill of an outgoing bubble: the chat theme's (its mean when it is
    /// a gradient), else the palette's own.
    pub(crate) fn outgoing_fill(&self) -> Rgba {
        super::bubble_theme::outgoing_bubble_color(self.out_fill)
    }

    /// Text on an outgoing bubble: white, unless a light theme fill needs
    /// dark text.
    pub(crate) fn outgoing_text(&self) -> Hsla {
        self.out_fill
            .map_or_else(|| Hsla::from(text_on_fill()), |fill| fill.text())
    }
}

/// `a` faded toward `b` by `t` (`0..=1`).
pub(super) fn mix_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0., 1.);
    let m = |x: f32, y: f32| x + (y - x) * t;
    Rgba {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
        a: m(a.a, b.a),
    }
}

/// Radius of a corner that joins a neighbouring bubble (tdesktop
/// `bubbleRadiusSmall` = `roundRadiusLarge`, 6).
pub(in crate::ui) const JOINED_RADIUS: f32 = 6.0;

impl BubbleLook {
    /// Pre-login synthetic placeholder: today's fixed look.
    pub(crate) fn demo() -> Self {
        Self {
            font: px(13.),
            plain: false,
            text: Hsla::from(rgb(0xffffff)),
            joined_above: false,
            joined_below: false,
            selected: 0.,
            out_fill: None,
            wide: false,
            history: qiro::bubble_layout::HistoryWidth::WIDE,
        }
    }
}

/// Grouped corners, as in Qiro (no tails): every corner is large; on the
/// side facing the sender's avatar a corner that joins a bubble of the
/// same sender above or below is small.
fn bubble_corners(
    content: component::bubble::BubbleContent,
    right: bool,
    look: BubbleLook,
) -> component::bubble::BubbleContent {
    if look.plain {
        return content;
    }
    let small = px(JOINED_RADIUS);
    // shortcut: a fixed 16 ignores a theme squared to radius 0; read the
    // theme here if that setting ever reaches bubbles.
    let content = content.rounded(px(super::bubble_theme::BUBBLE_RADIUS));
    if right {
        content
            .when(look.joined_above, |this| this.rounded_tr(small))
            .when(look.joined_below, |this| this.rounded_br(small))
    } else {
        content
            .when(look.joined_above, |this| this.rounded_tl(small))
            .when(look.joined_below, |this| this.rounded_bl(small))
    }
}

fn row(
    chat: qiro::ids::ChatId,
    id: u64,
    sender: impl Into<SharedString>,
    body: impl Into<SharedString>,
    kind: SyntheticKind,
    outgoing: bool,
) -> SyntheticRow {
    SyntheticRow {
        chat,
        id,
        sender: sender.into(),
        body: body.into(),
        kind,
        outgoing,
    }
}

impl Render for SyntheticChat {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows.clone();
        div()
            .id("history")
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .min_w_0()
            .px_3()
            .pt_2()
            .child(
                MessageScroller::new(
                    "synthetic-history",
                    self.scroller.clone(),
                    move |ix, _, _| {
                        rows.get(ix)
                            .cloned()
                            .map(message_bubble)
                            .unwrap_or_else(|| div().into_any_element())
                    },
                )
                .jump_button(false)
                .scrollbar(false)
                .size_full()
                .min_h_0(),
            )
    }
}

/// What a click on a sender's name does.
pub(crate) type SenderClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// kit Phase 4: optional per-message chrome for the shared kit shell.
/// Bundled so the bubble helpers keep one extra parameter instead of three.
#[derive(Default)]
pub(crate) struct MessageChrome {
    /// Incoming sender name → kit `MessageHeader` (above the bubble).
    /// `None` renders no header (outgoing messages never had one).
    pub sender: Option<SharedString>,
    /// The sender's name color (groups); `None` keeps the default text.
    pub sender_color: Option<Hsla>,
    /// The Premium status or star after the sender's name
    /// (`status_emoji::sender_status_element`).
    pub sender_status: Option<AnyElement>,
    /// The sender's tag in the group, at the right end of the name line.
    pub sender_badge: Option<qiro::inline_members::MemberBadge>,
    /// A click on the sender's name opens their profile, like the avatar.
    pub sender_click: Option<SenderClick>,
    /// "via @bot" and "for Ann" after the name and its status.
    pub sender_after: Vec<AnyElement>,
    /// The sender's boosts of the group, after the tag.
    pub sender_boosts: i32,
    /// Incoming sender avatar → kit `Message` avatar slot. `None` where the
    /// sender can't be identified (groups) — never invented.
    pub avatar: Option<AnyElement>,
    /// `HH:MM` + delivery checkmarks, painted inside the bubble at its
    /// bottom-right corner. `None` hides the footer.
    pub footer: Option<AnyElement>,
    /// The body already ends with trailing space reserved for the footer
    /// (`rich_text_reserving`), so the footer overlays the last text line
    /// instead of taking a line of its own.
    pub footer_inline: bool,
    /// The bubble ends with a picture: paint the footer on it as a pill.
    pub footer_overlay: bool,
    /// Builds `footer` again: an animation layer drawing a video under the
    /// pill redraws the pill above it (`anim_layer::mirror`).
    pub footer_rebuild: Option<std::rc::Rc<dyn Fn() -> Option<AnyElement>>>,
    /// Media-led bubble: thin inset instead of text padding.
    pub media_led: bool,
    /// The media stands on its own (`qiro::media_bubble`): no fill,
    /// border or gradient, and the media carries its own time pill
    /// (`media_footer_pill`).
    pub bubbleless: bool,
    /// Its last part stands on the chat background (big emoji, a sticker,
    /// a round video, reactions under a bare picture): the next message of
    /// the run keeps `BARE_GAP` more away.
    pub ends_bare: bool,
    /// Control in the bubble's top-right corner, under the pointer (message
    /// actions, `history::row_hover`). Right-click opens the same menu.
    pub actions: Option<AnyElement>,
    /// Full-width bar under the footer (the comments / replies bar).
    pub bottom_bar: Option<AnyElement>,
    /// Under the bubble, outside it, as wide as it: the inline keyboard
    /// (Telegram Desktop hangs `ReplyKeyboard` below the bubble).
    pub below: Option<AnyElement>,
    /// Content width of the picture / video / GIF / album that leads the
    /// bubble. The media decides the bubble's width (Telegram Desktop's
    /// `Photo::countCurrentSize`): captions, reactions and the footer wrap
    /// to it instead of widening the bubble.
    pub media_width: Option<Pixels>,
    /// The bubble's outer width limit when a monospace block needs more
    /// than `msgMaxWidth` (`bubble_width::bubble_width_limit`).
    pub max_width: Option<Pixels>,
}

/// Room under a message without a bubble, on top of the run's own gap.
const BARE_GAP: f32 = 6.;
/// The time pill's distance from the picture's right and bottom edges.
const MEDIA_PILL_INSET: f32 = 10.;
/// The time pill's padding beside the time (`px_1p5`).
const MEDIA_PILL_PAD_X: f32 = 6.;

/// The time on a picture: a dark pill in the bottom-right corner of the
/// nearest positioned parent (the bubble, or a bubble-less media block).
/// The hover group whose pointer shows a media bubble's time pill.
pub(crate) const MEDIA_TIME_GROUP: &str = "media-time";

pub(crate) fn media_footer_pill(
    footer: AnyElement,
    rebuild: Option<std::rc::Rc<dyn Fn() -> Option<AnyElement>>>,
) -> AnyElement {
    let pill = |footer: AnyElement| {
        div()
            .px(px(MEDIA_PILL_PAD_X))
            .rounded_full()
            .bg(gpui_kit::black().opacity(0.45))
            .text_color(gpui_kit::white())
            .child(footer)
    };
    // Qiro: the time over media shows only while the pointer is on
    // the bubble (`MEDIA_TIME_GROUP`).
    let pill_at = |footer| {
        pill(footer)
            .opacity(0.)
            .group_hover(MEDIA_TIME_GROUP, |style| style.opacity(1.))
            .absolute()
            .right(px(MEDIA_PILL_INSET))
            .bottom(px(MEDIA_PILL_INSET))
    };
    match rebuild {
        // Over an inline video the history's animation layer draws: it
        // draws the pill again, above the video.
        Some(rebuild) => super::anim_layer::mirror(pill_at(footer), move || {
            pill(rebuild().unwrap_or_else(|| Empty.into_any_element())).into_any_element()
        })
        .into_any_element(),
        None => pill_at(footer).into_any_element(),
    }
}

/// The time in the bubble's bottom right corner: 5 px under the last
/// line's own place and 2 px into the side padding (Telegram Desktop
/// `msgDateDelta`). A `media_led` bubble has no padding of its own. A `plain`
/// message (sticker, dice, big emoji) has no bubble to reach into: there the
/// offset would push the time onto the next message.
pub(crate) fn time_corner(footer: AnyElement, media_led: bool, plain: bool) -> Div {
    div()
        .flex_none()
        .map(|this| {
            if plain {
                this
            } else if media_led {
                this.pr(px(10.)).pb(px(3.))
            } else {
                this.mr(px(-2.)).mb(px(-5.))
            }
        })
        .child(footer)
}

/// Width the time/receipt footer needs inside a bubble (`21:44 ✓✓` at
/// `text_xs` plus breathing room). Outgoing rows carry delivery marks.
pub(crate) fn footer_reserve(outgoing: bool) -> Pixels {
    // `:56` when message times carry seconds.
    let seconds = if qiro::extras::shows_seconds() {
        16.
    } else {
        0.
    };
    if outgoing {
        px(62. + seconds)
    } else {
        px(46. + seconds)
    }
}

pub(crate) fn session_bubble_quoted(
    chat: qiro::ids::ChatId,
    id: u64,
    chrome: MessageChrome,
    body: impl Into<SharedString>,
    outgoing: bool,
    extra: Option<AnyElement>,
    quote: Option<AnyElement>,
    look: BubbleLook,
) -> AnyElement {
    message_bubble_with_quote(
        row(
            chat,
            id,
            chrome.sender.clone().unwrap_or_default(),
            body,
            SyntheticKind::Text,
            outgoing,
        ),
        extra,
        quote,
        None,
        chrome,
        look,
    )
}

pub(crate) fn session_bubble_rich(
    chat: qiro::ids::ChatId,
    id: u64,
    chrome: MessageChrome,
    outgoing: bool,
    body: AnyElement,
    extra: Option<AnyElement>,
    quote: Option<AnyElement>,
    look: BubbleLook,
) -> AnyElement {
    message_bubble_with_quote(
        row(
            chat,
            id,
            chrome.sender.clone().unwrap_or_default(),
            "",
            SyntheticKind::Text,
            outgoing,
        ),
        extra,
        quote,
        Some(body),
        chrome,
        look,
    )
}

fn message_bubble(row: SyntheticRow) -> AnyElement {
    let chrome = MessageChrome {
        sender: Some(row.sender.clone()),
        ..Default::default()
    };
    message_bubble_with_quote(row, None, None, None, chrome, BubbleLook::demo())
}

/// The sender's boosts of the group: a bolt, and how many past one.
fn boost_mark(boosts: i32, ink: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::NORMAL)
        .text_color(ink)
        .child(component::Icon::new(gpui_kit::assets::IconName::Zap).size(px(12.)))
        .when(boosts > 1, |this| this.child(boosts.to_string()))
}

fn message_bubble_with_quote(
    row: SyntheticRow,
    extra: Option<AnyElement>,
    quote: Option<AnyElement>,
    body_el: Option<AnyElement>,
    chrome: MessageChrome,
    look: BubbleLook,
) -> AnyElement {
    let image_h = match row.kind {
        SyntheticKind::ImageLoading(_) => px(40.),
        SyntheticKind::ImageLoaded => px(96.),
        _ => px(0.),
    };
    let rtl = matches!(row.kind, SyntheticKind::Rtl | SyntheticKind::Emoji);
    let body = row.body.clone();
    let has_body = !body.is_empty();
    let rich_body = body_el.is_some();
    let MessageChrome {
        sender,
        sender_color,
        sender_status,
        sender_badge,
        sender_click,
        sender_after,
        sender_boosts,
        avatar,
        footer,
        footer_inline,
        footer_overlay,
        footer_rebuild,
        media_led,
        bubbleless,
        ends_bare,
        actions,
        bottom_bar,
        below,
        media_width,
        max_width,
    } = chrome;
    let bare_sender = sender_status.is_none()
        && sender_badge.is_none()
        && sender_after.is_empty()
        && sender_boosts < 1;
    let room =
        super::history::bubble_width::BubbleRoom::new(look.history, avatar.is_some(), look.plain);
    // tdesktop `Element::hasRightLayout`: the wide layout keeps outgoing
    // messages on the left, tail and all; only their colors differ.
    let right = qiro::chat_wide::has_right_layout(row.outgoing, look.wide);
    let alignment = if right {
        component::message::MessageAlignment::End
    } else {
        component::message::MessageAlignment::Start
    };
    // kit Phase 4: the bubble surface keeps the Phase 0 palette
    // (`accent_strong()` / `bg_bubble_incoming()`); the kit only supplies
    // the shape/chrome, never the colors. Sender and footer live in the kit
    // `MessageHeader` / `MessageFooter` slots — the header above the bubble,
    // the footer below it, right-aligned like the old in-bubble timestamp.
    // Settings → Appearance: font size + bubble/plain style ride on top —
    // `look.text` overrides the text color; plain mode renders the kit
    // `Ghost` variant (no surface, padding, or border).
    // A theme with several outgoing colors: the bubble shows its slice of
    // the gradient laid over the message area.
    let gradient = look
        .out_fill
        .filter(|_| row.outgoing && !look.plain && !bubbleless)
        .and_then(|fill| {
            super::bubble_theme::gradient_layer(
                fill,
                look.joined_above,
                look.joined_below,
                look.selected,
            )
        });
    let bubble_content = component::bubble::BubbleContent::new()
        .relative()
        .children(gradient)
        // Where a delete's dust starts.
        .child(super::vanish::bubble_tracker(qiro::ids::ChatMessage::new(
            row.chat,
            qiro::ids::MessageId(row.id as i64),
        )))
        .when(!look.plain && !bubbleless, |this| {
            let (fill, picked) = if row.outgoing {
                let fill = look.outgoing_fill();
                (fill, super::chat_theme::bg_bubble_outgoing_selected(fill))
            } else {
                (
                    bg_bubble_incoming(),
                    super::chat_theme::bg_bubble_incoming_selected(),
                )
            };
            this.bg(mix_rgba(fill, picked, look.selected))
        })
        .when(bubbleless, |this| {
            this.bg(gpui_kit::transparent_black()).border_0()
        })
        .text_color(if look.plain {
            look.text
        } else if row.outgoing {
            look.outgoing_text()
        } else {
            Hsla::from(text_bright())
        })
        .when(rtl, |this| this.text_right())
        .map(|this| bubble_corners(this, right, look))
        // Telegram Desktop names a group sender inside the bubble, on its
        // first line, in the sender's color. Bubble-less rows (stickers,
        // round videos, big emoji) keep the name above instead.
        .when_some(sender.clone().filter(|_| !look.plain), |this, sender| {
            this.child(
                div()
                    .id("sender")
                    .role(Role::Label)
                    .aria_label(sender.clone())
                    .when(media_led, |this| this.px_3().pt_1())
                    .when_some(sender_click, |this, click| {
                        this.cursor_pointer().on_click(click)
                    })
                    .pb_0p5()
                    .text_size(look.font)
                    .font_weight(FontWeight::SEMIBOLD)
                    // On the outgoing fill the name is the bubble's own
                    // text: a peer colour would sink into it.
                    .when_some(sender_color.filter(|_| !row.outgoing), |this, color| {
                        this.text_color(color)
                    })
                    .map(|this| match bare_sender {
                        true => this.truncate().child(sender),
                        // The status sits right after the name, which
                        // shortens first (`Message::paintFromName`); the
                        // tag ends the line.
                        false => this
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().min_w_0().truncate().child(sender))
                            .children(sender_status)
                            .children(sender_after)
                            .when(sender_badge.is_some() || sender_boosts > 0, |this| {
                                let muted = super::message_text::message_muted();
                                this.child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .gap_1()
                                        .ml_auto()
                                        .pl_2()
                                        .children(sender_badge.map(|badge| {
                                            super::chrome::person_row::member_tag(
                                                &badge, 0.15, muted,
                                            )
                                        }))
                                        .when(sender_boosts > 0, |this| {
                                            this.child(boost_mark(sender_boosts, muted))
                                        }),
                                )
                            }),
                    }),
            )
        })
        // Media running to the edges leaves the header its own padding.
        .when_some(quote, |this, quote| {
            this.child(
                div()
                    .when(media_led && !look.plain, |this| this.px_2().pt_1().pb_1())
                    .child(quote),
            )
        })
        .when_some(body_el, |this, body_el| this.child(body_el))
        .when(!rich_body && has_body, |this| {
            this.child(
                div()
                    .id("body")
                    .role(Role::Label)
                    .aria_label(body.clone())
                    .text_size(look.font)
                    .child(body),
            )
        })
        .when(image_h > px(0.), |this| {
            this.child(
                div()
                    .mt_2()
                    .w(px(240.))
                    .h(image_h)
                    .rounded_md()
                    .bg(fill_muted())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if matches!(row.kind, SyntheticKind::ImageLoaded) {
                        tr(keys::Q_MISC_IMAGE_4_3)
                    } else {
                        tr(keys::Q_MISC_LOADING_IMAGE)
                    }),
            )
        })
        .when_some(extra, |this, el| this.child(el))
        .relative()
        // Telegram Desktop `msgMaxWidth`: the widest a bubble gets, less in
        // a narrow history (`BubbleRoom`). A wide monospace block lifts it
        // (`monospaceMaxWidth`); the kit bubble's 80% share caps that one.
        .max_w(max_width.unwrap_or(px(room.outer() as f32)))
        .line_height(relative(super::message_text::LINE_HEIGHT))
        // The picture runs to the bubble's edge: the kit's clear border
        // would show the bubble's color around it.
        .when(media_led && !look.plain, |this| this.p_0().border_0())
        .when_some(media_width, |this, width| {
            this.w(super::message_media::bubble_outer_width(
                width,
                media_led,
                look.plain || bubbleless,
            ))
        })
        .map(|this| match footer {
            Some(footer) if footer_overlay => this.child(media_footer_pill(footer, footer_rebuild)),
            Some(footer) if footer_inline => {
                // On the last line of the text, over the comments bar if any.
                let bottom = if bottom_bar.is_some() {
                    super::threads::BAR_SPAN + 6.
                } else {
                    3.
                };
                this.child(
                    div()
                        .absolute()
                        .right(px(10.))
                        .bottom(px(bottom))
                        .child(footer),
                )
            }
            // The comments bar closes the bubble, not the time.
            Some(footer) if bottom_bar.is_some() => this.child(
                div()
                    .flex()
                    .justify_end()
                    .mt_0p5()
                    .when(media_led && !look.plain, |line| line.px_3())
                    .child(footer),
            ),
            Some(footer) => this.child(
                div()
                    .flex()
                    .justify_end()
                    .child(time_corner(footer, media_led, look.plain)),
            ),
            None => this,
        })
        .when_some(bottom_bar, |this, bar| {
            this.child(div().when(media_led, |bar| bar.px_3()).child(bar))
        });
    let mut bubble = component::bubble::Bubble::new()
        .alignment(alignment)
        .content(bubble_content);
    // Hover-revealed actions anchored just outside the bubble's side edge
    // (right of incoming, left of outgoing), so they never cover its text
    // or time. The kit's reaction region is the bubble-anchored slot that
    // isn't clipped by the surface; restyle it to a bare container.
    if let Some(actions) = actions {
        let (side_alignment, outside) = if right {
            (component::message::MessageAlignment::Start, true)
        } else {
            (component::message::MessageAlignment::End, false)
        };
        let region = component::bubble::BubbleReactions::new()
            .side(component::bubble::BubbleReactionSide::Top)
            .alignment(side_alignment)
            // As tall as the bubble: the summary at its top, the share
            // button at its foot.
            .top(px(2.))
            .bottom(px(qiro::corner_buttons::SHARE_BOTTOM))
            .items_stretch()
            .p_0()
            .border_0()
            .bg(gpui_kit::transparent_black())
            .map(|this| {
                if outside {
                    this.left(px(-qiro::corner_buttons::SPAN))
                } else {
                    this.right(px(-qiro::corner_buttons::SPAN))
                }
            })
            .child(actions);
        bubble = bubble.reactions(region);
    }
    if look.plain {
        bubble = bubble.with_variant(component::bubble::BubbleVariant::Ghost);
    }
    let content = match below {
        Some(below) => component::message::MessageContent::new().child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .max_w(max_width.unwrap_or(px(room.outer() as f32)))
                // The kit's 80% cap would be of this shrink-wrapped column
                // and wrap the text; the column carries the limit instead.
                .child(bubble.max_w_full())
                // The bubble sets the width; the keyboard takes it and adds
                // none of its own, so the text never rewraps under it.
                .child(div().w(px(0.)).min_w_full().child(below)),
        ),
        None => component::message::MessageContent::new().bubble(bubble),
    };
    let mut message = component::message::Message::new()
        .alignment(alignment)
        .content(content);
    if let Some(sender) = sender.filter(|_| look.plain) {
        message = message.header(
            component::message::MessageHeader::new().child(
                div()
                    .id("sender")
                    .role(Role::Label)
                    .aria_label(sender.clone())
                    .font_weight(FontWeight::SEMIBOLD)
                    .when_some(sender_color, |this, color| this.text_color(color))
                    .child(sender)
                    .into_any_element(),
            ),
        );
    }
    if let Some(avatar) = avatar {
        // Transparent slot: real avatars paint their own background, and
        // the in-run spacer must stay invisible.
        message = message.avatar_slot(
            component::message::MessageAvatar::new()
                .bg(gpui_kit::transparent_black())
                .child(avatar),
        );
    }
    div()
        .id(("row", row.id))
        .group(MEDIA_TIME_GROUP)
        .w_full()
        .when(ends_bare && look.joined_below, |this| this.pb(px(BARE_GAP)))
        .child(message)
        .into_any_element()
}

#[cfg(test)]
mod time_corner_tests {
    use super::{Empty, IntoElement as _, Styled as _, px, time_corner};

    /// The time reaches into a bubble's padding, and with no bubble it stays
    /// inside its own message.
    #[test]
    fn a_time_without_a_bubble_stays_off_the_next_message() {
        let below = |media_led, plain| {
            let mut corner = time_corner(Empty.into_any_element(), media_led, plain);
            corner.style().margin.bottom
        };
        assert_eq!(below(false, false), Some(px(-5.).into()));
        assert_eq!(below(false, true), None);
        assert_eq!(below(true, true), None);
    }
}

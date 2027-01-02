//! What a gift's box shows of a plain gift, and the lines every own gift
//! has under its table (tdesktop `settings_credits_graphics.cpp`
//! `GenericCreditsEntryBox`, `AddStarGiftTable`): the sticker among golden
//! stars, who sent it, when, what it costs, whether it is on the profile,
//! and the one button at the bottom.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::earn::stars_label;
use super::message_text::format_unix_date_time;
use super::profile_gift_box::{COVER_STICKER, text_cell};
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with, trn, trn_with};
use qiro::power_saving;
use qiro::premium_hub::gift_view::GiftForm;
use qiro::premium_hub::{ReceivedGift, group_digits};
use qiro::state::Session;
use qiro::telegram::envelope::MessageSender;
use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::time::Instant;

/// The height the sticker takes above the title.
const COVER_HEIGHT: f32 = 135.;
const PARTICLES: u32 = 36;
/// The golds of the stars (tdesktop `StarParticles`, `Type::RadialInside`).
const GOLDS: [u32; 3] = [0xFFD666, 0xFFBE3C, 0xFFECAA];

/// `n`-th random number in 0..1 of particle `index`; always the same.
fn random(index: u32, n: u32) -> f32 {
    let mut x = index.wrapping_mul(0x9E37_79B9) ^ n.wrapping_mul(0x85EB_CA6B) ^ 0x5BD1_E995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x % 10_000) as f32 / 9_999.
}

/// A star flying from the middle of the cover out of it, over and over.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Star {
    /// Shares of the cover.
    x: f32,
    y: f32,
    scale: f32,
    /// Radians.
    turn: f32,
    alpha: f32,
}

fn star_at(index: u32, seconds: f32) -> Star {
    let angle = random(index, 0) * TAU;
    let speed = (0.3 + random(index, 1) * 0.5) * 0.05;
    // Until it is a tenth of the cover outside, in its direction.
    let (dx, dy) = (angle.cos(), angle.sin());
    let reach = 0.6 / dx.abs().max(dy.abs());
    let way = (random(index, 2) * reach + speed * seconds) % reach;
    let spin = random(index, 3);
    Star {
        x: 0.5 + dx * way,
        y: 0.5 + dy * way,
        scale: 0.3 + random(index, 4) * 0.7,
        turn: spin * TAU + (spin - 0.5) * TAU / 2. * seconds,
        alpha: 0.3 + random(index, 5) * 0.7,
    }
}

/// Golden stars behind the sticker; they stand still with animations off.
pub(super) fn golden_stars() -> impl IntoElement {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let moving = !power_saving::on(power_saving::Flag::StickersPanel);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let seconds = if moving {
                window.request_animation_frame();
                EPOCH.get_or_init(Instant::now).elapsed().as_secs_f32()
            } else {
                0.
            };
            for index in 0..PARTICLES {
                let star = star_at(index, seconds);
                let gold = GOLDS
                    .get(index as usize % GOLDS.len())
                    .copied()
                    .unwrap_or(super::earn::STAR_GOLD);
                let centre = point(
                    bounds.origin.x + bounds.size.width * star.x,
                    bounds.origin.y + bounds.size.height * star.y,
                );
                let corners: Vec<_> = (0..8)
                    .map(|corner| {
                        let radius = if corner % 2 == 0 { 7. } else { 2.8 } * star.scale;
                        let angle = star.turn + corner as f32 * TAU / 8.;
                        centre + point(px(radius * angle.cos()), px(radius * angle.sin()))
                    })
                    .collect();
                let mut path = PathBuilder::fill();
                path.add_polygon(&corners, true);
                if let Ok(path) = path.build() {
                    window.paint_path(path, Hsla::from(rgb(gold)).opacity(star.alpha));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// A small button after a value in the table (tdesktop
/// `starGiftSmallButton`).
fn small_button(id: &'static str, label: String, cx: &App) -> Stateful<Div> {
    let accent = cx.theme().primary;
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .flex_none()
        .h(px(18.))
        .px(px(6.))
        .rounded(px(9.))
        .flex()
        .items_center()
        .bg(accent.opacity(0.12))
        .hover(move |s| s.bg(accent.opacity(0.2)))
        .text_size(px(12.))
        .text_color(accent)
        .cursor_pointer()
        .role(gpui_kit::Role::Button)
        .child(label)
}

fn is_user(who: Option<MessageSender>, me: Option<i64>) -> bool {
    matches!(who, Some(MessageSender::User { user_id }) if Some(user_id) == me)
}

/// The title of a plain gift's box.
fn plain_title(gift: &ReceivedGift, me: Option<i64>, mine: bool) -> &'static str {
    let (from_me, to_me) = (is_user(gift.sender, me), is_user(gift.receiver, me));
    tr(if from_me && (to_me || mine) {
        keys::ACTION_GIFT_SELF_SUBTITLE
    } else if from_me {
        keys::CREDITS_BOX_HISTORY_ENTRY_GIFT_SENT
    } else if gift.was_converted {
        keys::CREDITS_BOX_HISTORY_ENTRY_GIFT_CONVERTED
    } else if !mine {
        keys::GIFT_LINK_LABEL_GIFT
    } else {
        keys::CREDITS_BOX_HISTORY_ENTRY_GIFT_NAME
    })
}

impl QiroApp {
    /// The sticker among the stars, the title and who released the gift.
    pub(super) fn plain_gift_cover(
        &self,
        gift: &ReceivedGift,
        mine: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let roots = self.media_display_roots();
        let me = self.session().and_then(|s| s.my_user_id);
        let sticker = self.gift_sticker(
            ("profile-gift-sticker", 0),
            gift.gift.sticker.as_ref(),
            COVER_STICKER,
            &roots,
            cx,
        );
        let publisher = self.publisher_link(gift.gift.publisher_chat_id, cx);
        div()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(COVER_HEIGHT))
                    .pt(px(10.))
                    .flex()
                    .justify_center()
                    .overflow_hidden()
                    .child(golden_stars())
                    .child(sticker),
            )
            .child(
                div()
                    .px(px(24.))
                    .text_size(px(17.))
                    .line_height(px(24.))
                    .font_semibold()
                    .text_center()
                    .child(plain_title(gift, me, mine)),
            )
            .children(publisher.map(|link| {
                link.mt(px(4.))
                    .text_size(px(13.))
                    .text_color(cx.theme().muted_foreground)
            }))
            .children(gift.was_refunded.then(|| {
                div()
                    .mt(px(4.))
                    .text_size(px(13.))
                    .text_color(cx.theme().danger)
                    .child(tr(keys::ACTION_GIFT_REFUNDED))
            }))
    }

    /// From, date, value, how many are left and whether it can become
    /// unique.
    pub(super) fn plain_gift_rows(
        &self,
        session: &Session,
        gift: &ReceivedGift,
        mine: bool,
        cx: &mut Context<Self>,
    ) -> Vec<(String, AnyElement)> {
        let me = session.my_user_id;
        let mut rows = Vec::new();
        let hidden = || text_cell(tr(keys::Q_MONEY_HIDDEN_SENDER).to_string());
        if is_user(gift.sender, me) {
            // To someone else: who has it. To oneself: no row.
            if let Some(to) = gift.receiver.filter(|to| !is_user(Some(*to), me)) {
                rows.push((
                    tr(keys::CREDITS_BOX_HISTORY_ENTRY_PEER).to_string(),
                    self.peer_cell(session, to, cx),
                ));
            }
        } else {
            let sender = gift.sender.filter(|_| mine || !gift.is_private);
            let cell = match sender {
                Some(sender) => {
                    let back = match sender {
                        MessageSender::User { user_id }
                            if mine && !session.is_bot_user(user_id) =>
                        {
                            Some(
                                small_button(
                                    "gift-send-back",
                                    tr(keys::GIFT_SEND_SMALL).to_string(),
                                    cx,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.open_send_gift_to_user(user_id, window, cx);
                                    },
                                )),
                            )
                        }
                        _ => None,
                    };
                    with_button(self.peer_cell(session, sender, cx), back)
                }
                None => hidden(),
            };
            rows.push((tr(keys::Q_MONEY_FROM).to_string(), cell));
        }
        if gift.date > 0 {
            rows.push((
                tr(keys::GIFT_RESALE_DATE).to_string(),
                text_cell(format_unix_date_time(i64::from(gift.date))),
            ));
        }
        if gift.gift.star_count > 0 {
            let id = gift.id.clone();
            let sell = (mine && gift.can_convert()).then(|| {
                small_button(
                    "gift-convert",
                    trn(keys::GIFT_SELL_SMALL, gift.sell_star_count),
                    cx,
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.ask_convert_gift(Some(id.clone()), cx)),
                )
            });
            rows.push((
                tr(keys::GIFT_LINK_LABEL_VALUE).to_string(),
                with_button(
                    stars_label(13., group_digits(gift.gift.star_count)).into_any_element(),
                    sell,
                ),
            ));
        }
        if let Some((total, left)) = gift.gift.supply.filter(|_| !gift.was_refunded) {
            let amount = group_digits(total);
            rows.push((
                tr(keys::GIFT_AVAILABILITY).to_string(),
                text_cell(if left > 0 {
                    trn_with(keys::GIFT_AVAILABILITY_LEFT, left, &[("amount", &amount)])
                } else {
                    tr_with(keys::GIFT_AVAILABILITY_NONE, &[("amount", &amount)])
                }),
            ));
        }
        if gift.can_be_upgraded && !gift.was_refunded {
            rows.push((
                tr(keys::GIFT_UNIQUE_STATUS).to_string(),
                text_cell(tr(keys::GIFT_UNIQUE_STATUS_NON).to_string()),
            ));
        }
        rows
    }

    /// "This gift is visible on your page. Hide ›" under the table of an
    /// own gift.
    pub(super) fn gift_shown_hint(
        &self,
        gift: &ReceivedGift,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !gift.can_toggle() {
            return None;
        }
        let unique = gift.gift.upgraded;
        let saved = gift.is_saved;
        // Without Upgrade, the main button itself shows a hidden gift.
        let link = if saved {
            Some(keys::GIFT_VISIBLE_HIDE_ARROW)
        } else {
            gift.upgrade_cost(true)
                .map(|_| keys::GIFT_VISIBLE_SHOW_ARROW)
        };
        let mut text = tr(if saved {
            keys::GIFT_VISIBLE_HINT
        } else if unique {
            keys::GIFT_HIDDEN_UNIQUE
        } else {
            keys::GIFT_HIDDEN_HINT
        })
        .to_string();
        let mut range = None;
        if let Some(link) = link {
            text.push(' ');
            let from = text.len();
            text.push_str(&tr_with(link, &[("arrow", "\u{203A}")]));
            range = Some(from..text.len());
        }
        if gift.is_private && gift.sender.is_some() && !unique {
            text.push_str("\n\n");
            text.push_str(tr(keys::GIFT_ANONYMOUS_HINT));
        }
        let ink = HighlightStyle {
            color: Some(cx.theme().primary),
            ..Default::default()
        };
        let ranges: Vec<_> = range.into_iter().collect();
        let marks: Vec<_> = ranges.iter().cloned().map(|range| (range, ink)).collect();
        let app = cx.entity().downgrade();
        let id = gift.id.clone();
        Some(
            div()
                .debug_selector(|| "gift-shown-hint".to_string())
                .w_full()
                .px(px(8.))
                .pb(px(16.))
                .text_center()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(cx.theme().muted_foreground)
                .child(
                    InteractiveText::new(
                        "gift-toggle-saved",
                        StyledText::new(text).with_highlights(marks),
                    )
                    .on_click(ranges, move |_, _, cx| {
                        let _ = app.update(cx, |this, cx| {
                            this.toggle_gift(id.clone(), !saved, cx);
                        });
                    }),
                )
                .into_any_element(),
        )
    }

    /// The one button under an own gift: Upgrade, Display on my Page;
    /// `None` is OK.
    pub(super) fn own_gift_button(
        &self,
        gift: &ReceivedGift,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        if let Some(cost) = gift.upgrade_cost(true) {
            let label = if cost == 0 {
                keys::GIFT_UPGRADE_FREE
            } else {
                keys::GIFT_UNIQUE_UPGRADE
            };
            return Some(
                Button::new("gift-upgrade")
                    .label(tr(label))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.set_gift_form(Some(GiftForm::upgrade(false)), window, cx);
                    })),
            );
        }
        if gift.is_saved || !gift.can_toggle() {
            return None;
        }
        let id = gift.id.clone();
        Some(
            Button::new("gift-show-on-page")
                .label(tr(keys::GIFT_SHOW_ON_PAGE))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_gift(id.clone(), true, cx);
                })),
        )
    }
}

/// A value and the small button after it.
fn with_button(value: AnyElement, button: Option<Stateful<Div>>) -> AnyElement {
    let Some(button) = button else {
        return value;
    };
    div()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(8.))
        .gap_y(px(2.))
        .child(value)
        .child(button)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{PARTICLES, star_at};

    #[test]
    fn stars_fly_from_the_middle_and_start_over() {
        for index in 0..PARTICLES {
            for second in 0..200 {
                let star = star_at(index, second as f32);
                assert!((-0.11..=1.11).contains(&star.x) && (-0.11..=1.11).contains(&star.y));
                assert!((0.3..=1.).contains(&star.scale) && (0.3..=1.).contains(&star.alpha));
            }
        }
        assert_ne!(star_at(1, 0.), star_at(2, 0.));
    }
}

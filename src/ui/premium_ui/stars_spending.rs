//! "Stars spending" in the Stars box (mokaGram `ShowSpendingStatsBox`):
//! the totals, by month, by category and the peers paid most, over the
//! history Qiro has loaded.

use crate::ui::app::QiroApp;
use crate::ui::earn::stars_label;
use crate::ui::settings_window::rows::{group, link_row_tinted};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::lang::{Key, keys, tr};
use qiro::local_time::month_name_nominative;
use qiro::premium_hub::group_digits;
use qiro::premium_hub::spending::{SpendCategory, spending};
use qiro::state::Session;

fn category_title(category: SpendCategory) -> Key {
    match category {
        SpendCategory::Gifts => keys::Q_MONEY_SPEND_GIFTS,
        SpendCategory::PaidMedia => keys::Q_MONEY_SPEND_PAID_MEDIA,
        SpendCategory::Reactions => keys::MANAGE_PEER_REACTIONS,
        SpendCategory::PaidMessages => keys::Q_MONEY_SPEND_PAID_MESSAGES,
        SpendCategory::Subscriptions => keys::Q_MONEY_SPEND_SUBSCRIPTIONS,
        SpendCategory::Ads => keys::Q_MONEY_SPEND_ADS,
        SpendCategory::Other => keys::Q_MONEY_SPEND_OTHER,
    }
}

/// One line: the label on the left, the Stars on the right.
fn line(label: impl Into<SharedString>, stars: Option<i64>, cx: &App) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px(px(14.))
        .min_h(px(40.))
        .text_sm()
        .child(div().min_w_0().truncate().child(label.into()))
        .children(stars.map(|s| {
            stars_label(13., group_digits(s))
                .text_color(cx.theme().foreground)
                .font_medium()
        }))
        .into_any_element()
}

/// The "Stars spending" row of the Stars box's links card.
pub(super) fn spending_button(cx: &mut Context<QiroApp>) -> AnyElement {
    link_row_tinted(
        "stars-spending",
        Some(IconName::ChartColumn),
        Some(rgb(0xFF9F0A).into()),
        tr(keys::Q_MONEY_SPENDING),
        None,
        cx.listener(|this, _, _, cx| this.show_stars_spending(true, cx)),
        cx,
    )
}

/// The spending summary that replaces the list while it shows.
pub(super) fn spending_body(session: &Session, cx: &mut Context<QiroApp>) -> AnyElement {
    let now = i32::try_from(qiro::local_time::now_unix()).unwrap_or(i32::MAX);
    let s = spending(&session.payments.hub.stars.rows, now);
    let mut total = vec![
        line(tr(keys::Q_MONEY_SPENDING_ALL_TIME), Some(s.total), cx),
        line(tr(keys::Q_MONEY_SPENDING_30_DAYS), Some(s.last_30_days), cx),
        line(
            format!("{} · {}", tr(keys::Q_MONEY_SPENDING_LOADED), s.counted),
            None,
            cx,
        ),
    ];
    if s.total == 0 {
        total.push(line(tr(keys::Q_MONEY_SPENDING_NONE), None, cx));
    }
    let months = s
        .months
        .iter()
        .map(|&(year, month, stars)| {
            let name = month_name_nominative(u8::try_from(month).unwrap_or(1));
            line(format!("{name} {year}"), Some(stars), cx)
        })
        .collect::<Vec<_>>();
    let categories = s
        .categories
        .iter()
        .map(|&(category, stars)| line(tr(category_title(category)), Some(stars), cx))
        .collect::<Vec<_>>();
    let top = s
        .top
        .iter()
        .map(|&(peer, stars)| line(session.sender_label(peer), Some(stars), cx))
        .collect::<Vec<_>>();
    let mut body = div()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            Button::new("stars-spending-back")
                .label(tr(keys::Q_MONEY_BACK_2))
                .ghost()
                .small()
                .on_click(cx.listener(|this, _, _, cx| this.show_stars_spending(false, cx))),
        )
        .child(
            div()
                .text_center()
                .text_size(px(15.))
                .font_semibold()
                .child(tr(keys::Q_MONEY_SPENDING)),
        )
        .child(group(Some(tr(keys::Q_MONEY_SPENDING_TOTAL)), total));
    for (title, rows) in [
        (keys::Q_MONEY_SPENDING_BY_MONTH, months),
        (keys::Q_MONEY_SPENDING_BY_CATEGORY, categories),
        (keys::Q_MONEY_SPENDING_TOP, top),
    ] {
        if !rows.is_empty() {
            body = body.child(group(Some(tr(title)), rows));
        }
    }
    body.into_any_element()
}

impl QiroApp {
    fn show_stars_spending(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(hub) = self.hub_mut() {
            hub.stars.show_spending(on);
        }
        cx.notify();
    }
}

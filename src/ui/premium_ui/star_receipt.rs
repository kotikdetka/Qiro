//! A Stars transaction's receipt: a small box over the Stars page
//! (tdesktop `ReceiptCreditsBox`): the amount, what it was, the facts table
//! and OK.

use super::super::app::QiroApp;
use super::super::chat_theme::success;
use super::super::message_text::format_unix_date_time;
use gpui_kit::component::button::*;
use gpui_kit::component::description_list::DescriptionList;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::premium_hub::StarTx;
use qiro::state::Session;

/// The receipt's body: the amount and title on top, the facts in a
/// bordered table (tdesktop `giveawayGiftCodeTable`), the copy link under it.
pub(in crate::ui) fn star_tx_facts(
    app: &QiroApp,
    session: &Session,
    tx: &StarTx,
    roots: &[std::path::PathBuf],
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let id = tx.id.clone();
    let amount_color = if tx.is_incoming() {
        success().into()
    } else {
        cx.theme().danger
    };
    // A gift's receipt leads with the gift (tdesktop
    // `creditsHistoryEntryStarGiftSize`).
    let gift = tx
        .gift_sticker
        .as_ref()
        .map(|sticker| app.gift_sticker(("stars-receipt-gift", 0), Some(sticker), 120., roots, cx));
    let head = div()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .pt_2()
        .children(gift)
        .child(
            div()
                .text_lg()
                .font_semibold()
                .text_center()
                .child(tx.title.clone()),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .font_semibold()
                .text_color(amount_color)
                .child(tx.amount.signed_label())
                .child(crate::ui::earn::star_icon(14.)),
        );
    let text = |s: String| div().child(s).into_any_element();
    let mut rows: Vec<(String, AnyElement)> = Vec::new();
    if !tx.detail.is_empty() {
        rows.push((
            tr(keys::Q_MONEY_DETAILS).to_string(),
            text(tx.detail.clone()),
        ));
    }
    if let Some(peer) = tx.peer {
        rows.push((
            tr(keys::Q_MONEY_WITH).to_string(),
            text(session.sender_label(peer)),
        ));
    }
    // tdesktop `giveawayGiftCodeValueMultiline` (giveaway.style:83): the
    // long id in a 10px face.
    rows.push((
        tr(keys::Q_MONEY_TRANSACTION_ID).to_string(),
        div()
            .text_size(px(10.))
            .child(id.clone())
            .into_any_element(),
    ));
    rows.push((
        tr(keys::GIFT_RESALE_DATE).to_string(),
        text(format_unix_date_time(tx.date as i64)),
    ));
    if tx.is_refund {
        rows.push((
            tr(keys::Q_MONEY_STATUS).to_string(),
            text(tr(keys::Q_MONEY_REFUNDED).to_string()),
        ));
    }
    let table = rows.into_iter().fold(
        DescriptionList::horizontal()
            .columns(1)
            .bordered(true)
            .small()
            // mokaGram giveawayGiftCodeTable radius 22, LabelMargin 13/10.
            .radius(px(22.))
            .cell_padding(px(13.), px(10.))
            // Wide enough for "Подробности" on one line.
            .label_width(px(124.)),
        |list, (label, value)| list.item(label, value, 1),
    );
    div()
        .flex()
        .flex_col()
        .gap_3()
        .child(head)
        .child(table)
        .child(
            div().flex().justify_center().child(
                Button::new("stars-copy-id")
                    .label(tr(keys::Q_MONEY_COPY_TRANSACTION_ID))
                    .ghost()
                    .small()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(id.clone()));
                    })),
            ),
        )
        .into_any_element()
}

impl QiroApp {
    fn close_star_tx(&mut self, cx: &mut Context<Self>) {
        if let Some(hub) = self.hub_mut() {
            hub.stars.select(None);
        }
        cx.notify();
    }

    /// The receipt card for the selected transaction, if one is selected.
    /// The Stars page draws it over itself with [`star_tx_layer`].
    pub(super) fn star_tx_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let session = self.session()?;
        let tx = session.payments.hub.selected_tx()?.clone();
        let body = star_tx_facts(self, session, &tx, &self.media_display_roots(), cx);
        let ok = Button::new("stars-receipt-ok")
            .label(tr(keys::BOX_OK))
            .primary()
            .w_full()
            .on_click(cx.listener(|this, _, _, cx| this.close_star_tx(cx)));
        Some(
            div()
                .id("stars-receipt")
                .w(px(RECEIPT_WIDTH))
                .max_w_full()
                .flex()
                .flex_col()
                .gap_4()
                .p_4()
                .text_color(cx.theme().popover_foreground)
                // A click on the card stays in it; one on the dim closes.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(body)
                .child(ok)
                .into_any_element(),
        )
    }
}

/// tdesktop `boxWideWidth` less the side margins: the receipt is a small box.
const RECEIPT_WIDTH: f32 = 340.;

/// The receipt over the whole window, dimmed behind like any box, above the
/// Stars page that drew it (the shell shows one kit box at a time, so the
/// receipt is the page's own layer, not a second box). A click on the dim
/// closes it; Esc closes the page with it.
pub(super) fn star_tx_layer(
    card: AnyElement,
    app: Entity<QiroApp>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let size = window.viewport_size();
    let radius = gpui_kit::component::popover_shape::popover_shape(window, cx)
        .map_or(cx.theme().radius_lg, |shape| shape.dialog_radius);
    let bg = cx.theme().popover;
    deferred(
        anchored().position(point(px(0.), px(0.))).child(
            div()
                // square: the dim behind the receipt.
                .id("stars-receipt-dim")
                .w(size.width)
                .h(size.height)
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().overlay)
                .occlude()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    app.update(cx, |this, cx| this.close_star_tx(cx));
                })
                .child(
                    // The fill is the rounded box's own: GPUI clips children
                    // to a rectangle, so a filled card would square it.
                    div()
                        .rounded(radius)
                        .bg(bg)
                        .shadow_lg()
                        .overflow_hidden()
                        .child(card),
                ),
        ),
    )
    .with_priority(30)
    .into_any_element()
}

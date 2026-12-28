//! Drag an account to its place among the others, in the main menu, in
//! Settings > Account and in the Accounts box (tdesktop
//! `VerticalLayoutReorder` over the account rows in
//! `window/window_main_menu.cpp`). The order is the one in `accounts.json`,
//! so the tray and Dock menus and the account shortcuts follow it.

use super::app::QiroApp;
use super::status_note::StatusNote;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use qiro::ids::AccountKey;
use qiro::lang::{keys, tr_with};
use qiro::settings::{AccountRecord, list_accounts, safe_app_root, set_accounts_order};
use std::path::PathBuf;

/// tdesktop `VerticalLayoutReorder`'s slide of the rows making room.
const SLIDE: std::time::Duration = std::time::Duration::from_millis(200);

/// The account in hand, as it follows the pointer.
#[derive(Clone)]
struct AccountDrag {
    key: AccountKey,
    name: SharedString,
    photo: Option<PathBuf>,
}

impl Render for AccountDrag {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap_2()
            .pl_1()
            .pr_4()
            .py_1()
            .rounded_full()
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow_md()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(crate::ui::chat_row::chat_avatar(
                &self.name,
                self.photo.as_deref(),
                28.,
            ))
            .child(self.name.clone())
    }
}

/// The order shown while an account is dragged. It counts only while the
/// drag is on (`shown_accounts`), and a new drag starts afresh.
pub(super) struct AccountReorder {
    key: AccountKey,
    order: Vec<AccountKey>,
    slid: Slid,
}

/// The rows that made room last, and which way.
#[derive(Default)]
struct Slid {
    /// Counts the moves: a new one plays its own slide.
    turn: usize,
    rows: Vec<AccountKey>,
    up: bool,
}

/// Moves `key` to `onto`'s place; the rows between them, which each make
/// room by one, and whether they go up.
fn move_onto(
    order: &mut Vec<AccountKey>,
    key: &AccountKey,
    onto: &AccountKey,
) -> Option<(Vec<AccountKey>, bool)> {
    let at = |wanted: &AccountKey| order.iter().position(|k| k == wanted);
    let (from, to) = (at(key)?, at(onto)?);
    if from == to {
        return None;
    }
    let moved = order.remove(from);
    order.insert(to, moved);
    let (first, count) = if from < to {
        (from, to - from)
    } else {
        (to + 1, from - to)
    };
    let rows = order.iter().skip(first).take(count).cloned().collect();
    Some((rows, from < to))
}

impl QiroApp {
    /// The accounts in the order on screen: the one a drag is making, or
    /// the kept one.
    pub(super) fn shown_accounts(&self, cx: &App) -> Vec<AccountRecord> {
        let mut accounts = safe_app_root()
            .map(|root| list_accounts(&root))
            .unwrap_or_default();
        if cx.has_active_drag()
            && let Some(drag) = &self.account.accounts.reorder
        {
            accounts.sort_by_key(|record| {
                drag.order
                    .iter()
                    .position(|key| key == &record.key)
                    .unwrap_or(usize::MAX)
            });
        }
        accounts
    }

    /// Makes an account's row draggable. The row that takes the click takes
    /// the drag too, so letting it go does not also click it.
    pub(super) fn account_drag_source<E: StatefulInteractiveElement>(
        &self,
        record: &AccountRecord,
        row: E,
        cx: &mut Context<Self>,
    ) -> E {
        let super::account_face::AccountFace { name, photo } = self.account_face(record);
        let drag = AccountDrag {
            key: record.key.clone(),
            name: name.into(),
            photo,
        };
        let start = cx.entity().downgrade();
        row.on_drag(drag, move |drag, _, _, cx| {
            let key = drag.key.clone();
            let _ = start.update(cx, |this, cx| this.start_account_drag(key, cx));
            cx.new(|_| drag.clone())
        })
    }

    /// The place of an account's row, `height` apart from the next one: a
    /// dragged account takes it, and its row slides to make room.
    pub(super) fn account_place(
        &self,
        record: &AccountRecord,
        height: f32,
        row: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = record.key.clone();
        let reorder = self
            .account
            .accounts
            .reorder
            .as_ref()
            .filter(|_| cx.has_active_drag());
        let in_hand = reorder.is_some_and(|r| r.key == key);
        let slide = reorder
            .map(|r| &r.slid)
            .filter(|slid| slid.rows.contains(&key))
            .map(|slid| (slid.turn, if slid.up { height } else { -height }));
        let row = div()
            .relative()
            .opacity(if in_hand { 0.4 } else { 1. })
            .child(row);
        let row = match slide {
            Some((turn, from)) => row
                .with_animation(
                    SharedString::from(format!("account-slide-{key}-{turn}")),
                    Animation::new(SLIDE).with_easing(ease_out_quint()),
                    move |row, t| row.top(px(from * (1. - t))),
                )
                .into_any_element(),
            None => row.into_any_element(),
        };
        // The place itself stays put while its row slides, so the pointer
        // never meets a moving row and swaps back.
        div()
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<AccountDrag>, _, cx| {
                    let (at, bounds) = (event.event.position, event.bounds);
                    if bounds.contains(&at) {
                        this.drag_account_over(&key, cx, |before| {
                            super::folder_tabs_drag::passed_middle(
                                before,
                                at.y,
                                bounds.top(),
                                bounds.size.height,
                            )
                        });
                    }
                }),
            )
            .child(row)
            .into_any_element()
    }

    fn start_account_drag(&mut self, key: AccountKey, cx: &mut Context<Self>) {
        let order = safe_app_root()
            .map(|root| list_accounts(&root))
            .unwrap_or_default()
            .into_iter()
            .map(|record| record.key)
            .collect();
        self.account.accounts.reorder = Some(AccountReorder {
            key,
            order,
            slid: Slid::default(),
        });
        cx.notify();
    }

    fn drag_account_over(
        &mut self,
        onto: &AccountKey,
        cx: &mut Context<Self>,
        passed: impl Fn(bool) -> bool,
    ) {
        let Some(drag) = self.account.accounts.reorder.as_mut() else {
            return;
        };
        let at = |wanted: &AccountKey| drag.order.iter().position(|k| k == wanted);
        let (Some(from), Some(to)) = (at(&drag.key), at(onto)) else {
            return;
        };
        if from != to
            && passed(from < to)
            && let Some((rows, up)) = move_onto(&mut drag.order, &drag.key, onto)
        {
            drag.slid = Slid {
                turn: drag.slid.turn + 1,
                rows,
                up,
            };
            cx.notify();
        }
    }

    /// The button went up, over the list or outside it: keeps the order
    /// shown, as tdesktop does.
    fn finish_account_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.account.accounts.reorder.take() else {
            return;
        };
        if let Some(root) = safe_app_root()
            && let Err(e) = set_accounts_order(&root, &drag.order)
        {
            self.set_note(StatusNote::error(tr_with(
                keys::Q_OPS_ERROR_2,
                &[("line", &e.to_string())],
            )));
        }
        cx.notify();
    }
}

/// The list around the draggable rows.
pub(super) fn account_drop_area(list: Div, cx: &mut Context<QiroApp>) -> Div {
    list.on_drop(cx.listener(|this, _: &AccountDrag, _, cx| this.finish_account_drag(cx)))
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|this, _, _, cx| {
                // Without a drag on, an order left from a cancelled one goes.
                if cx.has_active_drag() {
                    this.finish_account_drag(cx);
                } else {
                    this.account.accounts.reorder = None;
                }
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn a_dragged_account_takes_the_place_and_the_rows_between_make_room() {
        let key = |n: u8| AccountKey(format!("account-{n}"));
        let mut order = vec![key(1), key(2), key(3)];
        assert_eq!(
            move_onto(&mut order, &key(1), &key(3)),
            Some((vec![key(2), key(3)], true))
        );
        assert_eq!(order, vec![key(2), key(3), key(1)]);
        assert_eq!(
            move_onto(&mut order, &key(1), &key(3)),
            Some((vec![key(3)], false))
        );
        assert_eq!(order, vec![key(2), key(1), key(3)]);
        assert_eq!(move_onto(&mut order, &key(1), &key(1)), None);
        assert_eq!(move_onto(&mut order, &key(1), &key(9)), None);
    }
}

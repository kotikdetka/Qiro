//! The bar that replaces the conversation header while messages are
//! selected (tdesktop `TopBarWidget` selection mode): Forward N and
//! Delete N as accent pills, Cancel as plain accent text. What only Qiro
//! offers over a selection (copy, download, save, unpin, report) sits in
//! the ⋮ menu before Cancel.
//! Each button is built in its own function, so a debug build does not
//! reserve all of them in one frame (docs/decisions/main-thread-stack.md).
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::ids::ChatId;
use qiro::lang::{keys, tr};

/// `defaultActiveButton`: height, side padding, and the gap to its count.
const PILL_HEIGHT: f32 = 34.;
const PILL_PAD_X: f32 = 17.;
const COUNT_GAP: f32 = 7.;
/// `topBarActionSkip`: from the edges and between the buttons.
const ACTION_SKIP: f32 = 10.;
/// `defaultLightButton`: Cancel's side padding.
const CANCEL_PAD_X: f32 = 9.;
/// The buttons' text (`semiboldFont`).
const LABEL_SIZE: f32 = 13.;

/// An entry of the bar's ⋮ menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelectionExtra {
    Copy,
    Screenshot,
    Download,
    Save,
    SaveHtml,
    Unpin,
    Report,
}

impl SelectionExtra {
    fn label(self) -> &'static str {
        match self {
            Self::Copy => tr(keys::CONTEXT_COPY_SELECTED_ITEMS),
            Self::Screenshot => tr(keys::Q_EXTRAS_SHOT),
            Self::Download => tr(keys::Q_CHAT_DOWNLOAD_SELECTED),
            Self::Save => tr(keys::Q_CHAT_SAVE_SELECTED),
            Self::SaveHtml => tr(keys::CONTEXT_SAVE_HTML),
            Self::Unpin => tr(keys::Q_CHAT_UNPIN_SELECTED),
            Self::Report => tr(keys::Q_CHAT_REPORT),
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Copy => IconName::Copy,
            Self::Screenshot => IconName::Camera,
            Self::Download => IconName::Download,
            Self::Save => IconName::Folder,
            Self::SaveHtml => IconName::FileText,
            Self::Unpin => IconName::PinOff,
            Self::Report => IconName::Flag,
        }
    }

    pub(super) fn run(self, app: &mut QiroApp, window: &mut Window, cx: &mut Context<QiroApp>) {
        match self {
            Self::Copy => app.copy_selection_text(cx),
            Self::Screenshot => {
                if let Some(draft) = app.forward_draft() {
                    app.open_message_shot(draft.from_chat_id, draft.message_ids, window, cx);
                    app.end_selection(window, cx);
                }
            }
            Self::Download => app.download_selection(cx),
            Self::Save => app.save_selection(cx),
            Self::SaveHtml => app.save_selection_html(window, cx),
            Self::Unpin => {
                if let Some(draft) = app.forward_draft() {
                    app.confirm_unpin(
                        draft.from_chat_id,
                        draft.message_ids,
                        crate::ui::pin_box::UnpinOrigin::Selection,
                        window,
                        cx,
                    );
                }
            }
            Self::Report => app.report_selection(window, cx),
        }
    }
}

impl QiroApp {
    /// What the ⋮ menu offers for the selection now, in its order.
    pub(super) fn selection_extras(&self, chat_id: ChatId) -> Vec<SelectionExtra> {
        [
            (SelectionExtra::Copy, true),
            (SelectionExtra::Screenshot, self.can_shoot(chat_id)),
            (
                SelectionExtra::Download,
                !self.selection_missing_files(chat_id).is_empty(),
            ),
            (SelectionExtra::Save, self.selection_has_media(chat_id)),
            (
                SelectionExtra::SaveHtml,
                self.selection_html_target(chat_id).is_some(),
            ),
            (SelectionExtra::Unpin, self.selection_unpinnable(chat_id)),
            (SelectionExtra::Report, self.selection_reportable(chat_id)),
        ]
        .into_iter()
        .filter_map(|(extra, offered)| offered.then_some(extra))
        .collect()
    }

    /// The bar, slid `slide` (`0..=1`) of the way in over the header. It
    /// has no fill of its own: the header's block shows through.
    #[inline(never)]
    pub(super) fn selection_bar(
        &self,
        chat_id: ChatId,
        slide: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = self
            .frame
            .motion
            .selection
            .try_borrow()
            .map_or(0, |fx| fx.last_count);
        div()
            .id("selection-bar")
            .absolute()
            .left_0()
            .right_0()
            .h_full()
            .top(relative(-(1. - slide)))
            .occlude()
            .px(px(ACTION_SKIP))
            .flex()
            .items_center()
            .gap(px(ACTION_SKIP))
            .when(self.selection_forwardable(chat_id), |bar| {
                bar.child(selection_forward_button(count, cx))
            })
            .child(selection_delete_button(count, cx))
            .child(div().flex_1())
            .child(selection_more_button(self.selection_extras(chat_id), cx))
            .child(selection_cancel_button(cx))
            .into_any_element()
    }
}

/// `defaultActiveButton`: an accent pill, the label in capitals and the
/// count dimmed after it.
pub(super) fn action_pill(id: &'static str, label: &str, count: Option<usize>, cx: &App) -> Button {
    let ink = cx.theme().primary_foreground;
    let label = label.to_uppercase();
    let spoken = match count {
        Some(count) => format!("{label} {count}"),
        None => label.clone(),
    };
    Button::new(id)
        .primary()
        .rounded_full()
        .h(px(PILL_HEIGHT))
        .px(px(PILL_PAD_X))
        .accessibility_label(spoken)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(COUNT_GAP))
                .text_size(px(LABEL_SIZE))
                .font_semibold()
                .child(label)
                .when_some(count, |this, count| {
                    // `activeButtonSecondaryFg`.
                    this.child(div().text_color(ink.opacity(0.6)).child(count.to_string()))
                }),
        )
}

/// `defaultLightButton`: accent capitals with a fill only under the pointer.
pub(super) fn light_pill(id: &'static str, label: &str, cx: &App) -> Button {
    let label = label.to_uppercase();
    Button::new(id)
        .ghost()
        .rounded_full()
        .h(px(PILL_HEIGHT))
        .px(px(CANCEL_PAD_X))
        .accessibility_label(label.clone())
        .child(
            div()
                .text_size(px(LABEL_SIZE))
                .font_semibold()
                .text_color(cx.theme().primary)
                .child(label),
        )
}

#[inline(never)]
fn selection_forward_button(count: usize, cx: &mut Context<QiroApp>) -> AnyElement {
    action_pill(
        "selection-forward",
        tr(keys::CONTEXT_FORWARD_MSG),
        Some(count),
        cx,
    )
    .on_click(cx.listener(|this, _, window, cx| {
        this.open_forward_picker(window, cx);
    }))
    .into_any_element()
}

#[inline(never)]
fn selection_delete_button(count: usize, cx: &mut Context<QiroApp>) -> AnyElement {
    action_pill("selection-delete", tr(keys::BOX_DELETE), Some(count), cx)
        .on_click(cx.listener(|this, _, window, cx| {
            this.confirm_delete_selection(window, cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn selection_more_button(extras: Vec<SelectionExtra>, cx: &mut Context<QiroApp>) -> AnyElement {
    let owner = cx.entity().downgrade();
    Button::new("selection-more")
        .icon(Icon::new(IconName::EllipsisVertical).text_color(cx.theme().muted_foreground))
        .ghost()
        .rounded_full()
        .tooltip(tr(keys::PROFILE_ACTION_SHORT_MORE))
        .dropdown_menu(move |mut menu, _, _| {
            for extra in extras.iter().copied() {
                let owner = owner.clone();
                let item = PopupMenuItem::new(extra.label()).icon(extra.icon());
                let item = if extra == SelectionExtra::Report {
                    item.danger()
                } else {
                    item
                };
                menu = menu.item(item.on_click(move |_, window, cx| {
                    let _ = owner.update(cx, |this, cx| extra.run(this, window, cx));
                }));
            }
            menu
        })
        .into_any_element()
}

#[inline(never)]
fn selection_cancel_button(cx: &mut Context<QiroApp>) -> AnyElement {
    light_pill("selection-cancel", tr(keys::CANCEL), cx)
        .on_click(cx.listener(|this, _, window, cx| {
            this.end_selection(window, cx);
        }))
        .into_any_element()
}

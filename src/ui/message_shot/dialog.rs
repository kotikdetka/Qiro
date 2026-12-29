//! The box: the picture to draw over, how it looks, and what to do with it.
#![deny(clippy::indexing_slicing)]

use super::super::QiroApp;
use super::compose::MaskTool;
use super::{DragStep, MessageShot, Picture, part_of};
use crate::ui::media_panel::{segment_pill, segment_track};
use crate::ui::shell::{DialogKind, QiroShell, dialog_title, one_shot_dialog_content};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::*;
use gpui_kit::prelude::*;
use gpui_kit::*;
use qiro::lang::{Key, keys, tr};
use qiro::message_shot::{GRADIENTS, OWN, ShotCard, ShotLook};

const PICTURE_MAX_H: f32 = 260.;
const PICTURE_MIN_W: f32 = 240.;

fn heading(key: Key, cx: &App) -> Div {
    div()
        .pt_1()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(tr(key))
}

fn preview(open: &MessageShot, cx: &mut Context<QiroApp>) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let Some(print) = open.picture.print() else {
        let waiting = div()
            .h(px(220.))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(muted);
        return match open.picture {
            Picture::Failed => waiting.child(tr(keys::Q_EXTRAS_SHOT_FAILED)),
            _ => waiting.child(Spinner::new()),
        }
        .into_any_element();
    };
    let painted = open.painted.clone();
    let view = print.view.size(0);
    let ratio = view.width.0 as f32 / view.height.0.max(1) as f32;
    let release = |this: &mut QiroApp, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<_>| {
        this.drag_message_shot(DragStep::Up, cx)
    };
    div()
        .id("shot-picture")
        .relative()
        .w_full()
        // A long selection stays wide enough to draw over; the box scrolls.
        .max_w(px((PICTURE_MAX_H * ratio).max(PICTURE_MIN_W)))
        .mx_auto()
        .flex_none()
        .aspect_ratio(ratio)
        .cursor(CursorStyle::Crosshair)
        .child(img(print.view.clone()).size_full().rounded(px(12.)))
        .child(
            canvas(move |bounds, _, _| painted.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .children(open.drag.map(|drag| {
            let [x, y, w, h] = part_of(drag).0;
            div()
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .w(relative(w))
                .h(relative(h))
                .border_1()
                .border_dashed()
                .border_color(gpui_kit::white())
                .rounded(px(2.))
                .bg(gpui_kit::white().opacity(0.16))
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.drag_message_shot(DragStep::Down(event.position), cx)
            }),
        )
        .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
            if event.dragging() {
                this.drag_message_shot(DragStep::Move(event.position), cx)
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(release))
        .on_mouse_up_out(MouseButton::Left, cx.listener(release))
        .into_any_element()
}

/// The backgrounds as circles, a ring around the chosen one; the last is
/// the user's own and opens its colours.
fn backgrounds(look: ShotLook, cx: &mut Context<QiroApp>) -> Div {
    let chosen = look.background.min(OWN);
    let ring = cx.theme().foreground;
    h_flex()
        .flex_wrap()
        .gap(px(6.))
        .children((0..=OWN).map(|index| {
            let [from, to] = GRADIENTS.get(index).copied().unwrap_or(look.own);
            let circle = div()
                .size(px(24.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(linear_gradient(
                    135.,
                    linear_color_stop(rgb(from), 0.),
                    linear_color_stop(rgb(to), 1.),
                ))
                .when(index == OWN, |this| {
                    this.child(
                        Icon::new(IconName::Plus)
                            .size(px(14.))
                            .text_color(gpui_kit::white()),
                    )
                });
            div()
                .id(("shot-background", index))
                .p(px(3.))
                .rounded_full()
                .border_2()
                .border_color(if index == chosen {
                    ring
                } else {
                    transparent_black()
                })
                .cursor_pointer()
                .role(gpui_kit::Role::Button)
                .aria_label(if index == OWN {
                    tr(keys::Q_EXTRAS_SHOT_OWN).to_string()
                } else {
                    format!("{} {}", tr(keys::Q_EXTRAS_SHOT_BACKGROUND), index + 1)
                })
                .child(circle)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_message_shot_look(cx, |look| look.background = index);
                    if index == OWN {
                        this.open_own_background(window, cx);
                    }
                }))
        }))
}

fn cards(look: ShotLook, cx: &mut Context<QiroApp>) -> Div {
    segment_track(cx.theme()).flex_none().children(
        [
            ("shot-dark", keys::Q_EXTRAS_SHOT_DARK, ShotCard::Dark),
            ("shot-light", keys::Q_EXTRAS_SHOT_LIGHT, ShotCard::Light),
            ("shot-bare", keys::Q_EXTRAS_SHOT_BARE, ShotCard::Bare),
        ]
        .map(|(id, label, card)| {
            segment_pill(id, tr(label).into(), look.card == card, cx.theme())
                .flex_1()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_message_shot_look(cx, |look| look.card = card);
                }))
        }),
    )
}

fn tools(tool: MaskTool, cx: &mut Context<QiroApp>) -> Div {
    segment_track(cx.theme()).flex_none().children(
        [
            ("shot-blur", keys::Q_EXTRAS_SHOT_BLUR, MaskTool::Blur),
            ("shot-pixels", keys::Q_EXTRAS_SHOT_PIXELS, MaskTool::Pixels),
            ("shot-fill", keys::Q_EXTRAS_SHOT_FILL, MaskTool::Fill),
        ]
        .map(|(id, label, which)| {
            segment_pill(id, tr(label).into(), tool == which, cx.theme())
                .flex_1()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(open) = this.message_ui.message_shot.as_mut() {
                        open.tool = which;
                    }
                    cx.notify();
                }))
        }),
    )
}

type LookSwitch = fn(&mut ShotLook) -> &mut bool;

fn switches(mut look: ShotLook, cx: &mut Context<QiroApp>) -> Div {
    let rows: [(&'static str, Key, LookSwitch); 3] = [
        ("shot-frame", keys::Q_EXTRAS_SHOT_FRAME, |l| &mut l.frame),
        ("shot-shadow", keys::Q_EXTRAS_SHOT_SHADOW, |l| &mut l.shadow),
        ("shot-caption", keys::Q_EXTRAS_SHOT_CAPTION, |l| {
            &mut l.caption
        }),
    ];
    h_flex()
        .pt_2()
        .flex_wrap()
        .gap_x_6()
        .gap_y_2()
        .children(rows.map(|(id, label, field)| {
            Checkbox::new(id)
                .label(tr(label))
                .checked(*field(&mut look))
                .on_click(cx.listener(move |this, on: &bool, _, cx| {
                    let on = *on;
                    this.set_message_shot_look(cx, |look| *field(look) = on);
                }))
        }))
}

/// What dragging does, and the way back from it.
fn hint(open: &MessageShot, cx: &mut Context<QiroApp>) -> Div {
    h_flex()
        .w_full()
        .gap_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(tr(keys::Q_EXTRAS_SHOT_HINT)),
        )
        .child(
            Button::new("shot-undo")
                .icon(IconName::Undo2)
                .tooltip(tr(keys::Q_EXTRAS_SHOT_UNDO))
                .ghost()
                .small()
                .rounded_full()
                .disabled(open.masks.is_empty())
                .on_click(cx.listener(|this, _, _, cx| this.undo_message_shot_mask(cx))),
        )
}

fn buttons(open: &MessageShot, cx: &mut Context<QiroApp>) -> Div {
    let ready = matches!(open.picture, Picture::Shown(_));
    h_flex()
        .w_full()
        .gap_2()
        .justify_end()
        .child(
            Button::new("shot-save")
                .label(tr(keys::SETTINGS_SAVE))
                .ghost()
                .rounded_full()
                .disabled(!ready)
                .on_click(cx.listener(|this, _, _, cx| this.save_message_shot(cx))),
        )
        .child(
            Button::new("shot-copy")
                .label(tr(keys::MAC_MENU_COPY))
                .primary()
                .rounded_full()
                .disabled(!ready)
                .on_click(cx.listener(|this, _, _, cx| this.copy_message_shot(cx))),
        )
}

impl QiroApp {
    fn build_message_shot_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let kind = DialogKind::MessageShot;
        let on_close = QiroShell::on_close_kind(app, shell, kind, |this, _, cx| {
            this.close_message_shot(cx);
        });
        app.update(cx, |this, cx| {
            let look = this.chat_prefs.message_shot;
            let Some(open) = this.message_ui.message_shot.as_ref() else {
                return dialog.on_close(on_close);
            };
            let body = v_flex()
                .gap(px(8.))
                .child(preview(open, cx))
                .child(hint(open, cx))
                .child(heading(keys::Q_EXTRAS_SHOT_BACKGROUND, cx))
                .child(backgrounds(look, cx))
                .child(heading(keys::Q_EXTRAS_SHOT_CARD, cx))
                .child(cards(look, cx))
                .child(heading(keys::Q_EXTRAS_SHOT_HIDE_WITH, cx))
                .child(tools(open.tool, cx))
                .child(switches(look, cx))
                .into_any_element();
            dialog
                .width(px(420.))
                .overlay(true)
                .title(dialog_title(tr(keys::Q_EXTRAS_SHOT)))
                .content(one_shot_dialog_content(body))
                .footer(buttons(open, cx))
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    MessageShot => DialogSpec::new(
        5476,
        |app| app.message_ui.message_shot.is_some(),
        QiroApp::build_message_shot_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_message_shot(cx)),
}

crate::ui::screenshot_demo::register_demos![
    crate::ui::screenshot_demo::DemoSpec::chat_list("ready-message-shot").setup(
        |app, window, cx| {
            let chat = qiro::ids::ChatId(11);
            if let Some(session) = app.demo_session.as_mut() {
                session.open_chat(chat);
            }
            app.sync_chat_ui(cx);
            let ids = app
                .session()
                .and_then(|s| s.histories.get(&chat.0))
                .map(|h| {
                    h.messages
                        .keys()
                        .copied()
                        .map(qiro::ids::MessageId)
                        .collect()
                })
                .unwrap_or_default();
            app.open_message_shot(chat, ids, window, cx);
        }
    ),
];

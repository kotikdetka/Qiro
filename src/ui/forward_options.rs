//! The forward bar as mokaGram draws it: a compact pill above the field
//! (accent arrow, picture, who and what), and the "Forward Message" box
//! it opens (tdesktop `EditDraftOptions` with the forward's bubbles on top).
use super::app::QiroApp;
use super::chat_theme::{tile_red, tile_teal, tile_violet};
use super::chrome::pills::{light_pill, pill_row};
use super::conversation::forward_bubbles::drops_origin;
use super::forward_box::{BOX_WIDTH, box_frame};
use super::forward_stage::{BarOptions, ForwardStage};
use super::history::bubble_width::caption_parts;
use super::*;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, trn};
use qiro::telegram::envelope::MessageContent;

impl ForwardStage {
    /// The options box over the bar, when it is open.
    pub(crate) fn bar_options(&self) -> BarOptions {
        match self {
            Self::Bar { options, .. } => *options,
            _ => BarOptions::Shut,
        }
    }

    fn set_bar_options(&mut self, to: BarOptions) {
        if let Self::Bar { options, .. } = self {
            *options = to;
        }
    }
}

impl QiroApp {
    pub(super) fn open_forward_options(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.share.forward.draft() else {
            return;
        };
        let open = BarOptions::Open {
            send_copy: draft.send_copy,
            remove_caption: draft.remove_caption,
        };
        self.share.forward.set_bar_options(open);
        cx.notify();
    }

    /// Save keeps what was toggled; Cancel (✕, Esc) puts back the options
    /// the box was opened with.
    pub(super) fn close_forward_options(&mut self, save: bool, cx: &mut Context<Self>) {
        if let BarOptions::Open {
            send_copy,
            remove_caption,
        } = self.share.forward.bar_options()
            && !save
            && let Some(draft) = self.share.forward.draft_mut()
        {
            draft.send_copy = send_copy;
            draft.remove_caption = remove_caption;
        }
        self.share.forward.set_bar_options(BarOptions::Shut);
        cx.notify();
    }

    /// The pill above the composer once a destination was chosen: the
    /// accent arrow (`historyReplySkip` 53 to the picture), the picture of
    /// a single message, who and what, ✕. As wide as its lines, 40 tall.
    pub(super) fn forward_bar(
        &self,
        shown: &super::forward_preview::ForwardBarShown,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (from, text) = (shown.from.clone(), shown.text.clone());
        let several = shown.several;
        let thumb = self.forward_bar_thumb(shown, cx);
        let ink = cx.theme().foreground;
        let line = |text: AnyElement, ink: Hsla| {
            div()
                .truncate()
                .text_size(px(13.))
                .line_height(px(16.))
                .text_color(ink)
                .child(text)
        };
        let bar = div()
            .id("forward-bar")
            .debug_selector(|| "forward-bar".to_string())
            .flex()
            .items_center()
            .self_start()
            .max_w_full()
            .h(px(40.))
            .pl(px(6.))
            .rounded_full()
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(tr(keys::Q_OPS_FORWARD_MESSAGE_TITLE))
            .on_click(cx.listener(|this, _, _, cx| this.open_forward_options(cx)))
            .child(
                div().flex_none().w(px(47.)).child(
                    Icon::empty()
                        .path("icons/input-forward.svg")
                        .size(px(32.))
                        .text_color(accent()),
                ),
            )
            .children(thumb.map(|thumb| div().flex_none().mr(px(10.)).child(thumb)))
            .child(
                div()
                    .debug_selector(|| "forward-bar-text".to_string())
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(line(super::bidi_line::name_line(from), accent().into()).font_semibold())
                    // `messagesFont` in the accent for "N messages", the
                    // plain line of the message else.
                    .child(line(
                        super::bidi_line::one_line_plain(text),
                        if several { accent().into() } else { ink },
                    )),
            )
            .child(
                super::composer_ui::bar_close_button(
                    "forward-bar-cancel",
                    tr(keys::Q_OPS_CANCEL_FORWARD),
                    cx,
                )
                .ml(px(18.))
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.clear_forward(window, cx);
                })),
            );
        self.composer_bar_pill(bar, cx).into_any_element()
    }

    /// One row of the box (`settingsButton`: padding 60/10/22/10): a
    /// gradient tile with a white icon, then text.
    pub(super) fn forward_option_row(
        id: &'static str,
        icon: Icon,
        (top, base): (Rgba, Rgba),
        label: &'static str,
        danger: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let (hover, text) = (
            theme.secondary_hover,
            if danger {
                theme.danger
            } else {
                theme.foreground
            },
        );
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .flex()
            .items_center()
            .mx(px(8.))
            .pl(px(12.))
            .h(px(40.))
            .rounded(px(14.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .role(Role::Button)
            .aria_label(label)
            .child(
                div()
                    .flex_none()
                    .size(px(24.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(top, 0.),
                        linear_color_stop(base, 0.6),
                    ))
                    .child(icon.size(px(16.)).text_color(gpui_kit::white())),
            )
            .child(
                div()
                    .ml(px(16.))
                    .text_size(px(14.))
                    .text_color(text)
                    .child(label),
            )
            .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
    }

    /// What the box can change of this forward.
    fn forward_choices(&self) -> ForwardChoices {
        let (Some(draft), Some(session)) = (self.forward_draft(), self.session()) else {
            return ForwardChoices::default();
        };
        let Some(history) = session.histories.get(&draft.from_chat_id.0) else {
            return ForwardChoices::default();
        };
        let saved = session.is_saved_messages(draft.from_chat_id);
        let messages: Vec<&qiro::state::HistoryMessage> = draft
            .message_ids
            .iter()
            .filter_map(|id| history.messages.get(&id.0))
            .collect();
        ForwardChoices::of(
            &messages,
            saved,
            session
                .forward_bar_senders(draft.from_chat_id, &draft.message_ids)
                .len(),
        )
    }

    fn forward_options_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(draft) = self.forward_draft() else {
            return div().into_any_element();
        };
        let (send_copy, remove_caption) = (draft.send_copy, draft.remove_caption);
        let choices = self.forward_choices();
        let pick = |many: bool, one, several| tr(if many { several } else { one });
        let sender = choices.names.map(|many| {
            if send_copy {
                pick(
                    many,
                    keys::Q_OPS_SHOW_SENDER_NAME,
                    keys::Q_OPS_SHOW_SENDER_NAMES,
                )
            } else {
                pick(
                    many,
                    keys::Q_OPS_HIDE_SENDER_NAME,
                    keys::Q_OPS_HIDE_SENDER_NAMES,
                )
            }
        });
        let caption = choices.captions.map(|many| {
            if remove_caption {
                pick(many, keys::Q_OPS_SHOW_CAPTION, keys::Q_OPS_SHOW_CAPTIONS)
            } else {
                pick(many, keys::Q_OPS_HIDE_CAPTION, keys::Q_OPS_HIDE_CAPTIONS)
            }
        });
        let icon = |path: &'static str| Icon::empty().path(path);
        let muted = cx.theme().muted_foreground;
        let about = pick(
            draft.count() > 1,
            keys::Q_OPS_FORWARD_ABOUT,
            keys::FORWARD_MANY_ABOUT,
        );
        div()
            .flex()
            .flex_col()
            .pt(px(8.))
            .children(self.forward_bubbles(BOX_WIDTH, cx))
            .child(options_divider(cx))
            .children(sender.map(|label| {
                Self::forward_option_row(
                    "forward-option-sender",
                    if send_copy {
                        icon("icons/name-show.svg")
                    } else {
                        icon("icons/tile-incognito.svg")
                    },
                    tile_violet(),
                    label,
                    false,
                    cx,
                    move |this, _, cx| this.set_forward_send_copy(!send_copy, cx),
                )
            }))
            .children(caption.map(|label| {
                Self::forward_option_row(
                    "forward-option-caption",
                    icon(if remove_caption {
                        "icons/caption-show.svg"
                    } else {
                        "icons/caption-hide.svg"
                    }),
                    tile_violet(),
                    label,
                    false,
                    cx,
                    |this, _, cx| this.toggle_forward_remove_caption(cx),
                )
            }))
            .child(Self::forward_option_row(
                "forward-option-recipient",
                icon("icons/tile-reply.svg"),
                tile_teal(),
                tr(keys::Q_OPS_CHANGE_RECIPIENT),
                false,
                cx,
                |this, window, cx| {
                    this.close_forward_options(true, cx);
                    this.change_forward_recipient(window, cx);
                },
            ))
            .child(Self::forward_option_row(
                "forward-option-remove",
                icon("icons/tile-bin.svg"),
                tile_red(),
                tr(keys::Q_OPS_DO_NOT_FORWARD),
                true,
                cx,
                |this, window, cx| {
                    this.close_forward_options(true, cx);
                    this.clear_forward(window, cx);
                },
            ))
            .when(choices.names.is_some(), |this| {
                this.child(
                    div()
                        .pt(px(12.))
                        .px(px(22.))
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .text_color(muted)
                        .child(about),
                )
            })
            .into_any_element()
    }

    fn build_forward_options_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::ForwardOptions, |this, _, cx| {
                this.close_forward_options(false, cx);
            });
        let saver = app.downgrade();
        app.update(cx, |this, cx| {
            let body = this.forward_options_body(cx);
            let count = this.forward_draft().map_or(1, |draft| draft.count());
            let title = if count > 1 {
                trn(keys::FORWARD_MANY_TITLE, count)
            } else {
                tr(keys::Q_OPS_FORWARD_MESSAGE_TITLE).to_string()
            };
            // The box's own buttons are `boxButton`s here: 34 tall, 10 off
            // the corner.
            let footer = pill_row()
                .gap(px(6.))
                .px(px(10.))
                .child(
                    light_pill("forward-options-cancel", tr(keys::CANCEL), cx)
                        .h(px(34.))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.close_forward_options(false, cx)),
                        ),
                )
                .child(
                    light_pill("forward-options-save", tr(keys::SETTINGS_SAVE), cx)
                        .h(px(34.))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.close_forward_options(true, cx)),
                        ),
                );
            box_frame(dialog, title, 0.)
                .pb(px(10.))
                .content(crate::ui::shell::one_shot_dialog_content(body))
                .footer(footer)
                // Enter saves (`box->setSubmitCallback`).
                .on_ok(move |_, _, cx| {
                    let _ = saver.update(cx, |this, cx| this.close_forward_options(true, cx));
                    true
                })
                .on_close(on_close)
        })
    }
}

/// The hardly visible line between the bubbles and the rows.
pub(super) fn options_divider(cx: &App) -> Div {
    div()
        .mt(px(6.))
        .mb(px(3.))
        .h(px(1.))
        .w_full()
        .bg(cx.theme().border.opacity(0.35))
}

/// What the "Forward Message" box offers for its messages: `None` leaves
/// the row out, `Some(true)` words it for several.
#[derive(Debug, Default, PartialEq, Eq)]
struct ForwardChoices {
    names: Option<bool>,
    captions: Option<bool>,
}

impl ForwardChoices {
    /// `CanHideForwardAuthor`, `HasDropForwardedInfoSetting`,
    /// `ItemsForwardCaptionsCount` (`history_view_forward_panel.cpp`).
    fn of(messages: &[&qiro::state::HistoryMessage], from_saved: bool, senders: usize) -> Self {
        let forced = |message: &&qiro::state::HistoryMessage| {
            matches!(message.content, MessageContent::Dice(_))
        };
        if messages.is_empty() || messages.iter().all(forced) {
            return Self::default();
        }
        let named = messages
            .iter()
            .any(|message| !drops_origin(message, from_saved));
        let captions = messages
            .iter()
            .filter(|message| {
                qiro::composer::has_editable_caption(&message.content)
                    && !caption_parts(&message.content).0.is_empty()
            })
            .count();
        Self {
            names: named.then_some(senders > 1),
            captions: (captions > 0).then_some(captions > 1),
        }
    }
}

crate::ui::shell::register_dialogs! {
    /// "Forward Message": the forward bar's options (mokaGram).
    ForwardOptions => DialogSpec::new(
        2931,
        |app| matches!(app.share.forward.bar_options(), BarOptions::Open { .. }),
        QiroApp::build_forward_options_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_forward_options(false, cx)),
}

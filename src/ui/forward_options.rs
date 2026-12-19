//! The forward bar as mokaGram draws it: a compact pill above the field
//! (accent arrow, picture, who and what), and the "Forward Message" box
//! it opens (tdesktop `ForwardOptionsBox` rows, mokaGram tiles).
use super::app::QiroApp;
use super::forward_stage::{BarOptions, ForwardStage};
use super::*;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};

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

    /// The pill above the composer once a destination was chosen
    /// (mokaGram: height 40, round, on the field's fill).
    pub(super) fn forward_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (from, text) = self.forward_lines();
        let thumbs = self.forward_bar_thumbs(cx);
        let theme = cx.theme();
        let (fill, muted, hover) = (
            theme.secondary,
            theme.muted_foreground,
            theme.secondary_hover,
        );
        div()
            .id("forward-bar")
            .flex()
            .items_center()
            .gap_2()
            .h(px(40.))
            .pl_3()
            .pr_1()
            .rounded_full()
            .bg(fill)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .role(Role::Button)
            .aria_label(tr(keys::Q_OPS_FORWARD_MESSAGE_TITLE))
            .on_click(cx.listener(|this, _, _, cx| this.open_forward_options(cx)))
            .child(
                Icon::new(IconName::Forward)
                    .size(px(20.))
                    .text_color(accent()),
            )
            .children(thumbs)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .font_semibold()
                            .text_color(accent())
                            .child(super::bidi_line::name_line(from)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .text_color(muted)
                            .child(super::bidi_line::one_line_plain(text)),
                    ),
            )
            .child(
                Button::new("forward-bar-cancel")
                    .icon(IconName::X)
                    .small()
                    .ghost()
                    .rounded_full()
                    .accessibility_label(tr(keys::Q_OPS_CANCEL_FORWARD))
                    .on_click(cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.clear_forward(window, cx);
                    })),
            )
    }

    /// One row of the box: a coloured tile with a white icon, then text.
    fn forward_option_row(
        id: &'static str,
        icon: IconName,
        tile: Hsla,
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
            .flex()
            .items_center()
            .gap_3()
            .h(px(44.))
            .px_2()
            .rounded(px(12.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .role(Role::Button)
            .aria_label(label)
            .child(
                div()
                    .flex_none()
                    .size(px(26.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(tile)
                    .child(Icon::new(icon).size(px(16.)).text_color(gpui_kit::white())),
            )
            .child(div().text_size(px(15.)).text_color(text).child(label))
            .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
    }

    fn forward_options_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let draft = self.share.forward.draft();
        let send_copy = draft.is_some_and(|d| d.send_copy);
        let remove_caption = draft.is_some_and(|d| d.remove_caption);
        let multiple = self.forward_draft().is_some_and(|d| d.count() > 1);
        let pick = |one, many| tr(if multiple { many } else { one });
        let sender = if send_copy {
            pick(keys::Q_OPS_SHOW_SENDER_NAME, keys::Q_OPS_SHOW_SENDER_NAMES)
        } else {
            pick(keys::Q_OPS_HIDE_SENDER_NAME, keys::Q_OPS_HIDE_SENDER_NAMES)
        };
        let caption = if remove_caption {
            pick(keys::Q_OPS_SHOW_CAPTION, keys::Q_OPS_SHOW_CAPTIONS)
        } else {
            pick(keys::Q_OPS_HIDE_CAPTION, keys::Q_OPS_HIDE_CAPTIONS)
        };
        let theme = cx.theme();
        let (tile_hide, tile_recipient, tile_remove, muted) = (
            theme.primary,
            theme.success,
            theme.danger,
            theme.muted_foreground,
        );
        div()
            .flex()
            .flex_col()
            .gap_1()
            .children(self.forward_box_preview(cx))
            .child(div().h(px(8.)))
            .child(Self::forward_option_row(
                "forward-option-sender",
                IconName::UserX,
                tile_hide,
                sender,
                false,
                cx,
                move |this, _, cx| this.set_forward_send_copy(!send_copy, cx),
            ))
            .child(Self::forward_option_row(
                "forward-option-caption",
                IconName::Captions,
                tile_hide,
                caption,
                false,
                cx,
                move |this, _, cx| {
                    // Captions drop only from copies: hiding one hides
                    // the sender too, as tdesktop does.
                    if !send_copy {
                        this.set_forward_send_copy(true, cx);
                    }
                    this.toggle_forward_remove_caption(cx);
                },
            ))
            .child(Self::forward_option_row(
                "forward-option-recipient",
                IconName::Reply,
                tile_recipient,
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
                IconName::Trash,
                tile_remove,
                tr(keys::Q_OPS_DO_NOT_FORWARD),
                true,
                cx,
                |this, window, cx| {
                    this.close_forward_options(true, cx);
                    this.clear_forward(window, cx);
                },
            ))
            .child(
                div()
                    .pt_2()
                    .px_2()
                    .text_size(px(13.))
                    .text_color(muted)
                    .child(tr(keys::Q_OPS_FORWARD_ABOUT)),
            )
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
        app.update(cx, |this, cx| {
            let body = this.forward_options_body(cx);
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("forward-options-cancel")
                        .label(tr(keys::CANCEL))
                        .ghost()
                        .on_click(
                            cx.listener(|this, _, _, cx| this.close_forward_options(false, cx)),
                        ),
                )
                .child(
                    Button::new("forward-options-save")
                        .label(tr(keys::SETTINGS_SAVE))
                        .ghost()
                        .on_click(
                            cx.listener(|this, _, _, cx| this.close_forward_options(true, cx)),
                        ),
                );
            dialog
                .overlay(true)
                .w(px(360.))
                .title(crate::ui::shell::dialog_title(tr(
                    keys::Q_OPS_FORWARD_MESSAGE_TITLE,
                )))
                .content(crate::ui::shell::one_shot_dialog_content(body))
                .footer(footer)
                .on_close(on_close)
        })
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

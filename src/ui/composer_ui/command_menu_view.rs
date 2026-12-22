//! The `/` command menu popup above the composer.

use super::*;
use crate::ui::menu_surface::RowHighlight as _;
use qiro::composer::commands_with_username;

/// A command row's height.
const COMMAND_ROW: f32 = 48.;

impl QiroApp {
    /// Phase 3.3: the `/` command menu popup above the composer.
    /// Bot-specific commands first, then the global (`getCommands`)
    /// section when both exist. A bot's rows carry its userpic, and in a
    /// group the command reads `/command@bot` (tdesktop `FieldAutocomplete`).
    /// Tap sends; Up/Down/Enter via the key interceptor; Esc / blur /
    /// outside tap dismisses.
    pub(in crate::ui) fn command_menu_dropdown(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.chat_ui.command_menu.is_open() {
            return None;
        }
        self.command_menu_dropdown_body(cx)
    }

    /// `command_menu_dropdown` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    /// The outer function repeats this body's first check; keep the two in step.
    #[inline(never)]
    fn command_menu_dropdown_body(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (prefix, items) = self.command_menu_state(cx)?;
        let selected = self
            .chat_ui
            .command_menu
            .selected()
            .min(items.len().saturating_sub(1));
        let has_specific = items.iter().any(|item| !item.global);
        let has_global = items.iter().any(|item| item.global);
        let show_headers = has_specific && has_global;
        let with_username = commands_with_username(&items, &prefix);
        let mut list = div()
            .id("command-menu")
            // The history below would take the wheel first.
            .occlude()
            .track_scroll(&self.composer_ui.command_scroll)
            .flex()
            .flex_col()
            // A compact popup that scrolls (Telegram Desktop), not a
            // list covering the whole chat.
            // 4.5 rows show, the rest scrolls (Qiro `4.5 * mentionHeight`).
            .max_h(px(COMMAND_ROW * 4.5 + 8.))
            .overflow_y_scroll()
            // Spans the composer's width, 8 over it (the column's gap).
            .w_full()
            .rounded(px(12.))
            .border_1()
            .border_color(cx.theme().foreground.opacity(0.10))
            .shadow_md()
            // Rows run edge to edge: the panel's corners cut the first and
            // last one, so a lit row follows the panel's curve.
            .clip_rounded()
            .py_1()
            .bg(cx.theme().popover);
        let mut global_header_shown = false;
        for (index, item) in items.iter().enumerate() {
            if show_headers && item.global && !global_header_shown {
                global_header_shown = true;
                list = list.child(
                    div()
                        .px_3()
                        .pt_2()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::Q_CHAT_GLOBAL)),
                );
            }
            if item.quick_reply == Some(qiro::quick_replies::EDIT_ROW) {
                list = list.child(
                    div()
                        .id(("command-menu-item", index as u64))
                        .w_full()
                        .flex()
                        .justify_center()
                        .px_3()
                        .py_2()
                        .role(gpui_kit::Role::Button)
                        .aria_label(item.description.clone())
                        .cursor_pointer()
                        // mokaGram menu item hover: radius min(h/2, 16) (menu_item_base.h).
                        .rounded(px(16.))
                        .pressable(cx.theme())
                        .when(index == selected, |this| {
                            this.lit(cx.theme().foreground.opacity(0.08), cx)
                        })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                window.prevent_default();
                                this.send_command_menu_index(index, window, cx);
                            }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_semibold()
                                .text_color(cx.theme().primary)
                                .child(item.description.clone()),
                        ),
                );
                continue;
            }
            let command = item.command_text(with_username);
            let label = if item.description.is_empty() {
                command.clone()
            } else {
                format!("{command} — {}", item.description)
            };
            let highlighted = index == selected;
            let avatar = item.bot.as_ref().map(|bot| {
                let photo = self
                    .session()
                    .and_then(|s| s.user_photo_path(bot.user_id))
                    .and_then(|path| {
                        qiro::local_path::sandboxed_display_path(path, &self.media_display_roots())
                    });
                crate::ui::message_text::kit_avatar_element(&bot.name, photo.as_deref(), px(32.))
            });
            let text = if avatar.is_some() {
                // Qiro: the command semibold, its description beside it.
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_baseline()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_semibold()
                            .flex_none()
                            .child(command),
                    )
                    .when(!item.description.is_empty(), |this| {
                        this.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.))
                                .text_color(cx.theme().muted_foreground)
                                .child(item.description.clone()),
                        )
                    })
            } else {
                div().text_sm().flex_1().min_w_0().child(label.clone())
            };
            // Ephemeral-command icon (Telegram blog "Ephemeral Bot
            // Messages": ephemeral commands are marked with a special
            // icon in the bot menu) — eye-off, muted, trailing: the
            // command's result is only visible to the sender.
            let mut row = div()
                .id(("command-menu-item", index as u64))
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .px(px(12.))
                .min_h(px(COMMAND_ROW))
                .role(gpui_kit::Role::Button)
                .aria_label(label)
                .tab_index(0)
                .cursor_pointer()
                // mokaGram menu item hover: radius min(h/2, 16) (menu_item_base.h).
                .rounded(px(16.))
                .pressable(cx.theme())
                .when(highlighted, |this| {
                    this.lit(cx.theme().foreground.opacity(0.08), cx)
                })
                // On press, not click: the press moves focus off the
                // composer, whose blur closes this menu before a click
                // could land. Telegram Desktop sends a clicked command.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.send_command_menu_index(index, window, cx);
                    }),
                )
                .children(avatar)
                .child(text);
            if item.is_ephemeral {
                row = row.child(
                    Icon::new(IconName::EyeOff)
                        .size(px(16.))
                        .text_color(cx.theme().muted_foreground),
                );
            }
            list = list.child(row);
        }
        Some(list.into_any_element())
    }
}

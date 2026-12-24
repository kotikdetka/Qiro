//! The `/` command menu popup above the composer.

use super::*;
use qiro::composer::commands_with_username;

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
        let with_username = commands_with_username(&items, &prefix);
        let mut rows = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            let row = suggest_row(("command-menu-item", index as u64), index == selected, cx)
                .role(gpui_kit::Role::ListBoxOption)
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
                );
            if item.quick_reply == Some(qiro::quick_replies::EDIT_ROW) {
                rows.push(
                    row.justify_center()
                        .aria_label(item.description.clone())
                        .font_semibold()
                        .text_color(cx.theme().primary)
                        .child(item.description.clone())
                        .into_any_element(),
                );
                continue;
            }
            let command = item.command_text(with_username);
            let label = if item.description.is_empty() {
                command.clone()
            } else {
                format!("{command} — {}", item.description)
            };
            let avatar = item.bot.as_ref().map(|bot| {
                let photo = self
                    .session()
                    .and_then(|s| s.user_photo_path(bot.user_id))
                    .and_then(|path| {
                        qiro::local_path::sandboxed_display_path(path, &self.media_display_roots())
                    });
                crate::ui::message_text::kit_avatar_element(
                    &bot.name,
                    photo.as_deref(),
                    px(suggest_panel::PHOTO),
                )
            });
            // Telegram Desktop: the command semibold, its description beside
            // it; between them the mark of an ephemeral command, whose
            // result only the sender sees.
            rows.push(
                row.aria_label(label)
                    .children(avatar)
                    .child(div().flex_none().font_semibold().child(command))
                    .when(item.is_ephemeral, |this| {
                        this.child(
                            Icon::new(IconName::EyeOff)
                                .size(px(16.))
                                .text_color(cx.theme().muted_foreground),
                        )
                    })
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(item.description.clone()),
                    )
                    .into_any_element(),
            );
        }
        Some(suggest_panel(
            "command-menu",
            tr(keys::Q_CHAT_COMMAND_SUGGESTIONS),
            &self.composer_ui.list_scroll,
            rows,
            cx,
        ))
    }
}

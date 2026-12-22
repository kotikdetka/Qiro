//! The message menu's last line: whose emoji the message holds.

use super::*;
use crate::ui::menu_surface::{MenuRowCorners as _, RowHighlight as _};

impl QiroApp {
    /// "This message contains emoji from X pack", with its separator:
    /// opens the pack. Empty for a message without custom emoji.
    pub(super) fn menu_emoji_pack_rows(
        &self,
        message: &qiro::state::HistoryMessage,
        cx: &mut Context<Self>,
    ) -> Vec<MenuRow> {
        let packs = self
            .session()
            .map(|s| {
                s.message_emoji_pack_ids(effective_content(
                    &message.content,
                    message.ephemeral.as_ref(),
                ))
            })
            .unwrap_or_default();
        let pack_name = match packs[..] {
            [only] => self
                .session()
                .and_then(|s| s.stickers.emoji_pack_titles.get(&only))
                .and_then(|title| title.known().map(str::to_owned)),
            _ => None,
        };
        if let Some((before, bold, after)) =
            qiro::message_menu::emoji_pack_footer(packs.len(), pack_name.as_deref())
            && let Some(&first) = packs.first()
        {
            let row_hover = cx.theme().accent;
            return vec![
                menu_separator(order::EMOJI_PACKS - 1),
                (
                    order::EMOJI_PACKS,
                    div()
                        .id("menu-emoji-packs")
                        .px_3()
                        .py_1p5()
                        .menu_row_corners(&self.frame.menu.items, cx)
                        .cursor_pointer()
                        .text_xs()
                        .max_w(px(260.))
                        .text_color(text_muted())
                        .hover_highlight(row_hover, cx)
                        .menu_key_target(row_key(order::EMOJI_PACKS), &self.frame.menu.items, cx)
                        .role(gpui_kit::Role::MenuItem)
                        .aria_label(format!("{before}{bold}{after}"))
                        .child(before)
                        .child(div().font_semibold().child(bold))
                        .child(after)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.close_message_menu();
                            this.view_message_sticker_set(first, cx);
                        }))
                        .into_any_element(),
                ),
            ];
        }
        Vec::new()
    }
}

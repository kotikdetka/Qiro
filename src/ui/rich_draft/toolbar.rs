//! The rich editor's bar under the field: block buttons, one AI menu, close,
//! and the preview once the text has formatting to show.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::rich::{RichBlock, preview_blocks};
use qiro::text::TextEntityKind;

const DIVIDER: &str = "---";
/// The markup a line starts with to be a block, longest first.
const MARKS: [&str; 5] = ["## ", ">> ", "[] ", "# ", "- "];

/// Whether the block reads differently from what the field shows: plain text
/// with emoji does not, and a preview would only repeat it.
pub(super) fn formatted(block: &RichBlock) -> bool {
    match block {
        RichBlock::Empty | RichBlock::Unsupported { .. } => false,
        RichBlock::Paragraph { entities, .. } => entities
            .iter()
            .any(|entity| !matches!(entity.kind, TextEntityKind::CustomEmoji { .. })),
        _ => true,
    }
}

/// `text` with the caret's line turned into the block `mark` starts (or back
/// into text when it is one already), and the caret after it. A divider goes
/// on a line of its own under the caret's.
fn with_block(text: &str, caret: usize, mark: &str) -> (String, usize) {
    let before = text.get(..caret).unwrap_or(text);
    let start = before.rfind('\n').map_or(0, |at| at + 1);
    let (head, rest) = text.split_at_checked(start).unwrap_or((text, ""));
    if mark == DIVIDER {
        let (line, tail) = rest.split_at(rest.find('\n').unwrap_or(rest.len()));
        let gap = if line.is_empty() { "" } else { "\n" };
        let head = format!("{head}{line}{gap}{mark}\n");
        let caret = head.len();
        return (head + tail.strip_prefix('\n').unwrap_or(tail), caret);
    }
    let old = MARKS
        .into_iter()
        .find(|old| rest.starts_with(old))
        .unwrap_or("");
    let line = rest.get(old.len()..).unwrap_or("");
    let new = if old == mark { "" } else { mark };
    let caret = before.len().max(start + old.len()) - old.len() + new.len();
    (format!("{head}{new}{line}"), caret)
}

impl QiroApp {
    pub(in crate::ui) fn rich_editor_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut blocks = div()
            .id("rich-editor-blocks")
            .flex()
            .flex_wrap()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap_1();
        for (id, label, icon, mark) in [
            ("rich-block-h1", "H1", None, "# "),
            ("rich-block-h2", "H2", None, "## "),
            (
                "rich-block-list",
                tr(keys::Q_CHAT_LIST),
                Some(IconName::List),
                "- ",
            ),
            (
                "rich-block-check",
                tr(keys::Q_CHAT_CHECK),
                Some(IconName::ListChecks),
                "[] ",
            ),
            (
                "rich-block-details",
                tr(keys::Q_CHAT_DETAILS),
                Some(IconName::ChevronDown),
                ">> ",
            ),
            (
                "rich-block-divider",
                tr(keys::Q_CHAT_DIVIDER),
                Some(IconName::Minus),
                DIVIDER,
            ),
        ] {
            let button = Button::new(id).label(label).ghost().small();
            let button = match icon {
                Some(icon) => button.icon(icon),
                None => button,
            };
            blocks = blocks.child(button.on_click(cx.listener(move |this, _, window, cx| {
                this.composer.update(cx, |input, cx| {
                    let (text, caret) = with_block(&input.value(), input.cursor(), mark);
                    input.set_value(&text, window, cx);
                    input.set_selected_range(caret..caret, cx);
                    input.focus(window, cx);
                });
                cx.notify();
            })));
        }
        div()
            .id("rich-editor-bar")
            .flex()
            .flex_col()
            .gap_1()
            .px_2()
            .py_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(blocks.child(self.rich_ai_menu(cx)))
                    .child(
                        Button::new("rich-editor-close")
                            .icon(IconName::X)
                            .accessibility_label(tr(keys::CLOSE))
                            .ghost()
                            .small()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_rich_editor(window, cx);
                            })),
                    ),
            )
            .children(self.rich_editor_preview(cx))
    }

    /// The AI's tools on the draft. A draft with formatting goes as blocks,
    /// so it comes back formatted; "Create" takes it as the prompt.
    fn rich_ai_menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let app = cx.weak_entity();
        Button::new("rich-ai")
            .label(tr(keys::Q_AI_COMPOSE_BUTTON))
            .icon(IconName::Sparkles)
            .ghost()
            .small()
            .dropdown_menu(move |mut menu, _, _| {
                type Act = fn(&mut QiroApp, &mut Context<QiroApp>);
                let rows: [(&str, Act); 3] = [
                    (tr(keys::Q_CHAT_FIX), |this, cx| {
                        this.run_ai_composer_action(
                            cx,
                            tr(keys::Q_CHAT_AI_FIXING_THE_TEXT),
                            |live, chat, text| {
                                let blocks = preview_blocks(text);
                                if blocks.iter().any(formatted) {
                                    live.driver.fix_rich_message_with_ai(chat, &blocks)
                                } else {
                                    live.driver.fix_text_with_ai(chat, text)
                                }
                            },
                        );
                    }),
                    (tr(keys::Q_CHAT_REWRITE), |this, cx| {
                        this.run_ai_composer_action(
                            cx,
                            tr(keys::Q_CHAT_AI_REWRITING),
                            |live, chat, text| {
                                let blocks = preview_blocks(text);
                                if blocks.iter().any(formatted) {
                                    live.driver.compose_rich_message_with_ai(chat, &blocks)
                                } else {
                                    live.driver.compose_text_with_ai(chat, text)
                                }
                            },
                        );
                    }),
                    (tr(keys::Q_CHAT_CREATE), |this, cx| {
                        this.run_ai_composer_action(
                            cx,
                            tr(keys::Q_CHAT_AI_CREATING_FROM_THE_PROMPT),
                            |live, chat, text| live.driver.create_rich_message_with_ai(chat, text),
                        );
                    }),
                ];
                for (label, act) in rows {
                    let app = app.clone();
                    menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        let _ = app.update(cx, act);
                    }));
                }
                menu
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{DIVIDER, formatted, with_block};
    use qiro::rich::preview_blocks;

    #[test]
    fn a_block_button_changes_the_line_of_the_caret() {
        let text = "один\nдва";
        assert_eq!(with_block(text, 0, "# "), ("# один\nдва".into(), 2));
        assert_eq!(
            with_block(text, text.len(), "- "),
            ("один\n- два".into(), text.len() + 2)
        );
        assert_eq!(with_block("# a", 3, "# "), ("a".into(), 1));
        assert_eq!(with_block("# a", 0, "## "), ("## a".into(), 3));
        assert_eq!(with_block("a\nb", 1, DIVIDER), ("a\n---\nb".into(), 6));
        assert_eq!(with_block("", 0, DIVIDER), ("---\n".into(), 4));
    }

    #[test]
    fn plain_text_has_nothing_to_preview() {
        let any = |text: &str| preview_blocks(text).iter().any(formatted);
        assert!(!any("Розыгрыш\n\n12 победителей:\nпо 500 сом"));
        assert!(any("# Розыгрыш"));
        assert!(any("**Розыгрыш**"));
    }
}

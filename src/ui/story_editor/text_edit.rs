//! The text tool (tdesktop `scene_text_editing.cpp`): "A" starts a new
//! text in the middle of the canvas, a double click edits one. The text
//! shows live in its style while typed; Esc cancels, a click outside or
//! Done keeps it. A new text takes the last used colour, size, style,
//! typeface and alignment.
#![deny(clippy::indexing_slicing)]

use super::text_draw::{AUTO_SHRINK_HEIGHT, DEFAULT_FONT_DIVISOR, MIN_FONT_DIVISOR, text_size};
use super::{StoryEditor, TextEdit};
use qiro::story_scene::{
    Alignment, Canvas, EntryNumber, Item, ItemKind, Placement, Rgba, TextItem, TextStyle, Typeface,
};

/// What a new text starts with: the last used look (tdesktop
/// `TextPrefs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::ui) struct TextPrefs {
    pub(in crate::ui) color: Rgba,
    /// Font size over the canvas's short side.
    pub(in crate::ui) size_ratio: f64,
    pub(in crate::ui) style: TextStyle,
    pub(in crate::ui) typeface: Typeface,
    pub(in crate::ui) align: Alignment,
}

impl Default for TextPrefs {
    fn default() -> Self {
        Self {
            color: Rgba::WHITE,
            size_ratio: 1.0 / DEFAULT_FONT_DIVISOR,
            style: TextStyle::Plain,
            typeface: Typeface::Default,
            align: Alignment::Center,
        }
    }
}

fn short_side(canvas: Canvas) -> f64 {
    canvas.w.min(canvas.h)
}

/// The placement that fits `text` at `center`, turned `rotation`.
fn fitted(text: &TextItem, center: (f64, f64), rotation: f64, z: f64) -> Placement {
    let (w, h) = text_size(text);
    Placement {
        rotation,
        ..Placement::centered(center.0, center.1, w.max(1.0), h / w.max(1.0), z)
    }
}

impl StoryEditor {
    /// "A": a new empty text in the middle of the canvas.
    pub(super) fn start_new_text(&mut self) {
        self.finish_text(true);
        self.enter_paint();
        self.selection.clear();
        let prefs = self.text_prefs;
        let canvas = self.scene.canvas;
        let item = TextItem {
            text: String::new(),
            color: prefs.color,
            font_size: (prefs.size_ratio * short_side(canvas)).max(1.0),
            style: prefs.style,
            typeface: prefs.typeface,
            align: prefs.align,
            wrap: canvas.w,
        };
        let placement = fitted(&item, (canvas.w / 2.0, canvas.h / 2.0), 0.0, 0.0);
        self.text = TextEdit::Typing {
            target: None,
            item,
            placement,
        };
    }

    /// Double click on a text: type into it.
    pub(super) fn start_editing(&mut self, number: EntryNumber) -> bool {
        let Some(Item {
            placement,
            kind: ItemKind::Text(text),
        }) = self.scene.item(number).cloned()
        else {
            return false;
        };
        self.finish_text(true);
        self.selection.clear();
        self.text = TextEdit::Typing {
            target: Some(number),
            item: text,
            placement,
        };
        true
    }

    /// The text being typed: what the field now holds. The item grows from
    /// its centre, and shrinks its font while taller than a third of the
    /// canvas.
    pub(super) fn type_text(&mut self, value: &str) {
        let TextEdit::Typing {
            item, placement, ..
        } = &mut self.text
        else {
            return;
        };
        if item.text == value {
            return;
        }
        item.text = value.to_owned();
        let canvas = self.scene.canvas;
        let floor = short_side(canvas) / MIN_FONT_DIVISOR;
        while text_size(item).1 > canvas.h * AUTO_SHRINK_HEIGHT && item.font_size * 0.9 >= floor {
            item.font_size *= 0.9;
        }
        *placement = fitted(
            item,
            (placement.x, placement.y),
            placement.rotation,
            placement.z,
        );
    }

    /// End typing. `keep` saves: a new text with something in it becomes an
    /// item (one log entry), an edited one changes in place (no entry, as in
    /// tdesktop) or goes when emptied. Esc (`keep = false`) leaves things as
    /// they were.
    pub(super) fn finish_text(&mut self, keep: bool) {
        let TextEdit::Typing {
            target,
            item,
            placement,
        } = std::mem::replace(&mut self.text, TextEdit::None)
        else {
            return;
        };
        if !keep {
            return;
        }
        let trimmed = item.text.trim_end().to_owned();
        let empty = trimmed.trim().is_empty();
        let item = TextItem {
            text: trimmed,
            ..item
        };
        self.note_text_prefs(&item);
        match target {
            None if empty => {}
            None => {
                let placement = fitted(&item, (placement.x, placement.y), placement.rotation, 0.0);
                let number = self.scene.add(Item {
                    placement,
                    kind: ItemKind::Text(item),
                });
                self.select(number);
            }
            Some(number) if empty => self.scene.remove(number),
            Some(number) => {
                let placement = fitted(
                    &item,
                    (placement.x, placement.y),
                    placement.rotation,
                    placement.z,
                );
                if let Some(existing) = self.scene.item_mut(number) {
                    existing.placement.width = placement.width;
                    existing.placement.aspect = placement.aspect;
                    existing.placement.scale = 1.0;
                    existing.kind = ItemKind::Text(item);
                }
                self.select(number);
            }
        }
    }

    /// The look of `item` becomes the next text's.
    fn note_text_prefs(&mut self, item: &TextItem) {
        self.text_prefs = TextPrefs {
            color: item.color,
            size_ratio: item.font_size / short_side(self.scene.canvas),
            style: item.style,
            typeface: item.typeface,
            align: item.align,
        };
    }

    /// Change the look of the text being typed, or of the selected texts
    /// (the style, typeface and alignment buttons). Not logged, as in
    /// tdesktop.
    pub(super) fn restyle_text(&mut self, change: impl Fn(&mut TextItem)) {
        if let TextEdit::Typing {
            item, placement, ..
        } = &mut self.text
        {
            change(item);
            *placement = fitted(
                item,
                (placement.x, placement.y),
                placement.rotation,
                placement.z,
            );
            let item = item.clone();
            self.note_text_prefs(&item);
            return;
        }
        for number in self.selected() {
            let Some(existing) = self.scene.item_mut(number) else {
                continue;
            };
            let ItemKind::Text(text) = &mut existing.kind else {
                continue;
            };
            change(text);
            let text = text.clone();
            let (w, h) = text_size(&text);
            existing.placement.width = w / existing.placement.scale.max(f64::EPSILON);
            existing.placement.aspect = h / w.max(1.0);
            self.note_text_prefs(&text);
        }
    }

    /// The look the text buttons show: the text being typed, else the
    /// first selected text, else the next text's.
    pub(super) fn current_text_look(&self) -> TextPrefs {
        if let TextEdit::Typing { item, .. } = &self.text {
            return TextPrefs {
                color: item.color,
                size_ratio: item.font_size / short_side(self.scene.canvas),
                style: item.style,
                typeface: item.typeface,
                align: item.align,
            };
        }
        self.selected()
            .into_iter()
            .find_map(|number| match &self.scene.item(number)?.kind {
                ItemKind::Text(text) => Some(TextPrefs {
                    color: text.color,
                    size_ratio: text.font_size / short_side(self.scene.canvas),
                    style: text.style,
                    typeface: text.typeface,
                    align: text.align,
                }),
                _ => None,
            })
            .unwrap_or(self.text_prefs)
    }

    /// A handle resize of a text folds into its font size on release
    /// (tdesktop `bakeScale`), so it re-wraps and stays sharp.
    pub(super) fn bake_text_scale(&mut self, number: EntryNumber, before: &Placement) {
        let Some(item) = self.scene.item_mut(number) else {
            return;
        };
        let ItemKind::Text(text) = &mut item.kind else {
            return;
        };
        if before.width <= 0.0 || (item.placement.width - before.width).abs() < f64::EPSILON {
            return;
        }
        text.font_size = (text.font_size * item.placement.width / before.width).max(1.0);
        let (w, h) = text_size(text);
        item.placement.width = w;
        item.placement.aspect = h / w.max(1.0);
        item.placement.scale = 1.0;
    }
}

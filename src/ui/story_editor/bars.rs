//! The editor's controls (tdesktop `photo_editor_controls.cpp`, story
//! layout): the bottom bar for each mode, the bar above it (the caption
//! in Transform; undo, the brushes or the text look, the colours and redo
//! in Paint), and the menus they open.
#![deny(clippy::indexing_slicing)]

use super::tools::history_button;
use super::{Mode, PaintTool, Panel, Stage, StoryEditor, TextEdit};
use crate::ui::app::QiroApp;
use crate::ui::media_panel::PanelTab;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::input::Textarea;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, trn};
use qiro::story_composer::StoryExpiry;
use qiro::story_scene::{Alignment, ShapeKind, TextStyle, Typeface};

/// tdesktop `photoEditorBar`: 48 high, at most 422 wide, pill shaped.
pub(super) const BAR_HEIGHT: f32 = 48.0;
pub(super) const BAR_MAX_WIDTH: f32 = 422.0;

/// What is chosen on the bars, and Done (tdesktop `mediaviewTextLinkFg`).
pub(in crate::ui) fn picks_blue() -> Hsla {
    gpui_kit::rgb(0x4db8ff).into()
}

/// A quiet button on the editor's dark layer, in `ink` in both themes.
pub(super) fn ink_on_layer(ink: Hsla, cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .foreground(ink)
        .hover(gpui_kit::white().opacity(0.12))
        .active(gpui_kit::white().opacity(0.2))
        .shadow(false)
}

fn on_layer(cx: &App) -> ButtonCustomVariant {
    ink_on_layer(gpui_kit::white(), cx)
}

/// The pill the editor's buttons sit in.
pub(in crate::ui) fn bar() -> Div {
    div()
        .h(px(BAR_HEIGHT))
        .max_w(px(BAR_MAX_WIDTH))
        .w_full()
        .px(px(2.))
        .flex()
        .items_center()
        .justify_between()
        .rounded_full()
        .bg(gpui_kit::black().opacity(0.4))
        .text_color(gpui_kit::white())
}

/// A word at the bar's end: Cancel, Done.
pub(in crate::ui) fn edge_button(
    id: &'static str,
    label: &'static str,
    ink: Hsla,
    cx: &App,
) -> Button {
    Button::new(id)
        .label(label)
        .custom(ink_on_layer(ink, cx))
        .h(px(40.))
        .px(px(22.))
        .mx(px(2.))
        .rounded_full()
        .text_size(px(14.))
        .font_semibold()
}

/// An icon of the bar, blue while what it opens is on.
pub(in crate::ui) fn bar_icon(
    id: &'static str,
    icon: &'static str,
    size: f32,
    label: &'static str,
    active: bool,
    cx: &App,
) -> Button {
    let ink = if active {
        picks_blue()
    } else {
        gpui_kit::white().opacity(0.85)
    };
    Button::new(id)
        .icon(Icon::empty().path(icon).size(px(size)).text_color(ink))
        .custom(ink_on_layer(ink, cx))
        .size(px(40.))
        .rounded_full()
        .tooltip(label)
        .accessibility_label(label)
}

pub(super) fn style_name(style: TextStyle) -> &'static str {
    match style {
        TextStyle::Framed => tr(keys::PHOTO_EDITOR_TEXT_STYLE_FRAMED),
        TextStyle::SemiTransparent => tr(keys::PHOTO_EDITOR_TEXT_STYLE_SEMI_TRANSPARENT),
        TextStyle::Plain => tr(keys::PHOTO_EDITOR_TEXT_STYLE_PLAIN),
        TextStyle::Opaque => tr(keys::PHOTO_EDITOR_TEXT_STYLE_OPAQUE),
    }
}

pub(super) fn typeface_name(typeface: Typeface) -> &'static str {
    match typeface {
        Typeface::Default => tr(keys::PHOTO_EDITOR_FONT_DEFAULT),
        Typeface::Italic => tr(keys::Q_MISC_ITALIC),
        Typeface::Serif => tr(keys::PHOTO_EDITOR_FONT_SERIF),
        Typeface::Condensed => tr(keys::PHOTO_EDITOR_FONT_CONDENSED),
        Typeface::Monospace => tr(keys::Q_MISC_MONOSPACE),
    }
}

pub(super) fn shape_name(shape: ShapeKind) -> &'static str {
    match shape {
        ShapeKind::Circle => tr(keys::PHOTO_EDITOR_SHAPE_CIRCLE),
        ShapeKind::Rectangle => tr(keys::PHOTO_EDITOR_SHAPE_RECTANGLE),
        ShapeKind::Star => tr(keys::PHOTO_EDITOR_SHAPE_STAR),
        ShapeKind::Bubble => tr(keys::PHOTO_EDITOR_SHAPE_BUBBLE),
        ShapeKind::Arrow => tr(keys::PHOTO_EDITOR_SHAPE_ARROW),
    }
}

fn shape_icon(shape: ShapeKind, fill: bool) -> &'static str {
    match (shape, fill) {
        (ShapeKind::Circle, false) => "icons/editor/shape_circle.svg",
        (ShapeKind::Circle, true) => "icons/editor/shape_circle_fill.svg",
        (ShapeKind::Rectangle, false) => "icons/editor/shape_rectangle.svg",
        (ShapeKind::Rectangle, true) => "icons/editor/shape_rectangle_fill.svg",
        (ShapeKind::Star, false) => "icons/editor/shape_star.svg",
        (ShapeKind::Star, true) => "icons/editor/shape_star_fill.svg",
        (ShapeKind::Bubble, false) => "icons/editor/shape_bubble.svg",
        (ShapeKind::Bubble, true) => "icons/editor/shape_bubble_fill.svg",
        (ShapeKind::Arrow, _) => "icons/editor/shape_arrow.svg",
    }
}

fn align_icon(align: Alignment) -> IconName {
    match align {
        Alignment::Center => IconName::TextAlignCenter,
        Alignment::Left => IconName::TextAlignStart,
        Alignment::Right => IconName::TextAlignEnd,
    }
}

pub(super) fn period_hours(expiry: StoryExpiry) -> i64 {
    i64::from(expiry.seconds() / 3600)
}

impl QiroApp {
    pub(super) fn edit_story(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut StoryEditor),
    ) {
        let was = self.photo_is_painting();
        if let Some(editor) = self.scene_editor_mut() {
            change(editor);
            cx.notify();
        }
        self.photo_paint_left(was, cx);
    }

    /// The bottom bar of the mode the editor is in.
    pub(super) fn story_editor_main_bar(
        &self,
        editor: &StoryEditor,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let busy = !matches!(editor.stage, Stage::Editing);
        let cancel = edge_button(
            "story-editor-cancel",
            tr(keys::CANCEL),
            gpui_kit::white(),
            cx,
        )
        .disabled(busy);
        let Mode::Paint { tool, .. } = &editor.mode else {
            return bar()
                .child(cancel.on_click(cx.listener(|this, _, _, cx| this.story_editor_cancel(cx))))
                .child(
                    bar_icon(
                        "story-editor-flip",
                        "icons/editor/flip.svg",
                        24.,
                        tr(keys::PHOTO_EDITOR_MENU_FLIP),
                        editor.scene.edits.flipped,
                        cx,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.edit_story(cx, StoryEditor::flip))),
                )
                .child(
                    bar_icon(
                        "story-editor-rotate",
                        "icons/editor/rotate.svg",
                        24.,
                        tr(keys::Q_MISC_ROTATE),
                        false,
                        cx,
                    )
                    .on_click(
                        cx.listener(|this, _, _, cx| this.edit_story(cx, StoryEditor::rotate)),
                    ),
                )
                .child(
                    bar_icon(
                        "story-editor-paint",
                        "icons/editor/paint.svg",
                        24.,
                        tr(keys::Q_MISC_DRAW),
                        false,
                        cx,
                    )
                    .on_click(
                        cx.listener(|this, _, _, cx| this.edit_story(cx, StoryEditor::enter_paint)),
                    ),
                )
                .child(
                    bar_icon(
                        "story-editor-save",
                        "icons/editor/download.svg",
                        24.,
                        tr(keys::STORY_SAVE_FILE),
                        false,
                        cx,
                    )
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, _, cx| this.story_editor_save(cx))),
                )
                .child(
                    edge_button("story-editor-next", tr(keys::INTRO_NEXT), picks_blue(), cx)
                        .loading(matches!(editor.stage, Stage::Composing { .. }))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.story_editor_next(cx))),
                )
                .into_any_element();
        };
        let typing = !matches!(editor.text, TextEdit::None);
        let shapes_open = editor.panel == Panel::Shapes || matches!(tool, PaintTool::Shape { .. });
        let panel_open = self.story_editor_panel_active();
        bar()
            .child(cancel.on_click(cx.listener(|this, _, window, cx| {
                this.story_editor_end_text(false, window, cx);
                this.edit_story(cx, StoryEditor::cancel_paint);
            })))
            .child(
                bar_icon(
                    "story-editor-brush",
                    "icons/editor/paint.svg",
                    24.,
                    tr(keys::Q_MISC_DRAW),
                    matches!(tool, PaintTool::Draw) && !typing,
                    cx,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.story_editor_end_text(true, window, cx);
                    this.edit_story(cx, |editor| {
                        if let Mode::Paint { tool, .. } = &mut editor.mode {
                            *tool = PaintTool::Draw;
                        }
                    });
                })),
            )
            .child(
                bar_icon(
                    "story-editor-stickers",
                    "icons/editor/stickers.svg",
                    24.,
                    tr(keys::Q_MISC_STICKERS),
                    panel_open && !typing,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_story_editor_panel(PanelTab::Stickers, cx);
                })),
            )
            .child(if typing {
                // While a text is typed the "A" button gives emoji for it
                // (tdesktop's text button turns into the emoji toggle).
                bar_icon(
                    "story-editor-text-emoji",
                    "icons/editor/emoji.svg",
                    28.,
                    tr(keys::PHOTO_EDITOR_TEXT_PLACEHOLDER),
                    panel_open,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_story_editor_panel(PanelTab::Emoji, cx);
                }))
            } else {
                let label = tr(keys::PHOTO_EDITOR_TEXT_PLACEHOLDER);
                Button::new("story-editor-text")
                    .label("A")
                    .custom(ink_on_layer(gpui_kit::white().opacity(0.85), cx))
                    .size(px(40.))
                    .rounded_full()
                    .text_size(px(20.))
                    .font_semibold()
                    .tooltip(label)
                    .accessibility_label(label)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.story_editor_new_text(window, cx);
                    }))
            })
            .child(
                bar_icon(
                    "story-editor-shapes",
                    "icons/editor/shapes.svg",
                    28.,
                    tr(keys::PHOTO_EDITOR_KEYS_SHAPES),
                    shapes_open,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.edit_story(cx, |editor| {
                        editor.panel = if editor.panel == Panel::Shapes {
                            Panel::None
                        } else {
                            Panel::Shapes
                        };
                    });
                })),
            )
            .child(
                edge_button("story-editor-done", tr(keys::BOX_DONE), picks_blue(), cx).on_click(
                    cx.listener(|this, _, window, cx| {
                        this.story_editor_end_text(true, window, cx);
                        this.edit_story(cx, StoryEditor::keep_paint);
                    }),
                ),
            )
            .into_any_element()
    }

    /// Paint's bar above the bottom one: undo, the colour, the brushes (or
    /// the text's look), redo. The palette opens in place of the middle.
    pub(super) fn story_editor_paint_bar(
        &self,
        editor: &StoryEditor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let typing = !matches!(editor.text, TextEdit::None);
        let text_look = typing
            || editor.selected().iter().any(|number| {
                matches!(
                    editor.scene.item(*number).map(|item| &item.kind),
                    Some(qiro::story_scene::ItemKind::Text(_))
                )
            });
        let middle = if editor.panel == Panel::Palette {
            self.story_editor_palette(editor, window, cx)
        } else {
            let tools = if text_look {
                self.story_editor_text_controls(editor, cx)
            } else {
                self.story_editor_brushes(editor, window, cx)
            };
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .children(self.story_editor_color_button(editor, cx))
                .child(tools)
                .into_any_element()
        };
        bar()
            .child(
                history_button(
                    "story-editor-undo",
                    "icons/editor/undo.svg",
                    tr(keys::PHOTO_EDITOR_KEYS_CANVAS_UNDO),
                    typing || !editor.scene.can_undo(),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.edit_story(cx, StoryEditor::undo))),
            )
            .child(middle)
            .child(
                history_button(
                    "story-editor-redo",
                    "icons/editor/redo.svg",
                    tr(keys::Q_PREFS_REDO),
                    typing || !editor.scene.can_redo(),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.edit_story(cx, StoryEditor::redo))),
            )
            .into_any_element()
    }

    fn story_editor_text_controls(
        &self,
        editor: &StoryEditor,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let look = editor.current_text_look();
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                Button::new("story-editor-text-style")
                    .label(style_name(look.style))
                    .small()
                    .custom(on_layer(cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = TextStyle::ALL
                            .iter()
                            .cycle()
                            .skip_while(|style| **style != look.style)
                            .nth(1)
                            .copied()
                            .unwrap_or(TextStyle::Plain);
                        this.edit_story(cx, |editor| editor.restyle_text(|text| text.style = next));
                    })),
            )
            .child(
                Button::new("story-editor-text-font")
                    .label(typeface_name(look.typeface))
                    .small()
                    .custom(on_layer(cx))
                    .tooltip(tr(keys::PHOTO_EDITOR_FONT))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = Typeface::ALL
                            .iter()
                            .cycle()
                            .skip_while(|face| **face != look.typeface)
                            .nth(1)
                            .copied()
                            .unwrap_or(Typeface::Default);
                        this.edit_story(cx, |editor| {
                            editor.restyle_text(|text| text.typeface = next);
                        });
                    })),
            )
            .child(
                Button::new("story-editor-text-align")
                    .icon(align_icon(look.align))
                    .small()
                    .custom(on_layer(cx))
                    .tooltip(tr(keys::PHOTO_EDITOR_ALIGN))
                    .accessibility_label(tr(keys::PHOTO_EDITOR_ALIGN))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = look.align.next();
                        this.edit_story(cx, |editor| editor.restyle_text(|text| text.align = next));
                    })),
            )
            .into_any_element()
    }

    /// Transform's caption bar: the caption field and the period button
    /// (tdesktop `CaptionBar`).
    pub(super) fn story_editor_caption_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let hours = period_hours(self.stories.composer.expiry);
        div()
            .max_w(px(BAR_MAX_WIDTH))
            .w_full()
            .min_h(px(42.))
            .px_2()
            .py_1()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(21.))
            .bg(gpui_kit::black().opacity(0.4))
            .child(
                div().flex_1().min_w_0().child(
                    Textarea::new(&self.stories.composer_caption)
                        .appearance(false)
                        .aria_label(tr(keys::STORY_CAPTION_PH)),
                ),
            )
            .child(
                div()
                    .id("story-editor-period")
                    .role(gpui_kit::Role::Button)
                    .aria_label(tr(keys::Q_STORY_EDITOR_STORY_PERIOD))
                    .size(px(26.))
                    .rounded_full()
                    .border_2()
                    .border_color(gpui_kit::white())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .font_semibold()
                    .text_color(gpui_kit::white())
                    .cursor_pointer()
                    .child(hours.to_string())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.edit_story(cx, |editor| {
                            editor.panel = if editor.panel == Panel::Period {
                                Panel::None
                            } else {
                                Panel::Period
                            };
                        });
                    })),
            )
            .into_any_element()
    }

    /// The period menu: 6, 12, 24 or 48 hours; the shorter and longer ones
    /// need Premium (tdesktop `FillPeriodMenu`).
    pub(super) fn story_editor_period_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let premium = self.session().is_some_and(|s| s.my_is_premium());
        let current = self.stories.composer.expiry;
        menu_card()
            .child(
                div()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(gpui_kit::white().opacity(0.7))
                    .child(tr(keys::STORY_PERIOD_ABOUT)),
            )
            .children(StoryExpiry::ALL.into_iter().map(|expiry| {
                let allowed = premium || expiry == StoryExpiry::Day;
                Button::new(("story-editor-period-item", period_hours(expiry) as u64))
                    .label(trn(keys::HOURS, period_hours(expiry)))
                    .small()
                    .rounded_full()
                    .custom(on_layer(cx))
                    .selected(expiry == current)
                    .when(!allowed, |this| this.icon(IconName::Lock))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if allowed {
                            this.stories.composer.expiry = expiry;
                        } else {
                            this.set_note(crate::ui::status_note::StatusNote::info(
                                qiro::lang::trn_with(
                                    keys::STORY_PERIOD_PREMIUM,
                                    period_hours(expiry),
                                    &[("link", tr(keys::STORY_PERIOD_PREMIUM_LINK))],
                                ),
                            ));
                        }
                        this.edit_story(cx, |editor| editor.panel = Panel::None);
                    }))
            }))
            .into_any_element()
    }

    /// The Shapes menu: a row for each shape, and "Filled" that turns them
    /// all (tdesktop `showShapesMenu`). A pick arms the shape for the next
    /// drag on the canvas.
    pub(super) fn story_editor_shapes_menu(
        &self,
        editor: &StoryEditor,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fill = editor.shapes_filled;
        menu_card()
            .p(px(4.))
            .min_w(px(180.))
            .children(ShapeKind::ALL.into_iter().map(|shape| {
                menu_row(
                    ("story-editor-shape", shape as u64),
                    shape_picture(shape, fill),
                    shape_name(shape),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_story(cx, |editor| {
                        let fill = editor.shapes_filled;
                        if let Mode::Paint { tool, .. } = &mut editor.mode {
                            *tool = PaintTool::Shape { kind: shape, fill };
                        }
                        editor.selection.clear();
                        editor.panel = Panel::None;
                    });
                }))
            }))
            .child(menu_line())
            .child(
                menu_row(
                    "story-editor-shapes-filled",
                    round_check(fill),
                    tr(keys::PHOTO_EDITOR_SHAPE_FILLED),
                )
                .aria_selected(fill)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.edit_story(cx, |editor| editor.shapes_filled = !editor.shapes_filled);
                })),
            )
            .into_any_element()
    }
}

/// How long "Filled" takes to fill the shapes (`photoEditorShapeFillDuration`).
const FILL_TIME: std::time::Duration = std::time::Duration::from_millis(160);

/// A shape's outline, its filled picture growing over it or going away.
fn shape_picture(shape: ShapeKind, fill: bool) -> AnyElement {
    let icon = |fill| Icon::empty().path(shape_icon(shape, fill)).size(px(24.));
    div()
        .relative()
        .size(px(24.))
        .child(icon(false))
        .child(div().absolute().inset_0().child(icon(true)).with_animation(
            (
                "story-editor-shape-fill",
                shape as u64 * 2 + u64::from(fill),
            ),
            Animation::new(FILL_TIME),
            move |this, shown| this.opacity(if fill { shown } else { 1. - shown }),
        ))
        .into_any_element()
}

/// The round tick at the start of a menu row.
fn round_check(on: bool) -> AnyElement {
    div()
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_2()
                .border_color(if on {
                    picks_blue()
                } else {
                    gpui_kit::white().opacity(0.5)
                })
                .when(on, |this| {
                    this.bg(picks_blue()).child(
                        Icon::new(IconName::Check)
                            .size(px(12.))
                            .text_color(gpui_kit::white()),
                    )
                }),
        )
        .into_any_element()
}

/// The dark card the editor's menus and panels lie on.
pub(in crate::ui) fn on_menu_card<E: Styled>(element: E) -> E {
    element
        .rounded(px(crate::ui::chrome::menu_shape::MENU_RADIUS))
        .bg(gpui_kit::rgb(0x1f1f1f))
        .text_color(gpui_kit::white())
        .shadow_lg()
}

/// A row of an editor menu: its picture and its name.
pub(in crate::ui) fn menu_row(
    id: impl Into<ElementId>,
    icon: AnyElement,
    label: &'static str,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(36.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(px(crate::ui::chrome::menu_shape::MENU_RADIUS - 4.))
        .hover(|style| style.bg(gpui_kit::white().opacity(0.1)))
        .cursor_pointer()
        .text_sm()
        .tab_index(0)
        .role(gpui_kit::Role::MenuItem)
        .aria_label(label)
        .child(icon)
        .child(label)
}

/// The line between two parts of an editor menu.
pub(in crate::ui) fn menu_line() -> Div {
    div()
        .mx(px(10.))
        .my(px(4.))
        .h(px(1.))
        .bg(gpui_kit::white().opacity(0.1))
}

/// A dark floating card for the editor's menus.
pub(in crate::ui) fn menu_card() -> Div {
    on_menu_card(div().flex().flex_col().p_2())
}

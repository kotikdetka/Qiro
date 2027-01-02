//! The photo editor's crop bar (tdesktop `PhotoEditorControls`, the
//! Transform row): flip, turn, paint, the crop's ratio, and a sticker's
//! corners.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::photo_editor::PhotoEditor;
use super::story_editor::{bar, bar_icon, edge_button, menu_card, menu_line, menu_row, picks_blue};
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::component::button::Button;
use gpui_kit::component::popover::{Popover, PopoverState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr, tr_with};
use qiro::sticker_image::{Corners, corners_about, keep_ratio_label};

/// The ratios the crop menu offers, width over height; `None` is free.
fn crop_ratios(original: Option<f32>) -> [(&'static str, Option<f32>); 7] {
    [
        (tr(keys::PHOTO_EDITOR_CROP_ORIGINAL), original),
        (tr(keys::PHOTO_EDITOR_CROP_SQUARE), Some(1.)),
        ("3:2", Some(3. / 2.)),
        ("16:9", Some(16. / 9.)),
        ("3:4", Some(3. / 4.)),
        ("9:16", Some(9. / 16.)),
        (tr(keys::PHOTO_EDITOR_CROP_FREE), None),
    ]
}

/// Two ratios the menu takes for one (tdesktop `ratiosMatch`).
fn ratios_match(a: Option<f32>, b: Option<f32>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < 0.01,
        (None, None) => true,
        _ => false,
    }
}

impl QiroApp {
    /// Paint opens over the photo; its panel wants the stickers and masks.
    pub(super) fn open_photo_paint(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            let _ = live.driver.fetch_editor_stickers();
            let _ = live.driver.load_editor_masks();
        }
        self.photo_editor_mut(PhotoEditor::open_paint, cx);
        self.sync_editor_masks();
    }

    pub(super) fn photo_editor_crop_bar(
        &self,
        editor: &PhotoEditor,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let done = editor.done_label();
        bar()
            .child(
                edge_button(
                    "photo-editor-cancel",
                    tr(keys::CANCEL),
                    gpui_kit::white(),
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.close_photo_editor(cx))),
            )
            .child(
                bar_icon(
                    "photo-editor-flip",
                    "icons/editor/flip.svg",
                    24.,
                    tr(keys::PHOTO_EDITOR_MENU_FLIP),
                    editor.orientation.is_flipped(),
                    cx,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.photo_editor_mut(PhotoEditor::flip, cx)),
                ),
            )
            .child(
                bar_icon(
                    "photo-editor-rotate",
                    "icons/editor/rotate.svg",
                    24.,
                    tr(keys::Q_MISC_ROTATE),
                    false,
                    cx,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.photo_editor_mut(PhotoEditor::rotate, cx)),
                ),
            )
            .child(
                bar_icon(
                    "photo-editor-paint",
                    "icons/editor/paint.svg",
                    24.,
                    tr(keys::Q_MISC_DRAW),
                    false,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_photo_paint(cx))),
            )
            .when(!editor.is_set() && !editor.is_profile(), |bar| {
                bar.child(self.photo_editor_ratio(editor, cx))
            })
            .when(editor.is_set(), |bar| {
                bar.child(self.photo_editor_corners(editor, cx))
            })
            .child(
                edge_button("photo-editor-done", done, picks_blue(), cx).on_click(
                    cx.listener(|this, _, window, cx| this.save_photo_editor(window, cx)),
                ),
            )
            .into_any_element()
    }

    fn photo_editor_ratio(&self, editor: &PhotoEditor, cx: &mut Context<Self>) -> AnyElement {
        let current = editor.crop_ratio();
        let (width, height) = editor.dimensions();
        let original = (height > 0).then(|| width as f32 / height as f32);
        let app = cx.entity().downgrade();
        let button = bar_icon(
            "photo-editor-ratio",
            "icons/editor/ratio.svg",
            23.,
            tr(keys::Q_PHOTO_EDITOR_CROP_RATIO),
            current.is_some(),
            cx,
        );
        bar_menu("photo-editor-ratio-menu", button, move |popover| {
            let rows = crop_ratios(original).into_iter().enumerate();
            menu_card()
                .p(px(4.))
                .min_w(px(108.))
                .children(rows.map(|(index, (label, ratio))| {
                    let on = ratios_match(current, ratio);
                    check_row(("photo-editor-ratio-row", index), on, label).on_click(pick(
                        &app,
                        &popover,
                        move |editor| editor.set_crop_ratio(ratio),
                    ))
                }))
        })
    }

    fn photo_editor_corners(&self, editor: &PhotoEditor, cx: &mut Context<Self>) -> AnyElement {
        let current = editor.corners();
        let keep = editor.offers_keep_ratio().then(|| editor.keeps_ratio());
        let app = cx.entity().downgrade();
        let button = bar_icon(
            "photo-editor-corners",
            "icons/editor/corners.svg",
            23.,
            corners_about(),
            current != Corners::default(),
            cx,
        )
        .accessibility_label(tr_with(keys::Q_MISC_CORNERS, &[("label", current.label())]));
        bar_menu("photo-editor-corners-menu", button, move |popover| {
            menu_card()
                .p(px(4.))
                .max_w(px(260.))
                .child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .text_sm()
                        .text_color(gpui_kit::white().opacity(0.7))
                        .child(corners_about()),
                )
                .child(menu_line())
                .children(
                    Corners::ALL
                        .into_iter()
                        .enumerate()
                        .map(|(index, corners)| {
                            let on = corners == current;
                            check_row(("photo-editor-corners-row", index), on, corners.label())
                                .on_click(pick(&app, &popover, move |editor| {
                                    editor.set_corners(corners)
                                }))
                        }),
                )
                .when_some(keep, |menu, keep| {
                    menu.child(menu_line()).child(
                        check_row("photo-editor-keep-ratio", keep, keep_ratio_label())
                            .on_click(pick(&app, &popover, PhotoEditor::toggle_keep_ratio)),
                    )
                })
        })
    }
}

/// A menu over its button in the bar, dark in both themes like the bar.
fn bar_menu(
    id: &'static str,
    button: Button,
    menu: impl Fn(Entity<PopoverState>) -> Div + 'static,
) -> AnyElement {
    Popover::new(id)
        .appearance(false)
        .anchor(Anchor::BottomRight)
        .trigger(button)
        .content(move |_, _, cx| menu(cx.entity()))
        .into_any_element()
}

/// A menu row with a tick when it is the one in use.
fn check_row(id: impl Into<ElementId>, on: bool, label: &'static str) -> Stateful<Div> {
    let tick = div().size(px(16.)).when(on, |tick| {
        tick.child(Icon::new(IconName::Check).size(px(16.)))
    });
    menu_row(id, tick.into_any_element(), label).aria_selected(on)
}

/// What a click on a row does: changes the editor and closes the menu.
fn pick(
    app: &WeakEntity<QiroApp>,
    popover: &Entity<PopoverState>,
    change: impl Fn(&mut PhotoEditor) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let (app, popover) = (app.clone(), popover.clone());
    move |_, window, cx| {
        let _ = app.update(cx, |this, cx| {
            this.photo_editor_mut(|editor| change(editor), cx)
        });
        popover.update(cx, |state, cx| state.dismiss(window, cx));
    }
}

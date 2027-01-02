//! The editor's own logic, without a window.

use super::input::{KeyOutcome, Pointer};
use super::*;
use qiro::story_scene::{Rgba, ShapeKind};
use std::time::Instant;

fn editor() -> StoryEditor {
    StoryEditor::new(
        1,
        RgbaImage::from_pixel(64, 128, image::Rgba([40, 80, 120, 255])),
    )
}

fn at(x: f64, y: f64) -> Pointer {
    Pointer {
        at: (x, y),
        zoom: 0.5,
        shift: false,
        now: Instant::now(),
    }
}

#[test]
fn a_drag_in_paint_draws_one_undoable_stroke() {
    let mut editor = editor();
    editor.enter_paint();
    editor.press(at(100.0, 100.0));
    for step in 1..20 {
        editor.drag(at(
            100.0 + f64::from(step) * 20.0,
            100.0 + f64::from(step) * 10.0,
        ));
    }
    editor.release(at(480.0, 290.0));
    assert_eq!(editor.scene.items().len(), 1, "the stroke is an item");
    assert!(editor.scene.can_undo());
    editor.undo();
    assert!(editor.scene.items().is_empty());
}

#[test]
fn paint_cancel_puts_the_scene_back() {
    let mut editor = editor();
    editor.enter_paint();
    editor.start_new_text();
    editor.type_text("Hello");
    editor.finish_text(true);
    assert_eq!(editor.scene.items().len(), 1);
    editor.cancel_paint();
    assert!(
        editor.scene.items().is_empty(),
        "Cancel drops what Paint added"
    );
    assert!(!editor.mode.is_paint());
}

#[test]
fn an_empty_new_text_adds_nothing_and_a_kept_one_is_selected() {
    let mut editor = editor();
    editor.start_new_text();
    editor.type_text("   ");
    editor.finish_text(true);
    assert!(editor.scene.items().is_empty());
    editor.start_new_text();
    editor.type_text("Story");
    editor.finish_text(true);
    assert_eq!(editor.selected().len(), 1);
}

#[test]
fn a_dragged_item_moves_and_the_move_undoes() {
    let mut editor = editor();
    editor.enter_paint();
    let number = editor.add_centered(
        ItemKind::Shape(qiro::story_scene::ShapeItem {
            shape: ShapeKind::Rectangle,
            color: Rgba::WHITE,
            stroke: 8.0,
            fill: true,
            bend: 0.0,
        }),
        1.0,
        200.0,
    );
    let start = editor
        .scene
        .item(number)
        .map(|item| (item.placement.x, item.placement.y));
    let Some((x, y)) = start else {
        panic!("the shape was just added");
    };
    editor.press(at(x, y));
    editor.drag(at(x + 100.0, y + 50.0));
    editor.release(at(x + 100.0, y + 50.0));
    let moved = editor
        .scene
        .item(number)
        .map(|item| (item.placement.x, item.placement.y));
    assert_eq!(moved, Some((x + 100.0, y + 50.0)));
    editor.undo();
    let back = editor
        .scene
        .item(number)
        .map(|item| (item.placement.x, item.placement.y));
    assert_eq!(back, Some((x, y)), "the move is one log entry");
}

#[test]
fn an_armed_shape_is_drawn_by_the_next_drag_then_disarms() {
    let mut editor = editor();
    editor.enter_paint();
    if let Mode::Paint { tool, .. } = &mut editor.mode {
        *tool = PaintTool::Shape {
            kind: ShapeKind::Circle,
            fill: false,
        };
    }
    editor.press(at(200.0, 200.0));
    editor.drag(at(400.0, 300.0));
    editor.release(at(400.0, 300.0));
    let shapes: Vec<_> = editor
        .scene
        .items()
        .into_iter()
        .map(|(_, item)| item.placement)
        .collect();
    let [placement] = shapes.as_slice() else {
        panic!("one shape was drawn");
    };
    assert_eq!(placement.size(), (200.0, 100.0));
    assert!(matches!(
        editor.mode,
        Mode::Paint {
            tool: PaintTool::Draw,
            ..
        }
    ));
}

#[test]
fn the_wheel_enhances_in_steps_of_five_and_stops_at_100() {
    let mut editor = editor();
    let now = Instant::now();
    editor.wheel((0.0, 0.0), 120.0, false, now);
    assert_eq!(editor.scene.edits.enhance, 5);
    for _ in 0..40 {
        editor.wheel((0.0, 0.0), 120.0, false, now);
    }
    assert_eq!(editor.scene.edits.enhance, 100);
    assert!(editor.changed());
}

#[test]
fn keys_hand_the_app_what_is_its_own() {
    let mut editor = editor();
    assert_eq!(editor.key("enter", false, false), KeyOutcome::Next);
    assert_eq!(editor.key("s", true, false), KeyOutcome::Save);
    assert_eq!(editor.key("escape", false, false), KeyOutcome::Cancel);
    editor.enter_paint();
    assert_eq!(editor.key("a", false, false), KeyOutcome::StartText);
    assert_eq!(
        editor.key("escape", false, false),
        KeyOutcome::Handled,
        "Esc ends the typing"
    );
    assert_eq!(
        editor.key("escape", false, false),
        KeyOutcome::Handled,
        "then Paint"
    );
    assert!(!editor.mode.is_paint());
}

#[test]
fn the_story_renders_at_the_posted_size() {
    let editor = editor();
    let job = editor.compose_job();
    assert_eq!(
        job.output_size(),
        (720, 1280),
        "a small photo posts at 720 x 1280"
    );
    let image = job.draw(720);
    assert_eq!(image.map(|image| image.dimensions()), Some((720, 1280)));
}

/// A red line painted on a photo.
fn painted(photo: &RgbaImage) -> StoryEditor {
    let mut editor = StoryEditor::for_photo(photo.clone(), photo.dimensions());
    editor.enter_paint();
    editor.press(at(200.0, 150.0));
    for step in 1..20 {
        editor.drag(at(200.0 + f64::from(step) * 40.0, 150.0));
    }
    editor.release(at(1000.0, 150.0));
    editor
}

/// How many pixels look different.
fn differing(a: &RgbaImage, b: &RgbaImage) -> usize {
    assert_eq!(a.dimensions(), b.dimensions());
    a.pixels()
        .zip(b.pixels())
        .filter(|(a, b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 96))
        .count()
}

#[test]
fn a_painting_turns_with_its_photo() {
    use qiro::story_scene::turn::SceneTurn;
    let photo = RgbaImage::from_pixel(400, 200, image::Rgba([40, 80, 120, 255]));
    let drawn = painted(&photo).paint_layer().draw_over(photo.clone());
    let line = differing(&drawn, &photo);
    assert!(line > 100, "the line shows: {line} pixels");
    for turn in [SceneTurn::Quarter, SceneTurn::Flip] {
        let turned = |image: &RgbaImage| match turn {
            SceneTurn::Quarter => image::imageops::rotate270(image),
            SceneTurn::Flip => image::imageops::flip_horizontal(image),
        };
        let mut editor = painted(&photo);
        editor.turn_photo(turn);
        let result = editor.paint_layer().draw_over(turned(&photo));
        let off = differing(&result, &turned(&drawn));
        assert!(off * 10 < line, "{turn:?}: {off} of {line} pixels moved");
    }
}

#[test]
fn the_wheel_zooms_a_photo_around_the_pointer() {
    use gpui_kit::{Bounds, point, px, size};
    let bounds = Bounds::new(point(px(100.0), px(50.0)), size(px(400.0), px(200.0)));
    let mut view = PhotoView::default();
    view.zoom_at(point(px(100.0), px(50.0)), bounds, 120.0, false);
    assert!((view.factor() - 1.15).abs() < 0.001);
    view.zoom_at(bounds.center(), bounds, 12_000.0, false);
    assert!((view.factor() - 8.0).abs() < 0.001, "8 times at most");
    view.zoom_at(bounds.center(), bounds, -12_000.0, false);
    assert_eq!(view, PhotoView::default(), "and back to the whole photo");
}

#[test]
fn a_photo_too_long_to_place_is_refused() {
    let mut editor = editor();
    assert!(!editor.place_photo(RgbaImage::new(50, 10)));
    assert!(editor.place_photo(RgbaImage::new(40, 10)));
    assert_eq!(editor.scene.items().len(), 1);
}

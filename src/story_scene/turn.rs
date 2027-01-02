//! Turning a scene with the picture under it: a photo turned or mirrored
//! after it was painted on takes everything painted along, the undo log
//! included.
#![deny(clippy::indexing_slicing)]

use super::{
    Action, Canvas, EntryBody, Item, ItemKind, LineItem, Placement, SceneFile, StoryScene,
};

/// The two ways a picture turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneTurn {
    /// A quarter turn counterclockwise.
    Quarter,
    /// Mirrored left to right.
    Flip,
}

impl SceneTurn {
    fn point(self, canvas: Canvas, x: f64, y: f64) -> (f64, f64) {
        match self {
            Self::Quarter => (y, canvas.w - x),
            Self::Flip => (canvas.w - x, y),
        }
    }

    fn placement(self, canvas: Canvas, at: &mut Placement) {
        (at.x, at.y) = self.point(canvas, at.x, at.y);
        match self {
            Self::Quarter => at.rotation -= 90.0,
            Self::Flip => {
                at.rotation = -at.rotation;
                at.flipped = !at.flipped;
            }
        }
    }

    /// A stroke's box stays upright (the eraser cuts its pixels on the
    /// canvas's own grid): its pixels turn instead, see `turn`.
    fn line_placement(self, canvas: Canvas, at: &mut Placement) {
        (at.x, at.y) = self.point(canvas, at.x, at.y);
        if self == Self::Quarter {
            let (_, height) = at.size();
            at.width = height / at.scale;
            at.aspect = 1.0 / at.aspect;
        }
    }

    fn line(self, canvas: Canvas, line: &mut LineItem) {
        let right = line.left + f64::from(line.width);
        match self {
            Self::Quarter => {
                (line.left, line.top) = (line.top, canvas.w - right);
                (line.width, line.height) = (line.height, line.width);
            }
            Self::Flip => line.left = canvas.w - right,
        }
    }
}

impl StoryScene {
    /// Turn everything on the canvas and in the log. The strokes' files
    /// come back: their pixels must be turned the same way.
    pub fn turn(&mut self, turn: SceneTurn) -> Vec<SceneFile> {
        let canvas = self.canvas;
        let mut files = Vec::new();
        for entry in &mut self.entries {
            match &mut entry.body {
                EntryBody::Item(Item {
                    placement,
                    kind: ItemKind::Line(line),
                }) => {
                    turn.line_placement(canvas, placement);
                    turn.line(canvas, line);
                    files.push(line.file.clone());
                }
                EntryBody::Item(item) => turn.placement(canvas, &mut item.placement),
                // Only selectable items move, so no stroke is here.
                EntryBody::Action(Action::Placement(changes)) => {
                    for change in changes {
                        turn.placement(canvas, &mut change.before);
                        turn.placement(canvas, &mut change.after);
                    }
                }
                EntryBody::Action(Action::ZSwap { .. }) => {}
                EntryBody::Action(Action::Erase(changes)) => {
                    for change in changes {
                        turn.line(canvas, &mut change.before);
                        turn.line(canvas, &mut change.after);
                        files.push(change.before.file.clone());
                        files.push(change.after.file.clone());
                    }
                }
            }
        }
        if turn == SceneTurn::Quarter {
            self.canvas = Canvas {
                w: canvas.h,
                h: canvas.w,
            };
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        files.dedup();
        files
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story_scene::{EraseChange, ImageItem};

    fn line(file: &str) -> LineItem {
        LineItem {
            file: SceneFile(file.into()),
            left: 100.0,
            top: 20.0,
            width: 30,
            height: 50,
        }
    }

    fn painted() -> StoryScene {
        let mut scene = StoryScene::new();
        scene.canvas = Canvas { w: 400.0, h: 300.0 };
        let stroke = scene.add(Item {
            placement: Placement::centered(115.0, 45.0, 30.0, 50.0 / 30.0, 0.0),
            kind: ItemKind::Line(line("a")),
        });
        let picture = scene.add(Item {
            placement: Placement::centered(40.0, 60.0, 80.0, 0.5, 0.0),
            kind: ItemKind::Image(ImageItem {
                file: SceneFile("p".into()),
            }),
        });
        let before = scene.item(picture).map(|item| item.placement);
        if let Some(before) = before {
            scene.set_placement(
                picture,
                Placement {
                    x: 90.0,
                    rotation: 30.0,
                    ..before
                },
            );
            scene.commit_placements(&[(picture, before)]);
        }
        scene.erase(vec![EraseChange {
            item: stroke,
            before: line("a"),
            after: line("b"),
        }]);
        scene
    }

    #[test]
    fn a_quarter_turn_takes_strokes_items_and_the_log_along() {
        let mut scene = painted();
        let files = scene.turn(SceneTurn::Quarter);
        assert_eq!(files, vec![SceneFile("a".into()), SceneFile("b".into())]);
        assert_eq!(scene.canvas, Canvas { w: 300.0, h: 400.0 });
        let items = scene.items();
        let Some((
            _,
            Item {
                placement,
                kind: ItemKind::Line(stroke),
            },
        )) = items.first()
        else {
            panic!("the stroke is gone");
        };
        assert_eq!((stroke.left, stroke.top), (20.0, 270.0));
        assert_eq!((stroke.width, stroke.height), (50, 30));
        assert_eq!((placement.x, placement.y), (45.0, 285.0));
        assert!((placement.size().0 - 50.0).abs() < 1e-9);
        assert!((placement.size().1 - 30.0).abs() < 1e-9);
        // Undo after the turn goes back to the turned places.
        scene.undo();
        scene.undo();
        let items = scene.items();
        let Some((_, picture)) = items.get(1) else {
            panic!("the picture is gone");
        };
        assert_eq!((picture.placement.x, picture.placement.y), (60.0, 360.0));
        assert_eq!(picture.placement.rotation, -90.0);
    }

    #[test]
    fn four_quarters_and_two_flips_change_nothing_on_the_canvas() {
        let mut scene = painted();
        let was = painted();
        for _ in 0..4 {
            scene.turn(SceneTurn::Quarter);
        }
        scene.turn(SceneTurn::Flip);
        scene.turn(SceneTurn::Flip);
        for ((_, now), (_, before)) in scene.items().iter().zip(was.items()) {
            assert!((now.placement.x - before.placement.x).abs() < 1e-9);
            assert!((now.placement.y - before.placement.y).abs() < 1e-9);
            assert_eq!(now.placement.flipped, before.placement.flipped);
            assert!((now.placement.rotation - before.placement.rotation).rem_euclid(360.0) < 1e-9);
        }
    }
}

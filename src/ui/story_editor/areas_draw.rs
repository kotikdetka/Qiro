//! Pictures of the story's tappable areas (link and location pills,
//! weather, reactions, shared posts). They arrive with the areas tools;
//! until then such items, which only a draft could bring, are not drawn.

use qiro::story_scene::Item;
use tiny_skia::Pixmap;

pub(super) fn draw(_item: &Item, _scale: f32) -> Option<Pixmap> {
    None
}

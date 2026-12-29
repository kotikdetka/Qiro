//! A sticker's silhouette, drawn until its picture is on disk (Telegram
//! Desktop `PaintStickerThumbnailPath`).
use super::*;
use gpui_kit::*;
use qiro::telegram::envelope::{OutlineStep, StickerOutline};
use std::sync::Arc;
use std::time::Duration;

/// How long the silhouette gives way to the picture.
pub(in crate::ui) const PICTURE_IN: Duration = Duration::from_millis(200);

/// `outline` of a sticker of `own` pixels, fitted into a `w`x`h` box.
pub(in crate::ui) fn silhouette(
    outline: Arc<StickerOutline>,
    own: (i32, i32),
    (w, h): (Pixels, Pixels),
) -> Div {
    let color = Hsla::from(fill_muted());
    div().w(w).h(h).flex_none().child(
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| paint(&outline, own, bounds, color, window),
        )
        .size_full(),
    )
}

/// The silhouette breathing while the picture is on its way.
pub(in crate::ui) fn waiting_silhouette(
    id: impl Into<ElementId>,
    outline: Arc<StickerOutline>,
    own: (i32, i32),
    size: (Pixels, Pixels),
) -> AnyElement {
    silhouette(outline, own, size)
        .with_animation(
            id,
            Animation::new(Duration::from_secs(2))
                .repeat()
                .with_easing(bounce(ease_in_out)),
            |this, delta| this.opacity(1. - delta * 0.5),
        )
        .into_any_element()
}

/// Scale and offsets that fit `own` pixels into the middle of `w`x`h`.
fn fit((own_w, own_h): (i32, i32), w: f32, h: f32) -> (f32, f32, f32) {
    let (own_w, own_h) = (own_w.max(1) as f32, own_h.max(1) as f32);
    let scale = (w / own_w).min(h / own_h);
    (scale, (w - own_w * scale) / 2., (h - own_h * scale) / 2.)
}

fn paint(
    outline: &StickerOutline,
    own: (i32, i32),
    bounds: Bounds<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    let (scale, dx, dy) = fit(own, bounds.size.width.into(), bounds.size.height.into());
    let at = |(x, y): (i32, i32)| {
        point(
            bounds.origin.x + px(dx + x as f32 * scale),
            bounds.origin.y + px(dy + y as f32 * scale),
        )
    };
    let mut path = PathBuilder::fill();
    for steps in &outline.paths {
        let Some(last) = steps.last() else { continue };
        path.move_to(at(last.end()));
        for step in steps {
            match *step {
                OutlineStep::Line(end) => path.line_to(at(end)),
                OutlineStep::Curve { from, to, end } => {
                    path.cubic_bezier_to(at(end), at(from), at(to))
                }
            }
        }
        path.close();
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn a_wide_sticker_sits_in_the_middle_of_its_box() {
        assert_eq!(fit((512, 256), 64., 64.), (0.125, 0., 16.));
        assert_eq!(fit((100, 100), 50., 50.), (0.5, 0., 0.));
    }
}

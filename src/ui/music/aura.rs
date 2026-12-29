//! The living ground of the music: the cover's blurred picture wanders, and
//! its accent glows over it with the beat.
use super::*;

/// How far the ground has wandered, in seconds, and how strong the beat is
/// now, 0 to 1.
#[derive(Clone, Copy, Default)]
pub(in crate::ui) struct Life {
    pub(super) drift: f32,
    pub(super) beat: f32,
}

/// A blurred cover over the whole of the parent, which clips it: twice, the
/// two going their own ways, so its colours flow into each other.
pub(super) fn picture(picture: &Arc<RenderImage>, life: Life) -> Div {
    let layer = |scale: f32, phase: f32| {
        // As far as it can go without showing its edge.
        let free = (scale - 1.) / 2.;
        let left = -free + free * 0.9 * phase.sin();
        let top = -free + free * 0.9 * (phase * 0.7).cos();
        img(ImageSource::Render(picture.clone()))
            .absolute()
            .left(relative(left))
            .top(relative(top))
            .w(relative(scale))
            .h(relative(scale))
            .object_fit(ObjectFit::Fill)
    };
    div()
        .absolute()
        .inset_0()
        .child(layer(1.3 + 0.03 * life.beat, life.drift * 0.21))
        .child(layer(1.8 + 0.06 * life.beat, life.drift * 0.16 + 2.4).opacity(0.5))
}

/// One wide light in `color`, wandering over the parent.
pub(super) fn glow(color: Hsla, life: Life) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let phase = life.drift * 0.25;
            let center = bounds.origin
                + point(
                    bounds.size.width * (0.5 + 0.25 * phase.sin()),
                    bounds.size.height * (0.5 + 0.25 * (phase * 0.7).cos()),
                );
            // The light is all blur: a disc's shadow with no disc.
            let side = bounds.size.width.max(bounds.size.height) * (1. + 0.1 * life.beat);
            window.paint_drop_shadows(
                Bounds::centered_at(center, size(side * 0.5, side * 0.5)),
                Corners::all(side * 0.25),
                &[BoxShadow {
                    color,
                    offset: point(px(0.), px(0.)),
                    blur_radius: side * 0.25,
                    spread_radius: px(0.),
                    inset: false,
                }],
            );
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

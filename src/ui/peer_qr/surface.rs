//! The box itself (tdesktop `FillPeerQrBox` `relayout` and
//! `PeerQrSurface::paintEvent`): the backdrop, the emoji or gift
//! pattern, the card, the round buttons, the pill, the open panel and the toast,
//! laid out from [`qiro::peer_qr::layout`] for the panel's progress.
#![deny(clippy::indexing_slicing)]

use super::super::app::QiroApp;
use super::super::dismiss_layer::DismissLayer;
use super::super::shell::{DialogKind, QiroShell};
use super::art::Backdrop;
use super::card::{card, fit, hsla};
use super::code_view::{CodeFrame, millis};
use super::gift_view::{GiftArgs, gift_canvas};
use super::pattern_view::{PatternArgs, pattern_canvas};
use super::profile_out::OutMenu;
use super::view_model::QrView;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::theme::ActiveTheme;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::peer_qr::color::Rgba;
use qiro::peer_qr::layout::{
    BOX_WIDTH, BUTTON, BUTTON_SKIP, CARD_SKIP, CARD_WIDTH, ISLAND_BUTTON, PANEL_MARGIN, PILL_SKIP,
    box_layout, card_layout, placement_with, profile_box_layout, profile_placement,
};
use qiro::peer_qr::motion::{FLY_IN_MS, Wave, bounce_scale, dip_scale, ease_out_cubic, wave_tint};
use qiro::peer_qr::pattern::Rect;
use qiro::peer_qr::state::{QrAction, QrPanel};
use std::time::Instant;

/// Frames a second while something in the box moves.
const FPS: u32 = 60;

pub(super) fn rgba(color: Rgba) -> Hsla {
    gpui_kit::rgba(color.to_rgba_hex()).into()
}

fn at(value: f64) -> Pixels {
    px(value as f32)
}

/// A round 40-point button on the backdrop (tdesktop `peerQrButton`).
pub(super) fn round_button(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    view: &QrView,
    cx: &App,
) -> Button {
    let control = rgba(view.colors.control);
    Button::new(id)
        .icon(icon)
        .rounded_full()
        .custom(
            ButtonCustomVariant::new(cx)
                .color(control)
                .foreground(hsla(view.colors.foreground))
                .hover(control.opacity(0.8))
                .active(control.opacity(0.6)),
        )
        .w(px(BUTTON as f32))
        .h(px(BUTTON as f32))
        .tooltip(label)
        .accessibility_label(label)
}

/// DESIGN.md: a dialog's corners.
const BOX_RADIUS: f32 = 28.;

impl QiroApp {
    pub(in crate::ui) fn build_peer_qr_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(app, shell, DialogKind::PeerQr, |this, _, cx| {
            this.close_qr_box(cx);
        });
        let edge = app.read(cx).qr_view().map(|view| view.appearance.edge);
        let edge = hsla(edge.unwrap_or(qiro::peer_qr::appearance::DEFAULT_EDGE));
        let cancel_app = app.clone();
        let app = app.clone();
        dialog
            .overlay(true)
            .close_button(false)
            .w(px(BOX_WIDTH as f32))
            .p_0()
            .bg(edge)
            .border_color(edge)
            .rounded(px(BOX_RADIUS))
            .overflow_hidden()
            .content(move |content, window, cx| {
                let body = app.update(cx, |this, cx| this.qr_surface(window, cx));
                content.child(body)
            })
            .on_ok(|_, _, _| false)
            .on_cancel(move |_, _, cx| {
                cancel_app.update(cx, |this, cx| {
                    let panel_open = this
                        .peer_qr
                        .open
                        .as_ref()
                        .is_some_and(|open| open.state.panel.is_some());
                    if panel_open {
                        this.qr_act(QrAction::ClosePanel, cx);
                    }
                    !panel_open
                })
            })
            .on_close(on_close)
    }

    /// The box for this frame. Esc reaches it as the dialog's cancel, and
    /// closes an open panel before the box.
    fn qr_surface(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(view) = self.qr_view() else {
            return div().into_any_element();
        };
        let body = if view.peer_box() {
            self.qr_peer_surface(view, window, cx)
        } else {
            self.qr_custom_surface(&view, cx)
        };
        div()
            .id("peer-qr-box")
            .debug_selector(|| "peer-qr-box".into())
            .child(body)
            .into_any_element()
    }

    /// A peer's box, laid out for the panel's progress.
    fn qr_peer_surface(
        &mut self,
        mut view: QrView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.qr_follow_waiting_out(window, cx);
        let now = Instant::now();
        let animate = !cx.reduce_motion();
        let Some(open) = self.peer_qr.open.as_ref() else {
            return div().into_any_element();
        };
        let motion = open.motion;
        let opened = open.opened;
        let picks = open.state.emoji().to_vec();
        let swap = open.swap.clone();
        let gift = open.state.gift().cloned().map(Box::new);
        let gift_entry = open.gift_entry;
        let progress = motion.progress(now, animate);
        let face = self.qr_profile_face(&view, window, cx);
        let islands = if view.can_style { 3 } else { 0 };
        let layout = match &face {
            Some(face) => profile_box_layout(face.height(), islands),
            None => box_layout(true, islands),
        };
        let shown = motion.visible(now);
        let panel_height = shown.map_or(0., |panel| {
            self.qr_panel_height(panel, layout.width - 2. * PANEL_MARGIN)
        });
        let place = match &face {
            Some(_) => profile_placement(&layout, progress, panel_height),
            None => placement_with(&layout, progress, panel_height),
        };
        if motion.running(now, animate) {
            self.request_animation_tick(FPS, cx);
        }
        let card_rest = card_layout(CARD_WIDTH, true);
        let name = view
            .label
            .as_ref()
            .and_then(|label| fit(label, &card_rest, window));
        let code = view
            .shown
            .as_ref()
            .and_then(|shown| self.qr_code(&shown.link, view.colors.ink));
        let (card_x, card_y) = place.card.center();
        let farthest = card_x
            .max(layout.width - card_x)
            .hypot(card_y.max(layout.height - card_y));
        let backdrop = self.qr_backdrop_frame(
            view.appearance.center,
            view.appearance.edge,
            farthest,
            now,
            animate,
        );
        // While new colors spread, everything over the backdrop turns with
        // them.
        view.colors = backdrop.colors;
        let view = &view;
        let wave = backdrop.before.as_ref().map(|(_, wave, _)| wave.blend);
        let code = code
            .map(|code| CodeFrame::new(code, view.colors.ink, wave.unwrap_or(1.), now, animate));
        if animate && (code.is_some() || backdrop.before.is_some()) {
            self.request_animation_tick(FPS, cx);
        }
        let since = |started: Option<f64>| started.map_or(1., bounce_scale);
        let entry = if animate && face.is_some() {
            ease_out_cubic(millis(opened, now) / FLY_IN_MS)
        } else {
            1.
        };
        // The card jumps when its colors or link change and dips when only
        // the emoji do.
        let nudge = match &backdrop.before {
            Some((_, _, elapsed)) => since(Some(*elapsed)),
            None => {
                let dip = swap
                    .as_ref()
                    .filter(|_| animate)
                    .map_or(1., |swap| dip_scale(millis(swap.started, now)));
                dip * since(code.as_ref().and_then(CodeFrame::swap_elapsed))
            }
        } * (0.9 + 0.1 * entry);
        let mut glass = vec![layout.close, layout.copy, layout.island, layout.share];
        if progress > 0. {
            glass.push(place.panel);
        }
        let pattern = match &gift {
            Some(gift) => {
                let frame = self.qr_gift_frame(GiftArgs {
                    gift,
                    entry: gift_entry,
                    opened,
                    now,
                    animate,
                    width: layout.width,
                    height: layout.height,
                    card: place.card,
                    glass: &glass,
                });
                if frame.moving {
                    self.request_animation_tick(FPS, cx);
                }
                gift_canvas(frame).into_any_element()
            }
            None => {
                let frame = self.qr_pattern_frame(PatternArgs {
                    picks: &picks,
                    swap: swap.as_ref(),
                    opened,
                    now,
                    animate,
                    width: layout.width,
                    height: layout.height,
                    card: place.card,
                    glass: &glass,
                });
                if frame.moving {
                    self.request_animation_tick(FPS, cx);
                }
                pattern_canvas(frame).into_any_element()
            }
        };
        // Each menu stands on its button.
        let out_menus = [
            point(at(layout.copy.x), at(layout.copy.y - 8.)),
            point(
                at(layout.share.x + layout.share.width),
                at(layout.share.y - 8.),
            ),
        ];
        let controls = (1. - progress).clamp(0., 1.) as f32;
        let card_face = match &face {
            Some(face) => {
                super::profile_card::profile_card(face, place.scale * nudge).into_any_element()
            }
            None => card(
                &card_rest,
                place.scale * nudge,
                code,
                view.colors.ink,
                name.as_ref(),
            )
            .into_any_element(),
        };
        let mut root = div()
            .relative()
            .w(at(layout.width))
            .h(at(layout.height))
            .overflow_hidden()
            .child(qr_backdrop(view, place.card, backdrop))
            .child(pattern)
            .child(
                div()
                    .absolute()
                    .left(at(place.card.x + place.card.width * (1. - nudge) / 2.))
                    .top(at(place.card.y + place.card.height * (1. - nudge) / 2.))
                    .opacity(entry as f32)
                    .child(card_face),
            )
            .children(self.qr_pill(view, place.pill_top, cx))
            .children(face.is_some().then(|| title_plate(cx)))
            .child(
                div()
                    .absolute()
                    .left(at(layout.close.x))
                    .top(at(layout.close.y))
                    .child(self.qr_close_button(view, cx)),
            );
        if controls > 0. {
            root = root
                .child(
                    div()
                        .absolute()
                        .left(at(layout.copy.x))
                        .top(at(layout.copy.y))
                        .opacity(controls)
                        .child(self.qr_copy_button(view, cx)),
                )
                .children(view.can_share.then(|| {
                    div()
                        .absolute()
                        .left(at(layout.share.x))
                        .top(at(layout.share.y))
                        .opacity(controls)
                        .child(self.qr_share_button(view, cx))
                }))
                .children(view.can_style.then(|| {
                    div()
                        .absolute()
                        .left(at(layout.island.x))
                        .top(at(layout.island.y))
                        .opacity(controls)
                        .child(self.qr_island(view, cx))
                }));
        }
        if let Some(panel) = shown.filter(|_| progress > 0.) {
            let shown = self.qr_panel(
                view,
                panel,
                place.panel,
                progress,
                motion.open_elapsed_ms(now),
                cx,
            );
            root = root.child(
                DismissLayer::new(
                    "peer-qr-panel-dismiss",
                    cx.listener(|this, _, _, cx| this.qr_act(QrAction::ClosePanel, cx)),
                )
                .content(shown),
            );
        }
        root.children(self.qr_free_menu(view, place.pill_top, window, cx))
            .children(self.qr_out_menu(out_menus, window, cx))
            .children(self.qr_toast_element())
            .into_any_element()
    }

    /// An invite, chat or proxy link: a title by the close button, the
    /// square card, the about line, then copy and share.
    fn qr_custom_surface(&mut self, view: &QrView, cx: &mut Context<Self>) -> AnyElement {
        let now = Instant::now();
        let animate = !cx.reduce_motion();
        let card_rest = card_layout(CARD_WIDTH, false);
        let card_left = ((BOX_WIDTH - CARD_WIDTH) / 2.).floor();
        let card_top = BUTTON_SKIP + BUTTON + CARD_SKIP;
        let card_rect = Rect::new(card_left, card_top, card_rest.width, card_rest.height);
        let code = view
            .shown
            .as_ref()
            .and_then(|shown| self.qr_code(&shown.link, view.colors.ink))
            .map(|code| CodeFrame::new(code, view.colors.ink, 1., now, animate));
        if animate && code.is_some() {
            self.request_animation_tick(FPS, cx);
        }
        let backdrop =
            self.qr_backdrop_frame(view.appearance.center, view.appearance.edge, 0., now, false);
        let foreground = hsla(view.colors.foreground);
        let header = div()
            .h(at(BUTTON_SKIP * 2. + BUTTON))
            .pl(px(24.))
            .pr(at(BUTTON_SKIP))
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(foreground)
                    .children(view.title.map(tr)),
            )
            .child(self.qr_close_button(view, cx));
        let about = view.about.map(|about| {
            div()
                .w(at(CARD_WIDTH))
                .mx_auto()
                .mt(at(PILL_SKIP))
                .text_sm()
                .text_center()
                .text_color(foreground)
                .child(tr(about))
        });
        let buttons = div()
            .mt(at(CARD_SKIP))
            .px(at(BUTTON_SKIP))
            .pb(at(BUTTON_SKIP))
            .flex()
            .justify_between()
            .child(self.qr_copy_button(view, cx))
            .children(view.can_share.then(|| self.qr_share_button(view, cx)));
        div()
            .relative()
            .w(at(BOX_WIDTH))
            .overflow_hidden()
            .child(qr_backdrop(view, card_rect, backdrop))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(
                        div()
                            .mt(at(card_top - (BUTTON_SKIP * 2. + BUTTON)))
                            .mx_auto()
                            .child(card(&card_rest, 1., code, view.colors.ink, None)),
                    )
                    .children(about)
                    .child(buttons),
            )
            .children(self.qr_toast_element())
            .into_any_element()
    }

    /// Colors, Emoji and Gifts, one pill between copy and share.
    fn qr_island(&mut self, view: &QrView, cx: &mut Context<Self>) -> Div {
        let control = rgba(view.colors.control);
        let button = |id: &'static str,
                      icon: IconName,
                      label: &'static str,
                      panel: QrPanel,
                      cx: &mut Context<Self>| {
            tagged(
                id,
                Button::new(id)
                    .icon(icon)
                    .ghost()
                    .rounded_full()
                    .w(at(ISLAND_BUTTON))
                    .h(at(BUTTON))
                    .text_color(hsla(view.colors.foreground))
                    .tooltip(label)
                    .accessibility_label(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.qr_act(QrAction::OpenPanel(panel), cx)
                    })),
            )
        };
        div()
            .flex()
            .rounded_full()
            .bg(control)
            .child(button(
                "peer-qr-colors",
                IconName::Palette,
                tr(keys::QR_BOX_COLORS),
                QrPanel::Colors,
                cx,
            ))
            .child(button(
                "peer-qr-emoji",
                IconName::FaceSlightlySmiling,
                tr(keys::QR_BOX_EMOJI),
                QrPanel::Emoji,
                cx,
            ))
            .child(button(
                "peer-qr-gifts",
                IconName::Gift,
                tr(keys::QR_BOX_GIFTS),
                QrPanel::Gifts,
                cx,
            ))
    }

    fn qr_close_button(&mut self, view: &QrView, cx: &mut Context<Self>) -> Div {
        tagged(
            "peer-qr-close",
            round_button("peer-qr-close", IconName::X, tr(keys::CLOSE), view, cx).on_click(
                cx.listener(|this, _, window, cx| {
                    this.close_qr_box(cx);
                    this.close_kit_dialog_if_done(DialogKind::PeerQr, window, cx);
                }),
            ),
        )
    }

    fn qr_copy_button(&mut self, view: &QrView, cx: &mut Context<Self>) -> Div {
        let busy = self
            .peer_qr
            .open
            .as_ref()
            .is_some_and(|open| open.export.is_rendering());
        tagged(
            "peer-qr-copy",
            round_button(
                "peer-qr-copy",
                IconName::Copy,
                tr(keys::GROUP_INVITE_CONTEXT_COPY),
                view,
                cx,
            )
            .loading(busy)
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.qr_open_out_menu(OutMenu::Copy, cx) {
                    this.qr_copy(window, cx);
                }
            })),
        )
    }

    fn qr_share_button(&mut self, view: &QrView, cx: &mut Context<Self>) -> Div {
        tagged(
            "peer-qr-share",
            round_button(
                "peer-qr-share",
                IconName::Share2,
                tr(keys::GROUP_INVITE_CONTEXT_SHARE),
                view,
                cx,
            )
            .on_click(cx.listener(|this, _, window, cx| {
                if !this.qr_open_out_menu(OutMenu::Share, cx) {
                    this.qr_share(window, cx);
                }
            })),
        )
    }
}

/// The backdrop: the edge color and the gradient centered on the card,
/// spreading over the previous one behind a glowing ring, clipped to the
/// box's rounded corners.
fn qr_backdrop(view: &QrView, card: Rect, backdrop: Backdrop) -> Div {
    let (cx0, cy0) = card.center();
    let tint = hsla(wave_tint(view.appearance.center));
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded(px(BOX_RADIUS))
        .bg(hsla(view.appearance.edge))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let middle = bounds.origin + point(at(cx0), at(cy0));
                    let square = |radius: f64| {
                        Bounds::centered_at(middle, size(at(2. * radius), at(2. * radius)))
                    };
                    let placed = square(super::art::backdrop_radius());
                    let corners = Corners::all(px(BOX_RADIUS));
                    let paint = |image, part, corners, window: &mut Window| {
                        let _ = window.paint_image(part, placed, corners, image, 0, false);
                    };
                    let Some(image) = backdrop.image else {
                        return;
                    };
                    let Some((old, wave, _)) = backdrop.before else {
                        paint(image, bounds, corners, window);
                        return;
                    };
                    window.with_rounded_content_mask(bounds, corners, |window| {
                        paint(old, bounds, Corners::default(), window);
                        let circle = Corners::all(at(wave.radius));
                        paint(image, square(wave.radius), circle, window);
                        paint_glow(&wave, tint, square, window);
                    });
                },
            )
            .size_full(),
        )
}

/// The ring of light on the wave's front, brightest on it (tdesktop
/// `PaintWaveGlow`), as thin rings: GPUI has no radial gradient.
fn paint_glow(
    wave: &Wave,
    tint: Hsla,
    square: impl Fn(f64) -> Bounds<Pixels>,
    window: &mut Window,
) {
    const RING: f64 = 3.;
    let rings = (2. * wave.glow_half / RING).ceil() as usize;
    for index in 0..rings {
        let inner = wave.radius - wave.glow_half + RING * index as f64;
        if inner < 0. {
            continue;
        }
        let outer = inner + RING;
        let off = (inner + RING / 2. - wave.radius).abs() / wave.glow_half;
        let alpha = wave.glow_alpha * (1. - off).max(0.);
        window.paint_quad(quad(
            square(outer),
            Corners::all(at(outer)),
            transparent_black(),
            Edges::all(at(RING)),
            tint.opacity(alpha as f32),
            BorderStyle::Solid,
        ));
    }
}

/// The profile screenshot's title on a plate over the artwork (Qiro
/// `titlePlate`: `windowBg`, fully rounded, 12 to the sides and 6 above
/// and below the label, centred on the close button).
fn title_plate(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .absolute()
        .left(at(BUTTON_SKIP))
        .top(at(BUTTON_SKIP))
        .h(at(BUTTON))
        .flex()
        .items_center()
        .child(
            div()
                .px(px(12.))
                .py(px(6.))
                .rounded_full()
                .bg(theme.background)
                .text_color(theme.foreground)
                .text_size(px(16.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr(keys::Q_EXTRAS_PROFILE_SCREENSHOT)),
        )
}

/// `element` under a test selector named like its id.
fn tagged(selector: &'static str, element: impl IntoElement) -> Div {
    div().debug_selector(move || selector.into()).child(element)
}

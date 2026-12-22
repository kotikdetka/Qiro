//! One window's pages and layers giving way to each other: what the last
//! frame showed fades out over what the window shows now. Opening a chat,
//! opening or closing Settings, a profile, a section window or a menu all
//! go through here, so none of them appears or vanishes in one frame.
//!
//! The old side is a picture of the last frame (`snapshot_last_frame`), so
//! a layer needs no state of its own to leave: its state is already gone.
//! Where the window takes no pictures the change cuts, as with motion
//! reduced. The picture takes no input.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::chrome::PageSwitch;
use super::motion::{ease_out_circ, elapsed_since, interface_animations_off, progress};
use super::surface_reveal::{ENTER, EXIT};
use gpui_kit::base::PopupsClosed;
use gpui_kit::*;
use qiro::state::InfoPanelTarget;
use std::mem::{Discriminant, discriminant};
use std::rc::Rc;
use std::time::Instant;

/// How far a box rises into place as it opens.
const RISE: f32 = 8.;

/// Something that covers the window or a part of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Layer {
    /// The open chat (Floating crosses chats itself, `chat_switch`).
    Chat(Option<i64>),
    Settings,
    /// A section window over Qiro Settings.
    Section,
    PrivacyEditor,
    PrivacyExceptions,
    Profile(InfoPanelTarget),
    Earn,
    InstantView,
    MainMenu,
    StoryPage,
    /// `pops`: Floating's grows from its corner (`chrome::menu_pop`).
    Menu {
        kind: Discriminant<super::chat_list_state::ChatOverlay>,
        pops: bool,
    },
    /// The expanded reactions or the emoji status picker.
    Selector,
    StoryMenu,
    PlaylistMenu,
    CommunityMenu,
    WalletCard,
    /// The kit's popups (menus under buttons, selects, pickers), by how
    /// many have closed: they open with a motion of their own.
    PopupClosed(u64),
}

impl Layer {
    /// Layers that already move in by themselves; they only leave here.
    fn enters_itself(self) -> bool {
        matches!(
            self,
            Self::Profile(_)
                | Self::Earn
                | Self::MainMenu
                | Self::WalletCard
                | Self::PopupClosed(_)
                | Self::Menu { pops: true, .. }
        )
    }
}

/// The old frame on its way out.
struct Fading {
    picture: Rc<Snapshot>,
    size: Size<Pixels>,
    since: Instant,
    duration: std::time::Duration,
    opened: Vec<Layer>,
}

/// A window's fade: what it showed last, and the run if one is under way.
#[derive(Default)]
pub(crate) struct LayerFade {
    shown: Option<Vec<Layer>>,
    run: Option<Fading>,
}

impl LayerFade {
    /// Before the window draws `layers`: start, keep or end the fade.
    /// Returns whether it runs.
    fn settle(
        &mut self,
        layers: Vec<Layer>,
        animate: bool,
        window: &mut Window,
        now: Instant,
    ) -> bool {
        if let Some(before) = self.shown.as_ref()
            && *before != layers
        {
            let opened: Vec<_> = layers
                .iter()
                .copied()
                .filter(|layer| !before.contains(layer))
                .collect();
            let left = before
                .iter()
                .any(|layer| !layers.contains(layer) && !matches!(layer, Layer::Chat(_)));
            let enters = opened.iter().any(|layer| !layer.enters_itself());
            // The old picture goes before the next is taken: a window may
            // hold little more than one of its own size.
            self.run = None;
            if animate && (left || enters) {
                let size = window.viewport_size();
                self.run = window
                    .snapshot_last_frame(Bounds::new(Point::default(), size), 1.)
                    .map(|picture| Fading {
                        picture: Rc::new(picture),
                        size,
                        since: now,
                        duration: if enters { ENTER } else { EXIT },
                        opened,
                    });
            }
        }
        self.shown = Some(layers);
        if let Some(run) = &self.run
            && (!animate
                || run.size != window.viewport_size()
                || elapsed_since(run.since, now) >= run.duration)
        {
            self.run = None;
        }
        self.run.is_some()
    }

    /// How far below its place `layer` is drawn at `now`.
    pub(crate) fn rise(&self, layer: Layer, now: Instant) -> Pixels {
        self.run
            .as_ref()
            .filter(|run| run.opened.contains(&layer))
            .map_or(px(0.), |run| {
                let t = progress(elapsed_since(run.since, now), run.duration);
                px(RISE * (1. - ease_out_circ(t)))
            })
    }

    /// The old frame over the new one, while it fades.
    fn picture(&self, now: Instant) -> Option<impl IntoElement + use<>> {
        let run = self.run.as_ref()?;
        let (picture, size) = (run.picture.clone(), run.size);
        let opacity = 1. - progress(elapsed_since(run.since, now), run.duration);
        // Over the kit's popups, which are drawn deferred.
        Some(
            deferred(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        window.paint_snapshot(
                            &picture,
                            Bounds::new(Point::default(), size),
                            SnapshotDraw::IDENTITY.faded(opacity),
                        );
                    },
                )
                .absolute()
                .inset_0(),
            )
            .with_priority(usize::MAX),
        )
    }
}

impl QiroApp {
    fn layers_shown(&self, main: bool) -> Vec<Layer> {
        let mut layers = Vec::new();
        if self.message_ui.menu.menu_open() {
            layers.push(Layer::Menu {
                kind: discriminant(&self.message_ui.menu),
                pops: self.page_switch() == PageSwitch::Cross,
            });
        }
        if self.pickers.media_panel.selector_anchor().is_some() {
            layers.push(Layer::Selector);
        }
        if self
            .session()
            .is_some_and(|session| session.messages.instant_view.is_some())
        {
            layers.push(Layer::InstantView);
        }
        // The rest is the main window's alone.
        if !main {
            return layers;
        }
        if self.page_switch() == PageSwitch::Cut {
            layers.push(Layer::Chat(self.open_chat_id().map(|chat| chat.0)));
        }
        if self.settings.open() {
            layers.push(Layer::Settings);
            if self
                .settings
                .sub()
                .is_some_and(super::settings_window::SubPage::is_extras_section)
            {
                layers.push(Layer::Section);
            }
        }
        if self.privacy.layer.editor().is_some() {
            layers.push(Layer::PrivacyEditor);
        }
        if self.privacy.layer.exceptions().is_some() {
            layers.push(Layer::PrivacyExceptions);
        }
        if self.profile_modal_active()
            && let Some(modal) = self.dialogs.profile_modal.as_ref()
        {
            layers.push(Layer::Profile(modal.target));
        }
        if self.earn_layer_open() {
            layers.push(Layer::Earn);
        }
        if self.main_menu.stage.is_open() {
            layers.push(Layer::MainMenu);
        }
        if self.stories.page.is_some() {
            layers.push(Layer::StoryPage);
        }
        if self.chat_list.global.story_menu.is_some() {
            layers.push(Layer::StoryMenu);
        }
        if self.playback.playlist.menu().is_some() {
            layers.push(Layer::PlaylistMenu);
        }
        if self.admin.community.flow.row_menu.is_some() {
            layers.push(Layer::CommunityMenu);
        }
        if self.payments.wallet_card.is_some() {
            layers.push(Layer::WalletCard);
        }
        layers
    }

    /// At the start of a window's draw, `main` the main window's.
    pub(in crate::ui) fn settle_layers(
        &mut self,
        main: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut layers = self.layers_shown(main);
        layers.push(Layer::PopupClosed(PopupsClosed::count(window, cx)));
        let animate = !interface_animations_off() && !cx.reduce_motion();
        let now = cx.background_executor().now();
        if self
            .frame
            .surfaces
            .layers
            .settle(layers, animate, window, now)
        {
            self.request_app_tick(60, cx);
        }
    }

    /// The last frame, fading out over everything the window draws.
    pub(in crate::ui) fn leaving_layers(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        self.frame
            .surfaces
            .layers
            .picture(cx.background_executor().now())
    }

    /// How far below its place a box that is opening is drawn.
    pub(in crate::ui) fn layer_rise(&self, layer: Layer, cx: &App) -> Pixels {
        self.frame
            .surfaces
            .layers
            .rise(layer, cx.background_executor().now())
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "layer_fade_tests.rs"]
mod tests;

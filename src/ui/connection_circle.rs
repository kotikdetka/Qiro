//! The connection over the chat list's bottom left corner: a ring turning
//! on a round plate while the account is not connected, which opens the
//! proxy settings (mokaGram `Window::ConnectionState`,
//! `window_connecting_widget.cpp`). The words are in the chat's header.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::pressable::PressableDiv as _;
use super::surface_reveal::{self, CORNER, EXIT, Presence};
use gpui_kit::assets::IconName;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::state::{ConnectionIndicator, connection_indicator};
use std::time::{Duration, Instant};

/// `kConnectingStateDelay`: a short drop shows nothing.
const DELAY: Duration = Duration::from_millis(1000);
const PLATE: f32 = 40.;
const RING: f32 = 20.;
const INSET: f32 = 12.;

/// The circle's own clock: since when the account is not connected, and
/// how far the plate is in.
pub(crate) struct ConnectionCircle {
    since: Option<Instant>,
    presence: Presence<ConnectionIndicator>,
}

impl ConnectionCircle {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            since: None,
            presence: Presence::new(CORNER, EXIT, super::motion::linear, now),
        }
    }

    /// The state to show at `now`: `state` once it has lasted [`DELAY`].
    fn due(
        &mut self,
        state: Option<ConnectionIndicator>,
        now: Instant,
    ) -> Option<ConnectionIndicator> {
        let Some(state) = state else {
            self.since = None;
            return None;
        };
        let since = *self.since.get_or_insert(now);
        (now.saturating_duration_since(since) >= DELAY).then_some(state)
    }
}

impl QiroApp {
    /// What the account's connection says, `None` while connected.
    pub(super) fn connection_shown(&self) -> Option<ConnectionIndicator> {
        self.session()
            .map(|session| session.connection)
            .and_then(connection_indicator)
    }

    pub(super) fn connection_circle(
        &self,
        left: Pixels,
        bottom: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.connection_shown();
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let Ok(mut circle) = self.frame.surfaces.connection.try_borrow_mut() else {
            return None;
        };
        let due = circle.due(state, now);
        let waiting = state.is_some() && due.is_none();
        let drawn = circle.presence.follow(due, 0, animate, now);
        let moving = circle.presence.moving(now);
        drop(circle);
        if moving {
            self.request_app_tick(60, cx);
        } else if waiting {
            self.request_app_tick(4, cx);
        }
        let drawn = drawn?;
        let label = drawn.value.label();
        Some(
            div()
                .id("connection-circle")
                .debug_selector(|| "connection-circle".into())
                .absolute()
                .left(left + px(INSET))
                .bottom(bottom + px(INSET))
                .size(px(PLATE))
                .rounded_full()
                .occlude()
                .bg(cx.theme().popover)
                .shadow_md()
                .opacity(drawn.shown)
                .role(Role::Button)
                .aria_label(format!("{label} {}", tr(keys::PROXY_SETTINGS)))
                .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
                .child(
                    div()
                        .id("connection-circle-press")
                        .size_full()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .pressable(cx.theme())
                        .when(!drawn.leaving(), |this| {
                            this.cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| this.open_proxy_list(cx)))
                        })
                        .child(
                            Spinner::new()
                                .icon(IconName::LoaderCircle)
                                .with_size(px(RING))
                                .color(cx.theme().primary),
                        ),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ConnectionCircle, ConnectionIndicator, DELAY, Instant};

    #[test]
    fn a_short_drop_shows_nothing_and_a_long_one_shows_until_it_ends() {
        let start = Instant::now();
        let offline = Some(ConnectionIndicator::Offline);
        let mut circle = ConnectionCircle::new(start);
        assert_eq!(circle.due(offline, start), None);
        assert_eq!(circle.due(None, start + DELAY / 2), None);
        assert_eq!(circle.due(offline, start + DELAY), None, "counts anew");
        assert_eq!(circle.due(offline, start + DELAY * 2), offline);
        assert_eq!(circle.due(None, start + DELAY * 3), None);
    }
}

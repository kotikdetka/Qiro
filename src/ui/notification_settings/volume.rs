//! Notification sound volume slider (tdesktop "Volume" under notification
//! sounds, `Core::Settings::notificationsVolume`). App-wide, persisted by
//! `qiro::notify_prefs`, applied in `audio::NotificationSounds::play`.

use super::*;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use qiro::lang::{keys, tr};

impl QiroApp {
    /// Create the slider on first use, seeded from the saved volume.
    pub(in crate::ui) fn ensure_notification_volume_slider(&mut self, cx: &mut Context<Self>) {
        if self.notify.volume_slider.is_some() {
            return;
        }
        let start = f32::from(qiro::notify_prefs::current().volume_percent());
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(f32::from(qiro::notify_prefs::MAX_VOLUME))
                .step(1.0)
                .default_value(start)
        });
        cx.subscribe(&slider, |this, _, event: &SliderEvent, cx| {
            this.on_notification_volume_event(event, cx);
        })
        .detach();
        self.notify.volume_slider = Some(slider);
    }

    fn on_notification_volume_event(&mut self, event: &SliderEvent, cx: &mut Context<Self>) {
        match event {
            SliderEvent::Change(value) => {
                qiro::notify_prefs::set_volume_memory(volume_from_slider(value.end()));
                cx.notify();
            }
            SliderEvent::Release(value) => {
                qiro::notify_prefs::set_volume_memory(volume_from_slider(value.end()));
                qiro::notify_prefs::persist();
                // tdesktop plays the sound at the new volume on release.
                self.delivery
                    .notification_sounds
                    .play(crate::ui::audio::NotificationSound::DefaultTone);
                cx.notify();
            }
        }
    }

    pub(in crate::ui) fn notification_volume_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let percent = qiro::notify_prefs::current().volume_percent();
        div()
            .id("notification-volume-section")
            .flex()
            .flex_col()
            .gap_1()
            .pl(px(26.))
            .pr(px(22.)) // as switch_row inside a group: CARD_PAD 4 + ROW_TEXT_X 22, 4 + 18
            .py_3()
            .rounded(px(22.))
            .bg(cx.theme().tokens.group_box)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_size(crate::ui::settings_window::rows::ROW_TITLE_SIZE)
                            .child(tr(keys::Q_PREFS_SOUND_VOLUME)),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{percent}%")),
                    ),
            )
            .when_some(self.notify.volume_slider.clone(), |this, slider| {
                this.child(
                    div()
                        .id("notification-volume-slider")
                        .role(Role::Group)
                        .aria_label(tr(keys::Q_PREFS_NOTIFICATION_SOUND_VOLUME))
                        .child(Slider::new(&slider)),
                )
            })
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(keys::Q_PREFS_HOW_LOUD_QIRO_PLAYS_MESSAGE)),
            )
            .into_any_element()
    }
}

/// Slider position to a whole percent in 0-100.
fn volume_from_slider(value: f32) -> u8 {
    value
        .round()
        .clamp(0.0, f32::from(qiro::notify_prefs::MAX_VOLUME)) as u8
}

#[cfg(test)]
mod tests {
    use super::volume_from_slider;

    #[test]
    fn slider_positions_round_and_clamp() {
        assert_eq!(volume_from_slider(0.0), 0);
        assert_eq!(volume_from_slider(49.6), 50);
        assert_eq!(volume_from_slider(100.0), 100);
        assert_eq!(volume_from_slider(180.0), 100);
        assert_eq!(volume_from_slider(-4.0), 0);
    }
}

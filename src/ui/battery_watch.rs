//! Watches the system battery saver (tdesktop `base::BatterySaving`) and
//! forces every power-saving flag on while it is on.
//!
//! tdesktop is notified by the platform, and so is this watcher: macOS and
//! Windows through GPUI's power mode. GPUI's Linux backend reads only the
//! profile daemon, which a sandboxed app cannot reach, so Linux follows the
//! portal or the daemon itself (`qiro::battery_signal`). Without either, a
//! task asks every half minute while the switch is on, and not at all while
//! it is off (the first probe still runs so the switch is offered when the
//! platform has a saver). While an agent drives the window it also asks
//! every half minute, because the takeover glow's sweep stops in the
//! system's low-power mode even with the switch off
//! (`agent_takeover_glow::sweep_allowed`). The question can block (it runs
//! `gdbus`), so it runs on the background executor.
//!
//! Only a change touches the UI: the flags and GPUI's reduced motion are
//! updated and the windows redraw.
//!
//! Thermal pressure (macOS `NSProcessInfo.thermalState`; Linux and Windows
//! always report Nominal) feeds the same force path. It is event-driven
//! through `App::on_thermal_state_change`, with no polling.
#![deny(clippy::indexing_slicing)]

use gpui_kit::*;
#[cfg(target_os = "linux")]
use std::time::Duration;

/// Between probes while "Save Power on Low Battery" is on. Each probe may
/// spawn a process (Linux), and a battery saver is switched by hand, so half
/// a minute is prompt enough.
#[cfg(target_os = "linux")]
const POLL: Duration = Duration::from_secs(30);
/// Between checks while the switch is off: nothing depends on the answer,
/// so the task only waits to be poked when the switch comes back on.
#[cfg(target_os = "linux")]
const PARKED: Duration = Duration::from_secs(600);

/// The running watcher, held for the life of the app: the global is the
/// "started" mark, and the saver task it holds ends with it.
struct Watching {
    _saver: Option<Task<()>>,
}

impl Global for Watching {}

/// Start the watcher; later calls do nothing.
pub(crate) fn watch(cx: &mut App) {
    if cx.has_global::<Watching>() {
        return;
    }
    watch_thermal(cx);
    let saver = watch_saver(cx);
    cx.set_global(Watching { _saver: saver });
}

/// Follow the saver through GPUI: read it once, then on each change.
#[cfg(not(target_os = "linux"))]
fn watch_saver(cx: &mut App) -> Option<Task<()>> {
    apply_power_mode(cx);
    cx.on_power_mode_change(apply_power_mode).detach();
    None
}

#[cfg(not(target_os = "linux"))]
fn apply_power_mode(cx: &mut App) {
    // Unknown is the normal state on macOS: it does not tell Automatic from
    // High Power, only whether Low Power Mode is on.
    apply_answer(Some(cx.power_mode() == PowerMode::LowPower), cx);
}

#[cfg(target_os = "linux")]
fn watch_saver(cx: &mut App) -> Option<Task<()>> {
    qiro::battery_saving::start_events();
    Some(cx.spawn(async move |cx| {
        loop {
            let seen = qiro::wake::BATTERY.epoch();
            let answer = cx
                .background_executor()
                .spawn(async { qiro::battery_saving::probe() })
                .await;
            cx.update(|cx| apply_answer(answer, cx));
            // Hidden or behind another app, nothing draws, so nothing needs
            // the answer: activation pokes the wake and the probe runs then.
            let in_front = cx.update(|cx| cx.active_window().is_some());
            let wait = probe_wait(
                qiro::battery_saving::event_driven(),
                qiro::battery_saving::ignored(),
                in_front,
            );
            super::wake_wait::sleep_or_wake(
                cx.background_executor(),
                &qiro::wake::BATTERY,
                seen,
                wait,
            )
            .await;
        }
    }))
}

/// How long the probe loop rests before asking again.
#[cfg(target_os = "linux")]
fn probe_wait(event_driven: bool, ignored: bool, in_front: bool) -> Duration {
    if event_driven || ignored || !in_front {
        PARKED
    } else {
        POLL
    }
}

/// Follow the system thermal state: read it once, then on each change.
fn watch_thermal(cx: &mut App) {
    apply_thermal(cx);
    cx.on_thermal_state_change(apply_thermal).detach();
}

fn apply_thermal(cx: &mut App) {
    let thermal = match cx.thermal_state() {
        ThermalState::Nominal => qiro::battery_saving::Thermal::Nominal,
        ThermalState::Fair => qiro::battery_saving::Thermal::Fair,
        ThermalState::Serious => qiro::battery_saving::Thermal::Serious,
        ThermalState::Critical => qiro::battery_saving::Thermal::Critical,
    };
    let before = qiro::battery_saving::forcing();
    qiro::battery_saving::set_thermal(thermal);
    qiro::battery_saving::apply();
    if before != qiro::battery_saving::forcing() {
        crate::ui::reduce_motion_probe::apply(cx);
        cx.refresh_windows();
    }
}

/// Take the platform's answer in.
fn apply_answer(answer: Option<bool>, cx: &mut App) {
    let before = (
        qiro::battery_saving::state(),
        qiro::battery_saving::forcing(),
    );
    qiro::battery_saving::set_state(answer);
    qiro::battery_saving::apply();
    let after = (
        qiro::battery_saving::state(),
        qiro::battery_saving::forcing(),
    );
    if before != after {
        crate::ui::reduce_motion_probe::apply(cx);
        cx.refresh_windows();
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use super::{PARKED, POLL, probe_wait};

    #[test]
    fn the_probe_polls_only_while_something_is_shown_and_asks() {
        assert_eq!(probe_wait(false, false, true), POLL);
        assert_eq!(probe_wait(false, false, false), PARKED, "hidden");
        assert_eq!(probe_wait(true, false, true), PARKED, "signalled");
        assert_eq!(probe_wait(false, true, true), PARKED, "switch off");
    }
}

//! The driver's timed work, run once per poll by the UI loops (the account
//! on screen in `ui::notifications`, the others in
//! `ui::background_accounts`). None of it has timers of its own; the poll
//! loop already ticks.
use super::*;
use crate::net_watch::NetworkState;
use crate::proxy::ManagedProxy;
use crate::state::RequestPurpose;
use crate::system_proxy::Detected;
use crate::telegram::requests::{NetworkType, set_network_type};
use std::time::Instant;

/// The network as one client sees it. `net_watch` only knows routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reach {
    epoch: u64,
    way_out: bool,
}

/// Which account the poll is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickScope {
    /// The account on screen; `settings_open` while Settings is shown.
    OnScreen { settings_open: bool },
    /// A signed-in account in the background: only what keeps its
    /// requests and connection going.
    Background,
}

/// What the ticks did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickOutcome {
    /// Something changed or went out.
    pub progressed: bool,
    /// What changed is on screen: redraw now.
    pub redraw_now: bool,
}

impl TickOutcome {
    fn progress(&mut self, ran: bool) {
        self.progressed |= ran;
    }

    fn redraw(&mut self, ran: bool) {
        self.progressed |= ran;
        self.redraw_now |= ran;
    }
}

impl<S: JsonSender> ConnectDriver<S> {
    /// Run every tick that is due for `scope`.
    pub fn poll_ticks(
        &mut self,
        scope: TickScope,
        now: Instant,
        network: NetworkState,
    ) -> TickOutcome {
        let mut outcome = TickOutcome::default();
        // Q1/R5: re-send rate-limited reads whose wait is over and sweep
        // requests whose answer never came.
        outcome.redraw(self.request_tick(now));
        // `parity:data-proxy-web`: carrier failures and hosting changes.
        outcome.redraw(self.carrier_tick());
        outcome.progress(self.network_tick(network));
        outcome.progress(self.active_stories_tick(now));
        outcome.progress(self.chat_list_tick(now));
        // Communities' full infos: their notification settings decide the
        // mute of chats that keep the default, in the background too.
        outcome.progress(self.sync_community_full_infos().unwrap_or(false));
        self.pump_exports();
        // Star reactions: commit the ones whose Undo window ended, in the
        // background too (tdesktop's other sessions keep their send timer),
        // so a switch inside the window neither holds them nor sends them
        // late with no Undo on return.
        let now_ms = crate::state::unix_ms_now();
        let committed = self.paid_reaction_tick(now_ms);
        self.paid_trust_tick(now_ms);
        // A live story's Stars too: the story may play on in
        // Picture-in-Picture, or in another account, with no viewer tick
        // to commit them; held, they would be dropped when it is left.
        let committed = self.live_story_reaction_tick(now_ms) || committed;
        // `parity:data-proxy-extras`: "Use system proxy settings", for
        // every account: a background one follows the OS too.
        self.reread_system_proxy(now);
        let managed = self.managed_proxy();
        if managed != ManagedProxy::System {
            self.direct = Default::default();
        }
        let detected = match managed {
            ManagedProxy::Off => Detected::Direct,
            ManagedProxy::WebBridge => crate::ws_bridge::latest(),
            ManagedProxy::System => {
                let found = crate::system_proxy::latest(true);
                self.bridge_if_blocked(found, network.available, now)
            }
        };
        outcome.progress(self.system_proxy_tick(&detected));
        let TickScope::OnScreen { settings_open } = scope else {
            outcome.progress(committed);
            return outcome;
        };
        // User avatars the last frames showed without a file.
        outcome.progress(self.download_claimed_avatars());
        // Settings → My Grams: the balance probe and unknown names.
        outcome.progress(self.grams_tick(settings_open));
        // Bots named by a group's command list that the app does not know.
        outcome.progress(self.group_bot_users_tick());
        // Proxies: auto-switch.
        outcome.redraw(self.proxy_tick(crate::state::unix_ms_now()));
        // Keep the Undo toast's countdown redrawing while one is waiting.
        outcome.redraw(committed || self.session.payments.paid.has_pending());
        outcome
    }

    /// A proxy on the local network works with no route, and the proxy list
    /// arrives after the first poll, so it counts as a change.
    fn network_tick(&mut self, network: NetworkState) -> bool {
        if !self.parameters_sent() || !self.session.shutdown.is_running() {
            return false;
        }
        let proxy = &self.session.settings.proxy;
        let through_proxy =
            proxy.enabled().is_some() || proxy.system.iter().any(|entry| entry.is_enabled);
        let reach = Reach {
            epoch: network.epoch,
            way_out: network.available || through_proxy,
        };
        let seen = self.network_seen.replace(reach);
        if seen == Some(reach) || (seen.is_none() && reach.way_out) {
            return false;
        }
        let kind = if reach.way_out {
            NetworkType::Other
        } else {
            NetworkType::None
        };
        let extra = self.session.request(RequestPurpose::SetNetworkType, None);
        match self.sender.send_json(&set_network_type(extra, kind)) {
            Ok(()) => true,
            Err(_) => {
                self.session.requests.take(extra);
                self.network_seen = seen;
                false
            }
        }
    }

    /// tdesktop reads the OS proxy for each new connection, so ask while
    /// TDLib is opening one, and while it waits for a network that a proxy
    /// set just now could give it.
    fn reread_system_proxy(&mut self, now: Instant) {
        let wanted = self.managed_proxy() == ManagedProxy::System;
        let changes = crate::system_proxy::changes();
        if self
            .system_proxy
            .step(wanted, self.session.connection, changes, now)
        {
            crate::system_proxy::refresh();
        }
    }

    /// What the system mode connects through: the OS proxy `found`, or with
    /// none the bridge once Telegram does not answer directly. A proxy the
    /// OS names is never bypassed: it may be there to hide the address.
    pub(super) fn bridge_if_blocked(
        &mut self,
        found: Detected,
        network: bool,
        now: Instant,
    ) -> Detected {
        if found != Detected::Direct {
            self.direct = Default::default();
            return found;
        }
        if !self.direct_gave_up.get() {
            if !self.direct.step(self.session.connection, network, now) {
                return found;
            }
            log::info!("no direct answer from Telegram: using the ws bridge");
            self.direct_gave_up.set(true);
        }
        crate::ws_bridge::latest()
    }

    /// The managed proxy in use right now: none while a proxy of the user's
    /// own is on.
    fn managed_proxy(&self) -> ManagedProxy {
        let proxy = &self.session.settings.proxy;
        match proxy.enabled() {
            Some(_) => ManagedProxy::Off,
            None => proxy.prefs.managed,
        }
    }
}

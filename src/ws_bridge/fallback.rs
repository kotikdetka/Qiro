//! Turning the bridge on without being asked: where Telegram is blocked, a
//! direct connection never gets through, and the user should not have to
//! know about proxies to sign in.

use crate::telegram::envelope::ConnectionState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// How long a direct connection may take. An open network needs a second or
/// two.
pub const DIRECT_TIMEOUT: Duration = Duration::from_secs(8);

/// Whether direct connections were given up, shared by every account:
/// background ones mirror the proxy list of the one on screen, so they must
/// agree. Not saved: the next start tries directly again, in case the
/// network is another one.
#[derive(Debug, Clone, Default)]
pub struct GaveUp(Arc<AtomicBool>);

impl GaveUp {
    /// The app's one mark. `Default` makes one of its own (tests).
    pub fn app() -> Self {
        static APP: OnceLock<GaveUp> = OnceLock::new();
        APP.get_or_init(Self::default).clone()
    }

    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, gave_up: bool) {
        self.0.store(gave_up, Ordering::Relaxed);
    }
}

/// One client's direct connection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Direct {
    /// Connected, offline, or not connecting directly: no clock runs.
    #[default]
    Fine,
    /// There is a network, but no answer from Telegram since then.
    Unanswered { since: Instant },
}

impl Direct {
    /// Follow `connection`; true once it went unanswered for too long.
    #[must_use]
    pub fn step(&mut self, connection: ConnectionState, network: bool, now: Instant) -> bool {
        match connection {
            ConnectionState::Connecting if network => {}
            // Not through yet: where the line is cut again and again, this
            // comes between two "Connecting".
            ConnectionState::Updating if network => return false,
            _ => {
                *self = Self::Fine;
                return false;
            }
        }
        match *self {
            Self::Fine => {
                *self = Self::Unanswered { since: now };
                false
            }
            Self::Unanswered { since } => now.saturating_duration_since(since) >= DIRECT_TIMEOUT,
        }
    }
}

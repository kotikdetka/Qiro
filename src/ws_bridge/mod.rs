//! "Bypass blocking": Telegram through its own web servers, with no second
//! program (`docs/decisions/ws-bridge.md`).
//!
//! Where an operator slows down or cuts plain connections to Telegram, the
//! web version often still works: it talks to the same data centres over a
//! WebSocket inside TLS. TDLib cannot do that, so Qiro runs a small MTProto
//! proxy on 127.0.0.1 and hands it to TDLib as the hidden managed proxy
//! (`crate::system_proxy`). Each TDLib connection becomes one WebSocket to
//! `kws<dc>.web.telegram.org`, or to Qiro's own server, which hands it on
//! there, where Telegram's addresses are blocked too. Everything inside stays encrypted by TDLib;
//! only the outer obfuscation layer is changed here.
//!
//! Ported from tg-ws-proxy (<https://github.com/Flowseal/tg-ws-proxy>, MIT,
//! Copyright (c) 2026 Flowseal; `licenses/tg-ws-proxy-MIT.txt`). Its
//! Cloudflare relays on third parties' domains are left out on purpose.
#![deny(clippy::indexing_slicing)]

pub mod fallback;
mod pump;
mod routes;
#[cfg(test)]
mod tests;
mod wire;

use crate::calls::proxy::ProxyKind;
use crate::locks::lock_or_recover;
use crate::proxy::ProxyDraft;
use crate::system_proxy::Detected;
use crate::thread_guard::{InflightSlot, run_guarded, spawn_guarded};
use std::io::{self, Read};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// More connections than TDLib opens for every account together.
const MAX_CONNECTIONS: usize = 256;
/// How long TDLib may take to send its first 64 bytes.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);

/// The running bridge as a proxy for TDLib; `None` while nothing listens.
static RUNNING: Mutex<Option<ProxyDraft>> = Mutex::new(None);

/// The bridge, started on first use and kept until Qiro quits (an idle one
/// is a single sleeping thread). When it cannot listen, `Direct`: the next
/// tick tries again.
pub fn latest() -> Detected {
    let mut running = lock_or_recover(&RUNNING);
    if running.is_none() {
        match start() {
            Ok(proxy) => *running = Some(proxy),
            Err(error) => log::warn!("ws bridge: cannot listen: {error}"),
        }
    }
    running.clone().map_or(Detected::Direct, Detected::Proxy)
}

fn start() -> io::Result<ProxyDraft> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    // The secret keeps other programs on this computer out.
    let secret: [u8; 16] = rand::random();
    let mut proxy = ProxyDraft::empty(ProxyKind::Mtproto);
    proxy.server = Ipv4Addr::LOCALHOST.to_string();
    proxy.port = listener.local_addr()?.port();
    proxy.secret = secret.iter().map(|byte| format!("{byte:02x}")).collect();
    spawn_guarded("qiro-ws-bridge", move || {
        if let Some(Err(error)) = run_guarded(|| serve(&listener, secret)) {
            log::warn!("ws bridge: stopped: {error}");
        }
        // The next tick starts a new one and TDLib gets its address.
        *lock_or_recover(&RUNNING) = None;
        crate::wake::UPDATES.poke();
    })?;
    Ok(proxy)
}

fn serve(listener: &TcpListener, secret: [u8; 16]) -> io::Result<()> {
    let routes = Arc::new(routes::Routes::default());
    let open = Arc::new(AtomicUsize::new(0));
    loop {
        let (client, _) = listener.accept()?;
        let Some(slot) = InflightSlot::acquire(&open, MAX_CONNECTIONS) else {
            continue;
        };
        let routes = routes.clone();
        spawn_guarded("qiro-ws-conn", move || {
            let _slot = slot;
            if let Err(error) = carry(client, &secret, &routes) {
                log::debug!("ws bridge: {error}");
            }
        })?;
    }
}

/// One TDLib connection, from its first bytes to its end.
fn carry(mut client: TcpStream, secret: &[u8; 16], routes: &routes::Routes) -> io::Result<()> {
    client.set_read_timeout(Some(HELLO_TIMEOUT))?;
    client.set_nodelay(true)?;
    let mut first = [0; wire::INIT_LEN];
    client.read_exact(&mut first)?;
    let hello = wire::Hello::read(&first, secret)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not from this Qiro"))?;
    let relay = wire::Relay::new(hello.framing, hello.dc);
    let dc = hello.dc;
    let mut silence = pump::Silence::default();
    match routes.open(dc, &relay.init)? {
        routes::Link::Web(socket, place) => {
            let ended = pump::run(&client, *socket, hello, relay, &mut silence);
            if silence.stalled(Instant::now()) {
                routes.stalled(dc, place);
            }
            ended
        }
        routes::Link::Direct(socket) => {
            let socket = pump::Raw::new(socket);
            pump::run(&client, socket, hello, relay, &mut silence)
        }
    }
}

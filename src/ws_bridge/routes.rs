//! Ways to a data centre, best first, and which one worked last.

use super::pump::{Tcp, Web};
use super::wire::{INIT_LEN, MAX_PACKET};
use crate::locks::lock_or_recover;
use std::collections::HashMap;
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tungstenite::Message;
use tungstenite::client::ClientRequestBuilder;
use tungstenite::http::Uri;
use tungstenite::protocol::WebSocketConfig;

/// How long one step (connect, a TLS or WebSocket answer) may take.
const STEP_TIMEOUT: Duration = Duration::from_secs(5);
/// With no way through the web servers, how long plain connections are used
/// before the web servers are tried again.
const DIRECT_FOR: Duration = Duration::from_secs(60);
/// Telegram's web server that answers for data centres 2 and 4 and is
/// usually open when the one in DNS is not.
const WEB_2_AND_4: IpAddr = IpAddr::V4(Ipv4Addr::new(149, 154, 167, 220));
/// A name every certificate of Telegram's web servers covers: checked when
/// the connection names no host.
const ANY_WEB_HOST: &str = "web.telegram.org";

pub type TlsStream = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;

/// An open connection to Telegram, the relay's opening already sent.
pub enum Link {
    Web(Box<Web<TlsStream>>),
    Direct(TcpStream),
}

/// One way to a web server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebRoute {
    pub host: String,
    /// `None` asks DNS.
    pub ip: Option<IpAddr>,
    /// Whether the TLS opening names the host (some filters look for it).
    pub named: bool,
}

/// What worked last for a data centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    /// This place in [`web_routes`].
    Web(usize),
    /// None of them; plain TCP until then.
    DirectUntil(Instant),
}

#[derive(Default)]
pub struct Routes {
    known: Mutex<HashMap<i16, Known>>,
}

/// The web servers of `dc` (negative: its media servers), best first. The
/// CDN (203) is served by data centre 2's.
pub fn web_routes(dc: i16) -> Vec<WebRoute> {
    let number = match dc.unsigned_abs() {
        number @ 1..=5 => number,
        203 => 2,
        _ => return Vec::new(),
    };
    let main = format!("kws{number}.web.telegram.org");
    let hosts = if dc < 0 {
        vec![format!("kws{number}-1.web.telegram.org"), main]
    } else {
        vec![main]
    };
    let ips: &[Option<IpAddr>] = match number {
        2 | 4 => &[Some(WEB_2_AND_4), None],
        _ => &[None],
    };
    let mut routes = Vec::new();
    for named in [true, false] {
        for &ip in ips {
            routes.extend(hosts.iter().map(|host| WebRoute {
                host: host.clone(),
                ip,
                named,
            }));
        }
    }
    routes
}

/// The data centre's own address.
fn direct_ip(dc: i16) -> Option<IpAddr> {
    let ip = match dc.unsigned_abs() {
        1 => [149, 154, 175, 50],
        2 => [149, 154, 167, 51],
        3 => [149, 154, 175, 100],
        4 => [149, 154, 167, 91],
        5 => [149, 154, 171, 5],
        203 => [91, 105, 192, 100],
        _ => return None,
    };
    Some(ip.into())
}

impl Routes {
    /// Connect to `dc` and send `init`.
    pub fn open(&self, dc: i16, init: &[u8; INIT_LEN]) -> io::Result<Link> {
        let direct = direct_ip(dc)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "unknown data centre"))?;
        let known = lock_or_recover(&self.known).get(&dc).copied();
        let mut routes: Vec<_> = web_routes(dc).into_iter().enumerate().collect();
        match known {
            Some(Known::DirectUntil(until)) if Instant::now() < until => routes.clear(),
            Some(Known::Web(last)) if last < routes.len() => routes.rotate_left(last),
            _ => {}
        }
        let tried = !routes.is_empty();
        for (place, route) in routes {
            match open_web(&route, init) {
                Ok(web) => {
                    lock_or_recover(&self.known).insert(dc, Known::Web(place));
                    return Ok(Link::Web(Box::new(web)));
                }
                Err(error) => log::info!("ws bridge: dc {dc} via {route:?}: {error}"),
            }
        }
        // An error here is most likely no network at all: remember nothing.
        let mut socket = connect([SocketAddr::new(direct, 443)])?;
        if tried {
            let until = Instant::now() + DIRECT_FOR;
            lock_or_recover(&self.known).insert(dc, Known::DirectUntil(until));
        }
        socket.write_all(init)?;
        Ok(Link::Direct(socket))
    }
}

fn connect(addrs: impl IntoIterator<Item = SocketAddr>) -> io::Result<TcpStream> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "no address");
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, STEP_TIMEOUT) {
            Ok(socket) => {
                socket.set_read_timeout(Some(STEP_TIMEOUT))?;
                socket.set_write_timeout(Some(STEP_TIMEOUT))?;
                socket.set_nodelay(true)?;
                return Ok(socket);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

fn open_web(route: &WebRoute, init: &[u8; INIT_LEN]) -> io::Result<Web<TlsStream>> {
    let config = tls_config(route.named).ok_or_else(|| io::Error::other("tls setup"))?;
    let name = if route.named {
        route.host.as_str()
    } else {
        ANY_WEB_HOST
    };
    let name =
        rustls::pki_types::ServerName::try_from(name.to_string()).map_err(io::Error::other)?;
    let tls = rustls::ClientConnection::new(config, name).map_err(io::Error::other)?;
    let socket = match route.ip {
        Some(ip) => connect([SocketAddr::new(ip, 443)])?,
        None => connect((route.host.as_str(), 443).to_socket_addrs()?)?,
    };
    upgrade(rustls::StreamOwned::new(tls, socket), &route.host, init)
}

/// The WebSocket opening over `stream`, then `init` as its first message.
/// The socket is still blocking here, so every step ends within its timeout.
pub fn upgrade<S: Tcp>(stream: S, host: &str, init: &[u8; INIT_LEN]) -> io::Result<Web<S>> {
    let uri: Uri = format!("wss://{host}/apiws")
        .parse()
        .map_err(io::Error::other)?;
    let request = ClientRequestBuilder::new(uri).with_sub_protocol("binary");
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_PACKET))
        .max_frame_size(Some(MAX_PACKET));
    // `Interrupted` is a read that timed out: this route is no good.
    let (mut socket, _) = tungstenite::client::client_with_config(request, stream, Some(config))
        .map_err(|error| io::Error::other(error.to_string()))?;
    socket
        .send(Message::Binary(init.to_vec().into()))
        .map_err(io::Error::other)?;
    Ok(Web(socket))
}

/// The rustls client setup, made once for each kind.
fn tls_config(named: bool) -> Option<Arc<rustls::ClientConfig>> {
    static NAMED: OnceLock<Option<Arc<rustls::ClientConfig>>> = OnceLock::new();
    static UNNAMED: OnceLock<Option<Arc<rustls::ClientConfig>>> = OnceLock::new();
    let slot = if named { &NAMED } else { &UNNAMED };
    slot.get_or_init(|| {
        let mut config = crate::webauthn::hybrid::tunnel::tls_config()?;
        Arc::make_mut(&mut config).enable_sni = named;
        Some(config)
    })
    .clone()
}

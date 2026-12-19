//! Telegram data-centre ping (mokaGram «Пинг дата-центров»): how long a TCP
//! connect to each DC's port 443 takes.

use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// The DCs, their city (a lang key suffix) and address (mokaGram's list).
pub const DATACENTERS: [(u8, City, [u8; 4]); 5] = [
    (1, City::Miami, [149, 154, 175, 53]),
    (2, City::Amsterdam, [149, 154, 167, 51]),
    (3, City::Miami, [149, 154, 175, 100]),
    (4, City::Amsterdam, [149, 154, 167, 91]),
    (5, City::Singapore, [91, 108, 56, 130]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum City {
    Miami,
    Amsterdam,
    Singapore,
}

/// mokaGram gives up after 4 s.
const GIVE_UP: Duration = Duration::from_secs(4);

/// Blocking: the connect time in ms, or `None` with no answer.
pub fn measure(ip: [u8; 4]) -> Option<u32> {
    let addr = SocketAddr::from((ip, 443));
    let started = Instant::now();
    TcpStream::connect_timeout(&addr, GIVE_UP).ok()?;
    u32::try_from(started.elapsed().as_millis()).ok()
}

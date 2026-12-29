//! Carries bytes between TDLib and Telegram on one thread, both sockets
//! non-blocking.

use super::wire::{Hello, Packets, Relay};
use ctr::cipher::StreamCipher;
use polling::{Event, Events, Poller};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
use tungstenite::{Message, WebSocket};

/// Bytes held for a slow TDLib before Telegram is asked to wait.
const HOLD: usize = 1024 * 1024;
/// How long Telegram may leave a packet unanswered on a way that works.
const SILENCE: Duration = Duration::from_secs(5);
const CLIENT: usize = 0;
const SERVER: usize = 1;

/// A byte stream over a TCP socket the poller can watch.
pub trait Tcp: Read + Write {
    fn tcp(&self) -> &TcpStream;
}

impl Tcp for TcpStream {
    fn tcp(&self) -> &TcpStream {
        self
    }
}

impl Tcp for super::routes::TlsStream {
    fn tcp(&self) -> &TcpStream {
        &self.sock
    }
}

/// The side toward Telegram.
pub trait Upstream {
    fn tcp(&self) -> &TcpStream;
    /// Queue one encrypted packet.
    fn send(&mut self, packet: Vec<u8>) -> io::Result<()>;
    /// Push queued bytes out; `WouldBlock` while some are left.
    fn flush(&mut self) -> io::Result<()>;
    /// What came next, empty when it carries nothing; `WouldBlock` when
    /// there is no more.
    fn recv(&mut self) -> io::Result<Vec<u8>>;
}

/// A WebSocket: one message for each packet.
pub struct Web<S>(pub WebSocket<S>);

fn from_ws(error: tungstenite::Error) -> io::Error {
    match error {
        tungstenite::Error::Io(error) => error,
        error => io::Error::other(error),
    }
}

impl<S: Tcp> Upstream for Web<S> {
    fn tcp(&self) -> &TcpStream {
        self.0.get_ref().tcp()
    }

    fn send(&mut self, packet: Vec<u8>) -> io::Result<()> {
        match self
            .0
            .write(Message::Binary(packet.into()))
            .map_err(from_ws)
        {
            // The message is queued all the same.
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            sent => sent,
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush().map_err(from_ws)
    }

    fn recv(&mut self) -> io::Result<Vec<u8>> {
        match self.0.read().map_err(from_ws)? {
            Message::Binary(data) => Ok(data.to_vec()),
            Message::Close(_) => Err(io::ErrorKind::ConnectionAborted.into()),
            // tungstenite answers a ping itself, with the next flush.
            _ => Ok(Vec::new()),
        }
    }
}

/// A plain connection to a data centre.
pub struct Raw {
    socket: TcpStream,
    out: Vec<u8>,
}

impl Raw {
    pub fn new(socket: TcpStream) -> Self {
        let out = Vec::new();
        Self { socket, out }
    }
}

impl Upstream for Raw {
    fn tcp(&self) -> &TcpStream {
        &self.socket
    }

    fn send(&mut self, packet: Vec<u8>) -> io::Result<()> {
        self.out.extend(packet);
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        drain(&self.socket, &mut self.out)
    }

    fn recv(&mut self) -> io::Result<Vec<u8>> {
        read_some(&self.socket)
    }
}

/// Write as much of `out` as the socket takes; `WouldBlock` when some stays.
fn drain(mut socket: &TcpStream, out: &mut Vec<u8>) -> io::Result<()> {
    while !out.is_empty() {
        let sent = socket.write(out)?;
        if sent == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        out.drain(..sent);
    }
    Ok(())
}

fn read_some(mut socket: &TcpStream) -> io::Result<Vec<u8>> {
    let mut data = vec![0; 64 * 1024];
    let read = socket.read(&mut data)?;
    if read == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    data.truncate(read);
    Ok(data)
}

/// `None` for `WouldBlock`: nothing to do until the poller says so.
fn ready<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(None),
        Err(error) => Err(error),
    }
}

/// Whether Telegram stopped answering: some filters let a connection open
/// and then drop everything on it.
#[derive(Debug, Default)]
pub struct Silence {
    heard: bool,
    /// The first and the last packet sent since Telegram's last bytes.
    unanswered: Option<(Instant, Instant)>,
}

impl Silence {
    pub fn sent(&mut self, now: Instant) {
        let first = self.unanswered.map_or(now, |(first, _)| first);
        self.unanswered = Some((first, now));
    }

    pub fn heard(&mut self) {
        self.heard = true;
        self.unanswered = None;
    }

    /// Asked when the connection ends. After an answer one packet left over
    /// proves nothing (an acknowledgement gets none), so then it takes a
    /// second one, sent later into the same silence.
    pub fn stalled(&self, now: Instant) -> bool {
        self.unanswered.is_some_and(|(first, last)| {
            let until = if self.heard { last } else { now };
            until.saturating_duration_since(first) >= SILENCE
        })
    }
}

/// Carry both ways until one side ends, which is the `Err` returned.
pub fn run(
    client: &TcpStream,
    mut server: impl Upstream,
    hello: Hello,
    relay: Relay,
    silence: &mut Silence,
) -> io::Result<()> {
    client.set_nonblocking(true)?;
    server.tcp().set_nonblocking(true)?;
    let poller = Poller::new()?;
    // SAFETY: both sockets outlive `poller`'s use of them: they are taken
    // off it below, before this function lets go of either.
    unsafe {
        poller.add(client, Event::none(CLIENT))?;
        poller.add(server.tcp(), Event::none(SERVER))?;
    }
    let ended = carry(&poller, client, &mut server, hello, relay, silence);
    let _ = poller.delete(client);
    let _ = poller.delete(server.tcp());
    ended
}

fn carry(
    poller: &Poller,
    client: &TcpStream,
    server: &mut impl Upstream,
    hello: Hello,
    relay: Relay,
    silence: &mut Silence,
) -> io::Result<()> {
    let mut packets = Packets::new(hello.framing);
    let (mut from_client, mut to_client) = (hello.from_client, hello.to_client);
    let (mut to_server, mut from_server) = (relay.to_server, relay.from_server);
    let mut to_tdlib = Vec::new();
    let mut events = Events::new();
    loop {
        // Everything that can move now moves, whatever the poller named:
        // TLS and the WebSocket hold bytes the poller cannot see.
        let mut moved = false;
        let sent = ready(server.flush())?.is_some();
        if sent && let Some(mut data) = ready(read_some(client))? {
            from_client.apply_keystream(&mut data);
            for mut packet in packets
                .push(&data)
                .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?
            {
                to_server.apply_keystream(&mut packet);
                server.send(packet)?;
                silence.sent(Instant::now());
            }
            moved = true;
        }
        if to_tdlib.len() < HOLD
            && let Some(mut data) = ready(server.recv())?
        {
            silence.heard();
            from_server.apply_keystream(&mut data);
            to_client.apply_keystream(&mut data);
            to_tdlib.extend(data);
            moved = true;
        }
        let taken = ready(drain(client, &mut to_tdlib))?.is_some();
        if moved {
            continue;
        }
        poller.modify(client, Event::new(CLIENT, sent, !taken))?;
        let hungry = to_tdlib.len() < HOLD;
        poller.modify(server.tcp(), Event::new(SERVER, hungry, !sent))?;
        events.clear();
        poller.wait(&mut events, None)?;
        if events.iter().any(|event| event.is_interrupt()) {
            return Err(io::ErrorKind::ConnectionReset.into());
        }
    }
}

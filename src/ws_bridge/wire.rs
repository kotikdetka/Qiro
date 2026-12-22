//! The bytes: Telegram's transport obfuscation on both sides of the bridge
//! and the packet boundaries inside it
//! (<https://core.telegram.org/mtproto/mtproto-transports>).

use aes::Aes256;
use ctr::cipher::{KeyIvInit, StreamCipher};
use sha2::{Digest, Sha256};

/// Both sides open with this many random-looking bytes.
pub const INIT_LEN: usize = 64;
/// The largest packet carried; TDLib's are far smaller.
pub const MAX_PACKET: usize = 16 * 1024 * 1024;

pub type Cipher = ctr::Ctr128BE<Aes256>;

/// How packets are laid out inside the obfuscated stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    Abridged,
    Intermediate,
    PaddedIntermediate,
}

impl Framing {
    fn from_tag(tag: [u8; 4]) -> Option<Self> {
        match tag {
            [0xef, 0xef, 0xef, 0xef] => Some(Self::Abridged),
            [0xee, 0xee, 0xee, 0xee] => Some(Self::Intermediate),
            [0xdd, 0xdd, 0xdd, 0xdd] => Some(Self::PaddedIntermediate),
            _ => None,
        }
    }

    pub fn tag(self) -> [u8; 4] {
        match self {
            Self::Abridged => [0xef; 4],
            Self::Intermediate => [0xee; 4],
            Self::PaddedIntermediate => [0xdd; 4],
        }
    }

    /// The length of the first packet in `data`, header included; `None`
    /// while its header is not all there. The top bit of a length asks for
    /// a quick ack and is not part of it.
    fn packet_len(self, data: &[u8]) -> Option<usize> {
        if self != Self::Abridged {
            let header = data.first_chunk::<4>()?;
            return Some(4 + (u32::from_le_bytes(*header) & 0x7fff_ffff) as usize);
        }
        match data.first()? & 0x7f {
            0x7f => {
                let [_, a, b, c] = *data.first_chunk::<4>()?;
                Some(4 + u32::from_le_bytes([a, b, c, 0]) as usize * 4)
            }
            words => Some(1 + usize::from(words) * 4),
        }
    }
}

/// Cuts a decrypted stream into packets: each is its own WebSocket message.
pub struct Packets {
    framing: Framing,
    held: Vec<u8>,
}

impl Packets {
    pub fn new(framing: Framing) -> Self {
        let held = Vec::new();
        Self { framing, held }
    }

    /// The whole packets once `data` arrived; `None` when the stream makes
    /// no sense and the connection has to end.
    pub fn push(&mut self, data: &[u8]) -> Option<Vec<Vec<u8>>> {
        self.held.extend_from_slice(data);
        let mut whole = Vec::new();
        let mut rest = self.held.as_slice();
        while let Some(len) = self.framing.packet_len(rest) {
            if len > MAX_PACKET {
                return None;
            }
            let Some((packet, after)) = rest.split_at_checked(len) else {
                break;
            };
            whole.push(packet.to_vec());
            rest = after;
        }
        self.held = rest.to_vec();
        Some(whole)
    }
}

/// The key and IV sit in an init's bytes 8..56, forwards for one direction
/// and reversed for the other. `secret` is mixed in on TDLib's side only.
pub fn ciphers(init: &[u8; INIT_LEN], secret: Option<&[u8; 16]>) -> Option<(Cipher, Cipher)> {
    let forward: [u8; 48] = *init.get(8..)?.first_chunk()?;
    let mut backward = forward;
    backward.reverse();
    let cipher = |material: &[u8; 48]| {
        let key: [u8; 32] = *material.first_chunk()?;
        let iv: [u8; 16] = *material.last_chunk()?;
        let key = match secret {
            Some(secret) => Sha256::new()
                .chain_update(key)
                .chain_update(secret)
                .finalize()
                .into(),
            None => key,
        };
        Some(Cipher::new(&key.into(), &iv.into()))
    };
    Some((cipher(&forward)?, cipher(&backward)?))
}

/// TDLib's opening, read.
pub struct Hello {
    pub framing: Framing,
    /// The data centre; negative for its media servers.
    pub dc: i16,
    pub from_client: Cipher,
    pub to_client: Cipher,
}

impl Hello {
    /// `None` when `init` was not made with `secret`.
    pub fn read(init: &[u8; INIT_LEN], secret: &[u8; 16]) -> Option<Self> {
        let (mut from_client, to_client) = ciphers(init, Some(secret))?;
        let mut plain = *init;
        from_client.apply_keystream(&mut plain);
        let [t0, t1, t2, t3, d0, d1, _, _] = *plain.last_chunk::<8>()?;
        Some(Self {
            framing: Framing::from_tag([t0, t1, t2, t3])?,
            dc: i16::from_le_bytes([d0, d1]),
            from_client,
            to_client,
        })
    }
}

/// Qiro's own opening toward Telegram.
pub struct Relay {
    pub init: [u8; INIT_LEN],
    pub to_server: Cipher,
    pub from_server: Cipher,
}

impl Relay {
    pub fn new(framing: Framing, dc: i16) -> Self {
        loop {
            // Few openings are reserved, so this ends at once.
            if let Some(relay) = Self::from_random(rand::random(), framing, dc) {
                return relay;
            }
        }
    }

    /// `None` when `random` starts like another protocol, which Telegram
    /// would take it for.
    pub fn from_random(random: [u8; INIT_LEN], framing: Framing, dc: i16) -> Option<Self> {
        let start: [u8; 4] = *random.first_chunk()?;
        let next: [u8; 4] = *random.get(4..)?.first_chunk()?;
        let reserved = matches!(
            &start,
            [0xef, ..]
                | b"HEAD"
                | b"POST"
                | b"GET "
                | b"OPTI"
                | [0xee, 0xee, 0xee, 0xee]
                | [0xdd, 0xdd, 0xdd, 0xdd]
                | [0x16, 0x03, 0x01, 0x02]
        );
        if reserved || next == [0; 4] {
            return None;
        }
        let (mut to_server, from_server) = ciphers(&random, None)?;
        let mut plain = random;
        let [t0, t1, t2, t3] = framing.tag();
        let [d0, d1] = dc.to_le_bytes();
        let tail = plain.last_chunk_mut::<8>()?;
        let [.., r0, r1] = *tail;
        *tail = [t0, t1, t2, t3, d0, d1, r0, r1];
        to_server.apply_keystream(&mut plain);
        let mut init = random;
        *init.last_chunk_mut::<8>()? = *plain.last_chunk::<8>()?;
        Some(Self {
            init,
            to_server,
            from_server,
        })
    }
}

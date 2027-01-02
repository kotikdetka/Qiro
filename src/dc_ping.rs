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

impl City {
    pub fn key(self) -> crate::lang::Key {
        use crate::lang::keys;
        match self {
            Self::Miami => keys::Q_EXTRAS_DC_MIAMI,
            Self::Amsterdam => keys::Q_EXTRAS_DC_AMSTERDAM,
            Self::Singapore => keys::Q_EXTRAS_DC_SINGAPORE,
        }
    }
}

/// The data centre a file lives in, read from its `remoteFile.id`: URL-safe
/// base64 of a run-length coded location that starts with the file type and
/// the DC (TDLib `FullRemoteFileLocation::store`). `None` for a web file.
pub fn of_remote_file(remote_id: &str) -> Option<u8> {
    const WEB_LOCATION: i32 = 1 << 24;
    let mut coded = crate::webauthn::options::decode_base64(remote_id).into_iter();
    let mut head: Vec<u8> = Vec::with_capacity(8);
    while head.len() < 8 {
        // A zero byte is followed by how many zeros it stands for.
        match coded.next()? {
            0 => head.extend(std::iter::repeat_n(0, usize::from(coded.next()?))),
            byte => head.push(byte),
        }
    }
    let kind = i32::from_le_bytes(head.get(..4)?.try_into().ok()?);
    let dc = i32::from_le_bytes(head.get(4..8)?.try_into().ok()?);
    if kind & WEB_LOCATION != 0 {
        return None;
    }
    u8::try_from(dc).ok().filter(|dc| (1..=5).contains(dc))
}

/// "DC2, Amsterdam", or that the DC is not known.
pub fn label(dc: Option<u8>) -> String {
    use crate::lang::{keys, tr, tr_with};
    DATACENTERS
        .iter()
        .find(|(number, ..)| Some(*number) == dc)
        .map_or_else(
            || tr(keys::Q_EXTRAS_DC_UNKNOWN).to_string(),
            |(number, city, _)| {
                tr_with(
                    keys::Q_EXTRAS_DC,
                    &[("dc", &number.to_string()), ("city", tr(city.key()))],
                )
            },
        )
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webauthn::options::encode_base64url;

    #[test]
    fn a_remote_file_id_tells_its_data_centre() {
        // Type 1 with a file reference, DC 2; zeros are run-length coded.
        let photo = [1, 0, 2, 2, 2, 0, 3, 7, 7];
        assert_eq!(of_remote_file(&encode_base64url(&photo)), Some(2));
        // The same with the web flag, an unknown DC and a cut-off id.
        let web = [1, 0, 2, 1, 2, 0, 3, 7];
        assert_eq!(of_remote_file(&encode_base64url(&web)), None);
        let far = [1, 0, 2, 2, 9, 0, 3, 7];
        assert_eq!(of_remote_file(&encode_base64url(&far)), None);
        assert_eq!(of_remote_file(&encode_base64url(&[1, 0])), None);
        assert_eq!(of_remote_file(""), None);
    }
}

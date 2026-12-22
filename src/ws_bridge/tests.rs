use super::pump::Upstream;
use super::routes::{Link, Routes, WebRoute, upgrade, web_routes};
use super::wire::{Cipher, Framing, Hello, INIT_LEN, MAX_PACKET, Packets, Relay};
use super::{pump, wire};
use ctr::cipher::StreamCipher;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use tungstenite::Message;

const SECRET: [u8; 16] = [7; 16];

/// An opening a client with `secret` sends, and its two ciphers.
fn client_side(framing: Framing, dc: i16, secret: &[u8; 16]) -> ([u8; INIT_LEN], Cipher, Cipher) {
    let mut init: [u8; INIT_LEN] = std::array::from_fn(|at| at as u8 + 1);
    let (mut out, back) = wire::ciphers(&init, Some(secret)).unwrap();
    let mut plain = init;
    plain[56..60].copy_from_slice(&framing.tag());
    plain[60..62].copy_from_slice(&dc.to_le_bytes());
    out.apply_keystream(&mut plain);
    init[56..].copy_from_slice(&plain[56..]);
    (init, out, back)
}

fn hello(framing: Framing, dc: i16) -> (Hello, Cipher, Cipher) {
    let (init, out, back) = client_side(framing, dc, &SECRET);
    (Hello::read(&init, &SECRET).unwrap(), out, back)
}

#[test]
fn packets_are_cut_however_the_bytes_arrive() {
    let long = [&[0xff, 0x80, 0, 0][..], &[5; 512]].concat();
    let cases = [
        (
            Framing::Abridged,
            vec![vec![1, 9, 9, 9, 9], vec![0x82; 9], long],
        ),
        (
            Framing::Intermediate,
            vec![vec![4, 0, 0, 0, 1, 2, 3, 4], vec![2, 0, 0, 0x80, 1, 2]],
        ),
        (
            Framing::PaddedIntermediate,
            vec![vec![5, 0, 0, 0, 1, 2, 3, 4, 5]],
        ),
    ];
    for (framing, expected) in cases {
        let stream = expected.concat();
        for step in [1, 3, stream.len()] {
            let mut packets = Packets::new(framing);
            let got: Vec<_> = stream
                .chunks(step)
                .flat_map(|chunk| packets.push(chunk).unwrap())
                .collect();
            assert_eq!(got, expected, "{framing:?} by {step}");
        }
    }
    let oversize = (MAX_PACKET as u32).to_le_bytes();
    assert_eq!(Packets::new(Framing::Intermediate).push(&oversize), None);
}

#[test]
fn only_the_secret_opens_the_bridge() {
    let (init, ..) = client_side(Framing::PaddedIntermediate, -4, &SECRET);
    let read = Hello::read(&init, &SECRET).unwrap();
    assert_eq!((read.framing, read.dc), (Framing::PaddedIntermediate, -4));
    assert!(Hello::read(&init, &[8; 16]).is_none());
}

#[test]
fn an_opening_like_another_protocol_is_not_sent() {
    let make = |start: &[u8]| {
        let mut random = [1; INIT_LEN];
        random[..start.len()].copy_from_slice(start);
        Relay::from_random(random, Framing::Abridged, 2).is_some()
    };
    assert!(make(b"fine"));
    for start in [
        &b"POST"[..],
        b"\xef",
        b"\xee\xee\xee\xee",
        b"\x16\x03\x01\x02",
        b"fine\0\0\0\0",
    ] {
        assert!(!make(start), "{start:?}");
    }
}

#[test]
fn the_open_web_server_comes_first_and_hidden_names_last() {
    let route = |host: &str, fixed: bool, named| WebRoute {
        host: format!("{host}.web.telegram.org"),
        ip: fixed.then(|| Ipv4Addr::new(149, 154, 167, 220).into()),
        named,
    };
    assert_eq!(
        web_routes(203),
        [
            route("kws2", true, true),
            route("kws2", false, true),
            route("kws2", true, false),
            route("kws2", false, false),
        ]
    );
    assert_eq!(
        web_routes(-1),
        [
            route("kws1-1", false, true),
            route("kws1", false, true),
            route("kws1-1", false, false),
            route("kws1", false, false),
        ]
    );
    assert!(web_routes(9).is_empty());
}

/// TDLib on one end and a WebSocket server on the other, over loopback.
#[test]
fn packets_cross_the_bridge_both_ways_as_one_message_each() {
    let pair = || {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let near = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        (near, listener.accept().unwrap().0)
    };
    let (mut tdlib, client) = pair();
    let (up, telegram) = pair();
    let framing = Framing::Intermediate;
    let (hello, mut out, mut back) = hello(framing, 2);
    let relay = Relay::from_random([1; INIT_LEN], framing, 2).unwrap();
    let init = relay.init;

    let server = std::thread::spawn(move || {
        #[allow(clippy::result_large_err)]
        let mut socket = tungstenite::accept_hdr(
            telegram,
            |request: &tungstenite::handshake::server::Request,
             mut response: tungstenite::handshake::server::Response| {
                assert_eq!(request.uri().path(), "/apiws");
                let protocol = request.headers()["Sec-WebSocket-Protocol"].clone();
                response
                    .headers_mut()
                    .insert("Sec-WebSocket-Protocol", protocol);
                Ok(response)
            },
        )
        .unwrap();
        let first = socket.read().unwrap().into_data();
        let (mut from, mut to) = wire::ciphers(first[..].try_into().unwrap(), None).unwrap();
        let mut opening = first.to_vec();
        from.apply_keystream(&mut opening);
        assert_eq!(opening[56..62], [0xee, 0xee, 0xee, 0xee, 2, 0]);
        // Echo two packets, each its own message.
        for _ in 0..2 {
            let mut packet = socket.read().unwrap().into_data().to_vec();
            from.apply_keystream(&mut packet);
            assert_eq!(packet.len(), 4 + packet[0] as usize);
            to.apply_keystream(&mut packet);
            socket.send(Message::Binary(packet.into())).unwrap();
        }
        let _ = socket.close(None);
        let _ = socket.flush();
    });
    let bridge = std::thread::spawn(move || {
        let web = upgrade(up, "kws2.web.telegram.org", &init).unwrap();
        pump::run(&client, web, hello, relay)
    });

    let sent = [&[4, 0, 0, 0, 1, 2, 3, 4][..], &[2, 0, 0, 0, 5, 6]].concat();
    let mut bytes = sent.clone();
    out.apply_keystream(&mut bytes);
    tdlib.write_all(&bytes).unwrap();
    let mut echoed = vec![0; sent.len()];
    tdlib.read_exact(&mut echoed).unwrap();
    back.apply_keystream(&mut echoed);
    assert_eq!(echoed, sent);
    server.join().unwrap();
    assert!(bridge.join().unwrap().is_err(), "ends with the server");
}

/// Asks every data centre for `resPQ`, no account needed.
#[test]
#[ignore = "talks to Telegram's servers"]
fn every_data_centre_answers_through_the_web_servers() {
    let mut failed = Vec::new();
    for dc in [1, 2, 3, 4, 5, -1, -2, -3, -4, -5, 203, -203] {
        let nonce: [u8; 16] = rand::random();
        let mut request = vec![40, 0, 0, 0];
        request.extend([0; 8]);
        // A message id is the time in 2^-32 s, a multiple of 4.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        request.extend((now.as_secs() << 32).to_le_bytes());
        request.extend(20u32.to_le_bytes());
        request.extend(0xbe7e_8ef1u32.to_le_bytes());
        request.extend(nonce);
        let mut relay = Relay::new(Framing::Intermediate, dc);
        let outcome = match Routes::default().open(dc, &relay.init) {
            Ok(Link::Web(mut web)) => {
                relay.to_server.apply_keystream(&mut request);
                web.send(request)
                    .and_then(|()| web.flush())
                    .and_then(|()| web.recv())
                    .map(|mut answer| {
                        relay.from_server.apply_keystream(&mut answer);
                        answer.windows(16).any(|part| part == nonce)
                    })
                    .map_err(|error| error.to_string())
            }
            Ok(Link::Direct(_)) => Err("only directly".to_string()),
            Err(error) => Err(error.to_string()),
        };
        println!("dc {dc}: {outcome:?}");
        if outcome != Ok(true) {
            failed.push(dc);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

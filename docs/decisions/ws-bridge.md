# ws-bridge: "Bypass blocking" (`parity:data-proxy-ws-bridge`)

Some networks slow down or cut plain MTProto connections while Telegram's web version still works.
[tg-ws-proxy](https://github.com/Flowseal/tg-ws-proxy) (MIT, Flowseal) gets around that with a
second program the user runs and adds as a proxy. Qiro has the same thing built in, as a fourth
mode in the proxy settings.

## How it works
- `src/ws_bridge` listens on 127.0.0.1, on a random port and with a random secret, both new on each
  start. TDLib gets it as an MTProto proxy.
- It is the hidden managed entry that "Use system proxy settings" already had
  (`src/system_proxy`): one step a tick, not listed, not shared, not rotated, every account
  follows. `ProxyPrefs::managed` says which of the two feeds it; an old file's
  `use_system: bool` is still read.
- Each TDLib connection becomes one WebSocket to `kws<dc>.web.telegram.org/apiws`, one MTProto
  packet to a message. Only the outer obfuscation is redone; the MTProto encryption inside is
  TDLib's and the bridge cannot read it.
- Ways to a data centre, best first: the web server 149.154.167.220 (data centres 2 and 4), the
  one in DNS, then both without a host name in the TLS opening (data centres 1 and 3 answer that
  with another name's certificate, so it is refused there), then Qiro's own relay (below).
  Each gets one second alone, then the next is tried beside it, and the first to open wins. The way
  that worked is remembered. When none does, plain TCP to the data centre is used for a minute.
- Some filters let a connection open and then drop everything on it. A connection that ends after
  5 seconds of unanswered packets makes the next one start from the way after it.

## Qiro's relay
- Where Telegram's own addresses are blocked, none of its web servers opens. `qirogram.com/ws/kws<dc>`
  (nginx, `scripts/site-server/nginx.conf`) hands the WebSocket on to `kws<dc>.web.telegram.org`
  and to nothing else.
- It sees the user's IP address and how much is sent, not what: the MTProto encryption is between
  TDLib and Telegram. It logs nothing.
- It comes last, so only connections that cannot reach Telegram's servers use it.

## Turned on by itself
- In the default mode ("Use system proxy settings"), with no proxy in the OS and a network present,
  8 seconds of "Connecting" with no answer switch every account to the bridge
  (`src/ws_bridge/fallback.rs`). This works before sign-in too.
- "Updating" does not reset the 8 seconds, so a line that is cut again and again counts too.
- It lasts until Qiro quits or a proxy mode is picked by hand, and is not saved: the next start
  tries directly first.
- "Disable proxy", a custom proxy and a proxy set in the OS are never overridden.

## Left out on purpose
- tg-ws-proxy's Cloudflare relays: they are third parties' domains. Qiro sends traffic to Telegram
  or to its own server only.
- Its fake host name without a certificate check: Qiro always checks the certificate.
- Test data centres, and connections opened ahead of time.

## Limits
- Calls do not go through it.
- tg-ws-proxy's author reports that photos and videos may not load through data centre 2's web
  server on accounts without Premium.
- `cargo test --lib ws_bridge -- --ignored` asks every data centre for `resPQ` through the web
  servers, `through_the_relay` the same through Qiro's relay.
- Tested from an open network only: whether an operator also blocks `qirogram.com` is not known.

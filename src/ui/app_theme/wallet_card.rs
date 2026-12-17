//! The TON wallet card's own colours (Qiro
//! `wallet/wallet_card_gradient.cpp`, brand look); the card looks the same
//! in every theme, as in Qiro.

/// The conic sweep, one colour every 15° clockwise from the top.
pub(crate) const SWEEP: [u32; 24] = [
    0x0773fe, 0x046bfe, 0x0368fe, 0x046cff, 0x0872ff, 0x0b7aff, 0x1084ff, 0x1594ff, 0x1ea3fe,
    0x1da4fe, 0x169cfe, 0x0e94ff, 0x098cff, 0x0483ff, 0x027eff, 0x057efe, 0x0980ff, 0x0c82ff,
    0x1083fe, 0x178efe, 0x1b9afe, 0x1a96fe, 0x1488ff, 0x0d7dff,
];
/// The soft light in the middle (`CardCenterColor`).
pub(crate) const LIGHT: u32 = 0x0e7fff;
/// The QR plate's darker end; it starts white (`PaintCardQrPlate`).
pub(crate) const QR_PLATE_END: u32 = 0xbbbdc0;
/// The QR glyph (`CardQrIconFg`).
pub(crate) const QR_INK: u32 = 0x737373;

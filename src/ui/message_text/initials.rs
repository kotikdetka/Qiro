//! Initials avatar colours and letters, shared by the avatar fallback and
//! the profile screenshot card.

use gpui_kit::SharedString;

/// tdesktop `EmptyUserpic::UserpicColor`: the seven peer colours (red,
/// orange, violet, green, cyan, blue, pink) as `historyPeerNUserpicBg` →
/// `…Bg2`, the same in every theme (DESIGN.md, the fixed-colour exceptions).
const USERPIC_GRADIENTS: [(u32, u32); 7] = [
    (0xff885e, 0xff516a),
    (0xffcd6a, 0xffa85c),
    (0x82b1ff, 0x665fff),
    (0xa0de7e, 0x54cb68),
    (0x53edd6, 0x28c9b7),
    (0x72d5fd, 0x2a9ef1),
    (0xe0a2f3, 0xd669ed),
];

/// The top and bottom colours of the initials circle for `initials`.
pub(in crate::ui) fn initials_gradient(initials: &str) -> (u32, u32) {
    let index = (gpui_kit::hash(&SharedString::from(initials.to_string())) % 7) as usize;
    USERPIC_GRADIENTS
        .get(index)
        .copied()
        .unwrap_or((0x72d5fd, 0x2a9ef1))
}

/// Up to two initials: first letters of the first two words, or the first
/// two characters of a single word (gpui-kit's rule), uppercased.
pub(in crate::ui) fn avatar_initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let initials: String = match words.as_slice() {
        [] => String::new(),
        [single] => single.chars().take(1).collect(),
        [first, second, ..] => first
            .chars()
            .take(1)
            .chain(second.chars().take(1))
            .collect(),
    };
    initials.to_uppercase()
}

//! Initials avatar colours and letters, shared by the avatar fallback and
//! the profile screenshot card.

/// tdesktop `EmptyUserpic::UserpicColor`: the seven peer colours (red,
/// orange, violet, green, cyan, blue, pink) as `historyPeerNUserpicBg` →
/// `…Bg2` (DESIGN.md, the fixed-colour exceptions).
const USERPIC_GRADIENTS: [(u32, u32); 7] = [
    (0xff845e, 0xd45246),
    (0xfebb5b, 0xf68136),
    (0xb694f9, 0x6c61df),
    (0x9ad164, 0x46ba43),
    (0x5bcbe3, 0x359ad4),
    (0x5caffa, 0x408acf),
    (0xff8aac, 0xd95574),
];

/// Cyan and blue in the dark theme: one flat blue, as in its palette.
const DARK_BLUE: (u32, u32) = (0x3c86f6, 0x3c86f6);

/// The top and bottom colours of the photo-less circle for `name`: the
/// colour of the person or chat with that name.
pub(in crate::ui) fn initials_gradient(name: &str) -> (u32, u32) {
    let index = qiro::telegram::name_accent::avatar_color_index(name);
    if matches!(index, 4 | 5) && crate::ui::chat_theme::is_dark_palette() {
        return DARK_BLUE;
    }
    USERPIC_GRADIENTS.get(index).copied().unwrap_or(DARK_BLUE)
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

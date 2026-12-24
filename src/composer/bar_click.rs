//! What a click on the reply or edit bar does (tdesktop `FieldHeader`
//! click handling, `history_view_compose_controls.cpp`): the edit bar
//! jumps to the edited message; the reply bar opens its options, and a
//! Ctrl/Cmd click or a right click jumps to the replied message.

/// Which bar was clicked, with what its message allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarKind {
    Edit,
    Reply { same_chat: bool },
}

/// How it was clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarClick {
    Left,
    /// Left click with Ctrl (Cmd on macOS) held.
    LeftModified,
    Right,
}

/// What the click does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarAction {
    /// Scroll to the message and highlight it.
    JumpToMessage,
    /// Open the reply options.
    OpenOptions,
    Nothing,
}

pub fn bar_click_action(kind: BarKind, click: BarClick) -> BarAction {
    match (kind, click) {
        (BarKind::Edit, BarClick::Left | BarClick::LeftModified) => BarAction::JumpToMessage,
        // tdesktop's right click on an edit bar opens its media edit menu;
        // Qiro keeps those tools as buttons on the bar itself.
        (BarKind::Edit, BarClick::Right) => BarAction::Nothing,
        (BarKind::Reply { same_chat }, BarClick::LeftModified | BarClick::Right) => {
            if same_chat {
                BarAction::JumpToMessage
            } else {
                BarAction::Nothing
            }
        }
        (BarKind::Reply { .. }, BarClick::Left) => BarAction::OpenOptions,
    }
}

#[cfg(test)]
mod tests {
    use super::{BarAction, BarClick, BarKind, bar_click_action};

    #[test]
    fn edit_bar_jumps_to_the_edited_message() {
        assert_eq!(
            bar_click_action(BarKind::Edit, BarClick::Left),
            BarAction::JumpToMessage
        );
        assert_eq!(
            bar_click_action(BarKind::Edit, BarClick::Right),
            BarAction::Nothing
        );
    }

    #[test]
    fn reply_bar_left_click_opens_the_options() {
        for same_chat in [true, false] {
            assert_eq!(
                bar_click_action(BarKind::Reply { same_chat }, BarClick::Left),
                BarAction::OpenOptions
            );
        }
    }

    #[test]
    fn reply_bar_modified_or_right_click_jumps_in_the_same_chat() {
        for click in [BarClick::LeftModified, BarClick::Right] {
            assert_eq!(
                bar_click_action(BarKind::Reply { same_chat: true }, click),
                BarAction::JumpToMessage
            );
            assert_eq!(
                bar_click_action(BarKind::Reply { same_chat: false }, click),
                BarAction::Nothing
            );
        }
    }
}

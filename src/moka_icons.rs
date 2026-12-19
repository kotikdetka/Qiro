//! mokaGram's default icons (stock Telegram Desktop masks, GPL-3.0), served
//! in place of the Lucide icon of the same name. Generated from mokaGram's
//! `icon-themes/map.tsv`; credit in THIRD_PARTY.md.

/// The mokaGram icon for an asset path such as `icons/search.svg`.
pub(crate) fn get(path: &str) -> Option<&'static [u8]> {
    let bytes: &'static [u8] = match path {
        "icons/archive.svg" => include_bytes!("../assets/icons/moka/archive.svg"),
        "icons/arrow-left.svg" => include_bytes!("../assets/icons/moka/arrow-left.svg"),
        "icons/battery-charging.svg" => include_bytes!("../assets/icons/moka/battery-charging.svg"),
        "icons/bookmark.svg" => include_bytes!("../assets/icons/moka/bookmark.svg"),
        "icons/bot.svg" => include_bytes!("../assets/icons/moka/bot.svg"),
        "icons/calendar-days.svg" => include_bytes!("../assets/icons/moka/calendar-days.svg"),
        "icons/chart-column.svg" => include_bytes!("../assets/icons/moka/chart-column.svg"),
        "icons/chart-no-axes-column.svg" => {
            include_bytes!("../assets/icons/moka/chart-no-axes-column.svg")
        }
        "icons/chevron-right.svg" => include_bytes!("../assets/icons/moka/chevron-right.svg"),
        "icons/circle-question-mark.svg" => {
            include_bytes!("../assets/icons/moka/circle-question-mark.svg")
        }
        "icons/clock.svg" => include_bytes!("../assets/icons/moka/clock.svg"),
        "icons/copy.svg" => include_bytes!("../assets/icons/moka/copy.svg"),
        "icons/database.svg" => include_bytes!("../assets/icons/moka/database.svg"),
        "icons/download.svg" => include_bytes!("../assets/icons/moka/download.svg"),
        "icons/ellipsis.svg" => include_bytes!("../assets/icons/moka/ellipsis.svg"),
        "icons/file-text.svg" => include_bytes!("../assets/icons/moka/file-text.svg"),
        "icons/folder.svg" => include_bytes!("../assets/icons/moka/folder.svg"),
        "icons/forward.svg" => include_bytes!("../assets/icons/moka/forward.svg"),
        "icons/gift.svg" => include_bytes!("../assets/icons/moka/gift.svg"),
        "icons/image.svg" => include_bytes!("../assets/icons/moka/image.svg"),
        "icons/info.svg" => include_bytes!("../assets/icons/moka/info.svg"),
        "icons/languages.svg" => include_bytes!("../assets/icons/moka/languages.svg"),
        "icons/link.svg" => include_bytes!("../assets/icons/moka/link.svg"),
        "icons/list-checks.svg" => include_bytes!("../assets/icons/moka/list-checks.svg"),
        "icons/lock-keyhole.svg" => include_bytes!("../assets/icons/moka/lock-keyhole.svg"),
        "icons/log-out.svg" => include_bytes!("../assets/icons/moka/log-out.svg"),
        "icons/mail.svg" => include_bytes!("../assets/icons/moka/mail.svg"),
        "icons/map-pin.svg" => include_bytes!("../assets/icons/moka/map-pin.svg"),
        "icons/megaphone.svg" => include_bytes!("../assets/icons/moka/megaphone.svg"),
        "icons/message-circle.svg" => include_bytes!("../assets/icons/moka/message-circle.svg"),
        "icons/messages-square.svg" => include_bytes!("../assets/icons/moka/messages-square.svg"),
        "icons/mic.svg" => include_bytes!("../assets/icons/moka/mic.svg"),
        "icons/monitor-smartphone.svg" => {
            include_bytes!("../assets/icons/moka/monitor-smartphone.svg")
        }
        "icons/moon.svg" => include_bytes!("../assets/icons/moka/moon.svg"),
        "icons/palette.svg" => include_bytes!("../assets/icons/moka/palette.svg"),
        "icons/panels-right-bottom.svg" => {
            include_bytes!("../assets/icons/moka/panels-right-bottom.svg")
        }
        "icons/paperclip.svg" => include_bytes!("../assets/icons/moka/paperclip.svg"),
        "icons/pencil.svg" => include_bytes!("../assets/icons/moka/pencil.svg"),
        "icons/phone.svg" => include_bytes!("../assets/icons/moka/phone.svg"),
        "icons/pin.svg" => include_bytes!("../assets/icons/moka/pin.svg"),
        "icons/plus.svg" => include_bytes!("../assets/icons/moka/plus.svg"),
        "icons/qr-code.svg" => include_bytes!("../assets/icons/moka/qr-code.svg"),
        "icons/reply.svg" => include_bytes!("../assets/icons/moka/reply.svg"),
        "icons/search.svg" => include_bytes!("../assets/icons/moka/search.svg"),
        "icons/send.svg" => include_bytes!("../assets/icons/moka/send.svg"),
        "icons/settings.svg" => include_bytes!("../assets/icons/moka/settings.svg"),
        "icons/smile.svg" => include_bytes!("../assets/icons/moka/smile.svg"),
        "icons/star.svg" => include_bytes!("../assets/icons/moka/star.svg"),
        "icons/sun.svg" => include_bytes!("../assets/icons/moka/sun.svg"),
        "icons/trash.svg" => include_bytes!("../assets/icons/moka/trash.svg"),
        "icons/user-round.svg" => include_bytes!("../assets/icons/moka/user-round.svg"),
        "icons/user-round-plus.svg" => include_bytes!("../assets/icons/moka/user-round-plus.svg"),
        "icons/users-round.svg" => include_bytes!("../assets/icons/moka/users-round.svg"),
        "icons/video.svg" => include_bytes!("../assets/icons/moka/video.svg"),
        "icons/volume-2.svg" => include_bytes!("../assets/icons/moka/volume-2.svg"),
        "icons/volume-x.svg" => include_bytes!("../assets/icons/moka/volume-x.svg"),
        _ => return None,
    };
    Some(bytes)
}

//! mokaGram's default icons (stock Telegram Desktop masks, GPL-3.0), served
//! in place of the Lucide icon of the same name. Generated from mokaGram's
//! `icon-themes/map.tsv`; credit in THIRD_PARTY.md.

/// The mokaGram icon for an asset path such as `icons/search.svg`.
pub(crate) fn get(path: &str) -> Option<&'static [u8]> {
    let bytes: &'static [u8] = match path {
        "icons/archive.svg" => include_bytes!("../assets/icons/moka/archive.svg"),
        "icons/archive-restore.svg" => include_bytes!("../assets/icons/moka/archive-restore.svg"),
        "icons/arrow-left.svg" => include_bytes!("../assets/icons/moka/arrow-left.svg"),
        "icons/at-sign.svg" => include_bytes!("../assets/icons/moka/at-sign.svg"),
        "icons/badge-check.svg" => include_bytes!("../assets/icons/moka/badge-check.svg"),
        "icons/ban.svg" => include_bytes!("../assets/icons/moka/ban.svg"),
        "icons/battery-charging.svg" => include_bytes!("../assets/icons/moka/battery-charging.svg"),
        "icons/bell.svg" => include_bytes!("../assets/icons/moka/bell.svg"),
        "icons/birthday-add.svg" => include_bytes!("../assets/icons/moka/birthday-add.svg"),
        "icons/reorder.svg" => include_bytes!("../assets/icons/moka/reorder.svg"),
        "icons/bookmark.svg" => include_bytes!("../assets/icons/moka/bookmark.svg"),
        "icons/bot.svg" => include_bytes!("../assets/icons/moka/bot.svg"),
        "icons/brush.svg" => include_bytes!("../assets/icons/moka/brush.svg"),
        "icons/calendar.svg" => include_bytes!("../assets/icons/moka/calendar.svg"),
        "icons/calendar-days.svg" => include_bytes!("../assets/icons/moka/calendar-days.svg"),
        "icons/chart-column.svg" => include_bytes!("../assets/icons/moka/chart-column.svg"),
        "icons/chart-no-axes-column.svg" => {
            include_bytes!("../assets/icons/moka/chart-no-axes-column.svg")
        }
        "icons/chevron-right.svg" => include_bytes!("../assets/icons/moka/chevron-right.svg"),
        "icons/circle-check.svg" => include_bytes!("../assets/icons/moka/circle-check.svg"),
        "icons/circle-dollar-sign.svg" => {
            include_bytes!("../assets/icons/moka/circle-dollar-sign.svg")
        }
        "icons/circle-minus.svg" => include_bytes!("../assets/icons/moka/circle-minus.svg"),
        "icons/circle-plus.svg" => include_bytes!("../assets/icons/moka/circle-plus.svg"),
        "icons/circle-question-mark.svg" => {
            include_bytes!("../assets/icons/moka/circle-question-mark.svg")
        }
        "icons/circle-user.svg" => include_bytes!("../assets/icons/moka/circle-user.svg"),
        "icons/circle-x.svg" => include_bytes!("../assets/icons/moka/circle-x.svg"),
        "icons/clock.svg" => include_bytes!("../assets/icons/moka/clock.svg"),
        "icons/composer-command.svg" => include_bytes!("../assets/icons/moka/composer-command.svg"),
        "icons/contact.svg" => include_bytes!("../assets/icons/moka/contact.svg"),
        "icons/contact-round.svg" => include_bytes!("../assets/icons/moka/contact-round.svg"),
        "icons/copy.svg" => include_bytes!("../assets/icons/moka/copy.svg"),
        "icons/crown.svg" => include_bytes!("../assets/icons/moka/crown.svg"),
        "icons/database.svg" => include_bytes!("../assets/icons/moka/database.svg"),
        "icons/dialogs-bot.svg" => include_bytes!("../assets/icons/moka/dialogs-bot.svg"),
        "icons/dialogs-channel.svg" => include_bytes!("../assets/icons/moka/dialogs-channel.svg"),
        "icons/dialogs-chat.svg" => include_bytes!("../assets/icons/moka/dialogs-chat.svg"),
        "icons/download.svg" => include_bytes!("../assets/icons/moka/download.svg"),
        "icons/ellipsis.svg" => include_bytes!("../assets/icons/moka/ellipsis.svg"),
        "icons/eye.svg" => include_bytes!("../assets/icons/moka/eye.svg"),
        "icons/eye-off.svg" => include_bytes!("../assets/icons/moka/eye-off.svg"),
        "icons/face-slightly-smiling.svg" => {
            include_bytes!("../assets/icons/moka/face-slightly-smiling.svg")
        }
        "icons/caption-hide.svg" => include_bytes!("../assets/icons/moka/caption-hide.svg"),
        "icons/caption-show.svg" => include_bytes!("../assets/icons/moka/caption-show.svg"),
        "icons/document-fill.svg" => include_bytes!("../assets/icons/moka/document-fill.svg"),
        "icons/chatlist-mention.svg" => include_bytes!("../assets/icons/moka/chatlist-mention.svg"),
        "icons/chatlist-reaction.svg" => {
            include_bytes!("../assets/icons/moka/chatlist-reaction.svg")
        }
        "icons/heart-fill.svg" => include_bytes!("../assets/icons/moka/heart-fill.svg"),
        "icons/heart-line.svg" => include_bytes!("../assets/icons/moka/heart-line.svg"),
        "icons/soundcloud.svg" => include_bytes!("../assets/icons/moka/soundcloud.svg"),
        "icons/file.svg" => include_bytes!("../assets/icons/moka/file.svg"),
        "icons/file-text.svg" => include_bytes!("../assets/icons/moka/file-text.svg"),
        "icons/flag.svg" => include_bytes!("../assets/icons/moka/flag.svg"),
        "icons/flip-horizontal-2.svg" => {
            include_bytes!("../assets/icons/moka/flip-horizontal-2.svg")
        }
        "icons/folder.svg" => include_bytes!("../assets/icons/moka/folder.svg"),
        "icons/folder-open.svg" => include_bytes!("../assets/icons/moka/folder-open.svg"),
        "icons/forward.svg" => include_bytes!("../assets/icons/moka/forward.svg"),
        "icons/gem.svg" => include_bytes!("../assets/icons/moka/gem.svg"),
        "icons/gift.svg" => include_bytes!("../assets/icons/moka/gift.svg"),
        "icons/globe.svg" => include_bytes!("../assets/icons/moka/globe.svg"),
        "icons/hand.svg" => include_bytes!("../assets/icons/moka/hand.svg"),
        "icons/heart.svg" => include_bytes!("../assets/icons/moka/heart.svg"),
        "icons/image.svg" => include_bytes!("../assets/icons/moka/image.svg"),
        "icons/info.svg" => include_bytes!("../assets/icons/moka/info.svg"),
        "icons/key-round.svg" => include_bytes!("../assets/icons/moka/key-round.svg"),
        "icons/keyboard.svg" => include_bytes!("../assets/icons/moka/keyboard.svg"),
        "icons/languages.svg" => include_bytes!("../assets/icons/moka/languages.svg"),
        "icons/layout-dashboard.svg" => include_bytes!("../assets/icons/moka/layout-dashboard.svg"),
        "icons/link.svg" => include_bytes!("../assets/icons/moka/link.svg"),
        "icons/list.svg" => include_bytes!("../assets/icons/moka/list.svg"),
        "icons/list-checks.svg" => include_bytes!("../assets/icons/moka/list-checks.svg"),
        "icons/lock.svg" => include_bytes!("../assets/icons/moka/lock.svg"),
        "icons/lock-keyhole.svg" => include_bytes!("../assets/icons/moka/lock-keyhole.svg"),
        "icons/log-out.svg" => include_bytes!("../assets/icons/moka/log-out.svg"),
        "icons/mail.svg" => include_bytes!("../assets/icons/moka/mail.svg"),
        "icons/map-pin.svg" => include_bytes!("../assets/icons/moka/map-pin.svg"),
        "icons/megaphone.svg" => include_bytes!("../assets/icons/moka/megaphone.svg"),
        "icons/message-circle.svg" => include_bytes!("../assets/icons/moka/message-circle.svg"),
        "icons/message-square.svg" => include_bytes!("../assets/icons/moka/message-square.svg"),
        "icons/message-square-dot.svg" => {
            include_bytes!("../assets/icons/moka/message-square-dot.svg")
        }
        "icons/messages-square.svg" => include_bytes!("../assets/icons/moka/messages-square.svg"),
        "icons/mic.svg" => include_bytes!("../assets/icons/moka/mic.svg"),
        "icons/monitor-smartphone.svg" => {
            include_bytes!("../assets/icons/moka/monitor-smartphone.svg")
        }
        "icons/moon.svg" => include_bytes!("../assets/icons/moka/moon.svg"),
        "icons/music.svg" => include_bytes!("../assets/icons/moka/music.svg"),
        "icons/network.svg" => include_bytes!("../assets/icons/moka/network.svg"),
        "icons/palette.svg" => include_bytes!("../assets/icons/moka/palette.svg"),
        "icons/panels-right-bottom.svg" => {
            include_bytes!("../assets/icons/moka/panels-right-bottom.svg")
        }
        "icons/paperclip.svg" => include_bytes!("../assets/icons/moka/paperclip.svg"),
        "icons/pencil.svg" => include_bytes!("../assets/icons/moka/pencil.svg"),
        "icons/phone.svg" => include_bytes!("../assets/icons/moka/phone.svg"),
        "icons/pin.svg" => include_bytes!("../assets/icons/moka/pin.svg"),
        "icons/pin-off.svg" => include_bytes!("../assets/icons/moka/pin-off.svg"),
        "icons/profile-add-story.svg" => {
            include_bytes!("../assets/icons/moka/profile-add-story.svg")
        }
        "icons/profile-call.svg" => include_bytes!("../assets/icons/moka/profile-call.svg"),
        "icons/profile-edit-info.svg" => {
            include_bytes!("../assets/icons/moka/profile-edit-info.svg")
        }
        "icons/profile-gift.svg" => include_bytes!("../assets/icons/moka/profile-gift.svg"),
        "icons/profile-join.svg" => include_bytes!("../assets/icons/moka/profile-join.svg"),
        "icons/profile-leave.svg" => include_bytes!("../assets/icons/moka/profile-leave.svg"),
        "icons/profile-live-stream.svg" => {
            include_bytes!("../assets/icons/moka/profile-live-stream.svg")
        }
        "icons/profile-manage.svg" => include_bytes!("../assets/icons/moka/profile-manage.svg"),
        "icons/profile-message.svg" => include_bytes!("../assets/icons/moka/profile-message.svg"),
        "icons/profile-more.svg" => include_bytes!("../assets/icons/moka/profile-more.svg"),
        "icons/profile-mute.svg" => include_bytes!("../assets/icons/moka/profile-mute.svg"),
        "icons/profile-report.svg" => include_bytes!("../assets/icons/moka/profile-report.svg"),
        "icons/profile-set-photo.svg" => {
            include_bytes!("../assets/icons/moka/profile-set-photo.svg")
        }
        "icons/profile-unmute.svg" => include_bytes!("../assets/icons/moka/profile-unmute.svg"),
        "icons/qr-code.svg" => include_bytes!("../assets/icons/moka/qr-code.svg"),
        "icons/reply.svg" => include_bytes!("../assets/icons/moka/reply.svg"),
        "icons/rotate-ccw.svg" => include_bytes!("../assets/icons/moka/rotate-ccw.svg"),
        "icons/rotate-ccw-clock.svg" => include_bytes!("../assets/icons/moka/rotate-ccw-clock.svg"),
        "icons/search.svg" => include_bytes!("../assets/icons/moka/search.svg"),
        "icons/send.svg" => include_bytes!("../assets/icons/moka/send.svg"),
        "icons/settings.svg" => include_bytes!("../assets/icons/moka/settings.svg"),
        "icons/settings-2.svg" => include_bytes!("../assets/icons/moka/settings-2.svg"),
        "icons/share-2.svg" => include_bytes!("../assets/icons/moka/share-2.svg"),
        "icons/shield-check.svg" => include_bytes!("../assets/icons/moka/shield-check.svg"),
        "icons/shopping-bag.svg" => include_bytes!("../assets/icons/moka/shopping-bag.svg"),
        "icons/sliders-horizontal.svg" => {
            include_bytes!("../assets/icons/moka/sliders-horizontal.svg")
        }
        "icons/smile.svg" => include_bytes!("../assets/icons/moka/smile.svg"),
        "icons/star.svg" => include_bytes!("../assets/icons/moka/star.svg"),
        "icons/star-off.svg" => include_bytes!("../assets/icons/moka/star-off.svg"),
        "icons/sticker.svg" => include_bytes!("../assets/icons/moka/sticker.svg"),
        "icons/stories-archive.svg" => {
            include_bytes!("../assets/icons/moka/stories-archive.svg")
        }
        "icons/stories-recent.svg" => {
            include_bytes!("../assets/icons/moka/stories-recent.svg")
        }
        "icons/sun.svg" => include_bytes!("../assets/icons/moka/sun.svg"),
        "icons/tag.svg" => include_bytes!("../assets/icons/moka/tag.svg"),
        "icons/tag-x.svg" => include_bytes!("../assets/icons/moka/tag-x.svg"),
        "icons/thumbs-up.svg" => include_bytes!("../assets/icons/moka/thumbs-up.svg"),
        "icons/timer.svg" => include_bytes!("../assets/icons/moka/timer.svg"),
        "icons/trash.svg" => include_bytes!("../assets/icons/moka/trash.svg"),
        "icons/trending-up.svg" => include_bytes!("../assets/icons/moka/trending-up.svg"),
        "icons/type.svg" => include_bytes!("../assets/icons/moka/type.svg"),
        "icons/upload.svg" => include_bytes!("../assets/icons/moka/upload.svg"),
        "icons/user.svg" => include_bytes!("../assets/icons/moka/user.svg"),
        "icons/user-plus.svg" => include_bytes!("../assets/icons/moka/user-plus.svg"),
        "icons/user-round.svg" => include_bytes!("../assets/icons/moka/user-round.svg"),
        "icons/user-round-plus.svg" => include_bytes!("../assets/icons/moka/user-round-plus.svg"),
        "icons/input-forward.svg" => include_bytes!("../assets/icons/moka/input-forward.svg"),
        "icons/input-reply-settings.svg" => {
            include_bytes!("../assets/icons/moka/input-reply-settings.svg")
        }
        "icons/input-reply-quote.svg" => {
            include_bytes!("../assets/icons/moka/input-reply-quote.svg")
        }
        "icons/input-edit.svg" => include_bytes!("../assets/icons/moka/input-edit.svg"),
        "icons/input-link-settings.svg" => {
            include_bytes!("../assets/icons/moka/input-link-settings.svg")
        }
        "icons/show-in-chat.svg" => include_bytes!("../assets/icons/moka/show-in-chat.svg"),
        "icons/tile-reply.svg" => include_bytes!("../assets/icons/moka/tile-reply.svg"),
        "icons/tile-bin.svg" => include_bytes!("../assets/icons/moka/tile-bin.svg"),
        "icons/tile-incognito.svg" => include_bytes!("../assets/icons/moka/tile-incognito.svg"),
        "icons/name-show.svg" => include_bytes!("../assets/icons/moka/name-show.svg"),
        "icons/user-x.svg" => include_bytes!("../assets/icons/moka/user-x.svg"),
        "icons/users.svg" => include_bytes!("../assets/icons/moka/users.svg"),
        "icons/users-round.svg" => include_bytes!("../assets/icons/moka/users-round.svg"),
        "icons/video.svg" => include_bytes!("../assets/icons/moka/video.svg"),
        "icons/voice-to-text.svg" => include_bytes!("../assets/icons/moka/voice-to-text.svg"),
        "icons/volume-2.svg" => include_bytes!("../assets/icons/moka/volume-2.svg"),
        "icons/volume-x.svg" => include_bytes!("../assets/icons/moka/volume-x.svg"),
        "icons/media-stories.svg" => include_bytes!("../assets/icons/moka/media-stories.svg"),
        "icons/all-media.svg" => include_bytes!("../assets/icons/moka/all-media.svg"),
        "icons/craft-start.svg" => include_bytes!("../assets/icons/moka/craft-start.svg"),
        "icons/input-replace.svg" => include_bytes!("../assets/icons/moka/input-replace.svg"),
        "icons/nft-takeoff.svg" => include_bytes!("../assets/icons/moka/nft-takeoff.svg"),
        "icons/earn.svg" => include_bytes!("../assets/icons/moka/earn.svg"),
        "icons/order-price.svg" => include_bytes!("../assets/icons/moka/order-price.svg"),
        "icons/ton-gem.svg" => include_bytes!("../assets/icons/moka/ton-gem.svg"),
        "icons/premium/adsbubble.svg" => include_bytes!("../assets/icons/premium/adsbubble.svg"),
        "icons/premium/badge-star.svg" => include_bytes!("../assets/icons/premium/badge-star.svg"),
        "icons/premium/bold.svg" => include_bytes!("../assets/icons/premium/bold.svg"),
        "icons/premium/bubble.svg" => include_bytes!("../assets/icons/premium/bubble.svg"),
        "icons/premium/check.svg" => include_bytes!("../assets/icons/premium/check.svg"),
        "icons/premium/code.svg" => include_bytes!("../assets/icons/premium/code.svg"),
        "icons/premium/folder.svg" => include_bytes!("../assets/icons/premium/folder.svg"),
        "icons/premium/like.svg" => include_bytes!("../assets/icons/premium/like.svg"),
        "icons/premium/list.svg" => include_bytes!("../assets/icons/premium/list.svg"),
        "icons/premium/math.svg" => include_bytes!("../assets/icons/premium/math.svg"),
        "icons/premium/noads.svg" => include_bytes!("../assets/icons/premium/noads.svg"),
        "icons/premium/settings.svg" => include_bytes!("../assets/icons/premium/settings.svg"),
        "icons/premium/smile1.svg" => include_bytes!("../assets/icons/premium/smile1.svg"),
        "icons/premium/smile2.svg" => include_bytes!("../assets/icons/premium/smile2.svg"),
        "icons/premium/sparkle.svg" => include_bytes!("../assets/icons/premium/sparkle.svg"),
        "icons/premium/star.svg" => include_bytes!("../assets/icons/premium/star.svg"),
        "icons/premium/superscript.svg" => {
            include_bytes!("../assets/icons/premium/superscript.svg")
        }
        "icons/premium/table.svg" => include_bytes!("../assets/icons/premium/table.svg"),
        "icons/premium/tag.svg" => include_bytes!("../assets/icons/premium/tag.svg"),
        "icons/premium/user.svg" => include_bytes!("../assets/icons/premium/user.svg"),
        "icons/premium/video.svg" => include_bytes!("../assets/icons/premium/video.svg"),
        "icons/premium/video2.svg" => include_bytes!("../assets/icons/premium/video2.svg"),
        "icons/inline-card.svg" => include_bytes!("../assets/icons/moka/inline-card.svg"),
        "icons/inline-copy.svg" => include_bytes!("../assets/icons/moka/inline-copy.svg"),
        "icons/inline-switch.svg" => include_bytes!("../assets/icons/moka/inline-switch.svg"),
        "icons/inline-url.svg" => include_bytes!("../assets/icons/moka/inline-url.svg"),
        "icons/inline-web.svg" => include_bytes!("../assets/icons/moka/inline-web.svg"),
        "icons/ticks-read.svg" => include_bytes!("../assets/icons/moka/ticks-read.svg"),
        "icons/ticks-sent.svg" => include_bytes!("../assets/icons/moka/ticks-sent.svg"),
        "icons/qiro-badge-bubble.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-bubble.svg")
        }
        "icons/qiro-badge-bubble-q.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-bubble-q.svg")
        }
        "icons/qiro-badge-circle.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-circle.svg")
        }
        "icons/qiro-badge-circle-q.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-circle-q.svg")
        }
        "icons/qiro-badge-comb.svg" => include_bytes!("../assets/icons/moka/qiro-badge-comb.svg"),
        "icons/qiro-badge-comb-q.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-comb-q.svg")
        }
        "icons/qiro-badge-mark.svg" => include_bytes!("../assets/icons/moka/qiro-badge-mark.svg"),
        "icons/qiro-badge-seal.svg" => include_bytes!("../assets/icons/moka/qiro-badge-seal.svg"),
        "icons/qiro-badge-seal-q.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-seal-q.svg")
        }
        "icons/qiro-badge-shield.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-shield.svg")
        }
        "icons/qiro-badge-shield-q.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-shield-q.svg")
        }
        "icons/qiro-badge-spark.svg" => include_bytes!("../assets/icons/moka/qiro-badge-spark.svg"),
        "icons/qiro-badge-tile.svg" => include_bytes!("../assets/icons/moka/qiro-badge-tile.svg"),
        "icons/qiro-badge-tile-q.svg" => {
            include_bytes!("../assets/icons/moka/qiro-badge-tile-q.svg")
        }
        "icons/verified-check.svg" => include_bytes!("../assets/icons/moka/verified-check.svg"),
        "icons/verified-star.svg" => include_bytes!("../assets/icons/moka/verified-star.svg"),
        "icons/views-fill.svg" => include_bytes!("../assets/icons/moka/views-fill.svg"),
        "icons/call-add-member.svg" => include_bytes!("../assets/icons/moka/call-add-member.svg"),
        "icons/call-add-people.svg" => include_bytes!("../assets/icons/moka/call-add-people.svg"),
        "icons/call-answer.svg" => include_bytes!("../assets/icons/moka/call-answer.svg"),
        "icons/call-camera.svg" => include_bytes!("../assets/icons/moka/call-camera.svg"),
        "icons/call-camera-off.svg" => include_bytes!("../assets/icons/moka/call-camera-off.svg"),
        "icons/call-cancel.svg" => include_bytes!("../assets/icons/moka/call-cancel.svg"),
        "icons/call-discard.svg" => include_bytes!("../assets/icons/moka/call-discard.svg"),
        "icons/call-message.svg" => include_bytes!("../assets/icons/moka/call-message.svg"),
        "icons/call-mic.svg" => include_bytes!("../assets/icons/moka/call-mic.svg"),
        "icons/call-mic-off.svg" => include_bytes!("../assets/icons/moka/call-mic-off.svg"),
        "icons/call-present.svg" => include_bytes!("../assets/icons/moka/call-present.svg"),
        "icons/call-raised-hand.svg" => include_bytes!("../assets/icons/moka/call-raised-hand.svg"),
        "icons/call-row-mic.svg" => include_bytes!("../assets/icons/moka/call-row-mic.svg"),
        "icons/call-row-mic-off.svg" => include_bytes!("../assets/icons/moka/call-row-mic-off.svg"),
        "icons/call-settings.svg" => include_bytes!("../assets/icons/moka/call-settings.svg"),
        "icons/call-share.svg" => include_bytes!("../assets/icons/moka/call-share.svg"),
        "icons/record-mic.svg" => include_bytes!("../assets/icons/moka/record-mic.svg"),
        "icons/record-round.svg" => include_bytes!("../assets/icons/moka/record-round.svg"),
        "icons/record-bin.svg" => include_bytes!("../assets/icons/moka/record-bin.svg"),
        "icons/record-arrow.svg" => include_bytes!("../assets/icons/moka/record-arrow.svg"),
        "icons/record-once-fill.svg" => include_bytes!("../assets/icons/moka/record-once-fill.svg"),
        "icons/record-once-number.svg" => {
            include_bytes!("../assets/icons/moka/record-once-number.svg")
        }
        "icons/record-once.svg" => include_bytes!("../assets/icons/moka/record-once.svg"),
        "icons/zap.svg" => include_bytes!("../assets/icons/moka/zap.svg"),
        "icons/editor/camera.svg" => include_bytes!("../assets/icons/editor/camera.svg"),
        "icons/editor/corners.svg" => include_bytes!("../assets/icons/editor/corners.svg"),
        "icons/editor/download.svg" => include_bytes!("../assets/icons/editor/download.svg"),
        "icons/editor/emoji.svg" => include_bytes!("../assets/icons/editor/emoji.svg"),
        "icons/editor/flip.svg" => include_bytes!("../assets/icons/editor/flip.svg"),
        "icons/editor/keyboard.svg" => include_bytes!("../assets/icons/editor/keyboard.svg"),
        "icons/editor/paint.svg" => include_bytes!("../assets/icons/editor/paint.svg"),
        "icons/editor/ratio.svg" => include_bytes!("../assets/icons/editor/ratio.svg"),
        "icons/editor/redo.svg" => include_bytes!("../assets/icons/editor/redo.svg"),
        "icons/editor/rotate.svg" => include_bytes!("../assets/icons/editor/rotate.svg"),
        "icons/editor/shape_arrow.svg" => include_bytes!("../assets/icons/editor/shape_arrow.svg"),
        "icons/editor/shape_bubble.svg" => {
            include_bytes!("../assets/icons/editor/shape_bubble.svg")
        }
        "icons/editor/shape_bubble_fill.svg" => {
            include_bytes!("../assets/icons/editor/shape_bubble_fill.svg")
        }
        "icons/editor/shape_circle.svg" => {
            include_bytes!("../assets/icons/editor/shape_circle.svg")
        }
        "icons/editor/shape_circle_fill.svg" => {
            include_bytes!("../assets/icons/editor/shape_circle_fill.svg")
        }
        "icons/editor/shape_rectangle.svg" => {
            include_bytes!("../assets/icons/editor/shape_rectangle.svg")
        }
        "icons/editor/shape_rectangle_fill.svg" => {
            include_bytes!("../assets/icons/editor/shape_rectangle_fill.svg")
        }
        "icons/editor/shape_star.svg" => include_bytes!("../assets/icons/editor/shape_star.svg"),
        "icons/editor/shape_star_fill.svg" => {
            include_bytes!("../assets/icons/editor/shape_star_fill.svg")
        }
        "icons/editor/shapes.svg" => include_bytes!("../assets/icons/editor/shapes.svg"),
        "icons/editor/stickers.svg" => include_bytes!("../assets/icons/editor/stickers.svg"),
        "icons/editor/undo.svg" => include_bytes!("../assets/icons/editor/undo.svg"),
        _ => return None,
    };
    Some(bytes)
}

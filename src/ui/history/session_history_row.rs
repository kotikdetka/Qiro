//! Methods moved out of `history.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::widget_bubble::{time_over_widget, widget_width};
use qiro::lang::{keys, tr};

pub(in crate::ui) fn session_history_row(
    message: &HistoryMessage,
    files: &qiro::state::FileMap,
    downloading: &qiro::state::DownloadIntents,
    media_roots: &[PathBuf],
    // kit Phase 4: per-row chrome (sender header / outbox receipt /
    // avatar) computed at row-build time so the virtualized row doesn't
    // carry the chat.
    sender: Option<SenderLabel>,
    // The Premium status or star after the sender's name.
    sender_status: Option<AnyElement>,
    receipt: OutboxReceiptView,
    sender_avatar: Option<SenderAvatar>,
    reply_header: Option<qiro::state::ReplyHeader>,
    forward_header: Option<qiro::state::ForwardHeader>,
    via_bot: Option<String>,
    ephemeral: Option<String>,
    // Seek-bar view for audio/voice rows (`None` for other content).
    seek_bar: Option<SeekBarView>,
    animation_playing: bool,
    gif_play: Option<crate::ui::gif_clip::GifPlay>,
    sticker_frame: Option<super::super::sticker_player::StickerView>,
    // A dice's animated layers, bottom first (`DiceStickers::layers`;
    // empty for other rows).
    dice_layers: Vec<Option<super::super::sticker_player::StickerView>>,
    // The symbol over a collectible gift card's backdrop.
    gift_symbol: Option<std::sync::Arc<RenderImage>>,
    // Decoded animations of the message's custom emoji (by custom emoji id).
    animated_emoji: HashMap<i64, super::super::sticker_player::StickerView>,
    // The row's clip playing inline (muted autoplay), if any.
    inline: Option<super::super::inline_video::InlineFrame>,
    // A widget message's card (`QiroApp::widget_bubble`).
    widget: Option<crate::ui::widget_bubble::WidgetCard>,
    revealed: &crate::ui::message_text::revealed::Revealed,
    // Phase B4: whether the row's chat is a secret chat — selects the
    // "Self-destruct" vs "Auto-delete" service-row wording.
    _is_secret: bool,
    // The fact-check block under the message is expanded (`message_ui`).
    fact_check_expanded: bool,
    // Phase C2i: session for `messageCall` peer resolution ("Call
    // again" only for 1:1 chats).
    session: Option<&Session>,
    // Settings → Appearance: font size + bubble/plain style.
    look: BubbleLook,
    corner: CornerActions,
    reveal: Option<crate::ui::text_reveal::TextReveal>, // `bot_stream`
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    // Stickers, dice, round video messages and emoji-only messages (the ones
    // drawn big) stand on their own, without a bubble, as in Telegram
    // Desktop. Their time then sits on the chat background, so it takes
    // the theme's text color instead of the bubble's.
    let emoji_media = super::super::animated_emoji::message_emoji_media(message, session);
    let emoji_only = emoji_media.is_some();
    let stands_alone = emoji_only
        || matches!(
            message.content,
            MessageContent::Sticker(_) | MessageContent::VideoNote(_) | MessageContent::Dice(_)
        );
    let look = if stands_alone {
        BubbleLook {
            plain: true,
            text: cx.theme().foreground,
            ..look
        }
    } else {
        look
    };
    // Service actions (members, pins, gifts, topics…), timer changes and
    // screenshots: Telegram Desktop's wording as a centered pill — no
    // bubble, no reply/react/edit/delete controls.
    // The wide layout centres service messages in its column
    // (`Service::countGeometry`).
    let wide = look.wide;
    if super::super::service_row::is_service_row(&message.content) {
        return super::super::chat_wide_ui::wide_column(
            wide,
            super::super::service_row::service_message_row(
                message,
                session,
                files,
                media_roots,
                sticker_frame,
                gift_symbol,
                cx,
            ),
        );
    }
    // Community service rows (`messageChatAddedToCommunity` and kin).
    if let Some(text) =
        super::community_rows::community_service_text(message, session, sender.as_ref())
    {
        return super::super::chat_wide_ui::wide_column(
            wide,
            service_pill(("community-service-row", message.id.0 as u64), text, cx),
        );
    }
    // Phase C2f: `messageGroupCall` invitation service row (schema
    // 1.8.67, line 5288) — incoming and pending: Accept / Decline.
    if let MessageContent::GroupCallInvitation {
        is_active,
        was_missed,
        ..
    } = &message.content
    {
        return super::super::chat_wide_ui::wide_column(
            wide,
            QiroApp::group_call_invitation_row(message, *is_active, *was_missed, session, cx),
        );
    }
    let on_fill = message.is_outgoing && !look.plain;
    // A round video lays its time, header and buttons out itself
    // (`round_row`); its header stands on a service plate.
    let is_round = matches!(message.content, MessageContent::VideoNote(_));
    let round_comments = comments_info(message, session).filter(|_| is_round);
    let mut header = row_header(
        message,
        reply_header,
        forward_header,
        via_bot,
        ephemeral,
        on_fill || (is_round && cx.theme().mode.is_dark()),
        session,
        files,
        media_roots,
        cx,
    );
    // How wide the bubble may get in this history (`BubbleRoom`), and its
    // picture: edge to edge when it leads the bubble, inside the
    // padding under a header.
    let room = bubble_width::BubbleRoom::new(look.history, sender_avatar.is_some(), look.plain);
    // Qiro: a photo, video or GIF runs to the bubble's edges under a
    // reply or forward header too; only the header keeps its padding.
    let bleeds = leads_with_media(effective_content(
        &message.content,
        message.ephemeral.as_ref(),
    )) && !matches!(message.content, MessageContent::Widget(_));
    let media_max = room.media(header.is_none() || bleeds);
    let header_free = header.is_none();
    let chat_id = message.chat_id;
    let message_id = message.id;
    let (corner, has_share) = corner_with_share(corner, message, session);
    let mut more_btn = corner.mount(|| {
        // Comments take the share button's place beside a round video.
        if round_comments.is_some() {
            return message_actions_button(chat_id, message_id, cx);
        }
        message_corner_actions(chat_id, message_id, message, session, cx)
    });
    let footer_meta = row_footer_meta(message, receipt, session, files, media_roots);
    let signature = footer_meta.signature.clone();
    // Telegram Desktop widens a picture to its caption's longest line (the
    // time's skip block included when the caption ends the bubble).
    let info_width = footer_meta.reserve(footer_reserve(message.is_outgoing));
    // A file, song or voice message with nothing under its status line has
    // the time on that line (`Document::countOptimalSize`).
    let time_on_status = message.ephemeral.is_none()
        && match &message.content {
            MessageContent::VoiceNote(note) => {
                note.caption.is_empty()
                    && !transcription_shown(&note.transcription)
                    && seek_bar.as_ref().is_some_and(|bar| bar.error.is_none())
            }
            // The playing song's line is under its status.
            MessageContent::Audio(audio) => {
                audio.caption.is_empty()
                    && seek_bar
                        .as_ref()
                        .is_some_and(|bar| bar.error.is_none() && bar.slider.is_none())
            }
            MessageContent::Document(doc) => {
                doc.caption.is_empty() && !qiro::media_viewer::shows_as_photo(doc)
            }
            _ => false,
        };
    let file_room = if time_on_status {
        room.with_time(f32::from(info_width).ceil() as i32)
    } else {
        room
    };
    let mut reply_bar_el = (!is_round)
        .then(|| row_reply_bar(message, session, media_roots, cx))
        .flatten();
    let fast_buttons = session.is_some_and(|session| {
        session
            .fast_button_target(message.chat_id)
            .is_some_and(|target| {
                target.message_id == message.id && qiro::fast_buttons::is_enabled(target.bot_id)
            })
    });
    let mut keyboard = inline_keyboard(
        message,
        fast_buttons,
        session,
        media_roots,
        &animated_emoji,
        cx,
    );
    let has_caption = match &message.content {
        MessageContent::Photo(photo) => !photo.caption.is_empty(),
        MessageContent::Document(doc) => !doc.caption.is_empty(),
        MessageContent::Video(video) => !video.caption.is_empty(),
        MessageContent::Animation(animation) => !animation.caption.is_empty(),
        MessageContent::Widget(widget) => !widget.caption.is_empty(),
        _ => false,
    };
    // A picture, video or GIF with nothing else in its bubble stands on its
    // own, as in Telegram Desktop (`qiro::media_bubble`).
    // A widget keeps its bubble: the bubble's color is its page.
    let bubbleless = !look.plain
        && !matches!(message.content, MessageContent::Widget(_))
        && leads_with_media(effective_content(
            &message.content,
            message.ephemeral.as_ref(),
        ))
        && !qiro::media_bubble::MediaSurroundings {
            caption: has_caption,
            header: header.is_some(),
            sender_name: sender.is_some(),
            comments_bar: reply_bar_el.is_some(),
            keyboard: keyboard.is_some(),
            fact_check: message.extras.fact_check.is_some(),
            countdown: message.self_destruct_badge(unix_ms_now()).is_some()
                || message.auto_delete_chip(unix_ms_now()).is_some(),
        }
        .needs_bubble();
    let chip_row = message_reactions_row(
        message,
        if bubbleless {
            ChipPlace::Outside
        } else {
            ChipPlace::InBubble
        },
        session,
        files,
        media_roots,
        cx,
    );
    let has_chips = chip_row.is_some();
    let tail = bubble_width::caption_tail(message, reply_bar_el.is_some(), unix_ms_now());
    let caption_w = bubble_width::caption_width(
        cx,
        &message.content,
        look.font,
        bubble_width::caption_ends_bubble(tail).then_some(info_width),
    );
    let caption_w = caption_width_with_pill(caption_w, info_width);
    // A spoiler stays covered until clicked; once revealed, it renders as
    // the plain media it is.
    let reveal_key = super::super::spoiler_fx::media_key(message.chat_id, message.id);
    let media_revealed = revealed.spoiler_shown(&reveal_key);
    // Media corners follow the bubble (Telegram Desktop `BubbleRounding`): a
    // picture that leads the bubble takes its radius on the edges that are
    // free of the sender name, a caption above/below, badges or reactions.
    let corners = if bubbleless {
        MediaCorners::bare(
            cx,
            qiro::chat_wide::has_right_layout(message.is_outgoing, look.wide),
            look.joined_above,
        )
    } else {
        let media_led = (header.is_none() || bleeds)
            && leads_with_media(effective_content(
                &message.content,
                message.ephemeral.as_ref(),
            ));
        let caption_above = has_caption && caption_above_media(&message.content);
        let caption_below = has_caption && !caption_above;
        let badges = message.self_destruct_badge(unix_ms_now()).is_some()
            || message.auto_delete_chip(unix_ms_now()).is_some();
        MediaCorners::in_bubble(
            look.plain,
            media_led,
            sender.is_none() && header.is_none() && !caption_above,
            !caption_below && !badges && !has_chips,
        )
        .joined(
            qiro::chat_wide::has_right_layout(message.is_outgoing, look.wide),
            look.joined_above,
            look.joined_below,
        )
    };
    let covered_content = effective_content(&message.content, message.ephemeral.as_ref());
    // A revealed spoiler is plain media from here on: it shows, opens and
    // plays like any other.
    let unveiled = media_revealed
        .then(|| qiro::media_spoiler::unveiled(covered_content))
        .flatten();
    let content = unveiled.as_ref().unwrap_or(covered_content);
    let (frame_w, frame_h) = single_media_frame(content, caption_w, media_max).unwrap_or_default();
    let extra_media = match content {
        content if qiro::media_spoiler::has_media_spoiler(content) => Some(spoiler_cover(
            message.id.0 as u64,
            message.chat_id,
            message.id,
            content,
            files,
            downloading,
            (frame_w, frame_h),
            corners,
            cx,
        )),
        MessageContent::Photo(photo) => {
            Some(photo_attachment(
                message.id.0 as u64,
                photo,
                files,
                downloading,
                media_roots,
                None,
                Some((message.chat_id, message.id)),
                corners,
                caption_w,
                media_max,
                cx,
            ))
        }
        MessageContent::Document(doc) if qiro::media_viewer::shows_as_photo(doc) => {
            let gif = gif_play.filter(|_| animation_playing);
            Some(picture_file_attachment(message.id.0 as u64, doc, files, downloading, media_roots, (message.chat_id, message.id), (frame_w, frame_h), corners, gif, cx))
        }
        MessageContent::Document(doc) => Some(document_chip(
            message.id.0 as u64,
            doc,
            message.is_outgoing,
            files,
            downloading,
            session.map(|s| &s.media.folder_saves),
            media_roots,
            // The pause toggle is for user-initiated (listed) downloads.
            session
                .filter(|s| s.media.downloads.is_user(doc.file_id.0))
                .map(|s| s.media.downloads.is_paused(doc.file_id.0)),
            DocOrigin::Message(message.chat_id, message.id),
            file_room,
            cx,
        )),
        MessageContent::Sticker(sticker) => Some(crate::ui::send_fly::wrap(
            message,
            sticker,
            crate::ui::premium_sticker_effect::wrap(
                message.id.0 as u64,
                sticker,
                message.pending(),
                message.chat_id.0,
                message.id.0,
                // The effect plays toward the side the sticker faces.
                qiro::chat_wide::has_right_layout(message.is_outgoing, look.wide),
                sticker_attachment(
                    message.id.0 as u64,
                    sticker,
                    files,
                    downloading,
                    media_roots,
                    sticker_frame.clone(),
                    session.and_then(|s| s.stickers.outlines.get(sticker.file_id)),
                    cx,
                ),
                cx,
            ),
        )),
        // Voice and audio rows always get a seek view above.
        MessageContent::VoiceNote(note) => seek_bar.as_ref().map(|seek_bar| {
            voice_note_row(
                message.chat_id,
                message.id,
                message.is_outgoing,
                note,
                files,
                downloading,
                seek_bar,
                room,
                f32::from(info_width).ceil() as i32,
                true,
                cx,
            )
        }),
        MessageContent::Audio(audio) => seek_bar.as_ref().map(|seek_bar| {
            audio_row(
                (message.chat_id, message.id, message.is_outgoing),
                audio,
                files,
                downloading,
                media_roots,
                seek_bar,
                file_room,
                cx,
            )
        }),
        MessageContent::Animation(animation) => Some(animation_attachment(
            message.id,
            animation,
            files,
            downloading,
            media_roots,
            animation_playing,
            gif_play,
            inline,
            None,
            Some((message.chat_id, message.id)),
            corners,
            caption_w,
            media_max,
            cx,
        )),
        MessageContent::Video(video) => Some(video_attachment(
            message.id,
            video,
            files,
            downloading,
            media_roots,
            inline,
            None,
            Some((message.chat_id, message.id)),
            corners,
            caption_w,
            media_max,
            cx,
        )),
        MessageContent::VideoNote(note) => {
            let circle = video_note_circle(
                chat_id,
                message_id,
                message.is_outgoing,
                note,
                files,
                downloading,
                media_roots,
                inline,
                cx,
            );
            let around = super::round_row::RoundSurroundings {
                header: header.take(),
                footer: footer_meta.clone(),
                comments: round_comments,
                share: more_btn.take_if(|_| has_share && round_comments.is_none()),
                transcription: &note.transcription,
                secret: note.is_secret,
                right: qiro::chat_wide::has_right_layout(message.is_outgoing, look.wide),
                room,
            };
            Some(super::round_row::round_row(chat_id, message_id, circle, around, cx))
        }
        MessageContent::Poll(poll) => Some(poll_row(
            message,
            poll,
            (files, media_roots, session),
            room,
            super::super::message_poll::PollInk::new(on_fill, &look, cx),
            cx,
        )),
        // B15: checklist card (tasks, done marks, completer names).
        MessageContent::Checklist(checklist) => Some(checklist_body(
            message.chat_id,
            message.id,
            &checklist.list,
            session,
            cx,
        )),
        // Slice P1: invoice card + payment receipt rows.
        MessageContent::Invoice(invoice) => {
            Some(invoice_body(message.chat_id, message.id, invoice, cx))
        }
        MessageContent::PaymentSuccessful(success) => Some(payment_success_row(success)),
        MessageContent::PaymentReceived(received) => Some(payment_received_row(received)),
        MessageContent::Location(location) => Some(location_row(
            message.id.0 as u64,
            &location.location,
            location.live.as_ref(),
            location
                .live
                .is_some_and(|live| {
                    live.can_stop_at(message.is_outgoing, qiro::local_time::now_unix())
                })
                .then_some((message.chat_id, message.id)),
            map_tile_path(session, &location.location, files, media_roots),
            cx,
        )),
        MessageContent::Venue(venue) => Some(venue_row(
            message.id.0 as u64,
            venue,
            map_tile_path(session, &venue.location, files, media_roots),
            cx,
        )),
        MessageContent::Contact(contact) => Some(contact_row(
            message.id.0 as u64,
            contact,
            ContactCardState::of(contact.user_id, session),
            session
                .and_then(|s| s.user_photo_path(contact.user_id))
                .and_then(|path| sandboxed_display_path(path, media_roots)),
            room,
            cx,
        )),
        MessageContent::Dice(dice) => Some(dice_row(
            message.id.0 as u64,
            dice,
            files,
            media_roots,
            dice_layers,
        )),
        // Locked paid media and forwarded stories are bubble cards.
        MessageContent::Action(_) => action_card(message, session, files, downloading, media_roots, media_max, cx),
        MessageContent::Text(_)
        | MessageContent::RichMessage(_)
        | MessageContent::Game(_)
        | MessageContent::GroupCallInvitation { .. }
        | MessageContent::Call { .. }
        | MessageContent::ChatTtlChanged { .. }
        | MessageContent::ScreenshotTaken
        // Slice C2k: community service rows render no extra media.
        | MessageContent::ChatAddedToCommunity { .. }
        | MessageContent::ChatRemovedFromCommunity
        // Slice G9: the join-from-community service row renders no extra
        // media either (the name ships in the centered row text).
        | MessageContent::ChatJoinFromCommunity { .. } => None,
        MessageContent::Widget(_) => widget.map(|card| card.build(corners)),
        MessageContent::Unsupported { .. } => Some(
            div().id(("unsupported-update-card", message.id.0 as u64))
                .flex().flex_col().gap_2().p_3()
                .child(div().id(("unsupported-message-label", message.id.0 as u64))
                    .role(Role::Label)
                    .aria_label(tr(keys::Q_CHAT_QIRO_CANNOT_DISPLAY_THIS_MESSAGE))
                    .child(tr(keys::Q_CHAT_QIRO_CANNOT_DISPLAY_THIS_MESSAGE)))
                .child(Button::new(("unsupported-update", message.id.0 as u64))
                    .label(tr(keys::Q_CHAT_GET_LATEST_QIRO))
                    .on_click(cx.listener(|this, _, _, cx| this.open_link(qiro::updater::RELEASES_URL, cx))))
                .into_any_element(),
        ),
    };
    // Self-destruct badge: counts down locally against `unix_ms_now()` on
    // the 1-second tick (`ensure_self_destruct_tick`); TDLib deletes the
    // row when the timer fires.
    let outgoing = message.is_outgoing;
    let self_destruct_badge = message.self_destruct_badge(unix_ms_now()).map(|label| {
        div()
            .id(("self-destruct-badge", message.id.0 as u64))
            .mt_1()
            .text_xs()
            // Outgoing bubbles are accent-filled: inherit their text
            // color like the time footer instead of warning orange.
            .map(|this| {
                if outgoing {
                    this.opacity(0.8)
                } else {
                    this.text_color(warning_text())
                }
            })
            .child(label)
    });
    // Phase B4: auto-delete countdown chip (`message.auto_delete_in`,
    // schema 1.8.67 line 3148) — "🗑 59m left", decaying on the same
    // 1-second tick as the self-destruct badge.
    let auto_delete_chip = message.auto_delete_chip(unix_ms_now()).map(|label| {
        div()
            .id(("auto-delete-chip", message.id.0 as u64))
            .mt_1()
            .text_xs()
            // Outgoing bubbles are accent-filled: inherit their text
            // color like the time footer instead of warning orange.
            .map(|this| {
                if outgoing {
                    this.opacity(0.8)
                } else {
                    this.text_color(warning_text())
                }
            })
            .child(label)
    });
    // A time footer exists and nothing renders after the body/caption: the
    // footer can share its last line instead of taking a row of its own.
    let fact_check = super::fact_check_block::fact_check_block(
        message,
        fact_check_expanded,
        revealed,
        look.font,
        session,
        cx,
    );
    let tail_empty = fact_check.is_none()
        && self_destruct_badge.is_none()
        && auto_delete_chip.is_none()
        && signature.is_none()
        && chip_row.is_none();
    // A message ending in a right-to-left line takes its time on a line of
    // its own (Telegram Desktop): that line ends at the bubble's left.
    let ends_rtl = match effective_content(&message.content, message.ephemeral.as_ref()) {
        MessageContent::Text(text) => qiro::text::last_line_is_rtl(&text.text),
        MessageContent::Photo(photo) => qiro::text::last_line_is_rtl(&photo.caption),
        MessageContent::Document(doc) => qiro::text::last_line_is_rtl(&doc.caption),
        MessageContent::Animation(animation) => qiro::text::last_line_is_rtl(&animation.caption),
        MessageContent::Video(video) => qiro::text::last_line_is_rtl(&video.caption),
        MessageContent::VoiceNote(note) => qiro::text::last_line_is_rtl(&note.caption),
        MessageContent::Audio(audio) => qiro::text::last_line_is_rtl(&audio.caption),
        MessageContent::Widget(widget) => qiro::text::last_line_is_rtl(&widget.caption),
        _ => false,
    };
    let reserve_footer = tail_empty && message.date > 0 && !ends_rtl;
    // M2: ephemeral content replaces the regular content for rendering
    // (bot-built flows show the ephemeral variant to the current user).
    // A lone animated emoji or big custom emoji: stickers, not text.
    let emoji_block = super::super::animated_emoji::message_block(
        message,
        emoji_media.as_ref(),
        sticker_frame.as_ref(),
        &animated_emoji,
        files,
        media_roots,
        session,
        room,
        cx,
    );
    let text_body = match effective_content(&message.content, message.ephemeral.as_ref()) {
        MessageContent::Text(_) if emoji_block.is_some() => None,
        MessageContent::Text(text) => Some(message_text_block(
            (message.chat_id.0, message.id.0 as u64),
            text,
            files,
            downloading,
            media_roots,
            session
                .as_ref()
                .map(|s| &s.stickers.emoji.custom_emoji_stickers),
            &animated_emoji,
            revealed,
            // Settings → Appearance: message font size.
            look.font,
            session.is_none_or(|s| s.settings.media_prefs.big_emoji),
            reserve_footer.then(|| footer_meta.reserve(footer_reserve(message.is_outgoing))),
            room,
            reveal,
            cx,
        )),
        // Slice bots-games: the game card is the message's primary
        // content (thumbnail/title/text/description + Play/Scores).
        MessageContent::Game(game) => Some(game_card(
            message.chat_id,
            message.id,
            game,
            session,
            files,
            downloading,
            media_roots,
            revealed,
            look.font,
            // The game card's padding and border.
            room.media(false) - bubble_width::PADDED_CHROME,
            cx,
        )),
        // `HistoryView::Call`: a card in an ordinary bubble.
        MessageContent::Call {
            is_video,
            discard_reason,
            duration,
        } => Some(call_card(
            message.id,
            message.is_outgoing,
            *is_video,
            discard_reason,
            *duration,
            message.date,
            super::super::calls::call_message_peer(session, message.chat_id).map(|(id, _)| id),
            look.plain,
            cx,
        )),
        _ => None,
    };
    // MED4: caption element + position (`show_caption_above_media`,
    // schema 1.8.67 lines 6117/6128). Above → bubble body; below →
    // inside `extra` right after the media (the previous code always
    // rendered the caption above the media).
    let caption_above_el: Option<AnyElement>;
    let caption_below_el: Option<AnyElement>;
    let caption_reserved: bool;
    {
        let caption = Some(bubble_width::caption_parts(&message.content))
            .filter(|(caption, _)| !caption.is_empty());
        let below = !caption_above_media(&message.content);
        let el = caption.map(|(caption_text, caption_entities)| {
            rich_text_reserving(
                caption_text,
                caption_entities,
                (message.chat_id.0, message.id.0 as u64),
                true,
                revealed,
                // Settings → Appearance: caption follows the message font size.
                look.font,
                &super::super::message_text::message_emoji_paths(
                    caption_entities,
                    session.map(|s| &s.stickers.emoji.custom_emoji_stickers),
                    files,
                    media_roots,
                ),
                &animated_emoji,
                (below && reserve_footer)
                    .then(|| footer_meta.reserve(footer_reserve(message.is_outgoing))),
                cx,
            )
        });
        caption_reserved = below && reserve_footer && el.is_some();
        if caption_above_media(&message.content) {
            caption_above_el = el;
            caption_below_el = None;
        } else {
            caption_above_el = None;
            caption_below_el = el;
        }
    }
    // A just-revealed spoiler: its cover fades out over the media.
    let cover_fade = super::super::spoiler_fx::media_cover(covered_content, reveal_key, revealed);
    let extra_media = match (extra_media, cover_fade) {
        (Some(media), Some(super::super::spoiler_fx::MediaCover::Fading(opacity))) => {
            // Built outside the animation layer: the cover fades under an
            // opacity the layer can't apply, so the slice draws its specks.
            let cover = super::super::anim_layer::with_layer(None, || {
                spoiler_cover(
                    message.id.0 as u64,
                    message.chat_id,
                    message.id,
                    covered_content,
                    files,
                    downloading,
                    (frame_w, frame_h),
                    corners,
                    cx,
                )
            });
            Some(fading_spoiler(media, cover, opacity))
        }
        (media, _) => media,
    };
    let extra_media = extra_media.or(emoji_block);
    // Photo/GIF/video bubbles without a reply or forward header: the
    // picture sits on a thin inset and a caption gets its own padding.
    let media_led = (header.is_none() || bleeds)
        && extra_media.is_some()
        && leads_with_media(effective_content(
            &message.content,
            message.ephemeral.as_ref(),
        ));
    // Media with nothing under it shows its time on the picture.
    // Bubble-less media keeps it there even with reactions under it.
    // Views and a signature ride on the pill with the time.
    let ends_with_media = caption_below_el.is_none()
        && fact_check.is_none()
        && self_destruct_badge.is_none()
        && auto_delete_chip.is_none()
        && !has_chips
        && message.date > 0;
    let footer_overlay = media_led
        && match &message.content {
            MessageContent::Widget(_) => time_over_widget(message, reply_bar_el.is_some()),
            _ => {
                caption_below_el.is_none()
                    && ((ends_with_media && reply_bar_el.is_none())
                        || (bubbleless && message.date > 0))
            }
        };
    // Media under a reply or forward header, and media over the comments
    // bar, show their time on the picture too, not on a line of its own.
    let media_tail = !bubbleless
        && (reply_bar_el.is_some() || (!media_led && header.is_some()))
        && extra_media.is_some()
        && !matches!(message.content, MessageContent::Widget(_))
        && leads_with_media(effective_content(
            &message.content,
            message.ephemeral.as_ref(),
        ))
        && ends_with_media;
    let caption_below_el = caption_below_el.map(|caption| {
        if media_led {
            div().px_3().py_1().child(caption).into_any_element()
        } else {
            caption
        }
    });
    let extra_media = extra_media.map(|media| {
        crate::ui::forward_drag_source::media_block(session, message, media, media_led)
    });
    let footer_meta = footer_meta.on_picture(footer_overlay || media_tail || bubbleless);
    // Bubble-less media carries its time itself, so reactions under it
    // don't push the pill off the picture.
    let extra_media = extra_media.map(|media| {
        if !bubbleless && !media_tail {
            return media;
        }
        let pill = (footer_overlay || media_tail)
            .then(|| message_footer_meta(&footer_meta))
            .flatten()
            .map(|footer| {
                let meta = footer_meta.mirrored();
                crate::ui::synthetic::media_footer_pill(
                    footer,
                    Some(std::rc::Rc::new(move || message_footer_meta(&meta))),
                )
            });
        div()
            .relative()
            .group(crate::ui::synthetic::MEDIA_TIME_GROUP)
            .child(media)
            .children(pill)
            .into_any_element()
    });
    // mokaGram: the time rides on the reactions' line, not under it.
    let chips_carry_time = has_chips && !is_round && !bubbleless && !media_tail;
    let chip_row = chip_row.map(|chips| {
        let chips = chips.when(
            media_led && !bubbleless,
            super::reaction_chip_row::under_media,
        );
        match message_footer_meta(&footer_meta).filter(|_| chips_carry_time) {
            Some(footer) => div()
                .flex()
                .items_end()
                .gap_2()
                .child(chips.flex_1().min_w_0())
                .child(crate::ui::synthetic::time_corner(
                    footer, media_led, look.plain,
                ))
                .into_any_element(),
            None => chips.into_any_element(),
        }
    });
    let extra_media_present = extra_media.is_some();
    let extra_is_empty = extra_media.is_none() && caption_below_el.is_none() && tail_empty;
    #[allow(clippy::some_filter)]
    let extra = Some(
        div()
            .id(("bubble-extra", message.id.0 as u64))
            .flex()
            .flex_col()
            .when_some(extra_media, |this, media| this.child(media))
            // MED4: caption below the media.
            .when_some(caption_below_el, |this, el| this.child(el))
            .when_some(fact_check, |this, block| this.child(block))
            .when_some(self_destruct_badge, |this, badge| {
                this.child(badge.when(media_led, |badge| badge.px_3()))
            })
            .when_some(auto_delete_chip, |this, chip| {
                this.child(chip.when(media_led, |chip| chip.px_3()))
            })
            .when_some(chip_row, |this, chips| this.child(chips))
            .into_any_element(),
    )
    .filter(|_| !extra_is_empty);
    // kit Phase 4: the shared kit-shell chrome, built fresh per divergent
    // branch below (`MessageChrome` isn't `Clone` — it holds elements).
    // The text body reserved trailing footer space (mirrors the condition
    // in `message_text_block`: a link card below the text ends the bubble).
    let text_reserved = reserve_footer
        && matches!(
            effective_content(&message.content, message.ephemeral.as_ref()),
            MessageContent::Text(text)
                if !text.link_preview.as_ref().is_some_and(|preview| {
                    !preview.show_above_text && preview.has_card()
                })
        );
    // The leading picture / video / GIF decides the bubble's width.
    let media_width = (extra_media_present && !emoji_only)
        .then(|| {
            single_media_width(
                effective_content(&message.content, message.ephemeral.as_ref()),
                caption_w,
                media_max,
            )
        })
        .flatten()
        // A widget is as wide as its card.
        .or_else(|| widget_width(content, room, header_free).filter(|_| extra_media_present));
    let max_width = bubble_width::message_width_limit(cx, content, look.font, look.plain);
    let mut avatar_link = avatar_link(&sender_avatar, message, cx);
    let mut sender_status = sender_status;
    let (mut sender_click, mut sender_after) = sender_links(message, sender.as_ref(), on_fill, cx);
    let mut chrome = |footer_inline: bool| {
        let mut chrome = message_chrome(
            sender.clone(),
            receipt,
            sender_avatar.clone(),
            message.date,
            message.send,
        );
        // A spacer (no link) keeps its slot: taking it would drop the gutter.
        if let Some(link) = avatar_link.take()
            && let Some(avatar) = chrome.avatar.take()
        {
            chrome.avatar = Some(link.wrap(avatar));
        }
        chrome.sender_status = sender_status.take();
        chrome.sender_click = sender_click.take();
        chrome.sender_after = std::mem::take(&mut sender_after);
        chrome.footer = message_footer_meta(&footer_meta);
        if is_round || bubbleless || media_tail || chips_carry_time {
            // The media (or the reactions' line) carries the time.
            chrome.footer = None;
        }
        chrome.footer_inline = footer_inline;
        chrome.footer_overlay = footer_overlay;
        if footer_overlay && chrome.footer.is_some() {
            let meta = footer_meta.mirrored();
            chrome.footer_rebuild = Some(std::rc::Rc::new(move || message_footer_meta(&meta)));
        }
        chrome.media_led = media_led;
        chrome.bubbleless = bubbleless;
        chrome.ends_bare = stands_alone || (bubbleless && has_chips);
        chrome.media_width = media_width;
        chrome.max_width = max_width;
        chrome.actions = more_btn.take();
        chrome.bottom_bar = reply_bar_el.take();
        chrome.below = keyboard.take();
        chrome
    };
    // M2: `messageRichMessage` (schema 1.8.67, line 5143) renders its
    // `pageBlock*` list as a block stack; ephemeral content wins here too.
    let rich_body = match effective_content(&message.content, message.ephemeral.as_ref()) {
        MessageContent::RichMessage(rich) => Some(message_rich_block(
            rich,
            &super::super::message_text::RichLook {
                msg_key: (message.chat_id.0, message.id.0 as u64),
                chat_id: message.chat_id,
                message_id: message.id,
                revealed,
                font: look.font,
                emoji: &super::super::message_text::rich_emoji(&rich.blocks, session, media_roots),
                layered: &animated_emoji,
                session,
                media_roots,
                outgoing: message.is_outgoing,
                room,
                track: seek_bar.as_ref(),
                inset: 0,
            },
            session.is_some_and(|s| s.full_rich_loading(message.chat_id, message.id)),
            cx,
        )),
        _ => None,
    };
    if let Some(rich_body) = rich_body {
        return session_bubble_rich(
            message.chat_id,
            message.id.0 as u64,
            chrome(false),
            message.is_outgoing,
            rich_body,
            extra,
            header,
            // Settings → Appearance: font size + bubble/plain style.
            look,
        );
    }
    if let Some(text_body) = text_body {
        return session_bubble_rich(
            message.chat_id,
            message.id.0 as u64,
            chrome(
                (text_reserved || matches!(content, MessageContent::Call { .. })) && extra_is_empty,
            ),
            message.is_outgoing,
            text_body,
            extra,
            header,
            // Settings → Appearance: font size + bubble/plain style.
            look,
        );
    }
    // MED4: caption above the media → bubble body. Caption below the
    // media already rides inside `extra` (after the media), so it falls
    // through to the quoted fallback with an empty body.
    if let Some(caption_el) = caption_above_el {
        return session_bubble_rich(
            message.chat_id,
            message.id.0 as u64,
            chrome(false),
            message.is_outgoing,
            caption_el,
            extra,
            header,
            // Settings → Appearance: font size + bubble/plain style.
            look,
        );
    }
    session_bubble_quoted(
        message.chat_id,
        message.id.0 as u64,
        chrome(caption_reserved || (time_on_status && reserve_footer)),
        String::new(),
        message.is_outgoing,
        extra,
        header,
        // Settings → Appearance: font size + bubble/plain style.
        look,
    )
}

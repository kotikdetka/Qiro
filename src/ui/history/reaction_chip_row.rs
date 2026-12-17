//! The row of reaction chips (or Saved Messages tags) under a message.

use super::*;
use qiro::lang::{keys, tr_with};
use qiro::telegram::envelope::MessageReaction;

/// Whether `message` shows reaction chips (or a paid reaction).
fn has_reactions(message: &HistoryMessage) -> bool {
    !message.reaction_chips().is_empty() || message.paid_reaction().is_some()
}

/// The album item whose reactions show under the album. Telegram Desktop
/// draws the reactions of the group's first item (`GroupedMedia` lives on
/// `group->items.front()`); other apps can react to any item, so the first
/// item that has reactions wins.
pub(super) fn album_reactions_owner<'a>(
    messages: &[&'a HistoryMessage],
) -> Option<&'a HistoryMessage> {
    messages
        .iter()
        .copied()
        .find(|message| has_reactions(message))
}

/// Reactions under edge-to-edge media inside a bubble (a photo, an
/// album): the caption's side inset and tdesktop's `msgPadding.bottom`
/// below, so they sit off the picture and the bubble's edge. Outside a
/// bubble they stay flush with the media.
pub(in crate::ui) fn under_media(chips: Stateful<Div>) -> Stateful<Div> {
    chips.px_2().pb_2()
}

/// Where a reaction row stands.
#[derive(Clone, Copy)]
pub(in crate::ui) enum ChipPlace<'a> {
    /// Inside the bubble, closing it: the time rides on the row's line.
    InBubble(&'a super::super::message_text::FooterMeta),
    /// On the chat background, under bubble-less media or a service
    /// message: the chips take the service pill colors and the time stays
    /// elsewhere (tdesktop reactions without `Flag::InBubble`).
    Outside,
}

/// The reaction row under `message`, `None` when it has no reactions.
pub(in crate::ui) fn message_reactions_row(
    message: &HistoryMessage,
    place: ChipPlace,
    session: Option<&Session>,
    files: &qiro::state::FileMap,
    media_roots: &[PathBuf],
    cx: &mut Context<QiroApp>,
) -> Option<Stateful<Div>> {
    if !has_reactions(message) {
        return None;
    }
    let chips = message.reaction_chips();
    // Telegram Desktop shows who reacted (small avatars) instead of a
    // count when there are at most three known reactors, outside channels.
    let in_channel = session
        .and_then(|s| s.chats.get(&message.chat_id.0))
        .is_some_and(|chat| {
            matches!(
                chat.kind,
                qiro::telegram::envelope::ChatKind::Supergroup {
                    is_channel: true,
                    ..
                }
            )
        });
    let reactions = message
        .interaction_info
        .as_ref()
        .and_then(|info| info.reactions.as_ref());
    // Saved Messages reactions are tags: Telegram Desktop shows just the
    // tag's emoji, without a count or who reacted.
    let are_tags = reactions.is_some_and(|reactions| reactions.are_tags);
    let can_list_reactors = reactions.is_some_and(|reactions| reactions.can_get_added_reactions);
    Some(reaction_chip_row(
        message,
        &chips,
        are_tags,
        can_list_reactors,
        in_channel,
        session,
        files,
        media_roots,
        place,
        cx,
    ))
}

#[allow(clippy::too_many_arguments)]
fn reaction_chip_row(
    message: &HistoryMessage,
    chips: &[&MessageReaction],
    are_tags: bool,
    can_list_reactors: bool,
    in_channel: bool,
    session: Option<&Session>,
    files: &qiro::state::FileMap,
    media_roots: &[PathBuf],
    place: ChipPlace,
    cx: &mut Context<QiroApp>,
) -> Stateful<Div> {
    let outside = matches!(place, ChipPlace::Outside);
    let outside_bg = super::super::chat_palette::service_bg(cx.theme().secondary.opacity(0.85));
    // Qiro (history_view_reactions.cpp:39): in a bubble the chip is
    // the accent at 12% (18% in your own message), with no outline.
    let unchosen_bg = if outside {
        outside_bg
    } else {
        let mut tint: Hsla = accent().into();
        tint.a = if message.is_outgoing { 0.18 } else { 0.12 };
        tint
    };
    let message_id = message.id;
    let chat_id = message.chat_id;
    let mut row = div()
        .id(("reaction-chips", message_id.0 as u64))
        .debug_selector(move || format!("reaction-chips-{}", message_id.0))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .mt_1();
    // The Star reaction leads the row (tdesktop sorts it first).
    if let Some(paid) =
        super::super::paid_reaction_chip::row_paid_reaction(message, session, !chips.is_empty())
    {
        row = row.child(super::super::paid_reaction_chip::paid_reaction_chip(
            message, &paid, cx,
        ));
    }
    for (index, chip) in chips.iter().enumerate() {
        let Some(choice) = qiro::state::ReactionChoice::from_type(&chip.reaction_type) else {
            continue;
        };
        let count = chip.total_count;
        let chosen = chip.is_chosen;
        // TDLib can leave `recent_sender_ids` empty for a lone reaction;
        // then the one reactor is still known: you, or the private chat's peer.
        let lone = (chip.recent_senders.is_empty() && count == 1)
            .then(|| lone_reactor(message, chosen, session))
            .flatten();
        let senders: Vec<qiro::telegram::envelope::MessageSender> = match lone {
            Some(sender) => vec![sender],
            None => chip.recent_senders.clone(),
        };
        let reactors: Vec<(String, Option<PathBuf>)> =
            if !in_channel && count <= 3 && senders.len() == count as usize {
                senders
                    .iter()
                    .map(|sender| reactor_avatar(sender, session, media_roots))
                    .collect()
            } else {
                Default::default()
            };
        let glyph: AnyElement = match &choice {
            qiro::state::ReactionChoice::Emoji(emoji) => {
                let emoji = super::super::reactions::emoji_presentation(emoji);
                super::super::emoji_sprites::glyph(&emoji, px(super::super::reactions::CHIP_GLYPH))
                    .unwrap_or_else(|| div().child(emoji).into_any_element())
            }
            qiro::state::ReactionChoice::CustomEmoji(id) => {
                custom_emoji_chip_glyph(*id, session, files, media_roots)
            }
        };
        let label = match &choice {
            qiro::state::ReactionChoice::Emoji(emoji) => format!("{emoji} {count}"),
            qiro::state::ReactionChoice::CustomEmoji(_) => {
                tr_with(keys::Q_MEDIA_CUSTOM_EMOJI, &[("count", &count.to_string())])
            }
        };
        let tag_type = chip.reaction_type.clone();
        // Hover names who reacted; right-click opens the full list.
        let hover_text = (!are_tags).then(|| {
            let names: Vec<String> = chip
                .recent_senders
                .iter()
                .map(|sender| reactor_avatar(sender, session, media_roots).0)
                .collect();
            qiro::reaction_who::tooltip_text(&names, count)
        });
        let list_type = qiro::reaction_who::chip_opens_list(can_list_reactors, are_tags)
            .then(|| chip.reaction_type.clone());
        let chip_el = div()
            .id((
                "reaction-chip",
                (message_id.0 as u64)
                    .wrapping_mul(64)
                    .wrapping_add(index as u64),
            ))
            .when_some(hover_text.filter(|text| !text.is_empty()), |this, text| {
                this.tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(window, cx)
                })
            })
            .when_some(list_type, |this, reaction| {
                this.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_reactors_menu(
                            MessageMenuState {
                                chat_id,
                                message_id,
                                position: event.position,
                            },
                            reaction.clone(),
                            window,
                            cx,
                        );
                    }),
                )
            })
            .flex()
            .items_center()
            // chat.style reactionInline*: 22 high, padding 5/2/7/2,
            // 3 between the glyph and the count, semibold 12.
            // With userpics: 1 around them instead (reactionInlineUserpicsPadding).
            .gap(px(if reactors.is_empty() { 3. } else { 1. }))
            .h(px(22.))
            .pl(px(5.))
            .pr(px(if reactors.is_empty() { 7. } else { 1. }))
            .rounded_full()
            .text_xs()
            .font_semibold()
            .role(gpui_kit::Role::Button)
            .aria_label(label)
            .tab_index(0)
            .cursor_pointer()
            .pressable(cx.theme())
            .when(chosen, |this| this.bg(accent()).text_color(text_on_fill()))
            .when(!chosen && !outside, |this| {
                this.bg(unchosen_bg).text_color(accent())
            })
            .when(!chosen && outside, |this| {
                this.bg(unchosen_bg)
                    .text_color(cx.theme().secondary_foreground)
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.toggle_reaction(chat_id, message_id, choice.clone(), cx);
            }))
            .child(glyph)
            .map(|this| {
                if are_tags {
                    this
                } else if reactors.is_empty() {
                    this.child(count.to_string())
                } else {
                    // 20 px avatars of who reacted, each next one 13 px
                    // further, overlapping by 7 (reactionInlineUserpics).
                    this.child(div().flex().items_center().children(
                        reactors.iter().enumerate().map(|(ix, (name, photo))| {
                            div()
                                .when(ix > 0, |this| {
                                    this.ml(px(-7.)).rounded_full().border_1().border_color(
                                        if chosen { accent().into() } else { unchosen_bg },
                                    )
                                })
                                .child(super::super::message_text::kit_avatar_element(
                                    name,
                                    photo.as_deref(),
                                    px(if ix > 0 { 18. } else { 20. }),
                                ))
                        }),
                    ))
                }
            });
        // A Saved Messages tag has its own menu (Filter by Tag, Add or
        // Edit Name, Remove Tag).
        row = row.child(if are_tags {
            let named = session.is_some_and(|s| {
                s.threads
                    .saved
                    .tag_list()
                    .iter()
                    .any(|entry| entry.tag == tag_type && !entry.label.is_empty())
            });
            let premium = session
                .and_then(|s| s.my_user_id.and_then(|id| s.user(id)))
                .is_some_and(|user| user.is_premium);
            super::super::saved_sublists::tag_chip_menu(
                chip_el,
                super::super::saved_sublists::TagChipMenu {
                    owner: cx.entity().downgrade(),
                    tag: tag_type,
                    choice: qiro::state::ReactionChoice::from_type(&chip.reaction_type),
                    chat_id,
                    message_id,
                    named,
                    premium,
                },
            )
        } else {
            chip_el.into_any_element()
        });
    }
    // Qiro: the reactions get their own line; the bubble's footer
    // keeps the time on the line below them.
    let _ = place;
    row
}

/// Who left the only reaction when TDLib names nobody: you when it is
/// yours, otherwise the other side of a private chat.
fn lone_reactor(
    message: &HistoryMessage,
    chosen: bool,
    session: Option<&Session>,
) -> Option<qiro::telegram::envelope::MessageSender> {
    use qiro::telegram::envelope::{ChatKind, MessageSender};
    let session = session?;
    let user_id = if chosen {
        session.my_user_id?
    } else {
        match session.chats.get(&message.chat_id.0)?.kind {
            ChatKind::Private { user_id } | ChatKind::Secret { user_id, .. } => user_id.0,
            _ => return None,
        }
    };
    Some(MessageSender::User { user_id })
}

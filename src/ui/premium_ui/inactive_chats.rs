//! The joined communities limit box's "Least active communities" list
//! (tdesktop `ChannelsLimitBox` / `InactiveController`): tick the ones to
//! leave, and the box's button leaves them.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::chat_row::chat_avatar;
use crate::ui::chrome::person_row::{PERSON_AVATAR, Pick, pick_row, waiting_people};
use qiro::ids::ChatId;
use qiro::lang::trn;
use qiro::local_path::sandboxed_display_path;
use qiro::search_filters::local_day_number;
use qiro::state::PublicChatsFetch;

/// The list scrolls inside the box, so the text and the button stay put.
const LIST_MAX_HEIGHT: f32 = 336.;

/// How long ago `date` was, in the largest whole unit; `None` when it is
/// not in the past (`InactiveController::createRow`).
fn inactive_time(date: i64, now: i64) -> Option<String> {
    let days = local_day_number(now) - local_day_number(date);
    let secs = now - date;
    if days < 0 || secs <= 0 {
        return None;
    }
    Some(match days {
        0 if secs >= 3600 => trn(keys::HOURS, secs / 3600),
        0 if secs >= 60 => trn(keys::MINUTES, secs / 60),
        0 => trn(keys::SECONDS, secs),
        1..=6 => trn(keys::DAYS, days),
        7..=30 => trn(keys::WEEKS, days / 7),
        31..=364 => trn(keys::MONTHS, days / 31),
        _ => trn(keys::YEARS, days / 365),
    })
}

fn inactive_status(channel: bool, date: Option<i64>, now: i64) -> String {
    let kind = tr(if channel {
        keys::CHANNEL_STATUS
    } else {
        keys::GROUP_STATUS
    });
    match date.and_then(|date| inactive_time(date, now)) {
        Some(time) => tr_with(
            keys::CHANNELS_LEAVE_STATUS,
            &[("type", kind), ("time", &time)],
        ),
        None => kind.to_string(),
    }
}

impl QiroApp {
    /// The list under the limit box's text; asks for it the first time.
    pub(super) fn inactive_chats_list(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let fetch = self
            .session()
            .map(|s| s.groups.group_type.inactive_chats.clone())
            .unwrap_or_default();
        if fetch == PublicChatsFetch::None
            && let Some(live) = self.live.as_mut()
        {
            let _ = live.driver.load_inactive_chats();
        }
        let list = div().flex().flex_col().gap_1().child(
            div()
                .pt_2()
                .text_sm()
                .font_semibold()
                .child(tr(keys::CHANNELS_LEAVE_TITLE)),
        );
        let chats = match fetch {
            PublicChatsFetch::Loaded(chats) => chats,
            PublicChatsFetch::Failed => {
                return list
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(tr(keys::Q_PEOPLE_COULDNT_SEND_THE_CHANGE_TRY)),
                            )
                            .child(
                                Button::new("inactive-chats-retry")
                                    .label(tr(keys::BOT_DOWNLOAD_RETRY))
                                    .ghost()
                                    .small()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(live) = this.live.as_mut() {
                                            let _ = live.driver.load_inactive_chats();
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .into_any_element();
            }
            _ => return list.children(waiting_people(4)).into_any_element(),
        };
        let now = qiro::local_time::now_unix();
        let roots = self.media_display_roots();
        let rows: Vec<_> = chats
            .into_iter()
            .filter_map(|id| {
                let session = self.session()?;
                let chat = session.chats.get(&id.0)?;
                let photo = session
                    .chat_photo_path(id)
                    .and_then(|path| sandboxed_display_path(path, &roots));
                let pick = Pick {
                    name: chat.title.clone().into(),
                    status: inactive_status(
                        chat.is_channel(),
                        chat.last_message().map(|last| i64::from(last.date)),
                        now,
                    )
                    .into(),
                    ticked: self.screen.payments.inactive_ticked.contains(&id),
                    ..Pick::default()
                };
                let key = id.0.unsigned_abs();
                Some(pick_row(
                    ("inactive-chat", key),
                    key,
                    chat_avatar(&chat.title, photo.as_deref(), PERSON_AVATAR).into_any_element(),
                    pick,
                    cx.listener(move |this, ticked: &bool, _, cx| {
                        let picked = &mut this.screen.payments.inactive_ticked;
                        if *ticked {
                            picked.insert(id);
                        } else {
                            picked.remove(&id);
                        }
                        cx.notify();
                    }),
                    cx,
                ))
            })
            .collect();
        list.child(
            div()
                .id("inactive-chats-list")
                .flex()
                .flex_col()
                .max_h(px(LIST_MAX_HEIGHT))
                .overflow_y_scroll()
                .children(rows),
        )
        .into_any_element()
    }

    /// "Leave N communities", once something is ticked: it stands in for
    /// the box's other buttons.
    pub(super) fn leave_inactive_button(&self, cx: &mut Context<Self>) -> Option<Button> {
        let count = self.screen.payments.inactive_ticked.len();
        (count > 0).then(|| {
            Button::new("inactive-chats-leave")
                .debug_selector(|| "inactive-chats-leave".into())
                .label(trn(keys::CHANNELS_LEAVE, count as i64))
                .primary()
                .on_click(cx.listener(|this, _, window, cx| {
                    this.leave_inactive_chats(cx);
                    this.dismiss_premium_limit();
                    cx.notify();
                    this.close_kit_dialog_if_done(DialogKind::PremiumLimit, window, cx);
                }))
        })
    }

    fn leave_inactive_chats(&mut self, cx: &mut Context<Self>) {
        let ticked: Vec<ChatId> = std::mem::take(&mut self.screen.payments.inactive_ticked)
            .into_iter()
            .collect();
        let sent = self.live.as_mut().is_none_or(|live| {
            let failed = ticked
                .into_iter()
                .filter(|id| live.driver.leave_channel(*id).is_err())
                .count();
            failed == 0
        });
        self.set_note(if sent {
            StatusNote::info(tr(keys::CHANNELS_LEAVE_DONE))
        } else {
            StatusNote::error(tr(keys::Q_PEOPLE_COULD_NOT_LEAVE_CHANNEL))
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    // No `super::*`: the kit's glob brings its own `test` attribute.
    use super::inactive_status;

    const DAY: i64 = 86_400;

    #[test]
    fn the_status_names_the_largest_whole_unit() {
        let now = 1_790_000_000;
        for (ago, time) in [
            (3 * DAY, "3 days"),
            (15 * DAY, "2 weeks"),
            (63 * DAY, "2 months"),
            (800 * DAY, "2 years"),
        ] {
            assert_eq!(
                inactive_status(true, Some(now - ago), now),
                format!("channel, inactive {time}")
            );
        }
        assert_eq!(inactive_status(false, Some(now + 5), now), "group");
        assert_eq!(inactive_status(false, None, now), "group");
    }
}

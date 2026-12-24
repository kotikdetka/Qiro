//! The Premium page opened from someone's emoji status or Premium star
//! (tdesktop `Settings::ShowEmojiStatusPremium`): their status big at the
//! top with sparkles round it, who set it and from which emoji set, over
//! the usual feature list. Also the click wrapper of the badge itself.
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::profile_panels::action_row::ProfilePeer;
use qiro::ids::ChatId;
use qiro::lang::format::{split_bold, unmarked};
use qiro::premium_hub::premium_box::StatusOf;

/// The dialog's name fades in over this stretch of scrolling, once the
/// cover's own title has left (tdesktop `_smallTop`).
const TITLE_FADE: (f32, f32) = (170., 40.);
/// `settingsPremiumUserTitle.minWidth`.
const TITLE_WIDTH: f32 = 300.;

/// How much of the dialog's name shows with the page scrolled by `offset`.
fn title_alpha(offset: f32) -> f32 {
    ((offset - TITLE_FADE.0) / TITLE_FADE.1).clamp(0., 1.)
}

/// The status title and the range of the set's name in it.
fn status_title(
    name: &str,
    emoji: i64,
    set: Option<&str>,
) -> (String, Option<std::ops::Range<usize>>) {
    /// Stands for the link until the sentence is built, so a name that
    /// repeats the set's title cannot move the range.
    const HOLE: &str = "\u{1}";
    if emoji == 0 {
        return (
            tr_with(keys::PREMIUM_SUMMARY_USER_TITLE, &[("user", name)]),
            None,
        );
    }
    let Some(set) = set else {
        return (
            tr_with(keys::PREMIUM_EMOJI_STATUS_TITLE_COLORED, &[("user", name)]),
            None,
        );
    };
    let mut text = tr_with(
        keys::PREMIUM_EMOJI_STATUS_TITLE,
        &[("user", name), ("link", HOLE)],
    );
    let range = text.rfind(HOLE).map(|at| {
        text.replace_range(at..at + HOLE.len(), set);
        at..at + set.len()
    });
    (text, range)
}

impl QiroApp {
    /// A badge after a name that opens its owner's status in the Premium
    /// box. The name beside it has its own click, so this one stops here.
    pub(in crate::ui) fn status_click(
        &self,
        id: impl Into<ElementId>,
        badge: AnyElement,
        of: StatusOf,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(id)
            .flex_none()
            .cursor_pointer()
            .role(Role::Button)
            .aria_label(tr(keys::SCHEDULE_REPEAT_PROMO_LINK))
            .child(badge)
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.open_premium_status(of.clone(), cx);
            }))
            .into_any_element()
    }

    /// A click on someone's status: the gift they wear in its box, any
    /// other emoji or the star on the Premium page.
    pub(in crate::ui) fn open_premium_status(&mut self, of: StatusOf, cx: &mut Context<Self>) {
        if self.open_worn_gift(of.peer, cx) {
            return;
        }
        // tdesktop `EmojiStatus::Serialize`.
        self.open_premium_from(&format!("profile_:{}", of.peer), cx);
        if let Some(set) = self.status_set(of.emoji)
            && let Some(live) = self.live.as_mut()
        {
            let _ = live.driver.fetch_emoji_pack_title(set);
        }
        if let Some(open) = self.hub_mut().and_then(|hub| hub.premium_box.as_mut()) {
            open.status_of = Some(of);
        }
    }

    fn open_worn_gift(&mut self, peer: i64, cx: &mut Context<Self>) -> bool {
        let peer = if peer > 0 {
            ProfilePeer::User(peer)
        } else {
            ProfilePeer::Chat(ChatId(peer))
        };
        let Some(name) = self.worn_gift(peer).map(|gift| gift.name.clone()) else {
            return false;
        };
        let asked = self
            .live
            .as_mut()
            .is_some_and(|live| live.driver.request_worn_gift(&name).is_ok());
        if asked {
            self.open_box(DialogKind::ProfileGift);
            cx.notify();
        }
        asked
    }

    /// The emoji set status `id` comes from.
    fn status_set(&self, id: i64) -> Option<i64> {
        self.session()?
            .stickers
            .emoji
            .custom_emoji_stickers
            .iter()
            .find(|item| item.custom_emoji_id == Some(id))
            .map(|item| item.set_id)
            .filter(|set| *set != 0)
    }

    /// The Premium dialog's name on a status page: it waits for the cover
    /// to scroll away.
    pub(super) fn status_dialog_title(&self) -> Stateful<Div> {
        let offset = -f32::from(self.payments.premium_scroll.offset().y);
        crate::ui::shell::dialog_heading(self.promo_title()).opacity(title_alpha(offset))
    }

    /// The top of the Premium page for someone's status.
    pub(super) fn status_cover(&self, of: &StatusOf, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let set = self.status_set(of.emoji);
        let set_title = set.and_then(|set| {
            self.session()?
                .stickers
                .emoji_pack_titles
                .get(&set)?
                .known()
                .map(ToString::to_string)
        });
        let big = (of.emoji != 0)
            .then(|| self.status_cover_image(of.emoji, stars_cover::EMOJI_SIDE, cx))
            .flatten();
        let art = match big {
            Some(emoji) => stars_cover::emoji_cover_art(emoji),
            None => stars_cover::status_star_art(),
        };
        let (title, link) = status_title(&unmarked(&of.name), of.emoji, set_title.as_deref());
        let title = match link.zip(set) {
            Some((range, set)) => {
                let app = cx.entity().downgrade();
                let linked = HighlightStyle {
                    color: Some(cx.theme().primary),
                    ..Default::default()
                };
                InteractiveText::new(
                    "premium-status-title",
                    StyledText::new(title).with_highlights(vec![(range.clone(), linked)]),
                )
                .on_click(vec![range], move |_, _, cx| {
                    let _ = app.update(cx, |this, cx| this.view_message_sticker_set(set, cx));
                })
                .into_any_element()
            }
            None => div().child(title).into_any_element(),
        };
        let (about, bold) = split_bold(tr(if of.emoji == 0 {
            keys::PREMIUM_SUMMARY_USER_ABOUT
        } else {
            keys::PREMIUM_EMOJI_STATUS_ABOUT
        }));
        let strong = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .pb_2()
            .child(art)
            .child(
                div()
                    .max_w(px(TITLE_WIDTH))
                    .pt_4()
                    .pb(px(6.))
                    .text_size(px(16.))
                    .font_semibold()
                    .text_center()
                    .child(title),
            )
            .child(
                div()
                    .max_w(px(TITLE_WIDTH))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(muted)
                    .text_center()
                    .child(
                        StyledText::new(about)
                            .with_highlights(bold.into_iter().map(|range| (range, strong))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{status_title, title_alpha};

    #[test]
    fn the_link_is_the_set_even_when_the_name_repeats_it() {
        let (text, range) = status_title("Cats", 7, Some("Cats"));
        let range = range.expect("a known set is a link");
        assert_eq!(text.get(range.clone()), Some("Cats"));
        assert!(range.start > 0, "the first one is the person's name");
        assert_eq!(status_title("Ann", 7, None).1, None);
        assert_eq!(status_title("Ann", 0, Some("Cats")).1, None);
    }

    #[test]
    fn the_name_of_the_dialog_waits_for_the_cover_to_leave() {
        assert_eq!(title_alpha(0.), 0.);
        assert_eq!(title_alpha(1000.), 1.);
    }
}

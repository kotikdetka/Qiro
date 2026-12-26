//! "About These Ads" box from the sponsored message's Ad menu (Telegram
//! Desktop `AboutBox` in `menu/menu_sponsored.cpp`, strings
//! `lng_sponsored_revenued_*`). It explains what sponsored messages are,
//! lists the advertiser info TDLib sent (`sponsor.info`, `additional_info`;
//! tdesktop's "Advertiser info" submenu) and links to the ad platform.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::shell::{DialogKind, QiroShell};
use crate::ui::os_open::open_link_in;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::telegram::envelope::SponsoredMessage;
use std::cell::Cell;
use std::rc::Rc;

/// The ad platform page the footer's "Learn more" opens.
pub(super) const ADS_PLATFORM_URL: &str = "https://ads.telegram.org";

/// Where the ad was shown: the box words two of its points for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AdPlace {
    Channel,
    Search,
}

/// What the open box shows about the ad it was opened from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SponsoredAbout {
    /// Non-empty advertiser lines, in the order tdesktop lists them.
    pub(super) advertiser: Vec<String>,
    pub(super) place: AdPlace,
}

impl SponsoredAbout {
    pub(super) fn for_message(message: &SponsoredMessage) -> Self {
        Self {
            advertiser: advertiser_lines(&message.sponsor.info, &message.additional_info),
            place: AdPlace::Channel,
        }
    }

    pub(super) fn for_video(ad: &qiro::video_ads::VideoAd) -> Self {
        Self {
            advertiser: advertiser_lines(&ad.sponsor.info, &ad.additional_info),
            place: AdPlace::Channel,
        }
    }

    pub(super) fn for_search(ad: &qiro::state::SponsoredChat) -> Self {
        Self {
            advertiser: advertiser_lines(&ad.sponsor_info, &ad.additional_info),
            place: AdPlace::Search,
        }
    }
}

/// `sponsor.info` first, then `additional_info`; trimmed, empty lines and
/// exact duplicates dropped (TDLib often repeats the sponsor name).
pub(super) fn advertiser_lines(sponsor_info: &str, additional_info: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in [sponsor_info, additional_info] {
        let line = raw.trim();
        if !line.is_empty() && !lines.iter().any(|l| l == line) {
            lines.push(line.to_string());
        }
    }
    lines
}

impl QiroApp {
    pub(super) fn open_sponsored_about(
        &mut self,
        message: &SponsoredMessage,
        cx: &mut Context<Self>,
    ) {
        self.message_ui.sponsored_about = Some(SponsoredAbout::for_message(message));
        cx.notify();
    }

    pub(super) fn close_sponsored_about(&mut self, cx: &mut Context<Self>) {
        self.message_ui.sponsored_about = None;
        cx.notify();
    }

    pub(super) fn build_sponsored_about_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::SponsoredAbout, |this, _, cx| {
                this.close_sponsored_about(cx);
            });
        app.update(cx, |this, cx| {
            let Some(about) = this.message_ui.sponsored_about.clone() else {
                return dialog.on_close(on_close);
            };
            let muted = cx.theme().muted_foreground;
            let fill = cx.theme().secondary;
            let point = move |title: &'static str, text: &'static str| {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().font_semibold().child(title))
                    .child(div().text_sm().text_color(muted).child(text))
            };
            let (privacy, launch) = match about.place {
                AdPlace::Channel => (
                    keys::SPONSORED_REVENUED_INFO1_DESCRIPTION,
                    keys::Q_OPS_ANYONE_CAN_CREATE_AN_AD,
                ),
                AdPlace::Search => (
                    keys::SPONSORED_REVENUED_INFO1_SEARCH_DESCRIPTION,
                    keys::Q_OPS_ANYONE_CAN_CREATE_A_SEARCH_AD,
                ),
            };
            let mut body = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(tr(keys::SPONSORED_REVENUED_SUBTITLE)),
                )
                .child(point(tr(keys::SPONSORED_REVENUED_INFO1_TITLE), tr(privacy)))
                // Only a channel's owner gets a share.
                .children((about.place == AdPlace::Channel).then(|| {
                    point(
                        tr(keys::SPONSORED_REVENUED_INFO2_TITLE),
                        tr(keys::SPONSORED_REVENUED_INFO2_DESCRIPTION),
                    )
                }))
                .child(
                    point(
                        tr(keys::SPONSORED_REVENUED_INFO3_TITLE),
                        tr(keys::Q_OPS_YOU_CAN_TURN_OFF_ADS),
                    )
                    .child(
                        div().flex().child(
                            Button::new("sponsored-about-premium")
                                .label(tr(keys::Q_OPS_TELEGRAM_PREMIUM))
                                .link()
                                // tdesktop `ShowPremiumPreviewBox(NoAds)`.
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_premium_at(
                                        qiro::premium_hub::PremiumFeature::DisabledAds,
                                        cx,
                                    );
                                })),
                        ),
                    ),
                )
                .child(
                    point(tr(keys::SPONSORED_REVENUED_FOOTER_TITLE), tr(launch)).child(
                        div().flex().child(
                            Button::new("sponsored-about-learn-more")
                                .label(tr(keys::Q_OPS_LEARN_MORE))
                                .link()
                                .on_click({
                                    let app = app.downgrade();
                                    move |_, _, cx| open_link_in(&app, ADS_PLATFORM_URL, cx)
                                }),
                        ),
                    ),
                );
            if !about.advertiser.is_empty() {
                let copy_text = about.advertiser.join("\n");
                let mut info = div()
                    .id("sponsored-about-advertiser")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .p_4()
                    .rounded(px(22.))
                    .bg(fill)
                    .child(
                        div()
                            .text_sm()
                            .font_semibold()
                            .child(tr(keys::SPONSORED_INFO_MENU)),
                    );
                for line in &about.advertiser {
                    info = info.child(div().text_sm().text_color(muted).child(line.clone()));
                }
                body = body.child(
                    info.child(
                        div().flex().child(
                            Button::new("sponsored-about-copy")
                                .label(tr(keys::GROUP_INVITE_CONTEXT_COPY))
                                .ghost()
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_text.clone(),
                                    ));
                                }),
                        ),
                    ),
                );
            }
            let body = body
                .child(crate::ui::shell::box_buttons(
                    div().flex().justify_end().child(
                        Button::new("sponsored-about-ok")
                            .label(tr(keys::BOX_OK))
                            .primary()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.close_sponsored_about(cx);
                                this.close_kit_dialog_if_done(
                                    DialogKind::SponsoredAbout,
                                    window,
                                    cx,
                                );
                            })),
                    ),
                ))
                .into_any_element();
            let body = Rc::new(Cell::new(Some(body)));
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(tr(
                    keys::SPONSORED_MENU_REVENUED_ABOUT,
                )))
                .content(crate::ui::shell::scrollable_dialog_content(
                    move |content, _, _| {
                        let body = body.take().unwrap_or_else(|| div().into_any_element());
                        content.child(body)
                    },
                ))
                .on_close(on_close)
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// "About These Ads" from a sponsored message's Ad menu.
    SponsoredAbout => DialogSpec::new(
        7455,
        |app| app.message_ui.sponsored_about.is_some(),
        QiroApp::build_sponsored_about_dialog,
    )
    .per_window()
    .close(|app, _, cx| app.close_sponsored_about(cx)),
}

#[cfg(test)]
mod tests {
    use super::advertiser_lines;

    #[test]
    fn lines_are_trimmed_and_ordered() {
        assert_eq!(
            advertiser_lines("  Example Ads ", "Ad by Example"),
            vec!["Example Ads", "Ad by Example"]
        );
    }

    #[test]
    fn empty_and_duplicate_lines_are_dropped() {
        assert_eq!(advertiser_lines("Curated", ""), vec!["Curated"]);
        assert_eq!(advertiser_lines("Same", " Same "), vec!["Same"]);
        assert!(advertiser_lines("  ", "").is_empty());
    }
}

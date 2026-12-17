//! The Telegram Business dialog: the hub (with "Ads in Channels") and the
//! frame of every screen.

use super::View;
use crate::ui::app::QiroApp;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::link::Link;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::premium_hub::BusinessFeature;

/// Telegram's own icon of a hub row (tdesktop `settingsBusinessIcon*`,
/// `settingsPremiumIconTags`; white masks made from its @3x PNGs).
fn icon_of(feature: BusinessFeature) -> ImageSource {
    use std::sync::{Arc, OnceLock};
    static ICONS: [OnceLock<Arc<Image>>; 9] = [const { OnceLock::new() }; 9];
    let (slot, bytes): (usize, &'static [u8]) = match feature {
        BusinessFeature::Location => (
            0,
            include_bytes!("../../../assets/icons/telegram/business_location.png"),
        ),
        BusinessFeature::OpeningHours => (
            1,
            include_bytes!("../../../assets/icons/telegram/business_hours.png"),
        ),
        BusinessFeature::QuickReplies => (
            2,
            include_bytes!("../../../assets/icons/telegram/business_quick.png"),
        ),
        BusinessFeature::GreetingMessage => (
            3,
            include_bytes!("../../../assets/icons/telegram/business_greeting.png"),
        ),
        BusinessFeature::AwayMessage => (
            4,
            include_bytes!("../../../assets/icons/telegram/business_away.png"),
        ),
        BusinessFeature::Bots => (
            5,
            include_bytes!("../../../assets/icons/telegram/business_chatbots.png"),
        ),
        BusinessFeature::StartPage => (
            6,
            include_bytes!("../../../assets/icons/telegram/business_intro.png"),
        ),
        BusinessFeature::AccountLinks => (
            7,
            include_bytes!("../../../assets/icons/telegram/business_links.png"),
        ),
        BusinessFeature::ChatFolderTags
        | BusinessFeature::EmojiStatus
        | BusinessFeature::UpgradedStories => (
            8,
            include_bytes!("../../../assets/icons/telegram/business_tags.png"),
        ),
    };
    let image = ICONS.get(slot).map_or_else(
        || Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())),
        |cell| {
            cell.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())))
                .clone()
        },
    );
    ImageSource::Image(image)
}

/// tdesktop `Premium::FullHeightGradientStops`: the icon tiles run through
/// it from the first row to the last.
const TILE_STOPS: [(f32, u32); 5] = [
    (0.0, 0xf38926),
    (0.28, 0xe44456),
    (0.55, 0xa767ff),
    (0.75, 0x55a5ff),
    (1.0, 0x4acd43),
];

/// The tile colour at `at` (0 = first row, 1 = last).
fn tile_color(at: f32) -> Hsla {
    let at = at.clamp(0., 1.);
    let channel = |c: u32, shift: u32| ((c >> shift) & 0xff) as f32;
    let mut prev = (0.0_f32, 0xf38926_u32);
    for stop in TILE_STOPS {
        if at <= stop.0 {
            let span = (stop.0 - prev.0).max(f32::EPSILON);
            let t = ((at - prev.0) / span).clamp(0., 1.);
            let mix = |shift: u32| {
                let v =
                    channel(prev.1, shift) + (channel(stop.1, shift) - channel(prev.1, shift)) * t;
                (v.round() as u32).min(255) << shift
            };
            return rgb(mix(16) | mix(8) | mix(0)).into();
        }
        prev = stop;
    }
    rgb(prev.1).into()
}

const ADS_URL: &str = "https://ads.telegram.org";

fn title_of(view: View, include: bool, link_edit_is_new: bool) -> String {
    match view {
        View::Hub => tr(keys::BUSINESS_TITLE).into(),
        View::Greeting => tr(keys::Q_OPS_GREETING_MESSAGE).into(),
        View::Away => tr(keys::Q_OPS_AWAY_MESSAGE).into(),
        View::Hours => tr(keys::Q_OPS_BUSINESS_HOURS).into(),
        View::Day(day) => qiro::business_hours_edit::WEEKDAYS
            .get(day.min(6))
            .copied()
            .unwrap_or_default()
            .into(),
        View::TimeZone => tr(keys::Q_OPS_CHOOSE_TIME_ZONE).into(),
        View::Location => tr(keys::BUSINESS_SUBTITLE_LOCATION).into(),
        View::Picker if include => tr(keys::Q_OPS_INCLUDE_CHATS).into(),
        View::Picker => tr(keys::Q_OPS_EXCLUDE_CHATS).into(),
        View::StartPage => tr(keys::Q_OPS_START_PAGE).into(),
        View::StickerPick => tr(keys::Q_OPS_CHOOSE_STICKER).into(),
        View::ChatLinks => tr(keys::BUSINESS_SUBTITLE_CHAT_LINKS).into(),
        View::LinkEdit if link_edit_is_new => tr(keys::Q_OPS_NEW_LINK).into(),
        View::LinkEdit => tr(keys::Q_OPS_EDIT_LINK).into(),
        View::Chatbots => tr(keys::Q_OPS_CHAT_AUTOMATION).into(),
    }
}

impl QiroApp {
    /// tdesktop's "Ads in Channels" section, for Premium accounts.
    fn business_ads_section(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let on = self
            .session()
            .and_then(|s| s.my_user_id.and_then(|me| s.user_full_info(me)))
            .is_some_and(|info| info.extras.sponsored_enabled);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pt_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .child(tr(keys::BUSINESS_SUBTITLE_SPONSORED)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_sm().child(tr(keys::BUSINESS_BUTTON_SPONSORED)))
                    .child(
                        Switch::new("business-ads")
                            .checked(on)
                            .accessibility_label(tr(keys::BUSINESS_BUTTON_SPONSORED))
                            .on_click(cx.listener(|this, &next: &bool, _, cx| {
                                match this.live.as_mut() {
                                    Some(live) => {
                                        let _ = live.driver.set_sponsored_enabled(next);
                                    }
                                    None => this.business_error(Self::DEMO_LINE, cx),
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap_0p5()
                    .text_xs()
                    .text_color(muted)
                    .child(tr(keys::Q_OPS_AS_A_PREMIUM_SUBSCRIBER_YOU))
                    .child(
                        Link::new("business-ads-platform")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_link(ADS_URL, cx);
                            }))
                            .child(tr(keys::Q_OPS_TELEGRAM_AD_PLATFORM)),
                    ),
            )
    }

    fn business_hub_body(&mut self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let premium = self.business_premium();
        let mut body =
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_sm().text_color(muted).child(if premium {
                    tr(keys::BUSINESS_UNLOCKED)
                } else {
                    tr(keys::BUSINESS_ABOUT)
                }));
        let hover = cx.theme().secondary;
        let active = cx.theme().secondary_active;
        // The server's order (`getBusinessFeatures`), else tdesktop's.
        let features = self
            .session()
            .and_then(|s| s.payments.hub.business_features.data().cloned())
            .unwrap_or_else(|| BusinessFeature::FALLBACK_ORDER.to_vec());
        let last = features.len().saturating_sub(1).max(1) as f32;
        for (index, feature) in features.into_iter().enumerate() {
            let (title, about) = feature.text_keys();
            let tile = tile_color(index as f32 / last);
            body = body.child(
                div()
                    .id(SharedString::from(feature.td_type()))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .py_2()
                    .rounded(px(16.))
                    .cursor_pointer()
                    .role(gpui_kit::Role::Button)
                    .aria_label(tr(title))
                    .tab_index(0)
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(active))
                    // Qiro: Telegram's white icon on a rounded tile, as
                    // on every settings row.
                    .child(
                        div()
                            .flex_none()
                            .size(px(28.))
                            .rounded(px(8.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(tile)
                            .child(img(icon_of(feature)).size(px(24.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().font_semibold().child(tr(title)))
                            .child(div().text_xs().text_color(muted).child(tr(about))),
                    )
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .size(px(16.))
                            .text_color(muted),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.business_open_feature(feature, window, cx);
                    })),
            );
        }
        if premium {
            body = body.child(self.business_ads_section(cx));
        } else {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(tr(keys::Q_OPS_TELEGRAM_BUSINESS_IS_INCLUDED_IN)),
            );
        }
        let saving = self
            .session()
            .is_some_and(|s| s.settings.business.is_saving());
        body.when(saving, |this| {
            this.child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(tr(keys::Q_OPS_SAVING)),
            )
        })
    }

    fn business_footer(&mut self, view: View, cx: &mut Context<Self>) -> Div {
        let back = |label: &'static str| {
            Button::new("business-back")
                .label(label)
                .ghost()
                .on_click(cx.listener(|this, _, window, cx| this.business_back(window, cx)))
        };
        let primary =
            |id: &'static str, label: &'static str| Button::new(id).label(label).primary();
        let footer = div().flex().justify_end().gap_2();
        match view {
            View::Hub => footer.child(
                Button::new("business-close")
                    .label(tr(keys::CLOSE))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.close_business_saving(true, window, cx) {
                            this.close_kit_dialog_if_done(DialogKind::Business, window, cx);
                        }
                    })),
            ),
            View::Picker => footer.child(back(tr(keys::CANCEL))).child(
                primary("business-picker-done", tr(keys::BOX_DONE)).on_click(
                    cx.listener(|this, _, window, cx| this.finish_business_picker(window, cx)),
                ),
            ),
            View::Day(day) => footer.child(back(tr(keys::CANCEL))).child(
                primary("business-day-save", tr(keys::SETTINGS_SAVE)).on_click(
                    cx.listener(move |this, _, window, cx| this.save_business_day(day, window, cx)),
                ),
            ),
            View::LinkEdit => {
                let saving = self.business_link_saving();
                footer.child(back(tr(keys::CANCEL))).child(
                    primary("business-link-save", tr(keys::SETTINGS_SAVE))
                        .loading(saving)
                        .on_click(cx.listener(|this, _, _, cx| this.save_business_link(cx))),
                )
            }
            // The screens save when they are left, so their one button is
            // a full-width "Done" (Qiro's box button), not a lone
            // "Back"; the time zone list, sticker panel, links and QR code
            // have nothing to save and leave the same way.
            _ => footer.child(
                primary("business-back", tr(keys::BOX_DONE))
                    .w_full()
                    .h(px(42.))
                    .rounded_full()
                    .on_click(cx.listener(|this, _, window, cx| this.business_back(window, cx))),
            ),
        }
    }

    pub(in crate::ui) fn build_business_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        // Esc, the close button and the backdrop save the open screen too
        // (the kit already closed the dialog, so a problem is reported in
        // the status line).
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::Business, |this, window, cx| {
                this.close_business_saving(false, window, cx);
            });
        app.update(cx, |this, cx| {
            let Some((view, include, new_link, local_error, note)) =
                this.dialogs.business_dialog.as_ref().map(|d| {
                    (
                        d.view(),
                        d.screen.picker().is_some_and(|p| p.include),
                        d.screen.link_edit().is_none_or(|e| e.link.is_none()),
                        d.local_error().map(str::to_string),
                        d.note().map(str::to_string),
                    )
                })
            else {
                return dialog.on_close(on_close);
            };
            let mut body = match view {
                // Built from the saved settings only: until the full info
                // arrives there is nothing to show or change.
                _ if this.business_waits_for_info(view) => match this.business_info_error() {
                    // The request failed or was lost: say so, with a
                    // Retry, instead of "Loading…" with nothing on its way.
                    Some(error) => div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(error),
                        )
                        .child(
                            gpui_kit::component::button::Button::new("business-info-retry")
                                .label(tr(keys::Q_CHAT_RETRY))
                                .small()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.retry_business_info(cx);
                                })),
                        ),
                    None => div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(tr(keys::Q_MEDIA_LOADING)),
                },
                View::Hub => this.business_hub_body(cx),
                View::Greeting => this.business_greeting_body(cx),
                View::Away => this.business_away_body(cx),
                View::Hours => this.business_hours_body(cx),
                View::Day(_) => this.business_day_body(cx),
                View::TimeZone => this.business_zone_body(cx),
                View::Location => this.business_location_body(cx),
                View::Picker => this.business_picker_body(cx),
                View::StartPage => this.business_start_page_body(cx),
                View::StickerPick => this.business_sticker_pick_body(cx),
                View::ChatLinks => this.business_chat_links_body(cx),
                View::LinkEdit => this.business_link_edit_body(cx),
                View::Chatbots => this.business_chatbots_body(cx),
            };
            if let Some(note) = note {
                body = body.child(
                    div()
                        .id("business-note")
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(note),
                );
            }
            let server_error = this.session().and_then(|s| {
                s.settings
                    .business
                    .refusal(|area| view.shows(area))
                    .map(str::to_string)
            });
            // The screen's own line and TDLib's refusal both show: a local
            // "still loading" must not hide why the load failed.
            let server_error = server_error.filter(|line| local_error.as_ref() != Some(line));
            for (id, line) in [
                ("business-error", local_error),
                ("business-server-error", server_error),
            ] {
                if let Some(line) = line {
                    body = body.child(
                        div()
                            .id(id)
                            .text_xs()
                            .text_color(cx.theme().danger)
                            .child(line),
                    );
                }
            }
            let footer = this.business_footer(view, cx);
            let content = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(body)
                .child(footer)
                .into_any_element();
            dialog
                .overlay(true)
                .title(crate::ui::shell::dialog_title(title_of(
                    view, include, new_link,
                )))
                .content(crate::ui::shell::one_shot_dialog_content(content))
                .on_close(on_close)
        })
    }
}

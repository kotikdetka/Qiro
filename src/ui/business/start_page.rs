//! The Start Page screen ("Custom Intro", tdesktop
//! `settings_chat_intro.cpp`): a preview, the title and message fields,
//! the sticker (chosen in the sticker panel rising from its row, a random
//! hello sticker when none) and "Reset to Default". Saved when the screen is left.

use super::{Leave, StartPageDraft, View};
use crate::ui::app::QiroApp;
use crate::ui::media_panel::{PanelMode, PanelTab};
use gpui_kit::component::collapsible::Collapsible;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::business_info::BusinessInfo;
use qiro::business_start_page::StartPage;
use qiro::lang::{keys, tr};
use qiro::local_path::sandboxed_display_path;
use qiro::telegram::envelope::StickerItem;

/// The sticker of an empty chat's page (`st::chatIntroStickerPadding`).
pub(in crate::ui) const INTRO_STICKER: f32 = 96.;

/// What an empty chat shows in place of messages (tdesktop
/// `AboutView::makeIntro`): the title, the message and the sticker on one
/// service bubble.
pub(in crate::ui) fn intro_bubble(
    title: &str,
    message: &str,
    sticker: Option<AnyElement>,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .items_center()
        .max_w(px(224.))
        .px(px(11.))
        .pt(px(16.))
        .pb(px(16.))
        .rounded_xl()
        .bg(crate::ui::chat_palette::service_bg(
            theme.secondary.opacity(0.85),
        ))
        .text_color(theme.secondary_foreground)
        .text_sm()
        .text_center()
        .child(div().pb(px(4.)).font_semibold().child(title.to_string()))
        .child(message.to_string())
        .children(sticker.map(|sticker| div().pt(px(10.)).child(sticker)))
}

impl QiroApp {
    pub(super) fn new_start_page_draft(
        &self,
        saved: &BusinessInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> StartPageDraft {
        let saved = saved.start_page.clone().unwrap_or_default();
        let (title_max, message_max) = self.business_start_page_limits();
        StartPageDraft {
            base: saved.clone(),
            title: super::limited_input(
                window,
                cx,
                tr(keys::Q_OPS_ENTER_TITLE),
                &saved.title,
                title_max,
            ),
            message: super::limited_input(
                window,
                cx,
                tr(keys::Q_OPS_ENTER_MESSAGE),
                &saved.message,
                message_max,
            ),
            sticker: saved.sticker,
        }
    }

    fn business_start_page_limits(&self) -> (usize, usize) {
        self.session().map_or(
            (
                qiro::business_start_page::TITLE_MAX,
                qiro::business_start_page::MESSAGE_MAX,
            ),
            |s| {
                let extra = &s.settings.business_extra;
                (extra.start_page_title_max(), extra.start_page_message_max())
            },
        )
    }

    /// The sticker panel is open for this page. Only the main window draws
    /// the box.
    pub(in crate::ui) fn start_page_sticker_active(&self) -> bool {
        !self.windows.in_window()
            && self.business_view() == Some(View::StartPage)
            && self.pickers.media_panel.for_start_page_sticker()
    }

    fn toggle_start_page_stickers(&mut self, cx: &mut Context<Self>) {
        if self.start_page_sticker_active() {
            self.close_start_page_stickers(cx);
            return;
        }
        self.open_media_panel(PanelTab::Stickers, cx);
        self.set_media_panel_mode(PanelMode::StartPageSticker);
    }

    pub(super) fn close_start_page_stickers(&mut self, cx: &mut Context<Self>) {
        if self.start_page_sticker_active() {
            self.close_media_panel(cx);
        }
    }

    /// A sticker clicked in the panel. `true` when the start page took it
    /// (it is not sent).
    pub(in crate::ui) fn route_business_start_page_sticker(
        &mut self,
        sticker: &StickerItem,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.start_page_sticker_active() {
            return false;
        }
        if let Some(page) = self.business_mut().and_then(|d| d.screen.start_page_mut()) {
            page.sticker = Some(sticker.clone());
        }
        self.close_media_panel(cx);
        true
    }

    /// A sticker's still image (no click), or its emoji while it loads.
    pub(super) fn business_sticker_still(
        &mut self,
        sticker: &StickerItem,
        size: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(file) = sticker.display_file_id()
            && let Some(live) = self.live.as_mut()
        {
            let _ = live.driver.ensure_media_files(&[file]);
        }
        let roots = self.media_display_roots();
        let path = [sticker.display_file_id(), sticker.thumb_file_id]
            .into_iter()
            .flatten()
            .filter_map(|id| self.session()?.media.files.get(&id.0)?.usable_path())
            .find_map(|path| sandboxed_display_path(path, &roots));
        // The settings preview, not a chat.
        let head = crate::ui::sticker_player::panel_sticker_head(sticker.file_id);
        let animated = self.sticker_image(sticker.file_id, sticker.format, head, size, cx);
        let source = animated
            .map(ImageSource::Render)
            .or_else(|| path.map(ImageSource::from));
        let label = if sticker.emoji.is_empty() {
            tr(keys::Q_OPS_STICKER).to_string()
        } else {
            sticker.emoji.clone()
        };
        match source {
            Some(source) => img(source)
                .w(px(size))
                .h(px(size))
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => div()
                .size(px(size))
                .flex()
                .items_center()
                .justify_center()
                .child(label)
                .into_any_element(),
        }
    }

    /// The hello sticker a start page without its own sticker shows.
    pub(super) fn business_random_greeting(&mut self, seed: i64) -> Option<StickerItem> {
        let session = self.session()?;
        if session.stickers.stickers.greeting.is_idle()
            && let Some(live) = self.live.as_mut()
        {
            let _ = live.driver.fetch_greeting_stickers();
        }
        let list = self.session()?.stickers.stickers.greeting.data()?;
        let at = (seed.unsigned_abs() as usize).checked_rem(list.len())?;
        list.get(at).cloned()
    }

    /// The preview over the default chat wallpaper: the page as an empty
    /// chat shows it, with the chosen sticker or a random hello sticker
    /// (tdesktop `PreviewWrap`, `IntroWithRandomSticker`).
    fn business_start_page_preview(
        &mut self,
        page: &StartPage,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let me = self.session().and_then(|s| s.my_user_id).unwrap_or(0);
        let sticker = page
            .sticker
            .clone()
            .or_else(|| self.business_random_greeting(me));
        let sticker = sticker.map(|s| self.business_sticker_still(&s, INTRO_STICKER, cx));
        let look = self.chat_look(None, cx);
        crate::ui::wallpaper::paint_wallpaper(
            div()
                .id("business-intro-preview")
                .relative()
                .w_full()
                .rounded_lg()
                .overflow_hidden()
                .bg(cx.theme().background)
                .aria_label(tr(keys::Q_MISC_CHAT_PREVIEW)),
            look.wallpaper.as_ref(),
            look.dimming,
            crate::ui::wallpaper_cache::Slot::Preview,
        )
        .child(
            div()
                .relative()
                .flex()
                .justify_center()
                .py(px(16.))
                .child(intro_bubble(
                    page.shown_title(),
                    page.shown_message(),
                    sticker,
                    cx,
                )),
        )
        .into_any_element()
    }

    pub(super) fn business_start_page_body(&mut self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let Some((title, message, sticker)) = self
            .dialogs
            .business_dialog
            .as_ref()
            .and_then(|d| d.screen.start_page())
            .map(|p| (p.title.clone(), p.message.clone(), p.sticker.clone()))
        else {
            return div();
        };
        let (title_max, message_max) = self.business_start_page_limits();
        let page = StartPage {
            title: title.read(cx).value().trim().to_string(),
            message: message.read(cx).value().trim().to_string(),
            sticker: sticker.clone(),
        };
        let preview = self.business_start_page_preview(&page, cx);
        // tdesktop `AddLengthLimitLabel`: what is left, inside the field,
        // once little is.
        let field = |input: &Entity<InputState>, label: &'static str, max: usize| {
            let left =
                qiro::admin_extras::length_counter(input.read(cx).value().chars().count(), max);
            Input::new(input)
                .aria_label(label)
                .when_some(left, |field, left| {
                    field.suffix(div().text_xs().text_color(muted).child(left))
                })
        };
        let title_field = field(&title, tr(keys::Q_OPS_TITLE), title_max);
        let message_field = field(&message, tr(keys::Q_OPS_MESSAGE), message_max);
        let sticker_side = match &sticker {
            Some(sticker) => self.business_sticker_still(sticker, 24., cx),
            None => div()
                .text_color(cx.theme().primary)
                .child(tr(keys::Q_OPS_RANDOM))
                .into_any_element(),
        };
        let panel = self.start_page_sticker_active().then(|| {
            self.media_panel_popover("business-intro-sticker-cover", cx, |this, cx| {
                this.close_start_page_stickers(cx)
            })
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(preview)
            .child(title_field)
            .child(message_field)
            .child(
                div()
                    .relative()
                    .child(
                        crate::ui::pressable::action_row(
                            "business-intro-sticker",
                            None,
                            tr(keys::Q_OPS_CHOOSE_STICKER),
                            false,
                            cx,
                        )
                        .child(div().flex_1())
                        .child(sticker_side)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_start_page_stickers(cx);
                        })),
                    )
                    .children(panel),
            )
            .child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(muted)
                    .child(tr(keys::CHAT_INTRO_ABOUT)),
            )
            .child(
                Collapsible::new()
                    .motion_id("business-intro-reset-reveal")
                    .open(!page.is_empty())
                    .content(
                        crate::ui::pressable::action_row(
                            "business-intro-reset",
                            None,
                            tr(keys::Q_OPS_RESET_TO_DEFAULT),
                            true,
                            cx,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(page) =
                                this.business_mut().and_then(|d| d.screen.start_page_mut())
                            {
                                page.sticker = None;
                                let (title, message) = (page.title.clone(), page.message.clone());
                                title.update(cx, |input, cx| {
                                    input.set_value("", window, cx);
                                    input.focus(window, cx);
                                });
                                message.update(cx, |input, cx| input.set_value("", window, cx));
                            }
                            cx.notify();
                        })),
                    ),
            )
    }

    /// Save of the start page (when it is left).
    pub(super) fn save_business_start_page(&mut self, cx: &mut Context<Self>) -> Leave {
        let Some((title, message, sticker, saved)) = self
            .dialogs
            .business_dialog
            .as_ref()
            .and_then(|d| d.screen.start_page())
            .map(|p| {
                (
                    p.title.read(cx).value().trim().to_string(),
                    p.message.read(cx).value().trim().to_string(),
                    p.sticker.clone(),
                    p.base.clone(),
                )
            })
        else {
            return Leave::Go(None);
        };
        let same_sticker =
            sticker.as_ref().map(|s| s.file_id) == saved.sticker.as_ref().map(|s| s.file_id);
        if title == saved.title && message == saved.message && same_sticker {
            return Leave::Go(None);
        }
        let file = sticker.map(|s| s.file_id.0);
        self.business_send(tr(keys::Q_OPS_START_PAGE_2), |driver| {
            driver
                .save_business_start_page(&title, &message, file)
                .is_ok()
        })
    }
}

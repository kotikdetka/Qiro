//! Sponsored chats in the global search: the row with its "Ad ⋮" button and
//! menu, and the report box (Telegram Desktop `Dialogs::InnerWidget`,
//! `Menu::FillSponsored`, `Menu::ShowReportSponsoredBox`).
#![deny(clippy::indexing_slicing)]

use super::*;
use crate::ui::os_open::open_link_in;
use crate::ui::shell::{DialogKind, QiroShell};
use crate::ui::sponsored_about::{SponsoredAbout, advertiser_lines};
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use qiro::lang::{keys, tr, tr_with};
use qiro::state::{SponsoredChat, SponsoredChatReport};

/// The page the report's first step links to.
const AD_GUIDELINES_URL: &str = "https://promote.telegram.org/guidelines";

impl QiroApp {
    /// An ad above the public chats: a chat row with the "Ad ⋮" button.
    pub(super) fn sponsored_chat_row(
        &self,
        ad: SponsoredChat,
        query: &str,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<Div> {
        let chat_id = ad.chat_id;
        let unique_id = ad.unique_id;
        let chat = self.session().and_then(|s| {
            let chat = s.chats.get(&chat_id.0)?;
            let line = public_line(s, chat).unwrap_or_else(|| chat.sidebar_preview());
            Some((chat.title.clone(), line))
        });
        let (title, line) = chat.unwrap_or_else(|| {
            let id = chat_id.0.to_string();
            (tr_with(keys::Q_CORE_CHAT_3, &[("id", &id)]), String::new())
        });
        let owner = cx.entity().downgrade();
        let screen = self.screen_epoch();
        let seen = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                // The list's own mask: the row counts once all of it shows.
                if window.content_mask().bounds.intersect(&bounds) == bounds {
                    let owner = owner.clone();
                    cx.defer(move |cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.in_screen_scope(screen, cx, |this, _| {
                                if let Some(live) = this.live.as_mut() {
                                    live.driver.view_sponsored_chat(unique_id);
                                }
                            })
                        });
                    });
                }
            },
        )
        .absolute()
        .inset_0()
        .size_full();
        search_hit_row(
            ("search-sponsored-chat", chat_id.0 as u64),
            title,
            line,
            None,
            query,
            self.chat_photo_for_row(chat_id),
            self.row_density(),
            cx,
            move |this, window, cx| {
                if let Some(live) = this.live.as_mut() {
                    let _ = live.driver.open_sponsored_chat(unique_id);
                }
                this.select_search_chat(chat_id, window, cx);
                this.focus_clicked_chat(chat_id, window, cx);
            },
        )
        .relative()
        .child(self.sponsored_chat_button(ad, cx))
        .child(seen)
    }

    fn sponsored_chat_button(&self, ad: SponsoredChat, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        div()
            .flex_none()
            // The button's press is not the row's.
            .id(("sponsored-chat-button-box", ad.chat_id.0 as u64))
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Button::new(("sponsored-chat-menu", ad.chat_id.0 as u64))
                    .label(tr(keys::SEARCH_SPONSORED_BUTTON))
                    .xsmall()
                    .rounded_full()
                    .accessibility_label(tr(keys::Q_OPS_AD_OPTIONS))
                    .dropdown_menu(move |mut menu, window, cx| {
                        let info = advertiser_lines(&ad.sponsor_info, &ad.additional_info);
                        if !info.is_empty() {
                            let owner = owner.clone();
                            menu = menu
                                .submenu_with_icon(
                                    Some(gpui_kit::assets::IconName::Megaphone.into()),
                                    tr(keys::SPONSORED_INFO_MENU),
                                    window,
                                    cx,
                                    move |mut sub, _, _| {
                                        for line in &info {
                                            let (copied, owner) = (line.clone(), owner.clone());
                                            sub = sub.item(
                                                PopupMenuItem::new(line.clone()).on_click(
                                                    move |_, _, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                copied.clone(),
                                                            ),
                                                        );
                                                        let _ = owner.update(cx, |this, cx| {
                                                            this.set_note(StatusNote::info(tr(
                                                                keys::TEXT_COPIED,
                                                            )));
                                                            cx.notify();
                                                        });
                                                    },
                                                ),
                                            );
                                        }
                                        sub
                                    },
                                )
                                .separator();
                        }
                        let (about, about_ad) = (owner.clone(), ad.clone());
                        let (report, report_ad) = (owner.clone(), ad.clone());
                        let (hide, chat_id) = (owner.clone(), ad.chat_id);
                        menu.item(
                            PopupMenuItem::new(tr(keys::SPONSORED_MENU_REVENUED_ABOUT))
                                .icon(IconName::Info)
                                .on_click(move |_, _, cx| {
                                    let _ = about.update(cx, |this, cx| {
                                        this.message_ui.sponsored_about =
                                            Some(SponsoredAbout::for_search(&about_ad));
                                        cx.notify();
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(tr(keys::SPONSORED_MENU_REVENUED_REPORT))
                                .icon(IconName::Ban)
                                .on_click(move |_, _, cx| {
                                    let _ = report.update(cx, |this, cx| {
                                        let ad = report_ad.clone();
                                        this.open_box(DialogKind::SponsoredChatReport);
                                        this.quick_edit(
                                            |driver| driver.report_sponsored_chat(ad),
                                            cx,
                                        )
                                    });
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(tr(keys::Q_OPS_HIDE_ADS_PREMIUM))
                                .icon(IconName::CircleX)
                                .on_click(move |_, _, cx| {
                                    let _ = hide.update(cx, |this, cx| {
                                        if let Some(live) = this.live.as_mut() {
                                            let _ = live.driver.hide_sponsored_chats(chat_id);
                                        }
                                        cx.notify();
                                    });
                                }),
                        )
                    }),
            )
    }

    fn sponsored_chat_report(&self) -> Option<&SponsoredChatReport> {
        self.session().map(|s| &s.search.search.sponsored.report)
    }

    fn edit_sponsored_chat_report(
        &mut self,
        edit: impl FnOnce(&mut qiro::state::SponsoredChats),
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = self.live.as_mut() {
            edit(&mut live.driver.session.search.search.sponsored);
        } else if let Some(session) = self.demo_session.as_mut() {
            edit(&mut session.search.search.sponsored);
        }
        cx.notify();
    }

    pub(in crate::ui) fn close_sponsored_chat_report(&mut self, cx: &mut Context<Self>) {
        self.edit_sponsored_chat_report(|ads| ads.report = SponsoredChatReport::Idle, cx);
    }

    fn build_sponsored_chat_report_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close = QiroShell::on_close_kind(
            app,
            shell,
            DialogKind::SponsoredChatReport,
            |this, _, cx| this.close_sponsored_chat_report(cx),
        );
        app.update(cx, |this, cx| {
            let dialog = dialog.overlay(true).on_close(on_close);
            let report = this.sponsored_chat_report().cloned().unwrap_or_default();
            let asking = matches!(report, SponsoredChatReport::Asking { .. });
            let Some((page, has_back)) = report.page() else {
                return dialog;
            };
            let hover = crate::ui::pressable::hover_fill(cx.theme());
            let line = cx.theme().foreground.opacity(0.08);
            let muted = cx.theme().muted_foreground;
            let count = page.options.len();
            let mut group = div()
                .flex()
                .flex_col()
                .rounded(px(12.))
                .overflow_hidden()
                .bg(cx.theme().tokens.group_box)
                .when(asking, |group| group.opacity(0.6));
            for (index, option) in page.options.iter().enumerate() {
                let id = option.id.clone();
                group = group.child(
                    div()
                        .id(("sponsored-chat-report-option", index as u64))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .h(px(44.))
                        .px(px(14.))
                        .when(index > 0, |row| row.border_t_1().border_color(line))
                        .when(index == 0, |row| row.rounded_t(px(12.)))
                        .when(index + 1 == count, |row| row.rounded_b(px(12.)))
                        .cursor_pointer()
                        .text_size(px(14.))
                        .hover(move |style| style.bg(hover))
                        .role(gpui_kit::Role::Button)
                        .aria_label(option.text.clone())
                        .child(div().min_w_0().truncate().child(option.text.clone()))
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .size(px(16.))
                                .text_color(muted),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // The driver sends only from a step that asks.
                            if let Some(live) = this.live.as_mut()
                                && live.driver.pick_sponsored_chat_report(&id).is_err()
                            {
                                this.set_note(StatusNote::error(tr(
                                    keys::Q_CHAT_COULD_NOT_SEND_THE_REPORT,
                                )));
                            }
                            cx.notify();
                        })),
                );
            }
            let learn = (!has_back).then(|| {
                let link = tr(keys::REPORT_SPONSORED_REPORTED_LINK);
                let text = tr_with(keys::REPORT_SPONSORED_REPORTED_LEARN, &[("link", link)]);
                let app = app.downgrade();
                div()
                    .id("sponsored-chat-report-learn")
                    .px_1()
                    .text_size(px(13.))
                    .text_color(accent_strong())
                    .cursor_pointer()
                    .role(gpui_kit::Role::Link)
                    .aria_label(text.clone())
                    .child(text)
                    .on_click(move |_, _, cx| open_link_in(&app, AD_GUIDELINES_URL, cx))
            });
            let footer = div()
                .flex()
                .justify_end()
                .gap_2()
                .children(has_back.then(|| {
                    Button::new("sponsored-chat-report-back")
                        .label(tr(keys::Q_CHAT_BACK))
                        .ghost()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.edit_sponsored_chat_report(|ads| ads.report_back(), cx);
                        }))
                }))
                .child(
                    Button::new("sponsored-chat-report-close")
                        .label(tr(keys::CLOSE))
                        .ghost()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_sponsored_chat_report(cx);
                            this.close_kit_dialog_if_done(
                                DialogKind::SponsoredChatReport,
                                window,
                                cx,
                            );
                        })),
                );
            let title = page.title.clone();
            dialog.title(crate::ui::shell::dialog_title(title)).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w_full()
                    .min_w(px(360.))
                    .child(group)
                    .children(learn)
                    .child(footer),
            )
        })
    }
}

crate::ui::shell::register_dialogs! {
    /// The report of a sponsored chat found in the search.
    SponsoredChatReport => DialogSpec::new(
        5614,
        |app| app.sponsored_chat_report().is_some_and(|report| report.page().is_some()),
        QiroApp::build_sponsored_chat_report_dialog,
    )
    .close(|app, _, cx| app.close_sponsored_chat_report(cx)),
}

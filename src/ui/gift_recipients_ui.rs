//! "Gift Premium or Stars" (tdesktop `ChooseStarGiftRecipient`,
//! boxes/star_gift_box.cpp): the account itself, contacts with a birthday
//! around today, frequent contacts and the other contacts. A row opens the
//! gift picker for that person. Opened by the birthday suggestion when
//! several contacts celebrate, and by Settings > Premium Gifting. Who is
//! listed, and in what order, is `qiro::gift_recipients`.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::folder_share::finish_dialog;
use super::message_text::kit_avatar_element;
use super::payments_state::GiftPurpose;
use super::shell::{DialogKind, QiroShell};
use crate::ui::status_note::StatusNote;
use gpui_kit::component::button::*;
use gpui_kit::component::dialog::Dialog;
use gpui_kit::component::input::Input;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::*;
use gpui_kit::*;
use qiro::gift_recipients::{Heading, People, RowStatusIcon, Section, sections};
use qiro::lang::{keys, tr, tr_with};
use qiro::stars_gift::can_gift_stars;
use qiro::state::Session;
use qiro::telegram::envelope::ChatKind;

/// The avatar beside each name.
const AVATAR: f32 = 42.;
/// Rows drawn at once; the search narrows the rest.
const ROWS_MAX: usize = 200;

impl QiroApp {
    pub(super) fn open_gift_recipients(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_gift_recipients_for(GiftPurpose::Gift, window, cx);
    }

    /// The one recipient list, for a gift or for Stars (mokaGram
    /// `ChooseStarGiftRecipient` and the Stars gift box share it).
    pub(super) fn open_gift_recipients_for(
        &mut self,
        purpose: GiftPurpose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The field was made at start-up: its placeholder follows the
        // language in use now.
        self.payments.gift_recipient_search.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.set_placeholder(tr(keys::GIFT_RECIPIENT_SEARCH), window, cx);
        });
        if let Some(live) = self.live.as_mut()
            && live.driver.load_gift_recipients().is_err()
        {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULDNT_OPEN_THE_GIFTS)));
            cx.notify();
            return;
        }
        self.payments.gift_recipients = Some(purpose);
        self.open_box(DialogKind::GiftRecipients);
        cx.notify();
    }

    /// Retry on the failed contacts line: asks again, and says so when the
    /// request cannot even be sent.
    fn retry_gift_recipients(&mut self, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut()
            && live.driver.load_gift_recipients().is_err()
        {
            self.set_note(StatusNote::error(tr(keys::Q_MONEY_COULDNT_OPEN_THE_GIFTS)));
        }
        cx.notify();
    }

    fn close_gift_recipients(&mut self, cx: &mut Context<Self>) {
        self.payments.gift_recipients = None;
        cx.notify();
    }

    fn gift_recipient_picked(&mut self, user_id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let purpose = self.payments.gift_recipients;
        self.close_gift_recipients(cx);
        self.close_kit_dialog_if_done(DialogKind::GiftRecipients, window, cx);
        match purpose {
            Some(GiftPurpose::Stars) => {
                let name = self
                    .session()
                    .and_then(|s| s.user(user_id))
                    .map(|u| u.display_name())
                    .unwrap_or_default();
                self.open_stars_gift_for(user_id, &name, cx);
            }
            Some(GiftPurpose::Gift) | None => self.open_send_gift_to_user(user_id, window, cx),
        }
    }

    fn build_gift_recipients_dialog(
        app: &Entity<QiroApp>,
        shell: &Entity<QiroShell>,
        dialog: Dialog,
        cx: &mut App,
    ) -> Dialog {
        let on_close =
            QiroShell::on_close_kind(app, shell, DialogKind::GiftRecipients, |this, _, cx| {
                this.close_gift_recipients(cx);
            });
        app.update(cx, |this, cx| {
            let purpose = this.payments.gift_recipients.unwrap_or(GiftPurpose::Gift);
            let query = this
                .payments
                .gift_recipient_search
                .read(cx)
                .value()
                .to_string();
            let mut body = div().flex().flex_col().gap_1().child(
                div().pb_2().child(
                    Input::new(&this.payments.gift_recipient_search)
                        .aria_label(tr(keys::GIFT_RECIPIENT_SEARCH)),
                ),
            );
            if let Some(session) = this.session() {
                let contacts = &session.users_state.contacts;
                if contacts.error().is_some() {
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(tr(keys::Q_PEOPLE_COULDN_T_LOAD_CONTACTS))
                            .child(
                                Button::new("gift-recipients-retry")
                                    .label(tr(keys::Q_PEOPLE_RETRY))
                                    .secondary()
                                    .rounded_full()
                                    .small()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.retry_gift_recipients(cx);
                                    })),
                            ),
                    );
                } else if contacts.data().is_none() && this.live.is_some() {
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(Spinner::new().small())
                            .child(tr(keys::Q_PEOPLE_LOADING_CONTACTS)),
                    );
                }
                let mut shown = 0;
                for section in recipient_sections(session, &query, purpose) {
                    if let Some(heading) = section.heading {
                        body = body.child(heading_label(heading, cx));
                    }
                    for row in section.rows {
                        if shown == ROWS_MAX {
                            break;
                        }
                        shown += 1;
                        body = body.child(recipient_row(session, row.user_id, row.status, cx));
                    }
                }
            }
            // No footer Cancel: the header ✕ (or the back arrow over
            // Settings and Stars) closes (DESIGN.md «Шапка»).
            let title = match purpose {
                GiftPurpose::Gift => tr(keys::GIFT_PREMIUM_OR_STARS),
                GiftPurpose::Stars => tr(keys::GIFT_STARS_SUBTITLE),
            };
            finish_dialog(
                dialog,
                title.to_string(),
                body.into_any_element(),
                None,
                on_close,
            )
        })
    }
}

/// The chooser's sections from what the session knows today.
fn recipient_sections(session: &Session, query: &str, purpose: GiftPurpose) -> Vec<Section> {
    let today = qiro::local_time::civil_local(qiro::local_time::now_unix());
    let frequent: Vec<i64> = if session.search.search.top_chats_disabled {
        Vec::new()
    } else {
        session
            .search
            .search
            .top_chat_ids()
            .iter()
            .filter_map(|chat| match session.chats.get(&chat.0)?.kind {
                ChatKind::Private { user_id } => Some(user_id.0),
                _ => None,
            })
            .collect()
    };
    let contacts = session
        .users_state
        .contacts
        .data()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let stars = purpose == GiftPurpose::Stars;
    let people = People {
        // Stars go to someone else (`can_gift_stars`): no "for yourself" row.
        me: session.my_user_id.filter(|_| !stars),
        birthdays: &session.chat_list.suggestions.close_birthdays,
        frequent: &frequent,
        contacts,
        month: today.month,
        day: today.day,
    };
    sections(
        &people,
        query,
        |id| {
            session.gift_recipient_user(id).is_some()
                && (!stars
                    || session
                        .users
                        .get(&id)
                        .is_some_and(|u| can_gift_stars(u.id, session.my_user_id, u.is_bot)))
        },
        |id| {
            session
                .user(id)
                .map(|u| u.display_name())
                .unwrap_or_default()
        },
    )
}

fn heading_label(heading: Heading, cx: &App) -> impl IntoElement {
    let key = match heading {
        Heading::Birthdays => keys::GIFT_SUBTITLE_BIRTHDAYS,
        Heading::Frequent => keys::SETTINGS_TOP_PEERS_TITLE,
        Heading::Contacts => keys::CONTACTS_HEADER,
    };
    div()
        .pt_4()
        .pb_1()
        .px_3()
        .text_sm()
        .font_semibold()
        .text_color(cx.theme().muted_foreground)
        .child(tr(key))
}

fn recipient_row(
    session: &Session,
    user_id: i64,
    status: RowStatusIcon,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let name = session
        .user(user_id)
        .map(|user| user.display_name())
        .unwrap_or_default();
    let status = match status {
        RowStatusIcon::Yourself => Some(tr(keys::GIFT_SELF_STATUS).to_string()),
        RowStatusIcon::BirthdayToday => Some(tr_with(
            keys::GIFT_LIST_BIRTHDAY_STATUS_TODAY,
            &[("emoji", "\u{1F382}")],
        )),
        RowStatusIcon::BirthdayYesterday => {
            Some(tr(keys::GIFT_LIST_BIRTHDAY_STATUS_YESTERDAY).to_string())
        }
        RowStatusIcon::BirthdayTomorrow => {
            Some(tr(keys::GIFT_LIST_BIRTHDAY_STATUS_TOMORROW).to_string())
        }
        RowStatusIcon::Plain => None,
    };
    let label = match status.as_deref() {
        Some(status) => format!("{name}, {status}"),
        None => name.clone(),
    };
    let photo = session.user_photo_path(user_id).map(std::path::Path::new);
    let muted = cx.theme().muted_foreground;
    Button::new(("gift-recipient", user_id.unsigned_abs()))
        .ghost()
        .w_full()
        .h(px(56.))
        .rounded(px(12.))
        .accessibility_label(label)
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .w_full()
                .py_1()
                .child(kit_avatar_element(&name, photo, px(AVATAR)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .min_w_0()
                        .child(div().text_base().font_medium().truncate().child(name))
                        .children(
                            status.map(|status| div().text_sm().text_color(muted).child(status)),
                        ),
                ),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.gift_recipient_picked(user_id, window, cx);
        }))
        .into_any_element()
}

crate::ui::shell::register_dialogs! {
    /// "Gift Premium or Stars": pick who gets a gift.
    GiftRecipients => DialogSpec::new(
        3760,
        |app| app.payments.gift_recipients.is_some(),
        QiroApp::build_gift_recipients_dialog,
    )
    .close(|app, _, cx| app.close_gift_recipients(cx)),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "gift_recipients_tests.rs"]
mod tests;

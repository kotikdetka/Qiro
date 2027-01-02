//! Methods moved out of `message_menu_ui.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::status_note::StatusNote;
use qiro::lang::{keys, tr};

impl QiroApp {
    /// "Delete" on a row of the who-reacted list: the admin removes that
    /// member's reaction (`deleteMessageReactionsFromSender`), then the
    /// list is fetched again.
    pub(in crate::ui) fn delete_member_reaction(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        sender: MessageSender,
        cx: &mut Context<Self>,
    ) {
        self.screen.connection.set_note_for(
            &self.screen.windows,
            match self.live.as_mut() {
                Some(live) => match live
                    .driver
                    .delete_message_reactions_from(chat_id, message_id, sender)
                {
                    Ok(Some(_)) => StatusNote::silent(tr(keys::Q_CHAT_DELETING_REACTION)),
                    _ => StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_DELETE_THE_REACTION)),
                },
                None => StatusNote::info(tr(keys::Q_CHAT_REACTION_DELETION_NEEDS_A_LIVE)),
            },
        );
        cx.notify();
    }

    /// Whether "Report" stands on `sender`'s row of the who-reacted list:
    /// not for yourself or a contact, and not where you delete instead.
    pub(super) fn can_report_reaction(
        &self,
        actions: Option<MessageActions>,
        sender: MessageSender,
    ) -> bool {
        actions.is_some_and(|a| a.can_report_reactions && !a.can_delete_reactions)
            && match sender {
                MessageSender::User { user_id } => self.session().is_some_and(|session| {
                    session.my_user_id != Some(user_id)
                        && !session.user(user_id).is_some_and(|user| user.is_contact)
                }),
                MessageSender::Chat { .. } => true,
            }
    }

    /// The "Report reaction" box (`ReportReactionBox`): with "Ban user"
    /// ticked for who may restrict members.
    pub(super) fn ask_report_reaction(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        sender: MessageSender,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let banned = match sender {
            MessageSender::User { user_id }
                if self
                    .session()
                    .is_some_and(|session| session.chat_can_restrict_members(chat_id)) =>
            {
                Some(user_id)
            }
            _ => None,
        };
        let ban = std::rc::Rc::new(std::cell::Cell::new(true));
        let app = self.scoped_app(cx);
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (app, ban) = (app.clone(), ban.clone());
            let ticked = ban.clone();
            alert
                .title(tr(keys::REPORT_REACTION_TITLE))
                .description(tr(keys::REPORT_REACTION_ABOUT))
                .when(banned.is_some(), |alert| {
                    alert.content(move |content, _, _| {
                        let ban = ban.clone();
                        content.child(
                            gpui_kit::component::checkbox::Checkbox::new("report-reaction-ban")
                                .label(tr(keys::REPORT_AND_BAN_BUTTON))
                                .checked(ban.get())
                                .on_click(move |checked, window, _| {
                                    ban.set(*checked);
                                    window.refresh();
                                }),
                        )
                    })
                })
                .ok_text(tr(keys::REPORT_BUTTON))
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .cancel_text(tr(keys::CANCEL))
                .show_cancel(true)
                .on_ok(move |_, _, cx| {
                    let banned = banned.filter(|_| ticked.get());
                    let _ = app.update(cx, |this, cx| {
                        let sent = this.quick_edit(
                            |driver| driver.report_message_reactions(chat_id, message_id, sender),
                            cx,
                        );
                        if let (true, Some(user_id), Some(live)) =
                            (sent, banned, this.live.as_mut())
                        {
                            let note = match live.driver.ban_chat_member(chat_id, user_id, 0) {
                                Ok(Some(_)) => {
                                    crate::ui::undo::restricted_note(chat_id, user_id, true, None)
                                }
                                Ok(None) => return,
                                Err(_) => StatusNote::error(tr(keys::Q_CORE_NOT_CONNECTED)),
                            };
                            this.set_note(note);
                        }
                    });
                    true
                })
        });
    }

    /// The admin checkboxes the delete box adds for `message_id`
    /// (`boxes/moderate_messages_box.cpp`): Report Spam, Delete all from
    /// the user, Ban the user. `None` when nothing applies.
    pub(in crate::ui) fn moderation_offer(
        &self,
        chat_id: ChatId,
        message: &qiro::state::HistoryMessage,
        actions: Option<MessageActions>,
    ) -> Option<ModerationOffer> {
        use qiro::moderation::{GroupFlavor, ModerateInput, moderate_options};
        let session = self.session()?;
        let flavor = self.group_flavor(chat_id)?;
        let MessageSender::User { user_id } = message.sender? else {
            return None;
        };
        let actions = actions?;
        // The sender's standing, when the admin list is loaded; a plain
        // member otherwise (TDLib rejects a ban it does not allow).
        let (sender_status, sender_can_be_edited) = match session.groups.admin_lists.get(&chat_id.0)
        {
            Some(qiro::state::AdminListFetch::Loaded(list)) => list
                .iter()
                .find(|entry| entry.user_id == user_id)
                .map_or((ChannelMemberStatus::Member, false), |entry| {
                    if entry.is_owner {
                        (ChannelMemberStatus::Creator, false)
                    } else {
                        (ChannelMemberStatus::Administrator, entry.can_be_edited)
                    }
                }),
            _ => (ChannelMemberStatus::Member, false),
        };
        let options = moderate_options(&ModerateInput {
            flavor,
            sender_is_user: true,
            sender_is_self: message.is_outgoing || session.my_user_id == Some(user_id),
            can_report_spam: actions.can_report_supergroup_spam,
            can_delete_for_all: actions.can_be_deleted_for_all_users,
            // "Delete all reactions" goes with "Delete all messages".
            can_delete_reactions: actions.can_be_deleted_for_all_users
                && flavor == GroupFlavor::Supergroup,
            viewer_can_restrict: session.chat_can_restrict_members(chat_id),
            sender_status,
            sender_can_be_edited,
        });
        options.any().then(|| ModerationOffer {
            chat_id,
            user_id,
            user_name: session
                .user(user_id)
                .map(|u| u.display_name())
                .unwrap_or_else(|| tr(keys::Q_CHAT_THIS_USER).into()),
            options,
            can_restrict_instead: flavor == GroupFlavor::Supergroup && options.ban_or_restrict,
        })
    }
}

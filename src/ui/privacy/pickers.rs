//! Choosing who a Privacy list takes (tdesktop `BlockPeerBoxController`,
//! `PrivacyExceptionsBoxController`): photo, name and status, the search on
//! top.
#![deny(clippy::indexing_slicing)]

use super::{PrivacyEditorTarget, PrivacyExceptionKind, QiroApp};
use crate::ui::chrome::chat_picker::{ChatPicker, PickChat};
use crate::ui::privacy_layer::ExceptionPicker;
use gpui_kit::*;
use qiro::lang::{keys, tr};
use qiro::privacy::PrivacyRuleDetail;
use qiro::state::Session;
use qiro::telegram::envelope::ChatKind;
use std::collections::HashSet;

/// The people a list can take: those with a chat first, in the chat list's
/// order, then the rest of the contacts by name. Never you, Telegram itself
/// or anyone in `taken`.
fn people(session: &Session, taken: &[&[i64]]) -> Vec<PickChat> {
    let mut seen: HashSet<i64> = taken.iter().flat_map(|ids| ids.iter().copied()).collect();
    seen.extend(session.my_user_id);
    let with_chat = session
        .ordered_chats()
        .into_iter()
        .filter(|chat| !session.is_replies_chat(chat.id))
        .filter_map(|chat| match chat.kind {
            ChatKind::Private { user_id } => Some((user_id.0, chat.title.clone())),
            _ => None,
        });
    let contacts = session
        .contact_rows()
        .into_iter()
        .map(|row| (row.user_id, row.name));
    with_chat
        .chain(contacts)
        .filter(|(id, _)| !qiro::profile_cover::is_service_user(*id) && seen.insert(*id))
        .map(|(id, name)| PickChat::new(id, name))
        .collect()
}

/// The groups an exception list can take (the rule then covers their
/// members).
fn groups(session: &Session, detail: &PrivacyRuleDetail) -> Vec<PickChat> {
    session
        .ordered_chats()
        .into_iter()
        .filter(|chat| {
            matches!(
                chat.kind,
                ChatKind::BasicGroup { .. }
                    | ChatKind::Supergroup {
                        is_channel: false,
                        ..
                    }
            )
        })
        .filter(|chat| {
            !detail.always_chats.contains(&chat.id.0) && !detail.never_chats.contains(&chat.id.0)
        })
        .map(|chat| PickChat::new(chat.id.0, chat.title.clone()))
        .collect()
}

impl QiroApp {
    /// "Block user", over the Privacy page.
    pub(crate) fn privacy_block_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.privacy.layer.block_picker_open() {
            return None;
        }
        let session = self.session()?;
        let people = people(session, &[session.settings.blocked_ids()]);
        let body = self.people_picker("privacy-block-pick", people, cx, |this, id, cx| {
            this.block_user(id, cx);
        });
        Some(self.privacy_shell(cx, "block", tr(keys::BLOCKED_LIST_CONFIRM_OK), body))
    }

    /// The page of the exceptions box that adds a person or a group.
    pub(super) fn exception_picker_page(
        &self,
        target: PrivacyEditorTarget,
        kind: PrivacyExceptionKind,
        detail: &PrivacyRuleDetail,
        cx: &mut Context<Self>,
    ) -> Option<(&'static str, AnyElement)> {
        let session = self.session()?;
        match self.privacy.layer.exception_picker() {
            ExceptionPicker::Closed => None,
            ExceptionPicker::Contacts => {
                let people = people(session, &[&detail.always, &detail.never]);
                let body =
                    self.people_picker("privacy-picker-user", people, cx, move |this, id, cx| {
                        this.edit_exception(target, kind, id, true, cx);
                    });
                Some((tr(keys::Q_PREFS_CHOOSE_A_CONTACT), body))
            }
            ExceptionPicker::Groups => {
                let picker = ChatPicker::new(
                    cx.entity(),
                    "privacy-picker-chat",
                    groups(session, detail),
                    move |this, id, _, cx| this.edit_exception_chat(target, kind, id, true, cx),
                )
                .texts(
                    tr(keys::Q_PREFS_NO_MORE_GROUPS),
                    tr(keys::BOT_CHATS_NOT_FOUND),
                );
                Some((tr(keys::Q_PREFS_CHOOSE_A_GROUP), picker.into_any_element()))
            }
        }
    }

    /// The list of `people`; with none, why (still loading, failed, all
    /// taken).
    fn people_picker(
        &self,
        row_id: &'static str,
        people: Vec<PickChat>,
        cx: &mut Context<Self>,
        on_pick: impl Fn(&mut Self, i64, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        if people.is_empty() {
            return self.empty_contact_picker_note(cx);
        }
        ChatPicker::new(cx.entity(), row_id, people, move |this, id, _, cx| {
            on_pick(this, id, cx);
        })
        .texts(
            tr(keys::Q_PREFS_NO_MORE_CONTACTS),
            tr(keys::BLOCKED_LIST_NOT_FOUND),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    use qiro::diagnostics::MemorySink;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    #[test]
    fn the_list_leaves_out_yourself_and_everyone_already_in_it() {
        let sink = Arc::new(MemorySink::default());
        let mut session = Session::new(qiro::ids::AccountKey::primary(), sink.clone());
        super::super::apply_ready_privacy(&mut session, &sink, &AtomicU64::new(0));
        let ids = |taken: &[&[i64]], session: &Session| -> Vec<i64> {
            people(session, taken).iter().map(|row| row.id).collect()
        };
        assert_eq!(ids(&[&[63]], &session), [62, 61], "by name");
        session.my_user_id = Some(61);
        assert_eq!(ids(&[&[63]], &session), [62]);
    }
}

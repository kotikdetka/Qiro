use super::*;
use crate::diagnostics::MemorySink;
use crate::telegram::client::copy_and_parse;
use crate::telegram::envelope::MemberStatus;
use std::sync::atomic::AtomicU64;

static SEQ: AtomicU64 = AtomicU64::new(0);

const GROUP: ChatId = ChatId(-900);

fn apply(session: &mut Session, json: &str) {
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    session.apply(copy_and_parse(json, &SEQ, &sink).expect("envelope"));
}

fn ids(rows: &[AddPeopleRow]) -> Vec<i64> {
    rows.iter().map(|row| row.user_id).collect()
}

fn member(user_id: i64) -> ParsedChatMember {
    ParsedChatMember {
        member_id: MessageSender::User { user_id },
        standing: MemberStatus::Member,
        tag: String::new(),
        inviter_user_id: 0,
        joined_chat_date: 0,
    }
}

/// A group with members 10 (a contact too) and 11, and contact 20 outside.
fn seeded(can_add: bool) -> Session {
    let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
    let mut session = Session::new(crate::ids::AccountKey::primary(), sink);
    session.my_user_id = Some(1);
    for (id, name) in [(1, "Me"), (10, "Dana"), (11, "Omer"), (20, "Yael")] {
        apply(
            &mut session,
            &format!(
                r#"{{"@type":"updateUser","user":{{"@type":"user","id":{id},"first_name":"{name}","type":{{"@type":"userTypeRegular"}}}}}}"#
            ),
        );
    }
    apply(
        &mut session,
        &format!(
            r#"{{"@type":"updateNewChat","chat":{{"@type":"chat","id":{},"title":"Group","type":{{"@type":"chatTypeBasicGroup","basic_group_id":900}},"permissions":{{"@type":"chatPermissions","can_invite_users":{can_add}}},"unread_count":0}}}}"#,
            GROUP.0
        ),
    );
    session
        .users_state
        .contacts
        .insert_data_if_missing(|| vec![10, 20]);
    session.groups.basic_group_members.insert(
        GROUP.0,
        SupergroupMembersFetch::Loaded {
            members: vec![member(1), member(10), member(11)],
            total_count: 3,
        },
    );
    session
}

#[test]
fn members_come_first_and_are_not_repeated_among_contacts() {
    let session = seeded(true);
    let view = session.call_invite_view(Some(GROUP), &[11], &CallInvitePicks::default(), "");
    assert_eq!(ids(&view.members), [10, 11]);
    assert_eq!(ids(&view.people.rows), [20]);
    let in_call = view.members.last().expect("Omer");
    assert!(in_call.already_in && in_call.checked);
    assert_eq!(view.first_pickable(), Some((10, true)));
}

#[test]
fn a_picked_member_stays_known_as_one_when_the_list_goes() {
    let mut session = seeded(true);
    let mut picks = CallInvitePicks::default();
    picks.toggle(10, true);
    session.groups.basic_group_members.clear();
    let view = session.call_invite_view(Some(GROUP), &[], &picks, "");
    assert_eq!(ids(&view.members), [10]);
    assert_eq!(ids(&view.people.rows), [20]);
    picks.toggle(20, false);
    assert_eq!(picks.all(), [10, 20]);
    picks.toggle(10, true);
    assert_eq!(picks.all(), [20]);
}

#[test]
fn contacts_are_listed_only_where_they_can_be_added() {
    let session = seeded(false);
    let view = session.call_invite_view(Some(GROUP), &[], &CallInvitePicks::default(), "");
    assert_eq!(ids(&view.members), [10, 11]);
    assert!(view.people.rows.is_empty());
    let view = session.call_invite_view(None, &[], &CallInvitePicks::default(), "");
    assert!(view.members.is_empty(), "a conference call has no group");
    assert_eq!(view.people.rows.len(), 2);
}

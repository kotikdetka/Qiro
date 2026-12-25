use super::*;
use crate::telegram::envelope::parse_chat_event;

fn line_in(is_channel: bool, action: &str) -> Option<LogLine> {
    let names = |sender: &MessageSender| match sender {
        MessageSender::User { user_id: 1 } => LogName {
            name: "Ann".into(),
            username: None,
        },
        MessageSender::User { .. } => LogName {
            name: "Bob".into(),
            username: Some("bob".into()),
        },
        MessageSender::Chat { .. } => LogName {
            name: "News".into(),
            username: None,
        },
    };
    let context = LogContext {
        is_channel,
        my_id: 1,
        supergroup_id: 77,
        anyone_can_invite: false,
        now: civil_local(1_800_000_000),
        names: &names,
    };
    let json = format!(
        r#"{{"id":5,"date":1700000000,"member_id":{{"@type":"messageSenderUser","user_id":1}},"action":{action}}}"#
    );
    let value = serde_json::from_str(&json).expect("event json");
    event_line(&parse_chat_event(&value).expect("event"), &context)
}

fn line(action: &str) -> LogLine {
    line_in(false, action).expect("a line")
}

const ADMIN: &str = r#"{"@type":"chatMemberStatusAdministrator","rights":{"@type":"chatAdministratorRights","can_change_info":true,"can_pin_messages":true}}"#;
const MEMBER: &str = r#"{"@type":"chatMemberStatusMember"}"#;
const CREATOR: &str = r#"{"@type":"chatMemberStatusCreator"}"#;

fn promoted(old: &str, new: &str) -> String {
    format!(
        r#"{{"@type":"chatEventMemberPromoted","user_id":2,"old_status":{old},"new_status":{new}}}"#
    )
}

fn photo(caption: &str, file: i32) -> String {
    format!(
        r#"{{"id":9,"content":{{"@type":"messagePhoto","photo":{{"sizes":[{{"type":"x","width":10,"height":10,"photo":{{"@type":"file","id":{file}}}}}]}},"caption":{{"text":"{caption}","entities":[]}}}}}}"#
    )
}

fn edited(old: &str, new: &str) -> LogLine {
    line(&format!(
        r#"{{"@type":"chatEventMessageEdited","old_message":{old},"new_message":{new}}}"#
    ))
}

#[test]
fn new_rights_are_listed_with_what_was_added_and_taken_away() {
    assert_eq!(
        line(&promoted(MEMBER, ADMIN)).line.text,
        "Ann changed privileges for Bob (@bob)\n\n+Change info\n+Pin messages"
    );
    assert_eq!(
        line(&promoted(ADMIN, MEMBER)).line.text,
        "Ann changed privileges for Bob (@bob)\n\n\u{2212}Change info\n\u{2212}Pin messages"
    );
}

#[test]
fn an_ownership_transfer_is_one_line() {
    assert!(line_in(false, &promoted(CREATOR, ADMIN)).is_none());
    let text = line(&promoted(ADMIN, CREATOR)).line.text;
    assert!(text.contains("transferred ownership"), "{text}");
}

#[test]
fn a_ban_and_a_restriction_say_until_when() {
    let changed = |new: &str| {
        line(&format!(
            r#"{{"@type":"chatEventMemberRestricted","member_id":{{"@type":"messageSenderUser","user_id":2}},"old_status":{MEMBER},"new_status":{new}}}"#
        ))
        .line
        .text
    };
    assert_eq!(
        changed(r#"{"@type":"chatMemberStatusBanned","banned_until_date":0}"#),
        "Ann banned Bob (@bob)"
    );
    let until = sentence_stamp(&civil_local(1_900_000_000), &civil_local(1_800_000_000));
    let ban = changed(r#"{"@type":"chatMemberStatusBanned","banned_until_date":1900000000}"#);
    assert!(ban.ends_with(&format!("until {until}")), "{ban}");
    let restricted = changed(
        r#"{"@type":"chatMemberStatusRestricted","is_member":true,"restricted_until_date":0,"permissions":{"@type":"chatPermissions","can_send_basic_messages":true}}"#,
    );
    assert!(restricted.starts_with("Ann changed restrictions for Bob (@bob) indefinitely\n\n"));
    assert!(restricted.contains("\u{2212}Send polls"), "{restricted}");
    assert!(!restricted.contains("Send messages"), "{restricted}");
}

#[test]
fn an_edit_says_whether_the_caption_or_the_media_changed() {
    let caption = edited(&photo("old", 1), &photo("new", 1));
    assert_eq!(caption.line.text, "Ann edited caption:");
    let quote = caption.body.and_then(|body| body.quote).expect("former");
    assert_eq!(quote.1.text, "old");
    let media = edited(&photo("same", 1), &photo("same", 2));
    assert_ne!(media.line.text, "Ann edited caption:");
    assert!(media.body.is_some_and(|body| body.quote.is_none()));
}

#[test]
fn a_new_username_shows_both_links() {
    let changed =
        line(r#"{"@type":"chatEventUsernameChanged","old_username":"old","new_username":"new"}"#);
    let body = changed.body.expect("links");
    assert_eq!(body.text.text, "https://t.me/new");
    assert_eq!(body.quote.expect("former").1.text, "https://t.me/old");
}

#[test]
fn a_channel_has_its_own_wording() {
    let action = r#"{"@type":"chatEventMemberJoined"}"#;
    let texts = [false, true].map(|channel| line_in(channel, action).map(|l| l.line.text));
    assert_eq!(texts[0].as_deref(), Some("Ann joined the group"));
    assert_eq!(texts[1].as_deref(), Some("Ann joined the channel"));
}

#[test]
fn only_a_reportable_deletion_can_be_reported() {
    let deleted = |can: bool| {
        line(&format!(
            r#"{{"@type":"chatEventMessageDeleted","message":{},"can_report_anti_spam_false_positive":{can}}}"#,
            photo("spam", 1)
        ))
        .false_positive
    };
    assert_eq!(deleted(true), Some(9));
    assert_eq!(deleted(false), None);
}

#[test]
fn names_and_links_keep_their_places_in_the_text() {
    let created = line(
        r#"{"@type":"chatEventForumTopicCreated","topic_info":{"chat_id":5,"forum_topic_id":3,"name":"Ideas","icon":{"color":1,"custom_emoji_id":"42"}}}"#,
    )
    .line;
    for entity in &created.entities {
        let shown = created.text.get(entity.utf8_start..entity.utf8_end);
        match &entity.kind {
            TextEntityKind::Bold | TextEntityKind::MentionName { .. } => {
                assert_eq!(shown, Some("Ann"));
            }
            TextEntityKind::CustomEmoji { custom_emoji_id } => {
                assert_eq!((shown, *custom_emoji_id), (Some(EMOJI_PLACE), 42));
            }
            TextEntityKind::TextUrl { url } => {
                assert_eq!(url, "https://t.me/c/77/3");
                assert_eq!(shown, Some("🙂 Ideas"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(created.entities.len(), 4);
}

//! Screenshot demos: the buttons under a profile's name and its More
//! menu, for a contact, a location-based group and a channel.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::{DemoSpec, register_demos};
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::ChatId;
use qiro::state::{GroupsPurpose, InfoPanelTarget, MemberListFilter, RequestPurpose, Session};
use qiro::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

register_demos![
    DemoSpec::chats(
        "ready-profile-user",
        "screenshot demo — contact profile actions"
    )
    .setup(QiroApp::demo_profile_user),
    DemoSpec::chats(
        "ready-profile-group",
        "screenshot demo — group profile actions"
    )
    .setup(QiroApp::demo_profile_group),
    DemoSpec::chats(
        "ready-profile-channel",
        "screenshot demo — channel profile actions"
    )
    .setup(QiroApp::demo_profile_channel),
    DemoSpec::chats(
        "ready-profile-channel-admin",
        "screenshot demo — channel profile actions for its owner (Add Story)"
    )
    .setup(QiroApp::demo_profile_channel_owner),
    DemoSpec::chats(
        "ready-profile-modal-group",
        "screenshot demo — group profile layer with its members, scrolled to the end"
    )
    .setup(QiroApp::demo_profile_modal_group),
];

const PROFILE_USER: i64 = 81;
const PROFILE_GROUP: i64 = 82;
const PROFILE_CHANNEL: i64 = 83;

fn apply_all(session: &mut Session, sink: &Arc<MemorySink>, seq: &AtomicU64, jsons: &[String]) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    for json in jsons {
        if let Some(owned) = copy_and_parse(json, seq, &dyn_sink) {
            session.apply(owned);
        }
    }
}

fn listed_chat(id: i64, title: &str, kind: &str) -> [String; 2] {
    [
        format!(
            r#"{{"@type":"updateNewChat","chat":{{"id":{id},"title":"{title}","type":{kind},"can_be_reported":true,"unread_count":0}}}}"#
        ),
        format!(
            r#"{{"@type":"updateChatPosition","chat_id":{id},"position":{{"@type":"chatPosition","list":{{"@type":"chatListMain"}},"order":"70","is_pinned":false}}}}"#
        ),
    ]
}

fn apply_group(session: &mut Session, sink: &Arc<MemorySink>, seq: &AtomicU64) {
    let mut jsons: Vec<String> = listed_chat(
        PROFILE_GROUP,
        "Qiro Berlin",
        &format!(
            r#"{{"@type":"chatTypeSupergroup","supergroup_id":{PROFILE_GROUP},"is_channel":false}}"#
        ),
    )
    .into();
    jsons.extend([
        format!(
            r#"{{"@type":"updateSupergroup","supergroup":{{"@type":"supergroup","id":{PROFILE_GROUP},"is_channel":false,"has_location":true,"usernames":{{"@type":"usernames","active_usernames":["qiroberlin","qiro_de","berlinqiro"],"disabled_usernames":[],"editable_username":"qiroberlin","collectible_usernames":[]}},"status":{{"@type":"chatMemberStatusMember"}},"member_count":1284}}}}"#
        ),
        format!(
            r#"{{"@type":"updateSupergroupFullInfo","supergroup_id":{PROFILE_GROUP},"supergroup_full_info":{{"description":"Qiro users in Berlin: meetups, tips and help.","member_count":1284,"location":{{"@type":"chatLocation","location":{{"latitude":52.5219,"longitude":13.4132}},"address":"Alexanderplatz, Berlin"}}}}}}"#
        ),
        format!(
            r#"{{"@type":"updateChatOnlineMemberCount","chat_id":{PROFILE_GROUP},"online_member_count":37}}"#
        ),
    ]);
    apply_all(session, sink, seq, &jsons);
}

/// Twelve members of `PROFILE_GROUP`, the viewer its owner: an owner
/// and an admin rank, the rest plain.
fn apply_group_members(session: &mut Session, sink: &Arc<MemorySink>, seq: &AtomicU64) {
    let chat = ChatId(PROFILE_GROUP);
    let request = session.request(
        RequestPurpose::Groups(GroupsPurpose::GetSupergroupMembers {
            filter: MemberListFilter::Recent,
        }),
        Some(chat),
    );
    session
        .groups
        .note_member_first((PROFILE_GROUP, MemberListFilter::Recent), request, "");
    let names = [
        "Mira Stein",
        "Jonas Berg",
        "Ada Klein",
        "Tom Weber",
        "Lea Roth",
        "Ben Hart",
        "Noor Aziz",
        "Ivo Lang",
        "Sara Brandt",
        "Kai Fischer",
        "Ella Voss",
        "Paul Rehn",
    ];
    let mut jsons = vec![format!(
        r#"{{"@type":"updateSupergroup","supergroup":{{"@type":"supergroup","id":{PROFILE_GROUP},"is_channel":false,"member_count":1284,"status":{{"@type":"chatMemberStatusCreator","custom_title":"","is_anonymous":false,"is_member":true}}}}}}"#
    )];
    let mut members = Vec::new();
    for (n, name) in (8201_i64..).zip(names) {
        let (first, last) = name.split_once(' ').unwrap_or((name, ""));
        jsons.push(format!(
            r#"{{"@type":"updateUser","user":{{"@type":"user","id":{n},"first_name":"{first}","last_name":"{last}","status":{{"@type":"userStatusRecently"}},"type":{{"@type":"userTypeRegular"}}}}}}"#
        ));
        let status = match n {
            8201 => r#"{"@type":"chatMemberStatusCreator","custom_title":"","is_anonymous":false,"is_member":true}"#.to_string(),
            8202 => r#"{"@type":"chatMemberStatusAdministrator","custom_title":"","can_be_edited":false,"rights":{"@type":"chatAdministratorRights","can_manage_chat":true}}"#.to_string(),
            _ => r#"{"@type":"chatMemberStatusMember"}"#.to_string(),
        };
        members.push(format!(
            r#"{{"@type":"chatMember","member_id":{{"@type":"messageSenderUser","user_id":{n}}},"tag":"","inviter_user_id":0,"joined_chat_date":1760000000,"status":{status}}}"#
        ));
    }
    jsons.push(format!(
        r#"{{"@type":"chatMembers","@extra":"{}","total_count":12,"members":[{}]}}"#,
        request.0,
        members.join(",")
    ));
    apply_all(session, sink, seq, &jsons);
}

impl QiroApp {
    /// The group's profile as the centered layer, its members block
    /// scrolled into view: the one body scrolls and the corners cut it.
    fn demo_profile_modal_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            apply_group(session, &self.demo_ui.sink, &self.demo_ui.seq);
            session.open_chat(ChatId(PROFILE_GROUP));
        }
        self.open_profile_modal_target(InfoPanelTarget::Supergroup(PROFILE_GROUP), window, cx);
        if let Some(session) = self.demo_session.as_mut() {
            apply_group_members(session, &self.demo_ui.sink, &self.demo_ui.seq);
        }
        self.inline_members.scroll.scroll_to_bottom();
        self.set_note(StatusNote::silent("screenshot demo — group profile layer"));
        cx.notify();
    }

    fn demo_profile_user(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            let extra = session.request_for_user(RequestPurpose::GetUserFullInfo, PROFILE_USER);
            let mut jsons = vec![format!(
                r#"{{"@type":"updateUser","user":{{"id":{PROFILE_USER},"first_name":"Lena","last_name":"Vogel","phone_number":"15550101081","is_contact":true,"usernames":{{"@type":"usernames","active_usernames":["lenavogel"],"disabled_usernames":[],"editable_username":"lenavogel"}},"type":{{"@type":"userTypeRegular"}}}}}}"#
            )];
            jsons.extend(listed_chat(
                PROFILE_USER,
                "Lena Vogel",
                &format!(r#"{{"@type":"chatTypePrivate","user_id":{PROFILE_USER}}}"#),
            ));
            jsons.push(format!(
                r#"{{"@type":"userFullInfo","@extra":"{}","bio":{{"@type":"formattedText","text":"Product designer, Berlin.","entities":[]}},"can_be_called":true}}"#,
                extra.0
            ));
            apply_all(session, &self.demo_ui.sink, &self.demo_ui.seq, &jsons);
        }
        self.open_info_panel_target(InfoPanelTarget::User(PROFILE_USER), window, cx);
        self.set_note(StatusNote::silent("screenshot demo — contact profile"));
        cx.notify();
    }

    fn demo_profile_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            apply_group(session, &self.demo_ui.sink, &self.demo_ui.seq);
            session.open_chat(ChatId(PROFILE_GROUP));
        }
        self.open_info_panel_target(InfoPanelTarget::Supergroup(PROFILE_GROUP), window, cx);
        self.set_note(StatusNote::silent("screenshot demo — group profile"));
        cx.notify();
    }

    fn demo_profile_channel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_profile_channel_as(r#"{"@type":"chatMemberStatusMember"}"#, window, cx);
    }

    fn demo_profile_channel_owner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.demo_profile_channel_as(
            r#"{"@type":"chatMemberStatusCreator","custom_title":"","is_anonymous":false,"is_member":true}"#,
            window,
            cx,
        );
    }

    fn demo_profile_channel_as(
        &mut self,
        status: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(session) = self.demo_session.as_mut() {
            self.demo_ui.seq.store(session.last_seq, Ordering::SeqCst);
            apply_group(session, &self.demo_ui.sink, &self.demo_ui.seq);
            let mut jsons: Vec<String> = listed_chat(
                PROFILE_CHANNEL,
                "Qiro Releases",
                &format!(
                    r#"{{"@type":"chatTypeSupergroup","supergroup_id":{PROFILE_CHANNEL},"is_channel":true}}"#
                ),
            )
            .into();
            jsons.extend([
                format!(
                    r#"{{"@type":"updateSupergroup","supergroup":{{"@type":"supergroup","id":{PROFILE_CHANNEL},"is_channel":true,"usernames":{{"@type":"usernames","active_usernames":["qiroreleases"],"disabled_usernames":[],"editable_username":"qiroreleases","collectible_usernames":[]}},"status":{status},"member_count":20480}}}}"#
                ),
                format!(
                    r#"{{"@type":"updateSupergroupFullInfo","supergroup_id":{PROFILE_CHANNEL},"supergroup_full_info":{{"description":"New Qiro versions and what changed.","member_count":20480,"linked_chat_id":{PROFILE_GROUP},"can_send_gift":true}}}}"#
                ),
            ]);
            apply_all(session, &self.demo_ui.sink, &self.demo_ui.seq, &jsons);
            session.open_chat(ChatId(PROFILE_CHANNEL));
        }
        self.open_info_panel_target(InfoPanelTarget::Supergroup(PROFILE_CHANNEL), window, cx);
        self.set_note(StatusNote::silent("screenshot demo — channel profile"));
        cx.notify();
    }
}

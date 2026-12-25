//! Connect-driver tests: search upgrades (server chats, public posts,
//! hashtag scopes, frequent contacts, removing recents).
use super::super::*;
use super::*;
use crate::diagnostics::{DiagnosticSink, MemorySink};
use crate::ids::{AccountKey, ChatId};
use crate::platform::MemorySecretStore;
use crate::search_filters::{GlobalSearchFilters, SearchScope};
use crate::state::Session;
use crate::telegram::client::copy_and_parse;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

struct Fixture {
    driver: ConnectDriver<Arc<RecordingSender>>,
    recorder: Arc<RecordingSender>,
    sink: Arc<dyn DiagnosticSink>,
    seq: AtomicU64,
    _dir: std::path::PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let store = MemorySecretStore::new();
        let (dir, prepared) = prepared_tmp(&store);
        let sink: Arc<dyn DiagnosticSink> = Arc::new(MemorySink::new());
        let recorder = Arc::new(RecordingSender::new());
        let session = Session::new(AccountKey::primary(), sink.clone());
        let driver = ConnectDriver::new(session, recorder.clone(), test_credentials(), prepared);
        let mut fx = Self {
            driver,
            recorder,
            sink,
            seq: AtomicU64::new(0),
            _dir: dir,
        };
        fx.feed(r#"{"@type":"updateAuthorizationState","authorization_state":{"@type":"authorizationStateReady"}}"#);
        fx.recorder.sent.lock().unwrap().clear();
        fx
    }

    fn feed(&mut self, json: &str) {
        self.driver
            .ingest(copy_and_parse(json, &self.seq, &self.sink).unwrap())
            .unwrap();
    }

    fn requests(&self, type_name: &str) -> Vec<Value> {
        let needle = format!("\"@type\":\"{type_name}\"");
        self.recorder
            .snapshot()
            .iter()
            .filter(|j| j.contains(&needle))
            .map(|j| serde_json::from_str(j).unwrap())
            .collect()
    }
}

#[test]
fn a_typed_search_also_asks_the_server_for_chats() {
    let mut fx = Fixture::new();
    commit_typed_search(&mut fx.driver, "alice");
    let server = fx.requests("searchChatsOnServer");
    assert_eq!(server.len(), 1);
    assert_eq!(server[0]["query"], "alice");
    // It rides along: the three gating requests are still all sent.
    assert_eq!(fx.requests("searchChats").len(), 1);
    assert_eq!(fx.requests("searchPublicChats").len(), 1);
    assert_eq!(fx.requests("searchMessages").len(), 1);
}

#[test]
fn public_posts_scope_sends_only_the_posts_request() {
    let mut fx = Fixture::new();
    fx.driver
        .set_search_query("dune")
        .map(|outcome| match outcome {
            SearchQueryOutcome::Debounced { token } => {
                fx.driver.commit_debounced_search(token).unwrap();
            }
            other => panic!("{other:?}"),
        })
        .unwrap();
    let before = fx.recorder.snapshot().len();
    fx.driver
        .set_search_filters(GlobalSearchFilters::default().in_scope(SearchScope::PublicPosts))
        .unwrap();
    let sent = fx.recorder.snapshot();
    // The quota check is free and rides along; the search itself is one
    // request.
    let new: Vec<&String> = sent
        .iter()
        .skip(before)
        .filter(|json| !json.contains("getPublicPostSearchLimits"))
        .collect();
    assert_eq!(new.len(), 1, "{new:?}");
    let posts: Value = serde_json::from_str(new[0]).unwrap();
    assert_eq!(posts["@type"], "searchPublicPosts");
    assert_eq!(posts["query"], "dune");
    assert_eq!(posts["star_count"], 0);
}

#[test]
fn a_hashtag_click_searches_the_tag_in_the_chosen_scope() {
    let mut fx = Fixture::new();
    let flight = fx
        .driver
        .search_hashtag("#dune", SearchScope::PublicPosts)
        .unwrap();
    assert!(matches!(flight, Some(SearchFlight::PublicPosts(_))));
    let tag = fx.requests("searchPublicMessagesByTag");
    assert_eq!(tag.len(), 1);
    assert_eq!(tag[0]["tag"], "#dune");
    assert!(fx.requests("searchPublicPosts").is_empty());
    assert!(fx.driver.session.search.search.is_open());

    let flight = fx
        .driver
        .search_hashtag("#dune", SearchScope::MyMessages)
        .unwrap();
    assert!(matches!(flight, Some(SearchFlight::Query(..))));
    let mine = fx.requests("searchMessages").pop().unwrap();
    assert_eq!(mine["query"], "#dune");
}

#[test]
fn a_plain_query_in_the_public_scope_is_not_a_tag_search() {
    let mut fx = Fixture::new();
    fx.driver
        .search_hashtag("two words", SearchScope::PublicPosts)
        .unwrap();
    assert!(fx.requests("searchPublicMessagesByTag").is_empty());
    assert_eq!(fx.requests("searchPublicPosts").len(), 1);
}

#[test]
fn opening_search_loads_frequent_contacts_unless_disabled() {
    let mut fx = Fixture::new();
    fx.driver.open_search().unwrap();
    let top = fx.requests("getTopChats");
    assert_eq!(top.len(), 1);
    assert_eq!(top[0]["category"]["@type"], "topChatCategoryUsers");
    // Answer it, so a later open is free to ask again.
    let extra = top[0]["@extra"].as_str().unwrap().to_string();
    fx.feed(&format!(
        r#"{{"@type":"chats","@extra":"{extra}","total_count":0,"chat_ids":[]}}"#
    ));

    fx.driver.set_top_chats_disabled(true).unwrap();
    let option = fx.requests("setOption").pop().unwrap();
    assert_eq!(option["name"], "disable_top_chats");
    assert_eq!(option["value"]["value"], true);
    fx.driver.close_search();
    fx.driver.open_search().unwrap();
    assert_eq!(fx.requests("getTopChats").len(), 1);

    fx.driver.set_top_chats_disabled(false).unwrap();
    assert_eq!(fx.requests("setOption").len(), 2);
    fx.driver.close_search();
    fx.driver.open_search().unwrap();
    assert_eq!(fx.requests("getTopChats").len(), 2);
}

#[test]
fn removing_a_frequent_contact_is_optimistic() {
    let mut fx = Fixture::new();
    fx.driver.session.search.search.top_chats =
        crate::state::fetch::Fetch::Ready(vec![ChatId(11), ChatId(12)]);
    fx.driver.remove_top_chat(ChatId(11)).unwrap();
    assert_eq!(fx.driver.session.search.search.top_chat_ids(), [ChatId(12)]);
    let sent = fx.requests("removeTopChat");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["chat_id"], 11);
    // Already gone: nothing more is sent.
    assert_eq!(fx.driver.remove_top_chat(ChatId(11)).unwrap(), None);
    assert_eq!(fx.requests("removeTopChat").len(), 1);
}

#[test]
fn removing_one_recent_search_sends_remove_recently_found_chat() {
    let mut fx = Fixture::new();
    fx.driver.session.search.search.surface = crate::state::SearchSurface::Recents;
    fx.driver.session.search.search.chat_ids = vec![ChatId(7), ChatId(8)];
    fx.driver.remove_recent_search(ChatId(7)).unwrap();
    assert_eq!(fx.driver.session.search.search.chat_ids, vec![ChatId(8)]);
    let sent = fx.requests("removeRecentlyFoundChat");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["chat_id"], 7);
    assert_eq!(fx.driver.remove_recent_search(ChatId(7)).unwrap(), None);
}

fn error_for(fx: &mut Fixture, type_name: &str) {
    let sent = fx.requests(type_name);
    let extra = sent.last().expect("sent")["@extra"]
        .as_str()
        .expect("extra")
        .to_string();
    fx.feed(&format!(
        r#"{{"@type":"error","@extra":"{extra}","code":500,"message":"FLOOD"}}"#
    ));
}

#[test]
fn a_refused_removal_of_a_recent_or_frequent_chat_puts_it_back() {
    let mut fx = Fixture::new();
    fx.driver.session.search.search.surface = crate::state::SearchSurface::Recents;
    fx.driver.session.search.search.chat_ids = vec![ChatId(7), ChatId(8)];
    fx.driver.session.search.search.top_chats =
        crate::state::fetch::Fetch::Ready(vec![ChatId(11), ChatId(12)]);
    fx.driver.remove_recent_search(ChatId(7)).unwrap();
    fx.driver.remove_top_chat(ChatId(11)).unwrap();
    error_for(&mut fx, "removeRecentlyFoundChat");
    error_for(&mut fx, "removeTopChat");
    assert_eq!(
        fx.driver.session.search.search.chat_ids,
        vec![ChatId(7), ChatId(8)]
    );
    assert_eq!(
        fx.driver.session.search.search.top_chat_ids(),
        [ChatId(11), ChatId(12)]
    );
}

#[test]
fn a_refused_frequent_contacts_switch_goes_back_with_its_strip() {
    let mut fx = Fixture::new();
    fx.driver.session.search.search.top_chats =
        crate::state::fetch::Fetch::Ready(vec![ChatId(11), ChatId(12)]);
    fx.driver.set_top_chats_disabled(true).unwrap();
    assert!(fx.driver.session.search.search.top_chats_disabled);
    assert!(fx.driver.session.search.search.top_chat_ids().is_empty());
    error_for(&mut fx, "setOption");
    assert!(!fx.driver.session.search.search.top_chats_disabled);
    assert_eq!(
        fx.driver.session.search.search.top_chat_ids(),
        [ChatId(11), ChatId(12)]
    );
}

/// Sweep r4-03 round 2 (item 9): a refused `getTopChats` fails the strip's
/// fetch, and the next recents list does not ask again; closing the search
/// and opening it again does.
#[test]
fn a_refused_frequent_contacts_fetch_is_not_asked_again_until_the_next_open() {
    let mut fx = Fixture::new();
    fx.driver.open_search().unwrap();
    assert_eq!(fx.requests("getTopChats").len(), 1);
    error_for(&mut fx, "getTopChats");
    assert!(fx.driver.session.search.search.top_chats.error().is_some());
    fx.driver.fetch_top_chats().unwrap();
    assert_eq!(fx.requests("getTopChats").len(), 1, "not asked from render");
    fx.driver.close_search();
    fx.driver.open_search().unwrap();
    assert_eq!(fx.requests("getTopChats").len(), 2);
}

const AD: &str = r#"{"@type":"sponsoredChats","@extra":"EXTRA","chats":[{"@type":"sponsoredChat","unique_id":77,"chat_id":-300,"sponsor_info":"Ann Ltd","additional_info":""}]}"#;

fn answer_last(fx: &mut Fixture, type_name: &str, body: &str) {
    let sent = fx.requests(type_name);
    let extra = sent.last().expect("sent")["@extra"]
        .as_str()
        .expect("extra")
        .to_string();
    fx.feed(&body.replace("EXTRA", &extra));
}

fn shown_ads(fx: &Fixture) -> usize {
    fx.driver.session.search.search.shown_sponsored().len()
}

#[test]
fn ads_are_asked_for_a_long_enough_query_and_told_when_seen() {
    let mut fx = Fixture::new();
    commit_typed_search(&mut fx.driver, "ali");
    assert!(fx.requests("getSearchSponsoredChats").is_empty());
    commit_typed_search(&mut fx.driver, "alice");
    assert_eq!(fx.requests("getSearchSponsoredChats")[0]["query"], "alice");
    answer_last(&mut fx, "getSearchSponsoredChats", AD);
    assert_eq!(shown_ads(&fx), 1);
    fx.driver.view_sponsored_chat(77);
    fx.driver.view_sponsored_chat(77);
    assert_eq!(fx.requests("viewSponsoredChat").len(), 1);
    fx.driver.open_sponsored_chat(77).unwrap();
    assert_eq!(
        fx.requests("openSponsoredChat")[0]["sponsored_chat_unique_id"],
        77
    );
    // Another query starts without the old ad.
    commit_typed_search(&mut fx.driver, "bob");
    assert_eq!(shown_ads(&fx), 0);
}

#[test]
fn a_reported_ad_walks_the_questions_and_goes_away() {
    use crate::state::SponsoredChatReport;
    let mut fx = Fixture::new();
    commit_typed_search(&mut fx.driver, "alice");
    answer_last(&mut fx, "getSearchSponsoredChats", AD);
    let ad = fx.driver.session.search.search.shown_sponsored()[0].clone();
    fx.driver
        .report_ad(crate::state::ReportedAd::Chat(ad))
        .unwrap();
    let question = |title: &str| {
        format!(
            r#"{{"@type":"reportSponsoredResultOptionRequired","@extra":"EXTRA","title":"{title}","options":[{{"@type":"reportOption","id":"b3B0","text":"Spam"}}]}}"#
        )
    };
    let page = |fx: &Fixture| {
        fx.driver
            .session
            .search
            .search
            .sponsored
            .report
            .page()
            .map(|(page, back)| (page.title.clone(), back))
    };
    assert_eq!(page(&fx), None, "nothing to ask yet");
    answer_last(&mut fx, "reportSponsoredChat", &question("Why?"));
    assert_eq!(page(&fx), Some(("Why?".into(), false)));
    fx.driver.pick_sponsored_chat_report("b3B0").unwrap();
    // The question stays up, and a second press sends nothing.
    assert_eq!(fx.driver.pick_sponsored_chat_report("b3B0").unwrap(), None);
    answer_last(&mut fx, "reportSponsoredChat", &question("Which?"));
    assert_eq!(page(&fx), Some(("Which?".into(), true)));
    fx.driver.session.search.search.sponsored.report_back();
    assert_eq!(page(&fx), Some(("Why?".into(), false)));
    fx.driver.pick_sponsored_chat_report("b3B0").unwrap();
    assert_eq!(
        fx.requests("reportSponsoredChat").last().unwrap()["option_id"],
        "b3B0"
    );
    answer_last(
        &mut fx,
        "reportSponsoredChat",
        r#"{"@type":"reportSponsoredResultOk","@extra":"EXTRA"}"#,
    );
    let sponsored = &fx.driver.session.search.search.sponsored;
    assert_eq!(sponsored.report, SponsoredChatReport::Idle);
    assert_eq!(shown_ads(&fx), 0);
}

#[test]
fn only_premium_turns_the_ads_off() {
    let mut fx = Fixture::new();
    assert_eq!(fx.driver.hide_sponsored_chats(ChatId(-300)).unwrap(), None);
    assert!(fx.requests("toggleHasSponsoredMessagesEnabled").is_empty());
    fx.driver.session.payments.premium_option = Some(true);
    commit_typed_search(&mut fx.driver, "alice");
    answer_last(&mut fx, "getSearchSponsoredChats", AD);
    fx.driver
        .hide_sponsored_chats(ChatId(-300))
        .unwrap()
        .expect("sent");
    answer_last(
        &mut fx,
        "toggleHasSponsoredMessagesEnabled",
        r#"{"@type":"ok","@extra":"EXTRA"}"#,
    );
    assert_eq!(shown_ads(&fx), 0);
}

#[test]
fn the_apps_tab_lists_the_apps_in_use_and_takes_one_out() {
    let mut fx = Fixture::new();
    let apps = || GlobalSearchFilters::default().in_scope(SearchScope::Apps);
    fx.driver.set_search_filters(apps()).unwrap();
    let asked = fx.requests("getTopChats").pop().unwrap();
    assert_eq!(asked["category"]["@type"], "topChatCategoryWebAppBots");
    let extra = asked["@extra"].as_str().unwrap().to_string();
    fx.feed(&format!(
        r#"{{"@type":"chats","@extra":"{extra}","total_count":2,"chat_ids":[21,22]}}"#
    ));
    let recent = |fx: &Fixture| {
        let tabs = &fx.driver.session.search.search.tabs;
        tabs.recent_apps.data().cloned()
    };
    assert_eq!(recent(&fx), Some(vec![ChatId(21), ChatId(22)]));

    // Taken out at once, put back where it stood when the server refuses.
    fx.driver.remove_recent_app(ChatId(21)).unwrap();
    assert_eq!(recent(&fx), Some(vec![ChatId(22)]));
    let removal = fx.requests("removeTopChat").pop().unwrap();
    assert_eq!(removal["category"]["@type"], "topChatCategoryWebAppBots");
    let extra = removal["@extra"].as_str().unwrap().to_string();
    fx.feed(&format!(
        r#"{{"@type":"error","@extra":"{extra}","code":400,"message":"NO"}}"#
    ));
    assert_eq!(recent(&fx), Some(vec![ChatId(21), ChatId(22)]));

    // The next visit asks again.
    fx.driver
        .set_search_filters(GlobalSearchFilters::default())
        .unwrap();
    fx.driver.set_search_filters(apps()).unwrap();
    let mut asked = fx.requests("getTopChats");
    asked.retain(|json| json["category"]["@type"] == "topChatCategoryWebAppBots");
    assert_eq!(asked.len(), 2);
}

#[test]
fn a_query_on_the_apps_tab_searches_chats_but_no_messages() {
    let mut fx = Fixture::new();
    fx.driver
        .set_search_filters(GlobalSearchFilters::default().in_scope(SearchScope::Apps))
        .unwrap();
    commit_typed_search(&mut fx.driver, "game");
    assert_eq!(fx.requests("searchChats").len(), 1);
    assert_eq!(fx.requests("searchPublicChats").len(), 1);
    assert!(fx.requests("searchMessages").is_empty());
}

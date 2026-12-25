use super::*;

fn info() -> OauthLinkInfo {
    OauthLinkInfo {
        domain: "example.org".into(),
        ..Default::default()
    }
}

fn asked(info: OauthLinkInfo) -> OauthStage {
    let mut stage = OauthStage::Asking {
        request: RequestId(1),
        url: SecretCode("tg://oauth?token=x".into()),
        quiet: false,
    };
    stage.info_landed(Some(RequestId(9)), info.clone());
    assert!(stage.ask().is_none(), "another request's answer");
    stage.info_landed(Some(RequestId(1)), info);
    stage
}

fn refusal(server_type: &str) -> TdError {
    let mut error = TdError::from_code(400);
    error.server_type = Some(server_type.into());
    error
}

fn accept(stage: &mut OauthStage, allow_phone: bool) {
    let (ask, code) = match std::mem::take(stage) {
        OauthStage::Confirm { ask, code } | OauthStage::AskPhone { ask, code } => (ask, code),
        other => panic!("not ready: {other:?}"),
    };
    *stage = OauthStage::Accepting {
        request: RequestId(2),
        ask,
        code,
        allow_phone,
    };
}

#[test]
fn a_plain_site_goes_from_the_box_to_the_page() {
    let mut stage = asked(info());
    assert!(stage.next_page());
    accept(&mut stage, false);
    assert_eq!(stage.dismiss(), None, "a sent sign-in keeps its box");
    assert!(stage.accepting());
    stage.accepted(Some(RequestId(2)), "https://example.org/in".into());
    assert_eq!(
        stage.take_outcome(),
        Some(OauthOutcome::LoggedIn {
            domain: "example.org".into(),
            url: SecretCode("https://example.org/in".into()),
            without_phone: false,
        })
    );
    assert_eq!(stage, OauthStage::Idle);
}

#[test]
fn the_emoji_and_the_phone_number_are_asked_after_log_in() {
    let mut stage = asked(OauthLinkInfo {
        match_codes: vec!["🐶".into(), "🐱".into()],
        request_phone_number_access: true,
        ..info()
    });
    assert!(!stage.next_page());
    assert!(matches!(stage, OauthStage::PickCode { .. }));
    stage.back();
    assert!(matches!(stage, OauthStage::Confirm { .. }));
    assert!(!stage.next_page());
    assert!(!stage.picked("🐱".into()));
    assert!(matches!(&stage, OauthStage::AskPhone { code, .. } if code == "🐱"));
    accept(&mut stage, false);
    stage.accepted(Some(RequestId(2)), String::new());
    assert!(matches!(
        stage.take_outcome(),
        Some(OauthOutcome::LoggedIn {
            without_phone: true,
            ..
        })
    ));
}

#[test]
fn an_emoji_asked_first_is_checked_before_the_box() {
    let mut stage = asked(OauthLinkInfo {
        match_codes: vec!["🐶".into()],
        match_code_first: true,
        ..info()
    });
    let OauthStage::CodeFirst { ask } = std::mem::take(&mut stage) else {
        panic!("the emoji comes first");
    };
    stage = OauthStage::CheckingCode {
        request: RequestId(3),
        ask,
        code: "🐶".into(),
    };
    stage.code_matched(RequestId(4));
    assert!(matches!(stage, OauthStage::CheckingCode { .. }));
    stage.code_matched(RequestId(3));
    assert!(stage.next_page(), "a checked emoji is not asked again");
}

#[test]
fn refusals_end_the_sign_in() {
    let mut stage = asked(info());
    accept(&mut stage, false);
    stage.refused(Some(RequestId(2)), &refusal("URL_EXPIRED"));
    assert_eq!(stage.take_outcome(), Some(OauthOutcome::Expired));

    let mut stage = asked(info());
    accept(&mut stage, false);
    stage.refused(Some(RequestId(2)), &refusal("INTERNAL"));
    assert!(matches!(
        stage.take_outcome(),
        Some(OauthOutcome::Failed { .. })
    ));

    // Nobody clicked the link TDLib offered: its failure says nothing.
    let mut stage = OauthStage::Asking {
        request: RequestId(1),
        url: SecretCode::default(),
        quiet: true,
    };
    stage.refused(Some(RequestId(1)), &refusal("URL_EXPIRED"));
    assert_eq!(stage, OauthStage::Idle);
}

#[test]
fn closing_the_box_gives_the_link_to_decline() {
    let mut stage = asked(info());
    assert!(!format!("{stage:?}").contains("token"));
    assert_eq!(
        stage.dismiss(),
        Some(SecretCode("tg://oauth?token=x".into()))
    );
    assert_eq!(stage, OauthStage::Idle);
}

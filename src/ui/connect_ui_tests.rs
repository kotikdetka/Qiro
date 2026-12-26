use crate::ui::app::{PaneMode, QiroApp};
use crate::ui::connect_ui::ConnectStage;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::auth::StartupFailure;
use qiro::connect::ConnectBlocker;
use qiro::telegram::envelope::AuthorizationState;

const RETRY: &str = "retry-connection";
const PHONE_FORM: &str = "country-select";

fn open(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    let root = qiro::scratch::process_dir("qiro-failure-card");
    let _ = std::fs::create_dir_all(&root);
    qiro::settings::use_isolated_app_root(root.clone());
    cx.update(gpui_kit::init);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let demo = ScreenshotDemo::named("need-tdjson");
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        *slot_in.borrow_mut() = Some(view.clone());
        let shell = cx.new(|_| QiroShell::new(view));
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("app");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    app.update(&mut vcx, |app, _| {
        app.background.test_root = Some(root);
    });
    vcx.run_until_parked();
    (app, vcx)
}

fn shown(vcx: &mut VisualTestContext, id: &'static str) -> bool {
    vcx.update(|window, cx| window.render_frame(cx));
    vcx.update(|window, _| window.try_find(id).is_some())
}

fn reads(vcx: &mut VisualTestContext, text: &str) -> bool {
    let quoted = format!("{text:?}");
    vcx.update(|window, cx| {
        window.set_a11y_forced(true);
        window.render_frame(cx);
        let tree = window.a11y_tree_snapshot().expect("a tree");
        format!("{:?}", tree.nodes).contains(&quoted)
    })
}

#[gpui_kit::test]
fn each_blocker_shows_its_reason_and_retry_and_never_the_phone_form(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    for (blocker, failure) in [
        (ConnectBlocker::LockedStore, StartupFailure::KeyLocked),
        (ConnectBlocker::StoreError, StartupFailure::KeyUnreadable),
        (
            ConnectBlocker::MissingKeyAgainstExistingDb,
            StartupFailure::KeyMissing,
        ),
        (
            ConnectBlocker::DataFolder,
            StartupFailure::DataFolder { detail: None },
        ),
        (ConnectBlocker::MissingTdjson, StartupFailure::Library),
        (ConnectBlocker::TdjsonLoad, StartupFailure::Library),
        (ConnectBlocker::TdjsonVersion, StartupFailure::Library),
        (ConnectBlocker::ReceiveThread, StartupFailure::NoThread),
    ] {
        app.update(&mut vcx, |app, cx| {
            app.auth_demo.stage = ConnectStage::Idle;
            app.open_client(Err(blocker), cx);
        });
        assert!(reads(&mut vcx, failure.reason()), "{failure:?}");
        assert!(shown(&mut vcx, RETRY));
        assert!(!shown(&mut vcx, PHONE_FORM));
        assert!(app.read_with(&vcx, |app, _| app.connection.status_note().is_empty()));
    }
}

#[gpui_kit::test]
fn a_database_tdlib_refused_shows_its_reason_and_retry(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    for failure in [
        StartupFailure::WrongKey,
        StartupFailure::DataFolder { detail: None },
    ] {
        app.update(&mut vcx, |app, cx| {
            app.auth_demo.stage = ConnectStage::Blocked(failure.clone());
            cx.notify();
        });
        assert!(reads(&mut vcx, failure.reason()), "{failure:?}");
        assert!(shown(&mut vcx, RETRY));
        assert!(!shown(&mut vcx, PHONE_FORM));
    }
}

#[gpui_kit::test]
fn a_build_without_credentials_keeps_its_note_and_offers_no_retry(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    app.update(&mut vcx, |app, cx| {
        app.open_client(Err(ConnectBlocker::MissingCredentials), cx);
    });
    assert!(app.read_with(&vcx, |app, _| {
        matches!(app.pane_mode(), PaneMode::Synthetic) && !app.connection.status_note().is_empty()
    }));
    assert!(!shown(&mut vcx, RETRY));
}

#[gpui_kit::test]
fn trying_again_leaves_the_card_for_a_new_connection(cx: &mut TestAppContext) {
    let (app, mut vcx) = open(cx);
    app.update(&mut vcx, |app, cx| {
        app.open_client(Err(ConnectBlocker::LockedStore), cx);
    });
    assert!(shown(&mut vcx, RETRY));
    let generation = app.read_with(&vcx, |app, _| app.connect.generation);
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.click(RETRY, cx);
    });
    assert_eq!(
        app.read_with(&vcx, |app, _| app.current_auth()),
        AuthorizationState::WaitTdlibParameters,
        "the reason goes as soon as a new attempt starts"
    );
    assert!(!shown(&mut vcx, RETRY));
    assert_eq!(
        app.read_with(&vcx, |app, _| app.connect.generation),
        generation + 1
    );
    vcx.run_until_parked();
}

/// The unfinished sign-in's database goes, the account's settings stay, and
/// a second client's database is never deleted.
#[gpui_kit::test]
fn a_restarted_sign_in_deletes_only_its_old_database(cx: &mut TestAppContext) {
    use crate::ui::signin_restart::{OldStep, OverQr, PhoneRestart};
    use qiro::{ids::AccountKey, settings::AccountPaths};
    let (app, mut vcx) = open(cx);
    let root = qiro::scratch::process_dir("qiro-old-qr-step");
    let account = AccountKey::primary();
    let paths = AccountPaths::for_root(&root, &account);
    let database = paths.tdlib_database.join("td.binlog");
    let settings = paths.tdlib_database.with_file_name("prefs.json");
    let write = || {
        std::fs::create_dir_all(&paths.tdlib_database).unwrap();
        std::fs::write(&database, b"x").unwrap();
        std::fs::write(&settings, b"x").unwrap();
    };
    write();
    app.update(&mut vcx, |app, _| app.delete_old_qr_step(&account, &paths));
    assert!(database.exists(), "no restart: nothing is deleted");
    app.update(&mut vcx, |app, _| {
        app.auth_ui.signin.over_qr = OverQr::Restarting(PhoneRestart {
            account: account.clone(),
            old_step: OldStep::Kept,
            number: "+15550100000".into(),
            shown: "+1 555 010 0000".into(),
            countries: Vec::new(),
        });
        app.delete_old_qr_step(&AccountKey::new("other").unwrap(), &paths);
    });
    assert!(database.exists(), "another account");
    app.update(&mut vcx, |app, _| app.delete_old_qr_step(&account, &paths));
    assert!(!database.exists() && paths.tdlib_database.is_dir() && settings.exists());
    write();
    app.update(&mut vcx, |app, _| app.delete_old_qr_step(&account, &paths));
    assert!(database.exists(), "only once");
    let _ = std::fs::remove_dir_all(&root);
}

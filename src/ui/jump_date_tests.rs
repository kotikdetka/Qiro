//! The "Jump to date" box clears its open flag when its dialog closes
//! (needs the `demo-capture` feature for gpui-kit's test support).
use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::{DialogKind, QiroShell};
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};

fn new_app(
    cx: &mut TestAppContext,
    demo: &'static str,
) -> (Entity<QiroApp>, Entity<QiroShell>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx
            .new(|cx| QiroApp::new_with_demo(window, cx, None, Some(ScreenshotDemo::named(demo))));
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some((view, shell.clone()));
        Root::new(shell, window, cx)
    });
    let (app, shell) = slot.borrow().clone().expect("the app view");
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, shell, vcx)
}

fn calendar_open(app: &Entity<QiroApp>, vcx: &mut VisualTestContext) -> bool {
    app.read_with(vcx, |app, _| {
        app.session()
            .is_some_and(|s| s.search.history_calendar.is_some())
    })
}

#[gpui_kit::test]
fn the_dialog_close_clears_the_open_calendar(cx: &mut TestAppContext) {
    let (app, shell, mut vcx) = new_app(cx, "ready-chats");
    let vcx = &mut vcx;
    vcx.run_until_parked();
    app.update_in(vcx, |app, _, cx| app.open_jump_date_ui(cx));
    vcx.run_until_parked();
    assert!(calendar_open(&app, vcx));
    shell.read_with(vcx, |shell, _| {
        assert_eq!(shell.open_dialog, Some(DialogKind::JumpToDate));
    });
    app.update_in(vcx, |app, _, cx| app.close_jump_date_ui(cx));
    vcx.run_until_parked();
    assert!(!calendar_open(&app, vcx));
    shell.read_with(vcx, |shell, _| assert_eq!(shell.open_dialog, None));
}

/// Choosing days: Cancel leaves the choosing, not the box.
#[gpui_kit::test]
fn cancel_leaves_the_choosing_of_days_first(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt;
    use qiro::state::{CalendarPage, DaySelection};
    let (app, _shell, mut vcx) = new_app(cx, "ready-delete-days");
    let vcx = &mut vcx;
    vcx.run_until_parked();
    let page = |vcx: &mut VisualTestContext| {
        app.read_with(vcx, |app, _| {
            let search = &app.session().expect("a session").search;
            search.history_calendar.as_ref().map(|c| c.page)
        })
    };
    assert!(matches!(
        page(vcx),
        Some(CalendarPage::Select(DaySelection::Range { .. }))
    ));
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.click("jump-date-leave-select", cx);
    });
    vcx.run_until_parked();
    assert_eq!(page(vcx), Some(CalendarPage::Days));
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.click("jump-date-select-days", cx);
    });
    vcx.run_until_parked();
    assert_eq!(page(vcx), Some(CalendarPage::Select(DaySelection::Empty)));
}

#[test]
fn the_russian_calendar_has_seven_distinct_weekday_headers() {
    use qiro::lang::{Snapshot, install, isolate_thread};
    use std::collections::HashSet;

    isolate_thread();
    let entries = qiro::lang::parse::parse_strings(include_str!("../../lang/ru/misc.strings"))
        .expect("the Russian strings file parses");
    let mut pack = Snapshot::new("ru", "ru", false);
    pack.layer_entries(&entries);
    install(Some(pack));
    let headers = crate::ui::month_calendar::weekday_headers();
    install(None);

    let unique: HashSet<&str> = headers.iter().copied().collect();
    assert_eq!(
        headers.len(),
        7,
        "the header has seven columns: {headers:?}"
    );
    assert_eq!(unique.len(), 7, "each weekday differs: {headers:?}");
    assert!(
        headers.iter().all(|label| label.chars().count() >= 2),
        "Cyrillic short names are not byte-sliced: {headers:?}"
    );
}

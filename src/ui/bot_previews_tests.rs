//! The previews page over the demo bot (no connection, so nothing is sent).
use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext, VisualTestContext, px, size};
use qiro::ids::FileId;

#[gpui_kit::test]
fn a_press_marks_a_preview_once_one_is_marked(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(900.)), move |window, cx| {
        let demo = ScreenshotDemo::named("ready-bot-previews");
        let view = cx.new(|cx| QiroApp::new_with_demo(window, cx, None, Some(demo)));
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().expect("the app view");
    let mut vcx = VisualTestContext::from_window(handle.into(), cx);
    let vcx = &mut vcx;
    vcx.run_until_parked();
    let bot = app.read_with(vcx, |app, _| {
        let open = app.session().and_then(|s| s.bots.previews.open.as_ref());
        open.expect("the previews are open").of.bot_user_id
    });
    app.update(vcx, |app, cx| {
        app.with_previews(bot, |open| open.toggle_selected(FileId(5300)), cx);
    });
    vcx.run_until_parked();
    vcx.update(|window, cx| {
        window.render_frame(cx);
        window.click(("bot-preview", 5301_u64), cx);
    });
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        let open = app.open_previews(bot).expect("still open");
        assert_eq!(open.selected(), [FileId(5300), FileId(5301)]);
    });
}

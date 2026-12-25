use crate::ui::app::QiroApp;
use crate::ui::screenshot_demo::ScreenshotDemo;
use gpui_kit::TestAppContext;
use qiro::telegram::envelope::NotificationSettingsScope;

#[gpui_kit::test]
fn a_chat_already_in_the_list_is_not_offered_and_a_removed_one_is(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.add_window(|window, cx| {
        let demo = Some(ScreenshotDemo::named("ready-chats"));
        let mut app = QiroApp::new_with_demo(window, cx, None, demo);
        app.demo_notification_exceptions(false);
        app
    });
    let scope = NotificationSettingsScope::PrivateChats;
    let offered = |app: &QiroApp| -> Vec<i64> {
        let taken = app.exception_ids(scope).cloned().unwrap_or_default();
        app.session()
            .map(|s| super::addable(s, scope, &taken))
            .unwrap_or_default()
            .iter()
            .map(|chat| chat.id)
            .collect()
    };
    let _ = window.update(cx, |app, _, cx| {
        let id = *app
            .exception_ids(scope)
            .and_then(|ids| ids.first())
            .expect("the demo has private chats");
        assert!(!offered(app).contains(&id));
        app.reset_notification_exception(qiro::ids::ChatId(id), cx);
        assert!(offered(app).contains(&id));
    });
}

//! A downloaded HEIC sent as a file opens in the viewer, which pages over
//! the chat's files and shows a card for a file that is not a picture
//! (needs the `demo-capture` feature for gpui-kit's test support).
use crate::ui::app::QiroApp;
use crate::ui::keybindings::bind_keys;
use crate::ui::screenshot_demo::ScreenshotDemo;
use crate::ui::shell::QiroShell;
use gpui_kit::component::Root;
use gpui_kit::{AppContext, Entity, TestAppContext, VisualTestContext, px, size};
use qiro::ids::{ChatId, FileId, MessageId};
use qiro::media_viewer::MediaViewerKind;

fn new_app(cx: &mut TestAppContext) -> (Entity<QiroApp>, VisualTestContext) {
    cx.update(gpui_kit::init);
    cx.update(bind_keys);
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(size(px(1100.), px(800.)), move |window, cx| {
        let view = cx.new(|cx| {
            QiroApp::new_with_demo(
                window,
                cx,
                None,
                Some(ScreenshotDemo::named("ready-image-files")),
            )
        });
        let shell = cx.new(|_| QiroShell::new(view.clone()));
        *slot_in.borrow_mut() = Some(view);
        Root::new(shell, window, cx)
    });
    let app = slot.borrow().clone().unwrap();
    let vcx = VisualTestContext::from_window(handle.into(), cx);
    (app, vcx)
}

fn card_shown(app: &QiroApp) -> bool {
    let session = app.session().expect("demo session");
    let item = app.viewer.state.current().expect("an item").clone();
    app.viewer_file_card(&item, &session.media.files, &session.media.downloads)
        .is_some()
}

#[gpui_kit::test]
fn a_heic_file_opens_in_the_viewer_and_pages_over_files(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    // Still on the server: the click downloads instead of opening.
    app.update_in(vcx, |app, _, cx| {
        app.open_document(ChatId(11), MessageId(902), FileId(913), cx);
    });
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| assert!(!app.viewer.state.is_open()));
    // Downloaded: the picture opens in the viewer, among the chat's files.
    app.update_in(vcx, |app, _, cx| {
        app.open_document(ChatId(11), MessageId(901), FileId(911), cx);
    });
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        assert!(app.viewer.state.is_open());
        assert_eq!(app.viewer.state.position(), Some((1, 3)));
        let item = app.viewer.state.current().expect("an item");
        assert_eq!(item.kind, MediaViewerKind::ImageFile);
        assert_eq!(item.file_name.as_deref(), Some("IMG_2041.HEIC"));
        assert!(!card_shown(app));
        // Laid out at the file's own size, not the 320 px thumbnail's.
        let real = crate::ui::image_decode::picture_size(
            &crate::ui::demo::demo_media_allowlist().join("showcase/ridge.heic"),
        )
        .ok()
        .map(|(w, h)| (w as i32, h as i32));
        let shown = app.viewer_natural_size(item).expect("a size");
        assert_ne!(Some(shown), item.natural_size);
        if real.is_some() {
            assert_eq!(Some(shown), real);
        }
    });
    // The text file further on is a card.
    app.update_in(vcx, |app, _, cx| {
        app.viewer.state.next();
        app.viewer.state.next();
        cx.notify();
    });
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        let item = app.viewer.state.current().expect("an item");
        assert_eq!(item.kind, MediaViewerKind::File);
        assert!(card_shown(app));
    });
}

/// A picture just sent as a file lies where the user picked it, outside
/// Telegram's folders: the viewer still opens the file, not its thumbnail.
#[gpui_kit::test]
fn a_sent_picture_file_opens_from_where_it_was_picked(cx: &mut TestAppContext) {
    let (app, mut vcx) = new_app(cx);
    let vcx = &mut vcx;
    let picked = std::env::temp_dir().join(format!("qiro-sent-{}.png", std::process::id()));
    image::RgbaImage::new(900, 600)
        .save(&picked)
        .expect("a PNG");
    let path = picked.to_string_lossy().into_owned();
    let file = |id: i32, path: &str| {
        serde_json::json!({
            "@type": "file", "id": id, "size": 10, "expected_size": 10,
            "local": {"@type": "localFile", "path": path, "can_be_downloaded": true,
                "can_be_deleted": false, "is_downloading_active": false,
                "is_downloading_completed": true, "download_offset": 0,
                "downloaded_prefix_size": 10, "downloaded_size": 10},
            "remote": {"@type": "remoteFile", "id": "x", "unique_id": format!("u{id}"),
                "is_uploading_active": false, "is_uploading_completed": true, "uploaded_size": 10}
        })
    };
    let thumb = crate::ui::demo::demo_media_allowlist().join("showcase/ridge.heic");
    let update = serde_json::json!({
        "@type": "updateNewMessage",
        "message": {
            "@type": "message", "id": 990, "chat_id": 11, "is_outgoing": true,
            "content": {
                "@type": "messageDocument",
                "document": {
                    "@type": "document", "file_name": "paste.png", "mime_type": "image/png",
                    "thumbnail": {"@type": "thumbnail", "width": 320, "height": 213,
                        "format": {"@type": "thumbnailFormatJpeg"},
                        "file": file(9901, &thumb.to_string_lossy())},
                    "document": file(9902, &path)
                },
                "caption": {"@type": "formattedText", "text": "", "entities": []}
            }
        }
    });
    app.update_in(vcx, |app, _, cx| {
        let session = app.demo_session.as_mut().expect("demo session");
        let seq = std::sync::atomic::AtomicU64::new(session.last_seq + 1);
        let sink: std::sync::Arc<dyn qiro::diagnostics::DiagnosticSink> =
            std::sync::Arc::new(qiro::diagnostics::MemorySink::new());
        let owned = qiro::telegram::client::copy_and_parse(&update.to_string(), &seq, &sink)
            .expect("parses");
        session.apply(owned);
        app.open_document(ChatId(11), MessageId(990), FileId(9902), cx);
    });
    vcx.run_until_parked();
    app.read_with(vcx, |app, _| {
        let item = app.viewer.state.current().expect("an item");
        assert_eq!(app.viewer_natural_size(item), Some((900, 600)));
        let files = &app.session().expect("demo session").media.files;
        let shown =
            crate::ui::message_media::viewer_display_path(item, files, &app.media_display_roots());
        assert_eq!(shown, std::fs::canonicalize(&picked).ok());
    });
    let _ = std::fs::remove_file(&picked);
}

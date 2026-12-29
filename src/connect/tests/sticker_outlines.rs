//! Sticker outlines: asked once while a sticker has no picture.
use super::media_library::Harness;
use crate::ids::FileId;
use crate::state::SuggestFor;
use crate::telegram::envelope::{OutlineStep, StickerFormat, StickerItem};

fn sticker(file: i32) -> StickerItem {
    StickerItem {
        custom_emoji_id: None,
        id: file.into(),
        set_id: 1,
        emoji: "✅".into(),
        width: 512,
        height: 512,
        format: StickerFormat::Webp,
        file_id: FileId(file),
        thumb_file_id: None,
        thumb_width: 0,
        thumb_height: 0,
        needs_repainting: false,
        premium: None,
    }
}

#[test]
fn a_waiting_sticker_gets_its_outline_once() {
    let mut h = Harness::ready();
    let items = [sticker(900), sticker(901)];
    h.driver.ensure_sticker_outlines(&items).unwrap();
    h.driver.ensure_sticker_outlines(&items).unwrap();
    let asks = h.sent("getStickerOutline");
    assert_eq!(asks.len(), 2);
    h.ingest(&format!(
        r#"{{"@type":"outline","@extra":"{}","paths":[{{"@type":"closedVectorPath","commands":[
            {{"@type":"vectorPathCommandLine","end_point":{{"@type":"point","x":10.4,"y":20}}}},
            {{"@type":"vectorPathCommandCubicBezierCurve","start_control_point":{{"x":1,"y":2}},
              "end_control_point":{{"x":3,"y":4}},"end_point":{{"x":5,"y":6}}}}]}}]}}"#,
        Harness::extra_of(&asks[0]).0
    ));
    h.ingest(&format!(
        r#"{{"@type":"error","@extra":"{}","code":404,"message":"Not Found"}}"#,
        Harness::extra_of(&asks[1]).0
    ));
    let outlines = &h.driver.session.stickers.outlines;
    assert_eq!(
        outlines.get(FileId(900)).unwrap().paths,
        vec![vec![
            OutlineStep::Line((10, 20)),
            OutlineStep::Curve {
                from: (1, 2),
                to: (3, 4),
                end: (5, 6)
            }
        ]]
    );
    assert!(outlines.get(FileId(901)).is_none());
    h.driver.ensure_sticker_outlines(&items).unwrap();
    assert_eq!(h.sent("getStickerOutline").len(), 2);
}

/// The suggested stickers download ahead of the chat's thumbnails, and
/// another emoji does not keep showing the old one's stickers.
#[test]
fn suggested_stickers_download_first_and_go_with_their_emoji() {
    let mut h = Harness::ready();
    let panel = &mut h.driver.session.stickers.stickers;
    panel.suggestions = vec![sticker(900)];
    panel.suggest_for = SuggestFor::Asked {
        emoji: "✅".into(),
        request: crate::ids::RequestId(1),
    };
    h.driver.maybe_download_open_thumbs().unwrap();
    let asked = h.sent("downloadFile");
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0]["priority"],
        crate::connect::INLINE_RESULTS_DOWNLOAD_PRIORITY
    );
    assert_eq!(h.sent("getStickerOutline").len(), 1);
    h.driver.update_sticker_suggestions("😂").unwrap();
    assert!(h.driver.session.stickers.stickers.suggestions.is_empty());
}

use super::*;

fn clip(id: i32) -> BotPreview {
    BotPreview {
        file: FileId(id),
        content: StoryContentView::Unsupported,
    }
}

fn ready(ids: &[i32]) -> BotPreviews {
    let mut open = BotPreviews::new(7, true);
    open.stage = PreviewsStage::Loading {
        request: RequestId(1),
    };
    open.landed(
        RequestId(1),
        ids.iter().map(|id| clip(*id)).collect(),
        Some(vec!["ru".into(), String::new(), "ru".into()]),
    );
    open
}

#[test]
fn only_the_asked_list_lands() {
    let mut open = BotPreviews::new(7, true);
    open.stage = PreviewsStage::Loading {
        request: RequestId(2),
    };
    open.landed(RequestId(1), vec![clip(1)], None);
    assert!(open.items.is_empty());
    assert_eq!(open.refused(RequestId(2)), None);
    assert_eq!(open.stage, PreviewsStage::Failed);
    assert_eq!(ready(&[1]).languages, ["ru"]);
}

#[test]
fn a_new_preview_goes_first_and_an_edited_one_stays_in_its_place() {
    let mut open = ready(&[1, 2]);
    open.stage = PreviewsStage::Uploading {
        request: RequestId(3),
        replaces: None,
    };
    assert_eq!(
        open.uploaded(RequestId(3), Some(clip(9))),
        Some(PreviewsNews::Published)
    );
    open.stage = PreviewsStage::Uploading {
        request: RequestId(4),
        replaces: Some(FileId(1)),
    };
    assert_eq!(
        open.uploaded(RequestId(4), Some(clip(8))),
        Some(PreviewsNews::Updated)
    );
    assert_eq!(open.files(), [FileId(9), FileId(8), FileId(2)]);
}

#[test]
fn a_draft_language_outlives_a_reload_and_goes_with_its_last_preview() {
    let mut open = ready(&[1]);
    assert!(open.switch_language("de"));
    assert!(!open.switch_language("de"), "it is the one shown");
    assert!(open.switch_language(""));
    open.stage = PreviewsStage::Loading {
        request: RequestId(5),
    };
    open.landed(RequestId(5), vec![clip(1)], Some(vec!["ru".into()]));
    assert_eq!(open.languages, ["ru", "de"]);
    assert!(open.switch_language("ru"));
    open.stage = PreviewsStage::Deleting {
        request: RequestId(6),
        all: true,
    };
    assert!(!open.switch_language("de"), "not while something is saved");
    open.saved(RequestId(6));
    assert!(open.general());
    assert_eq!(open.languages, ["de"]);
    assert_eq!(open.stage, PreviewsStage::Stale);
}

#[test]
fn a_refused_order_is_asked_again_and_a_refused_upload_is_not() {
    let mut open = ready(&[1, 2]);
    open.mode = PreviewsMode::Reordering;
    open.set_order(&[FileId(2), FileId(1)]);
    assert_eq!(open.files(), [FileId(2), FileId(1)]);
    open.stage = PreviewsStage::SavingOrder {
        request: RequestId(3),
        sent: open.files(),
    };
    assert_eq!(open.refused(RequestId(3)), Some(PreviewsNews::NotSaved));
    assert_eq!(open.stage, PreviewsStage::Stale);
    assert!(!open.reordering());
    open.stage = PreviewsStage::Uploading {
        request: RequestId(4),
        replaces: None,
    };
    assert_eq!(open.refused(RequestId(4)), Some(PreviewsNews::NotUploaded));
    assert_eq!(open.stage, PreviewsStage::Ready);
}

#[test]
fn unmarking_the_last_one_leaves_the_selection() {
    let mut open = ready(&[1, 2]);
    open.toggle_selected(FileId(1));
    assert_eq!(open.selected(), [FileId(1)]);
    assert!(!open.can_add(10));
    open.toggle_selected(FileId(1));
    assert_eq!(open.mode, PreviewsMode::Opens);
    assert!(open.can_add(10));
    assert!(!open.can_add(2), "the language is full");
}

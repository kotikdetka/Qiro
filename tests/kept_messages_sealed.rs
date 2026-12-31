//! The kept messages on disk, in a process of their own: the stores and
//! their key are process-wide.
use qiro::ids::AccountKey;
use qiro::kept_history::{self, KeptCopy};
use qiro::platform::DatabaseKey;
use qiro::{history_vault, settings};

fn copy(message_id: i64, text: &str) -> KeptCopy {
    KeptCopy {
        chat_id: 1,
        message_id,
        text: text.into(),
        at: i32::MAX - 10,
        ..KeptCopy::default()
    }
}

#[test]
fn kept_messages_are_only_on_disk_sealed() {
    let root = settings::safe_app_root().expect("a test root");
    std::fs::create_dir_all(&root).expect("folder");
    let (plain, sealed) = (
        root.join("kept_history.json"),
        root.join("kept_history.bin"),
    );
    let old = serde_json::json!({ "deleted": [copy(1, "the old secret")] });
    std::fs::write(&plain, old.to_string()).expect("an earlier version's file");

    // Before an account connects nothing is read, and nothing is replaced.
    kept_history::keep_deleted(vec![copy(9, "too early")]);
    assert!(kept_history::deleted_copies().is_empty());
    assert!(plain.exists() && !sealed.exists());

    let account = AccountKey("a".into());
    let key = DatabaseKey::from_bytes(vec![7; 32]).expect("key");
    history_vault::unlock(&root, &account, &key);
    assert!(!plain.exists(), "the readable file is gone");
    assert_eq!(kept_history::deleted_copies(), [copy(1, "the old secret")]);

    let moved = std::fs::read(&sealed).expect("the moved copies");
    kept_history::keep_deleted(vec![copy(2, "the new secret")]);
    settings::flush_deferred_writes();
    let bytes = std::fs::read(&sealed).expect("sealed file");
    for file in [&bytes, &moved] {
        assert!(!file.windows(6).any(|part| part == b"secret"));
    }
    let opened = history_vault::unseal("kept_history.bin", &bytes).expect("its key opens it");
    let opened = String::from_utf8(opened).expect("json");
    assert!(opened.contains("the old secret") && opened.contains("the new secret"));
    assert!(
        history_vault::unseal("seen_messages.bin", &bytes).is_none(),
        "one file is not taken for the other"
    );

    // The last account leaves: the copies and their key go.
    kept_history::clear(i32::MAX);
    history_vault::forget(&root, &account);
    assert!(kept_history::deleted_copies().is_empty());
    assert!(history_vault::unseal("kept_history.bin", &bytes).is_none());
    assert!(!root.join("history-keys.json").exists());
}

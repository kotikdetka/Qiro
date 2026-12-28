//! The accounts' own order, as the user dragged it (tdesktop
//! `Domain::setOrder`).

use super::*;

/// Keep the accounts in `order`. Accounts it does not name stay after it,
/// in the order they had.
pub fn set_accounts_order(app_root: &Path, order: &[AccountKey]) -> std::io::Result<()> {
    update_registry(app_root, |registry| {
        let before = registry.listed();
        registry.entries.sort_by_key(|entry| {
            entry
                .record()
                .and_then(|record| order.iter().position(|key| key == &record.key))
                .unwrap_or(usize::MAX)
        });
        Ok(registry.listed() != before)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_order_is_kept_and_unnamed_accounts_stay_last() {
        let root = std::env::temp_dir().join(format!("qiro-accounts-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let first = AccountKey::primary();
        let second = add_account(&root, "Second").unwrap();
        let third = add_account(&root, "Third").unwrap();
        let active = active_account(&root);
        let unknown = AccountKey("gone".into());
        set_accounts_order(&root, &[third.clone(), unknown, first.clone()]).unwrap();
        let keys: Vec<_> = list_accounts(&root).into_iter().map(|r| r.key).collect();
        assert_eq!(keys, vec![third, first, second]);
        assert_eq!(active_account(&root), active);
        let _ = std::fs::remove_dir_all(&root);
    }
}

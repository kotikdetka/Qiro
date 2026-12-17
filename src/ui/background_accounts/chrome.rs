//! Where the other accounts show outside the Accounts list: the account
//! name in the window title, and the unread dot on the main menu button
//! with the counter on its "Accounts" item.

use super::*;
use qiro::notify_accounts::account_name_in_title;
use qiro::telegram::envelope::AuthorizationState;

impl QiroApp {
    /// The signed-in user's name for the window title, while two or more
    /// accounts are signed in (tdesktop `authedName`; a background account
    /// that is restoring its session counts, one that needs a sign-in
    /// does not).
    pub(in crate::ui) fn title_account_name(&self) -> Option<String> {
        let session = &self.live.as_ref()?.driver.session;
        if !matches!(session.auth, AuthorizationState::Ready) {
            return None;
        }
        let others = self
            .background
            .clients
            .iter()
            .filter(|client| client.live().is_some())
            .count();
        if !account_name_in_title(1 + others) {
            return None;
        }
        let me = session.my_user_id?;
        session.user(me).map(|user| user.display_name())
    }

    /// The other accounts' unread total for the main menu's "Accounts"
    /// item (tdesktop's accounts toggle badge); `None` when there is none.
    pub(in crate::ui) fn other_accounts_unread(&self) -> Option<AccountUnread> {
        let unread = self.background.total_unread();
        (unread.count > 0).then_some(unread)
    }
}

/// The other accounts' counter on the main menu's "Accounts" tile.
pub(in crate::ui) fn accounts_unread_pill(unread: AccountUnread, cx: &App) -> AnyElement {
    super::account_row::counter_pill("accounts-menu", unread, cx)
}

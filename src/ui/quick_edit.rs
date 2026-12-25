//! Small edits that TDLib answers with an update: nothing to wait for on
//! screen, only a note when one could not go out.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::status_note::StatusNote;
use gpui_kit::Context;
use qiro::connect::{ConnectDriver, ConnectSendError, LiveSender};
use qiro::ids::RequestId;
use qiro::lang::{keys, tr};

impl QiroApp {
    /// Send one edit; whether it went out.
    pub(in crate::ui) fn quick_edit(
        &mut self,
        send: impl FnOnce(&mut ConnectDriver<LiveSender>) -> Result<RequestId, ConnectSendError>,
        cx: &mut Context<Self>,
    ) -> bool {
        let sent = self
            .live
            .as_mut()
            .is_some_and(|live| send(&mut live.driver).is_ok());
        if !sent {
            self.screen.connection.set_note_for(
                &self.screen.windows,
                StatusNote::error(tr(keys::Q_CORE_NOT_CONNECTED)),
            );
        }
        cx.notify();
        sent
    }
}

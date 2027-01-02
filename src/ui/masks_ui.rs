//! Mask sticker sets: the manage box (`ui/stickers_manager`, Masks and
//! Archived tabs) of the sets the editor's sticker panel offers in its
//! Masks tab, as tdesktop does. A mask sticker is placed as a plain
//! picture; neither app fits it to a face.
#![deny(clippy::indexing_slicing)]
use super::app::QiroApp;
use crate::ui::status_note::StatusNote;
use gpui_kit::*;
use qiro::lang::{keys, tr};

impl QiroApp {
    pub(super) fn masks_panel_mut(&mut self) -> Option<&mut qiro::state::MasksPanel> {
        if let Some(live) = self.live.as_mut() {
            Some(&mut live.driver.session.stickers.masks)
        } else {
            self.demo_session
                .as_mut()
                .map(|session| &mut session.stickers.masks)
        }
    }

    pub(super) fn open_mask_sets(&mut self, cx: &mut Context<Self>) {
        self.settings
            .sticker_manager
            .scroll
            .set_offset(point(px(0.), px(0.)));
        if let Some(live) = self.live.as_mut() {
            // The manager counts as open only once the box can open: a
            // refused open leaves nothing behind for the upkeep to serve.
            if live.driver.open_mask_sets().is_err() {
                self.set_note(StatusNote::error(tr(keys::Q_MISC_COULD_NOT_LOAD_MASKS)));
                cx.notify();
                return;
            }
            live.driver.set_sticker_manager_open(true);
        } else if let Some(session) = self.demo_session.as_mut() {
            session.stickers.masks.set_dialog_open(true);
            session.stickers.manager.covers.show();
        }
        self.open_box(crate::ui::shell::DialogKind::MaskSets);
        cx.notify();
    }

    pub(super) fn change_mask_set(
        &mut self,
        set_id: i64,
        installed: bool,
        archived: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(masks) = self.masks_panel_mut() {
            masks.confirm_remove = None;
        }
        if let Some(live) = self.live.as_mut() {
            self.screen.connection.set_note_for(
                &self.screen.windows,
                match live.driver.change_mask_set(set_id, installed, archived) {
                    Ok(Some(_)) => StatusNote::silent(tr(keys::Q_MISC_UPDATING_MASKS)),
                    Ok(None) => StatusNote::silent(tr(keys::Q_MISC_A_MASK_UPDATE_IS_ALREADY)),
                    Err(_) => StatusNote::error(tr(keys::Q_MISC_COULD_NOT_UPDATE_MASKS)),
                },
            );
        }
        cx.notify();
    }
}

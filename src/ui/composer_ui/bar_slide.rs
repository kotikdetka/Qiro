//! The edit, reply, forward and link bars above the composer sliding open and
//! shut (`surface_reveal`), so the composer grows and shrinks instead of
//! jumping. Telegram Desktop shows its field header at once
//! (`FieldHeader::updateVisible`, `history_view_compose_controls.cpp`);
//! its pinned and sponsored bars slide (`Ui::SlideWrap`,
//! `slideWrapDuration` 150 ms), and the bars here follow those.
#![deny(clippy::indexing_slicing)]

use crate::ui::app::QiroApp;
use crate::ui::surface_reveal::{self, Attached, Presence, slide_open};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

/// A bar's height until it was laid out once.
const BAR_GUESS: Pixels = px(super::BAR_HEIGHT);
/// A circle of the split row and the gap to the field pill.
const FIELD_INSET: f32 =
    crate::ui::chrome::EXTRAS_COMPOSER_SIDE + crate::ui::chrome::EXTRAS_COMPOSER_GAP;

impl QiroApp {
    /// The surface's scope: the open chat, so a bar never slides out of
    /// one chat into another.
    fn bar_scope(&self) -> u64 {
        self.open_chat_id().map_or(0, |chat| chat.0 as u64)
    }

    /// Follows `state` on `presence` and asks for frames while it moves.
    fn follow_bar<T: Clone + PartialEq>(
        &self,
        presence: &std::cell::RefCell<Presence<T>>,
        state: Option<T>,
        cx: &mut Context<Self>,
    ) -> Option<surface_reveal::Drawn<T>> {
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        // A presence in use (a re-entrant render) draws no bar this frame
        // and the next one follows.
        let Ok(mut presence) = presence.try_borrow_mut() else {
            return None;
        };
        let drawn = presence.follow(state, self.bar_scope(), animate, now);
        let moving = presence.moving(now);
        drop(presence);
        if moving {
            self.slices
                .window
                .composer_bar_moved(cx.background_executor().now());
            self.request_animation_tick(60, cx);
        }
        drawn
    }

    /// The bars over the composer's row, each sliding open when it comes and
    /// shut when it goes. `split`: the row is circles around a field pill
    /// and the bars are as wide as that pill, from its left edge (`button`:
    /// one stands before it).
    pub(in crate::ui) fn composer_bars(
        &self,
        split: bool,
        button: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let surfaces = &self.frame.surfaces;
        let mut bars: Vec<AnyElement> = Vec::new();
        let gap = self.composer_bar_gap();
        let mut add = |content: AnyElement, shown: f32, size: &surface_reveal::Measured| {
            let content = div()
                .flex()
                .flex_col()
                .when(split, |this| {
                    let side = px(FIELD_INSET);
                    this.mr(side).when(button, |this| this.ml(side))
                })
                .child(content);
            bars.push(slide_open(
                content.into_any_element(),
                shown,
                size.height.clone(),
                BAR_GUESS,
                gap,
                Attached::Bottom,
            ));
        };
        // The forward bar's lines come from the forward draft, which is
        // still there while the bar slides shut.
        if let Some(drawn) = self.follow_bar(
            &surfaces.forward_bar,
            self.forward_bar_here().then_some(()),
            cx,
        ) {
            let bar = self.forward_bar(cx).into_any_element();
            add(bar, drawn.shown, &surfaces.forward_bar_size);
        }
        let edit = self
            .chat_ui
            .pending_edit()
            .map(qiro::composer::ComposerEdit::for_display);
        if let Some(drawn) = self.follow_bar(&surfaces.edit_bar, edit, cx) {
            let bar = self.composer_edit_banner(&drawn.value, cx);
            add(bar, drawn.shown, &surfaces.edit_bar_size);
        }
        let reply = self.chat_ui.reply().cloned();
        if let Some(drawn) = self.follow_bar(&surfaces.reply_bar, reply, cx) {
            let bar = self.composer_reply_banner(&drawn.value, cx);
            add(bar, drawn.shown, &surfaces.reply_bar_size);
        }
        if let Some(drawn) = self.follow_bar(&surfaces.link_bar, self.link_bar(cx), cx) {
            let bar = self.link_bar_view(&drawn.value, cx);
            add(bar, drawn.shown, &surfaces.link_bar_size);
        }
        bars
    }
}

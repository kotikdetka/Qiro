//! Methods moved out of `message_text.rs` to keep files under 1000 lines.

use super::*;

impl FooterMeta {
    pub(in crate::ui) fn of(
        message: &qiro::state::HistoryMessage,
        receipt: OutboxReceiptView,
        views: Option<i32>,
        signature: Option<String>,
    ) -> Self {
        Self {
            date: message.date,
            delivery: DeliveryView::of(message.send, receipt),
            views,
            signature,
            edited: message.extras.edit_date > 0,
            deleted: qiro::kept_history::is_ghost(message.chat_id.0, message.id.0, message.date),
            pinned: message.is_pinned,
            imported: message.extras.import_info.is_some(),
            tooltip: with_earlier_versions(
                qiro::state::footer_tooltip(message, format_unix_date_time),
                message,
            ),
            effect: None,
            on_picture: false,
            mirror: false,
            forward_drag: None,
        }
    }

    /// The footer of a message sent with an effect gets its badge.
    pub(in crate::ui) fn with_effect(
        mut self,
        effect: Option<crate::ui::message_effect_badge::FooterEffect>,
    ) -> Self {
        self.effect = effect;
        self
    }

    /// Whether the footer lies on a picture's dark pill, where it is white.
    pub(in crate::ui) fn on_picture(mut self, on_picture: bool) -> Self {
        self.on_picture = on_picture;
        self
    }

    /// The footer's time starts a forward drag of the message.
    pub(in crate::ui) fn with_forward_drag(
        mut self,
        drag: Option<qiro::forward_drag::ForwardDrag>,
    ) -> Self {
        self.forward_drag = drag;
        self
    }

    /// The footer as an animation layer draws it again over a picture
    /// (`anim_layer::mirror`): it takes no hover and no press, which the
    /// row's own under it has, and a layer holding a hitbox draws in whole
    /// frames.
    pub(in crate::ui) fn mirrored(&self) -> Self {
        Self {
            tooltip: None,
            forward_drag: None,
            mirror: true,
            ..self.clone()
        }
    }

    /// Width the whole footer needs: `base` (time and receipt) plus the
    /// extras that precede it.
    pub(in crate::ui) fn reserve(&self, base: Pixels) -> Pixels {
        let mut width = base;
        // The footer shows one label: «удалено» wins over imported/edited.
        if self.deleted {
            width += px(56.);
        } else if self.imported || (self.edited && !qiro::extras::short_edited()) {
            width += px(44.);
        } else if self.edited {
            width += px(28.);
        }
        if self.pinned {
            width += px(20.);
        }
        if let Some(views) = self.views {
            // The eye, the gaps around it and the count.
            let count = crate::ui::statistics::format_view_count(views);
            width += px(28. + 7. * count.chars().count() as f32);
        }
        if self.effect.is_some() {
            // The cell and the footer's gap after it (tdesktop
            // `countEffectMaxWidth`).
            width += px(crate::ui::message_effect_badge::CELL + 8.0);
        }
        width
    }

    pub(super) fn plain(&self) -> bool {
        self.views.is_none()
            && self.signature.is_none()
            && !self.edited
            && !self.deleted
            && !self.pinned
            && !self.imported
            && self.effect.is_none()
            && self.tooltip.is_none()
    }
}

/// Qiro's Deleted keeps the text before each edit: the time's hover
/// lists those versions under the dates.
fn with_earlier_versions(
    tooltip: Option<String>,
    message: &qiro::state::HistoryMessage,
) -> Option<String> {
    let versions = qiro::kept_history::edits_of(message.chat_id.0, message.id.0, message.date);
    if versions.is_empty() {
        return tooltip;
    }
    let mut text = tooltip.unwrap_or_default();
    for version in versions {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(tr(keys::Q_EXTRAS_EARLIER_VERSION));
        text.push_str(": ");
        text.push_str(&version.text);
    }
    Some(text)
}

/// The footer's edited label: Qiro's short «изм.» while that switch
/// is on (`chats.edited_pencil`), else «изменено».
pub(super) fn edited_label() -> &'static str {
    if qiro::extras::short_edited() {
        tr(keys::Q_EXTRAS_EDITED_SHORT)
    } else {
        tr(keys::Q_MEDIA_EDITED)
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
mod tests {
    use super::{DeliveryView, FooterMeta, message_footer_meta};
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{
        AppContext, Context, Entity, IntoElement, ParentElement, Render, TestAppContext,
        VisualTestContext, Window, div, px, size,
    };
    use qiro::forward_drag::ForwardDrag;
    use qiro::ids::{ChatId, MessageId};

    #[test]
    fn a_failed_send_is_never_drawn_as_on_its_way() {
        use qiro::state::{OutboxReceiptView, SendState};
        let failed = SendState::Failed { can_retry: true };
        for receipt in [
            OutboxReceiptView::None,
            OutboxReceiptView::Sent,
            OutboxReceiptView::Read,
        ] {
            assert_eq!(DeliveryView::of(failed, receipt), DeliveryView::Failed);
        }
    }

    struct Footer(FooterMeta);

    impl Render for Footer {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().children(message_footer_meta(&self.0))
        }
    }

    struct Host(Entity<Footer>);

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(self.0.clone().live())
        }
    }

    fn interactive_views(meta: FooterMeta, cx: &mut TestAppContext) -> usize {
        let window = cx.open_window(size(px(200.), px(100.)), |_, cx| {
            Host(cx.new(|_| Footer(meta)))
        });
        let mut vcx = VisualTestContext::from_window(window.into(), cx);
        vcx.update(|window, cx| {
            window.render_frame(cx);
            window.interactive_live_views()
        })
    }

    #[gpui_kit::test]
    fn a_mirrored_footer_builds_no_hitboxes(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let meta = FooterMeta {
            date: 1_790_000_000,
            delivery: DeliveryView::Incoming,
            views: None,
            signature: None,
            edited: true,
            deleted: false,
            pinned: false,
            imported: false,
            tooltip: Some("Sent".to_string()),
            effect: None,
            on_picture: false,
            mirror: false,
            forward_drag: ForwardDrag::begin(ChatId(1), MessageId(2), &[], false, |_| true).ok(),
        };
        assert_eq!(interactive_views(meta.clone(), cx), 1, "the row's own");
        assert_eq!(interactive_views(meta.mirrored(), cx), 0, "the layer's");
    }
}

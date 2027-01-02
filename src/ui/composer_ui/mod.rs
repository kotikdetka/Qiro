//! Composer command menus, quote/reply/edit banners, link previews and captions.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::demo::{demo_file_json, demo_thumb_png_path};
use super::*;
use crate::ui::glass::{GlassRole, GlassSurface as _};
use crate::ui::status_note::StatusNote;
use gpui_kit::TestSupportExt;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::composer::{
    ComposerEdit, ComposerReplyTo, LinkPreviewChoice, PreviewMediaSize, find_urls,
};
use qiro::diagnostics::{DiagnosticSink, MemorySink};
use qiro::ids::{ChatId, FileId, MessageId};
use qiro::lang::{keys, tr};
use qiro::state::{RequestPurpose, Session};
use qiro::telegram::client::copy_and_parse;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::Duration;
/// The composer's icon buttons (attach, emoji): a ghost button whose look
/// has no plate; only the icon brightens under the pointer.
pub(in crate::ui) fn still_icon_button(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .foreground(crate::ui::chat_theme::text_faint().into())
        .hover_foreground(crate::ui::chat_theme::icon_over().into())
}

pub(super) fn apply_ready_stickers(session: &mut Session, sink: &Arc<MemorySink>, seq: &AtomicU64) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let thumb_path = demo_thumb_png_path();
    let loaded = demo_file_json(41, &thumb_path, true);
    let pending = demo_file_json(43, "", false);
    let history = format!(
        r#"{{"@type":"updateNewMessage","message":{{"id":401,"chat_id":11,"is_outgoing":false,"content":{{"@type":"messageSticker","is_premium":false,"sticker":{{"@type":"sticker","id":"9001","set_id":"77","width":512,"height":512,"emoji":"😀","format":{{"@type":"stickerFormatWebp"}},"full_type":{{"@type":"stickerFullTypeRegular","premium_animation":null}},"thumbnail":{{"@type":"thumbnail","format":{{"@type":"thumbnailFormatPng"}},"width":128,"height":128,"file":{loaded}}},"sticker":{pending}}}}}}}}}"#
    );
    if let Some(owned) = copy_and_parse(&history, seq, &dyn_sink) {
        session.apply(owned);
    }
    session.stickers.stickers.open = true;
    let sets_extra = session.request(RequestPurpose::GetInstalledStickerSets, None);
    session
        .stickers
        .stickers
        .lists
        .installed
        .begin_with(sets_extra);
    let sets = format!(
        r#"{{"@type":"stickerSets","@extra":"{}","total_count":1,"sets":[{{"@type":"stickerSetInfo","id":"77","title":"Demo stickers","name":"DemoStickers","thumbnail":null,"thumbnail_outline":null,"is_owned":false,"is_installed":true,"is_archived":false,"is_official":true,"sticker_type":{{"@type":"stickerTypeRegular"}},"needs_repainting":false,"is_allowed_as_chat_emoji_status":false,"is_viewed":true,"size":2,"covers":[]}}]}}"#,
        sets_extra.0
    );
    if let Some(owned) = copy_and_parse(&sets, seq, &dyn_sink) {
        session.apply(owned);
    }
    let set_extra = session.request(RequestPurpose::GetStickerSet, None);
    session.mark_sticker_set_loading(77, set_extra);
    let smile = demo_file_json(41, &thumb_path, true);
    let wave = demo_file_json(44, "", false);
    let set = format!(
        r#"{{"@type":"stickerSet","@extra":"{}","id":"77","title":"Demo stickers","name":"DemoStickers","thumbnail":null,"thumbnail_outline":null,"is_owned":false,"is_installed":true,"is_archived":false,"is_official":true,"sticker_type":{{"@type":"stickerTypeRegular"}},"needs_repainting":false,"is_allowed_as_chat_emoji_status":false,"is_viewed":true,"stickers":[{{"@type":"sticker","id":"9001","set_id":"77","width":512,"height":512,"emoji":"😀","format":{{"@type":"stickerFormatWebp"}},"full_type":{{"@type":"stickerFullTypeRegular","premium_animation":null}},"thumbnail":{{"@type":"thumbnail","format":{{"@type":"thumbnailFormatPng"}},"width":128,"height":128,"file":{smile}}},"sticker":{pending}}},{{"@type":"sticker","id":"9002","set_id":"77","width":512,"height":512,"emoji":"👋","format":{{"@type":"stickerFormatTgs"}},"full_type":{{"@type":"stickerFullTypeRegular","premium_animation":null}},"thumbnail":null,"sticker":{wave}}}],"emojis":[]}}"#,
        set_extra.0
    );
    if let Some(owned) = copy_and_parse(&set, seq, &dyn_sink) {
        session.apply(owned);
    }
}

pub(super) fn apply_ready_sticker_playback(
    session: &mut Session,
    sink: &Arc<MemorySink>,
    seq: &AtomicU64,
) {
    let dyn_sink: Arc<dyn DiagnosticSink> = sink.clone();
    let root = super::demo::demo_media_allowlist();
    session.stickers.stickers.selection.stickers.clear();
    for (id, name, format) in [
        (44, "demo-sticker.tgs", "stickerFormatTgs"),
        (45, "demo-sticker.webm", "stickerFormatWebm"),
    ] {
        let file = demo_file_json(id, &root.join(name).to_string_lossy(), true);
        let json = format!(
            r#"{{"@type":"updateNewMessage","message":{{"id":{id},"chat_id":11,"is_outgoing":false,"content":{{"@type":"messageSticker","is_premium":false,"sticker":{{"@type":"sticker","id":"{id}","set_id":"77","width":128,"height":128,"emoji":"😀","format":{{"@type":"{format}"}},"full_type":{{"@type":"stickerFullTypeRegular","premium_animation":null}},"thumbnail":null,"sticker":{file}}}}}}}}}"#
        );
        if let Some(owned) = copy_and_parse(&json, seq, &dyn_sink) {
            session.apply(owned);
        }
        session
            .stickers
            .stickers
            .selection
            .stickers
            .push(qiro::telegram::envelope::StickerItem {
                custom_emoji_id: None,
                id: i64::from(id),
                set_id: 77,
                emoji: "😀".into(),
                width: 128,
                height: 128,
                format: if id == 44 {
                    qiro::telegram::envelope::StickerFormat::Tgs
                } else {
                    qiro::telegram::envelope::StickerFormat::Webm
                },
                file_id: FileId(id),
                thumb_file_id: None,
                thumb_width: 0,
                thumb_height: 0,
                needs_repainting: false,
                premium: None,
            });
    }
    for id in [101, 102, 103, 401] {
        if let Some(history) = session.histories.get_mut(&11) {
            history.messages.remove(&id);
        }
    }
    session.settings.media_prefs.loop_animated_stickers =
        std::env::var("QIRO_DEMO_LOOP_STICKERS").as_deref() != Ok("off");
}

impl QiroApp {
    /// Quote & Reply (Telegram Desktop): reply quoting the part of the
    /// message selected in the history. The quote must be verbatim message
    /// text; its UTF-16 offset is located in the full text.
    pub(super) fn begin_quote_reply(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        (quote, nth): (&str, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let quote = quote.trim();
        let Some(selection) = self
            .message_quotable(chat_id, message_id)
            .and_then(|text| text.quote_for_nth(quote, nth))
        else {
            // Not verbatim text of the message (it shouldn't happen for a
            // selection); reply to the whole message instead.
            self.begin_reply_from_message(chat_id, message_id, window, cx);
            return;
        };
        let reply = qiro::composer::ComposerReplyTo::with_quote(chat_id, message_id, selection);
        self.begin_reply_to(reply, window, cx);
        cx.notify();
    }

    /// The media panel of the window in place shows its GIFs tab. The
    /// session's `gifs.open` is the download gate for every window's panel
    /// (`sync_gif_downloads`), not this window's.
    pub(super) fn gif_panel_open(&self) -> bool {
        self.pickers.media_panel.shows_gifs()
    }

    /// The GIFs are a tab of this window's media panel: closing them
    /// closes it.
    pub(super) fn close_gif_panel(&mut self, cx: &mut Context<Self>) {
        if self.close_media_panel(cx) {
            self.set_note(StatusNote::silent(tr(keys::Q_CHAT_GIFS_CLOSED)));
        }
    }

    pub(super) fn send_gif_pick(
        &mut self,
        file_id: FileId,
        duration: i32,
        width: i32,
        height: i32,
        cx: &mut Context<Self>,
    ) {
        if self.route_story_reply_gif(file_id, duration, (width, height), cx) {
            return;
        }
        let chat_id = self.session().and_then(|session| session.open_chat_id());
        let Some(chat_id) = chat_id else {
            return;
        };
        // Phase A1: slow-mode gate applies to GIF sends too.
        if self.slow_mode_blocked(chat_id, cx) {
            return;
        }
        if self.deny_send(qiro::send_rights::SendKind::Gifs, cx) {
            return;
        }
        let reply = self.send_reply_for(chat_id, cx);
        let sent = if let Some(live) = self.live.as_mut() {
            let result = live.driver.send_animation(
                chat_id,
                qiro::telegram::requests::AnimationSend {
                    file_id,
                    duration,
                    width,
                    height,
                    reply_to: reply,
                    // Parity slice 4: the driver addresses the open topic
                    // from the session; the UI passes no topic.
                    topic_id: None,
                },
            );
            let ok = result.is_ok();
            self.set_note(if ok {
                StatusNote::silent(tr(keys::Q_CHAT_SENDING_GIF))
            } else {
                StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_SEND_GIF))
            });
            ok
        } else if self.demo_session.is_some() {
            self.apply_demo_gif(chat_id, file_id, duration, width, height, reply);
            self.set_note(StatusNote::silent(tr(
                keys::Q_CHAT_DEMO_GIF_APPLIED_LOCALLY_NO,
            )));
            true
        } else {
            false
        };
        if sent {
            self.consume_sent_reply(chat_id, cx);
        }
        cx.notify();
    }

    /// The sticker sets Settings shows (the stickers manager, the business
    /// start page) are open. Only the main window draws them, so a chat
    /// window never sees them open (its Escape and its recording leave
    /// them alone).
    pub(super) fn sticker_panel_open(&self) -> bool {
        !self.windows.in_window()
            && self
                .session()
                .is_some_and(|session| session.stickers.stickers.open)
    }

    pub(super) fn close_sticker_panel(&mut self, cx: &mut Context<Self>) {
        if self
            .settings
            .box_open(crate::ui::settings_state::SettingsBox::Stickers)
        {
            self.close_stickers_manager(cx);
            return;
        }
        if let Some(live) = self.live.as_mut() {
            live.driver.close_sticker_panel();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.stickers.stickers.close();
        }
        self.set_note(StatusNote::silent(tr(keys::Q_CHAT_STICKERS_CLOSED)));
        cx.notify();
    }
}

/// What the body of a context bar does when clicked
/// (`qiro::composer::bar_click_action`).
pub(super) struct BarClicks {
    pub(super) kind: qiro::composer::BarKind,
    pub(super) run: std::rc::Rc<dyn Fn(qiro::composer::BarAction, &mut Window, &mut App)>,
}

/// A composer bar's height (`historyReplyHeight`, measured 40).
pub(in crate::ui) const BAR_HEIGHT: f32 = 40.;

/// The first line of a composer bar, and the second: 13 on 16.
fn bar_line(text: AnyElement, ink: Hsla) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(13.))
        .line_height(px(16.))
        .text_color(ink)
        .child(text)
}

/// One bar over the composer (tdesktop `FieldHeader`), 40 tall: the accent
/// icon with the text at 53 (`historyReplySkip`), for replied-to or edited
/// media a small rounded thumbnail (`st::historyReplyPreview`) ahead of the
/// text, then `trailing` and a thin ✕ in a square seat. `preview` is a
/// single line in the main text colour (`historyComposeAreaFg`).
#[allow(clippy::too_many_arguments)]
fn composer_context_bar_rich(
    id: &'static str,
    icon: &'static str,
    title: impl Into<SharedString>,
    preview: AnyElement,
    thumb: Option<AnyElement>,
    trailing: Option<AnyElement>,
    close: Button,
    clicks: Option<BarClicks>,
    cx: &App,
) -> Stateful<Div> {
    use qiro::composer::{BarClick, bar_click_action};
    let color: Hsla = accent().into();
    // The icon and text are one target; the trailing buttons are not.
    let target = div()
        .id((id, 1usize))
        .test_support()
        .flex()
        .flex_1()
        .h_full()
        .min_w_0()
        .items_center()
        .pl(px(6.))
        .rounded_full()
        .child(
            div()
                .flex_none()
                .w(px(47.))
                .child(Icon::empty().path(icon).size(px(32.)).text_color(color)),
        )
        // `st::msgReplyBarSkip`.
        .children(thumb.map(|thumb| div().flex_none().mr(px(10.)).child(thumb)))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    bar_line(
                        super::bidi_line::name_line(title.into()).into_any_element(),
                        color,
                    )
                    .font_semibold(),
                )
                .child(bar_line(preview, cx.theme().foreground)),
        )
        .when_some(clicks, |this, clicks| {
            let (kind, run) = (clicks.kind, clicks.run);
            let on_right = run.clone();
            this.cursor_pointer()
                .role(Role::Button)
                .tab_index(0)
                .focus_visible({
                    let ring = super::pressable::focus_ring(cx.theme());
                    move |style| style.shadow(vec![ring])
                })
                .on_click(move |event, window, cx| {
                    let click = if event.modifiers().secondary(cx) {
                        BarClick::LeftModified
                    } else {
                        BarClick::Left
                    };
                    run(bar_click_action(kind, click), window, cx);
                })
                .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                    on_right(bar_click_action(kind, BarClick::Right), window, cx);
                })
        });
    div()
        .id(id)
        .relative()
        .w_full()
        .h(px(BAR_HEIGHT))
        .flex()
        .items_center()
        .child(target)
        .children(trailing)
        .child(close)
}

/// The ✕ of a composer bar: a thin glyph, its centre 20 from the edge.
pub(in crate::ui) fn bar_close_button(id: &'static str, label: &'static str, cx: &App) -> Button {
    Button::new(id)
        .icon(Icon::new(IconName::X).size(px(14.)))
        .custom(still_icon_button(cx))
        .flex_none()
        .size(px(BAR_HEIGHT))
        .tooltip(label)
        .accessibility_label(label)
}

impl QiroApp {
    /// The paperclip: Qiro's attach menu (`MakeAttachBotsMenu`), a
    /// compact card that opens above the paperclip from its left corner.
    pub(super) fn attach_menu_button(
        &self,
        polls_allowed: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        // B15: "Checklist" is offered only to Premium accounts in chats
        // where checklists can be sent (`PeerData::canCreateTodoLists`).
        let checklists_allowed = self.checklist_creation_allowed();
        // Mini apps: the attachment menu bots that open in this chat
        // (`updateAttachmentMenuBots`, filtered like tdesktop's
        // `PeerMatchesTypes`).
        let attach_bots = self.attachment_menu_bots_for_open_chat();
        Button::new("composer-attach")
            .icon(IconName::Paperclip)
            .custom(still_icon_button(cx))
            .accessibility_label(tr(keys::Q_CHAT_ATTACH))
            .on_click({
                let owner = owner.clone();
                move |event, window, cx| {
                    if matches!(event, ClickEvent::Keyboard(_)) {
                        // The keyboard opens the menu: it has no hover.
                        window.dispatch_action(
                            Box::new(gpui_kit::base::actions::Confirm { secondary: false }),
                            cx,
                        );
                    } else {
                        // A click goes straight to photos and videos, no menu
                        // (Telegram `chooseAttach`); hover shows the menu.
                        let _ = owner.update(cx, |this, cx| this.pick_attachments(false, cx));
                    }
                }
            })
            .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, _, _| {
                type Act = std::rc::Rc<dyn Fn(&mut QiroApp, &mut Window, &mut Context<QiroApp>)>;
                // Qiro's order; polls and checklists only where they
                // can be sent, as Qiro hides rather than greys them.
                let mut rows: Vec<(&'static str, IconName, Act)> = vec![
                    (
                        tr(keys::Q_CHAT_PHOTO_OR_VIDEO),
                        IconName::Image,
                        std::rc::Rc::new(|this, _, cx| this.pick_attachments(false, cx)),
                    ),
                    (
                        tr(keys::ATTACH_DOCUMENT),
                        IconName::File,
                        std::rc::Rc::new(|this, _, cx| this.pick_attachments(true, cx)),
                    ),
                ];
                if polls_allowed {
                    rows.push((
                        tr(keys::POLLS_MENU_ITEM),
                        IconName::ChartBar,
                        std::rc::Rc::new(|this, window, cx| this.open_poll_dialog(window, cx)),
                    ));
                }
                if checklists_allowed {
                    rows.push((
                        tr(keys::Q_CHAT_ATTACH_TODO),
                        IconName::ListChecks,
                        std::rc::Rc::new(|this, window, cx| this.open_checklist_dialog(window, cx)),
                    ));
                }
                rows.push((
                    tr(keys::Q_CHAT_ATTACH_ARTICLE),
                    IconName::NotebookPen,
                    std::rc::Rc::new(|this, window, cx| {
                        this.open_rich_editor_with_field(window, cx)
                    }),
                ));
                rows.push((
                    tr(keys::Q_CHAT_ATTACH_LOCATION),
                    IconName::MapPin,
                    std::rc::Rc::new(|this, _, cx| this.open_location_picker(cx)),
                ));
                // shortcut: picks any file (audio goes as music), no saved-music box like Qiro's `MusicAttachBox`; upgrade when Qiro grows one.
                rows.push((
                    tr(keys::Q_MEDIA_SHARED_TAB_MUSIC),
                    IconName::Volume2,
                    std::rc::Rc::new(|this, _, cx| this.pick_attachments(true, cx)),
                ));
                let mut menu = menu.min_w(px(200.));
                for (label, icon, act) in rows {
                    let owner = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::element(move |_, _| attach_menu_row(label, Icon::new(icon)))
                            .accessibility_label(label)
                            .on_click(move |_, window, cx| {
                                let _ = owner.update(cx, |this, cx| act(this, window, cx));
                            }),
                    );
                }
                for entry in attach_bots.iter().cloned() {
                    let owner = owner.clone();
                    let bot_id = entry.bot_id;
                    let icon = match entry.icon_svg {
                        Some(svg) => Icon::default().data(&svg),
                        None => Icon::new(IconName::Bot),
                    };
                    let name: SharedString = entry.name.into();
                    menu = menu.item(
                        PopupMenuItem::element({
                            let name = name.clone();
                            move |_, _| attach_menu_row(name.clone(), icon.clone())
                        })
                        .accessibility_label(name)
                        .on_click(move |_, _, cx| {
                            let _ = owner
                                .update(cx, |this, cx| this.open_attachment_menu_bot(bot_id, cx));
                        }),
                    );
                }
                menu
            })
            // Hover shows the menu, leaving it closes it (300 ms).
            .open_on_hover(true)
    }
}

/// A Qiro attach-menu row: the shared row icon, 13px label, 32 tall.
fn attach_menu_row(label: impl Into<SharedString>, icon: Icon) -> impl IntoElement {
    h_flex()
        .h(px(32.))
        .gap(px(12.))
        .items_center()
        .text_size(px(13.))
        .child(super::pressable::row_icon(icon))
        .child(label.into())
}

impl QiroApp {
    /// The `@` suggestions above the composer: avatar, name, @username.
    pub(super) fn mention_menu_dropdown(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let items = self.mention_menu_items(cx);
        if items.is_empty() {
            return None;
        }
        let selected = self.composer_ui.mention_selected.min(items.len() - 1);
        let query = self
            .mention_trigger(cx)
            .map(|(_, query)| query)
            .unwrap_or_default();
        let mut rows = Vec::with_capacity(items.len());
        for (index, (user_id, name, username)) in items.into_iter().enumerate() {
            let photo = self
                .session()
                .and_then(|s| s.user_photo_path(user_id))
                .and_then(|path| {
                    qiro::local_path::sandboxed_display_path(path, &self.media_display_roots())
                });
            let label = if username.is_empty() {
                name.clone()
            } else {
                format!("{name} @{username}")
            };
            // The part of the username typed so far is in the accent.
            let typed = if username.to_lowercase().starts_with(&query.to_lowercase()) {
                query.chars().count()
            } else {
                0
            };
            rows.push(
                suggest_row(("mention-item", index as u64), index == selected, cx)
                    .role(gpui_kit::Role::ListBoxOption)
                    .aria_label(label)
                    // On press: the composer's blur closes this menu
                    // before a click could land.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            window.prevent_default();
                            this.pick_mention_index(index, window, cx);
                        }),
                    )
                    .child(super::message_text::kit_avatar_element(
                        &name,
                        photo.as_deref(),
                        px(suggest_panel::PHOTO),
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .font_semibold()
                            .truncate()
                            .child(super::bidi_line::name_line(name)),
                    )
                    .when(!username.is_empty(), |this| {
                        this.child(typed_name('@', &username, typed, cx))
                    })
                    .into_any_element(),
            );
        }
        Some(suggest_panel(
            "mention-menu",
            tr(keys::Q_CHAT_MENTION_SUGGESTIONS),
            &self.composer_ui.list_scroll,
            rows,
            cx,
        ))
    }
}

mod bar_slide;
mod command_menu_view;
mod send_sticker_pick;
mod suggest_panel;
mod text_limit;
pub(in crate::ui) use send_sticker_pick::LinkBar;
pub(in crate::ui) use suggest_panel::{suggest_panel, suggest_row, suggest_surface, typed_name};
pub(in crate::ui) use text_limit::TextLimitMemo;

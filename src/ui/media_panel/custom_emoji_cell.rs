//! Methods moved out of `media_panel.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::glass::{GlassRole, GlassSurface as _};
use crate::ui::status_note::StatusNote;
use crate::ui::sticker_player::{Part, panel_sticker_head};
use qiro::lang::{keys, tr, tr_with};
use qiro::peer_qr::theme::ThemeEmoji;

impl QiroApp {
    pub(super) fn emoji_cell(
        &self,
        id: u64,
        emoji: SharedString,
        inks: &PanelInks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // A recently used emoji offers "Reset recent emoji" (the list is
        // local; tdesktop clears it from the same section).
        let in_recent = self.pickers.media_panel.reaction().is_none()
            && self.session().is_some_and(|s| {
                s.settings
                    .media_prefs
                    .recent_emoji
                    .iter()
                    .any(|e| *e == *emoji)
            });
        let owner = cx.entity().downgrade();
        let this_emoji = emoji.to_string();
        let hover = inks.hover;
        let pick = self.profile_background_pick(&ThemeEmoji::Plain(emoji.to_string()), cx);
        let cell = div()
            .id(("panel-emoji", id))
            .relative()
            .size(px(EMOJI_CELL))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(16.))
            .cursor_pointer()
            .text_size(px(26.))
            .when(pick.is_some(), |cell| cell.bg(inks.chosen))
            .hover(|style| style.bg(hover))
            .role(gpui_kit::Role::Button)
            .aria_label(emoji.clone())
            .on_click(cx.listener({
                let emoji = emoji.clone();
                move |this, _, window, cx| this.insert_panel_emoji(emoji.clone(), window, cx)
            }))
            .child(
                crate::ui::emoji_sprites::glyph(
                    &emoji,
                    crate::ui::emoji_sprites::edge_for(px(26.)),
                )
                .unwrap_or_else(|| emoji.clone().into_any_element()),
            )
            .children(pick);
        if !in_recent {
            return cell.into_any_element();
        }
        cell.context_menu(move |menu, _, _| {
            let reset_owner = owner.clone();
            let remove_owner = owner.clone();
            let emoji = this_emoji.clone();
            menu.item(
                PopupMenuItem::new(tr(keys::Q_MISC_REMOVE_FROM_RECENT)).on_click(
                    move |_, _, cx| {
                        let emoji = emoji.clone();
                        let _ = remove_owner.update(cx, |this, cx| {
                            this.set_media_pref(
                                move |prefs| prefs.recent_emoji.retain(|e| *e != emoji),
                                cx,
                            );
                            this.pickers.media_panel.key = None;
                            cx.notify();
                        });
                    },
                ),
            )
            .item(
                PopupMenuItem::new(tr(keys::Q_MISC_RESET_RECENT_EMOJI)).on_click(
                    move |_, _, cx| {
                        let _ = reset_owner.update(cx, |this, cx| this.reset_recent_emoji(cx));
                    },
                ),
            )
        })
        .into_any_element()
    }

    pub(super) fn custom_emoji_cell(
        &self,
        id: u64,
        item: StickerItem,
        on_screen: bool,
        inks: &PanelInks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Every visible custom emoji animates (Telegram Desktop), each
        // drawn at its cell's pixel size by the sticker player. Rows the list
        // built beyond the viewport (overdraw) hold still and do not ask
        // the frame clock for redraws.
        // The reaction selector is this panel in reaction mode, with its own
        // switch (tdesktop `EmojiListWidget::powerSavingFlag`).
        let flag = if self.pickers.media_panel.reaction().is_some() {
            qiro::power_saving::Flag::EmojiReactions
        } else {
            qiro::power_saving::Flag::EmojiPanel
        };
        let ink = inks.emoji;
        let hover = inks.hover;
        let pick = item
            .custom_emoji_id
            .and_then(|id| self.profile_background_pick(&ThemeEmoji::Custom(id), cx));
        // Battery and animations: the emoji panel shows stills.
        let saving = qiro::power_saving::on(flag);
        let layered = self
            .panel_layer()
            .filter(|_| on_screen && !saving)
            .and_then(|layer| {
                crate::ui::anim_layer::with_layer(Some(&layer), || {
                    let view =
                        self.custom_emoji_view(&item, ink, CUSTOM_EMOJI_SIZE, Part::Chrome, cx)?;
                    let frames = crate::ui::anim_layer::frames(view);
                    Some(frames.size(px(CUSTOM_EMOJI_SIZE)).into_any_element())
                })
            });
        let animated = if saving || layered.is_some() {
            None
        } else if on_screen {
            self.custom_emoji_image(&item, ink, CUSTOM_EMOJI_SIZE, Part::Chrome, cx)
        } else {
            self.custom_emoji_image_parked(&item, ink, CUSTOM_EMOJI_SIZE, Part::Chrome, cx)
        };
        let still = self.panel_still(&item);
        let premium = self.session().is_some_and(|s| s.my_is_premium());
        let fallback: SharedString = item.emoji.clone().into();
        let custom_emoji_id = item.custom_emoji_id;
        let status_id = self.pickers.media_panel.status().and(custom_emoji_id);
        let cell = div()
            .id(("panel-custom-emoji", id))
            .size(px(EMOJI_CELL))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(16.))
            .cursor_pointer()
            .when(pick.is_some(), |cell| cell.bg(inks.chosen))
            .hover(|style| style.bg(hover))
            .role(gpui_kit::Role::Button)
            .aria_label(tr_with(
                keys::SR_MESSAGE_CUSTOM_EMOJI,
                &[("emoji", &item.emoji.to_string())],
            ))
            .when(!premium, |this| this.opacity(0.55))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.insert_panel_custom_emoji(&item, window, cx)
            }))
            .child(layered.unwrap_or_else(|| {
                match animated.map(ImageSource::from).or(still) {
                    Some(source) => img(source)
                        .id(("panel-custom-emoji-img", id))
                        .size(px(CUSTOM_EMOJI_SIZE))
                        .aspect_square()
                        .object_fit(ObjectFit::Contain)
                        .into_any_element(),
                    None => div().text_size(px(22.)).child(fallback).into_any_element(),
                }
            }))
            .children(pick);
        if let Some(status_id) = status_id {
            return self.with_status_duration_menu(cell, status_id, cx);
        }
        // The emoji panel's own menu (tdesktop `fillRecentMenu`): Set
        // Status, or Remove Status on the emoji that is the status now.
        let action = self
            .pickers
            .media_panel
            .reaction()
            .is_none()
            .then(|| self.menu_status_action(custom_emoji_id))
            .flatten();
        match action {
            Some(action) => {
                let owner = cx.entity().downgrade();
                cell.context_menu(move |menu, _, _| {
                    super::with_status_item(menu, Some(action), owner.clone())
                })
                .into_any_element()
            }
            None => cell.into_any_element(),
        }
    }

    pub(super) fn panel_sticker_cell(
        &mut self,
        id: u64,
        item: StickerItem,
        recent_section: bool,
        inks: &PanelInks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hovered = self.pickers.media_panel.hovered == Some(item.file_id);
        // Only the hovered sticker animates; the rest stay still.
        let animated = hovered
            // The cell less its padding (`p_1`).
            .then(|| {
                let head = panel_sticker_head(item.file_id);
                self.sticker_image(item.file_id, item.format, head, STICKER_CELL - 8., cx)
            })
            .flatten()
            // TDLib may send no thumbnail: the sticker's own first frame.
            .or_else(|| {
                item.display_file_id().is_none().then(|| {
                    self.sticker_first_frame(item.file_id, item.format, STICKER_CELL - 8., cx)
                })?
            });
        let still = self.panel_still(&item);
        let source = animated.map(ImageSource::Render).or(still);
        // What flies into the chat when this sticker is sent.
        let fly_image = source.clone();
        let file_id = item.file_id;
        // A Premium sticker carries the lock (or, with Premium, the star).
        let premium_mark = self
            .session()
            .filter(|s| item.requires_premium() && s.premium_badges_shown())
            .map(|s| crate::ui::premium_mark::premium_mark(s.my_is_premium()));
        let favorite = self.session().is_some_and(|s| {
            s.stickers
                .stickers
                .favorites
                .iter()
                .any(|f| f.file_id == file_id)
        });
        let in_recent = recent_section
            && self.session().is_some_and(|s| {
                s.stickers
                    .stickers
                    .recent
                    .iter()
                    .any(|r| r.file_id == file_id)
            });
        let owner = cx.entity().downgrade();
        let picked = item.clone();
        let (emoji, width, height) = (item.emoji.clone(), item.width, item.height);
        let thumb = item
            .thumb_file_id
            .filter(|id| id.0 != 0)
            .map(|id| (id, item.thumb_width, item.thumb_height));
        div()
            .id(("panel-sticker", id))
            .relative()
            .size(px(STICKER_CELL))
            .p_1()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(16.))
            .cursor_pointer()
            .hover(|style| style.bg(inks.hover))
            .role(gpui_kit::Role::Button)
            .aria_label(tr_with(
                keys::Q_MEDIA_SEND_STICKER,
                &[("emoji", &item.emoji.to_string())],
            ))
            .on_hover(cx.listener(move |this, hovering: &bool, _, cx| {
                let next = hovering.then_some(file_id);
                if this.pickers.media_panel.hovered != next
                    && (*hovering || this.pickers.media_panel.hovered == Some(file_id))
                {
                    this.pickers.media_panel.hovered = next;
                    this.notify_panel(cx);
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.route_story_editor_sticker(&picked, cx)
                    || this.route_business_start_page_sticker(&picked, cx)
                {
                    return;
                }
                crate::ui::send_fly::note_source(file_id, fly_image.clone(), (width, height));
                this.send_sticker_pick(file_id, emoji.clone(), width, height, thumb, cx);
                crate::ui::send_fly::note_source(file_id, None, (width, height));
                this.close_media_panel(cx);
            }))
            .context_menu(move |menu, _, _| {
                let favorite_owner = owner.clone();
                let recent_owner = owner.clone();
                let menu = menu.item(
                    PopupMenuItem::new(if favorite {
                        tr(keys::Q_MEDIA_REMOVE_FROM_FAVORITES)
                    } else {
                        tr(keys::Q_MEDIA_ADD_TO_FAVORITES)
                    })
                    .on_click(move |_, _, cx| {
                        let _ = favorite_owner.update(cx, |this, cx| {
                            let sent = this.live.as_mut().is_some_and(|live| {
                                live.driver.set_favorite_sticker(file_id, !favorite).is_ok()
                            });
                            if sent && !favorite {
                                this.note_faved_replaced(file_id, cx);
                            }
                            cx.notify();
                        });
                    }),
                );
                if in_recent {
                    menu.item(PopupMenuItem::new(tr(keys::EMOJI_REMOVE_RECENT)).on_click(
                        move |_, _, cx| {
                            let _ = recent_owner.update(cx, |this, cx| {
                                if let Some(live) = this.live.as_mut() {
                                    let _ = live.driver.remove_recent_sticker(file_id);
                                } else if let Some(session) = this.demo_session.as_mut() {
                                    session
                                        .stickers
                                        .stickers
                                        .recent
                                        .retain(|s| s.file_id != file_id);
                                }
                                cx.notify();
                            });
                        },
                    ))
                } else {
                    menu
                }
            })
            .child(match source {
                // GPUI advances an animated image's frames only for an
                // element with an id (its frame state lives there).
                Some(source) => img(source)
                    .id(("panel-sticker-img", id))
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
                None => match self
                    .session()
                    .and_then(|s| s.stickers.outlines.get(file_id))
                {
                    Some(outline) => crate::ui::sticker_outline::silhouette(
                        outline.clone(),
                        (width, height),
                        (px(STICKER_CELL - 8.), px(STICKER_CELL - 8.)),
                    )
                    .into_any_element(),
                    None => div()
                        .size_full()
                        .rounded_md()
                        .bg(cx.theme().muted.opacity(0.5))
                        .into_any_element(),
                },
            })
            .children(premium_mark)
            .child(crate::ui::send_fly::cell_probe(self.windows.scope, file_id))
            .into_any_element()
    }

    /// "Reset recent emoji": clear the local recently-used lists.
    pub(in crate::ui) fn reset_recent_emoji(&mut self, cx: &mut Context<Self>) {
        self.set_media_pref(
            |prefs| {
                prefs.recent_emoji.clear();
                prefs.recent_custom_emoji_ids.clear();
            },
            cx,
        );
        self.pickers.media_panel.key = None;
        cx.notify();
    }

    pub(super) fn insert_panel_emoji(
        &mut self,
        emoji: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.react_from_panel(qiro::state::ReactionChoice::Emoji(emoji.to_string()), cx) {
            return;
        }
        if self.route_profile_background_emoji(ThemeEmoji::Plain(emoji.to_string()), cx) {
            return;
        }
        if self.route_story_reply_emoji(emoji.as_ref(), window, cx)
            || self.route_story_editor_emoji(emoji.as_ref(), window, cx)
        {
            return;
        }
        if self.route_poll_option_emoji(emoji.as_ref(), window, cx)
            || self.route_group_title_emoji(emoji.as_ref(), window, cx)
            || self.route_quick_reply_emoji(emoji.as_ref(), window, cx)
        {
            return;
        }
        self.composer.update(cx, |input, cx| {
            input.replace(emoji.as_ref(), window, cx);
            input.focus(window, cx);
        });
        let emoji = emoji.to_string();
        self.set_media_pref(
            move |prefs| {
                prefs.recent_emoji.retain(|e| e != &emoji);
                prefs.recent_emoji.insert(0, emoji);
                prefs
                    .recent_emoji
                    .truncate(qiro::emoji_catalog::RECENT_LIMIT);
            },
            cx,
        );
    }

    pub(super) fn insert_panel_custom_emoji(
        &mut self,
        item: &StickerItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pickers.media_panel.status().is_some() {
            if let Some(id) = item.custom_emoji_id {
                self.choose_panel_status(Some(id), 0, cx);
            }
            return;
        }
        if let Some(id) = item.custom_emoji_id
            && self.react_from_panel(qiro::state::ReactionChoice::CustomEmoji(id), cx)
        {
            return;
        }
        if let Some(id) = item.custom_emoji_id
            && self.route_profile_background_emoji(ThemeEmoji::Custom(id), cx)
        {
            return;
        }
        // On a story, a custom emoji is placed like a sticker.
        if self.route_story_editor_sticker(item, cx) {
            return;
        }
        // A chat title takes standard emoji only (tdesktop `PeerTitle`).
        if self.text_field_emoji_active() {
            return;
        }
        if !self.session().is_some_and(|s| s.my_is_premium()) {
            self.set_note(StatusNote::info(tr(
                keys::Q_MEDIA_CUSTOM_EMOJI_NEED_TELEGRAM_PREMIUM,
            )));
            cx.notify();
            return;
        }
        let Some(id) = item.custom_emoji_id else {
            return;
        };
        // Drawn inline in the field, one caret stop (codex:composer-input).
        let fallback = item.emoji.clone();
        if self.route_story_reply_custom_emoji(&fallback, id, window, cx) {
            return;
        }
        if self.route_poll_option_custom_emoji(&fallback, id, window, cx) {
            return;
        }
        self.insert_composer_custom_emoji(&fallback, id, window, cx);
        self.composer
            .update(cx, |input, cx| input.focus(window, cx));
        self.set_media_pref(
            move |prefs| {
                prefs.recent_custom_emoji_ids.retain(|e| *e != id);
                prefs.recent_custom_emoji_ids.insert(0, id);
                prefs.recent_custom_emoji_ids.truncate(128);
            },
            cx,
        );
    }

    pub(super) fn jump_to_panel_section(&mut self, section: usize, cx: &mut Context<Self>) {
        if let Some(first) = self
            .pickers
            .media_panel
            .sections
            .get(section)
            .map(|s| s.first_row)
        {
            self.pickers.media_panel.list.scroll_to(ListOffset {
                item_ix: first,
                offset_in_item: px(0.),
            });
            self.pickers.media_panel.active_section = section;
            cx.notify();
        }
    }

    /// The panel's contents under its tabs: the search field, the grid and
    /// the strip of sections.
    pub(in crate::ui) fn media_panel_body(
        &mut self,
        tab: PanelTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let metrics = self.chrome_metrics();
        if tab == PanelTab::Gifs {
            self.gif_picker_panel(cx)
        } else {
            let inks = self.panel_inks(cx);
            let weak = cx.weak_entity();
            let sections = self.pickers.media_panel.sections.clone();
            let active = self.pickers.media_panel.active_section;
            let on_backdrop = self.panel_on_backdrop();
            let in_editor = self.pickers.media_panel.for_editor();
            let tinted = on_backdrop || in_editor;
            let field = if self.pickers.media_panel.status().is_some() {
                &self.pickers.status_search_input
            } else if self.pickers.media_panel.reaction().is_some() {
                &self.pickers.reaction_search_input
            } else if tab == PanelTab::Emoji {
                &self.pickers.emoji_search_input
            } else {
                &self.pickers.sticker_search_input
            };
            field.update(cx, |field, _| {
                field.set_placeholder_color(tinted.then_some(inks.weak));
            });
            let search = div().px_2().pt_2().child(panel_search_plate(
                Textarea::new(field)
                    .aria_label(if self.pickers.media_panel.status().is_some() {
                        tr(keys::Q_EMOJI_STATUS_SEARCH)
                    } else if tab == PanelTab::Emoji {
                        tr(keys::Q_MEDIA_SEARCH_EMOJI)
                    } else {
                        tr(keys::Q_MEDIA_SEARCH_STICKERS)
                    })
                    .appearance(false)
                    .text_color(inks.text),
                &inks,
            ));
            // Footer pack icons are each set's first sticker: load the sets
            // and icon files they need, after the visible rows (two defers
            // put these behind the rows' requests; loads are capped).
            let mut icon_sets = Vec::new();
            let mut icon_files = Vec::new();
            for section in &sections {
                if let SectionIcon::Set(source) = section.icon {
                    match (self.panel_item(source, 0), source) {
                        (Some(item), _) => icon_files.extend(item.display_file_id()),
                        (None, StickerSource::Set(set_id)) => icon_sets.push(set_id),
                        // Mask sets load with the tab (`load_editor_masks`).
                        (None, _) => {}
                    }
                }
            }
            if !icon_sets.is_empty() || !icon_files.is_empty() {
                self.defer_screen(cx, move |this, cx| {
                    this.defer_screen(cx, move |this, _| {
                        if let Some(live) = this.live.as_mut() {
                            let _ = live.driver.ensure_library_sets(&icon_sets);
                            let _ = live.driver.ensure_media_files(&icon_files);
                        }
                    });
                });
            }
            let strip = (tab == PanelTab::Stickers
                && self.pickers.media_panel.reaction().is_none()
                && self.panel_query(cx).is_empty())
            .then(|| self.sticker_category_strip(cx))
            .flatten();
            let empty = self.pickers.media_panel.rows.is_empty();
            // Rows cannot ask the list where they are while it lays them
            // out, so take that from its last layout now.
            self.pickers.media_panel.on_screen = super::on_screen_rows(
                &self.pickers.media_panel.list,
                self.pickers.media_panel.rows.len(),
            );
            let list = list(
                self.pickers.media_panel.list.clone(),
                move |ix, _window, cx| {
                    weak.update(cx, |this, cx| this.render_panel_row(ix, cx))
                        .unwrap_or_else(|_| div().into_any_element())
                },
            )
            .flex_1()
            .min_h_0();
            let footer = div()
                .id("media-panel-sections")
                .flex()
                .items_center()
                // Qiro `defaultEmojiPan`: footer 36, icons 30 wide, 3 apart.
                .h(px(36.))
                .flex_none()
                .gap(px(3.))
                .px_2()
                // mokaGram draws the line over the footer only in the status picker
                // (tabbed_selector.cpp `_bottomShadow`, Mode::EmojiStatus).
                .when(self.pickers.media_panel.status().is_some(), |this| {
                    this.border_t_1().border_color(cx.theme().border)
                })
                .overflow_x_scroll()
                .children(sections.into_iter().enumerate().map(|(index, section)| {
                    let icon: AnyElement = match section.icon {
                        SectionIcon::Glyph(icon) => {
                            Icon::new(icon).size(px(20.)).into_any_element()
                        }
                        SectionIcon::Set(source) => self
                            .panel_item(source, 0)
                            .and_then(|item| self.panel_still(item))
                            .map(|path| {
                                img(path)
                                    .size(px(24.))
                                    .aspect_square()
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element()
                            })
                            .unwrap_or_else(|| {
                                div()
                                    .size(px(22.))
                                    .rounded(px(16.))
                                    .bg(cx.theme().muted)
                                    .into_any_element()
                            }),
                    };
                    section_chip(
                        ("panel-section", index as u64),
                        icon,
                        section.label,
                        true,
                        index == active,
                        if tinted {
                            inks.hover
                        } else {
                            cx.theme().accent
                        },
                        cx.listener(move |this, _, _, cx| {
                            this.jump_to_panel_section(index, cx);
                        }),
                        cx,
                    )
                    .when(tinted, |chip| {
                        chip.rounded(px(16.))
                            .text_color(inks.weak)
                            .when(index == active, |chip| {
                                chip.bg(inks.chosen).text_color(inks.text)
                            })
                    })
                    .map(|chip| crate::ui::chrome::dropdown::footer_chip(chip, metrics))
                }))
                .children((tab == PanelTab::Masks).then(|| self.manage_masks_chip(&inks, cx)));
            // On the backdrop the strip stands on top (Telegram Desktop's
            // drop-down selector).
            let (above, below) = if on_backdrop {
                (Some(footer), None)
            } else {
                (None, Some(footer))
            };
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(above)
                .child(search)
                .children(strip)
                .child(if empty {
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(inks.weak)
                        .child(if tab == PanelTab::Stickers {
                            tr(keys::Q_MEDIA_NO_STICKERS_HERE_YET)
                        } else {
                            tr(keys::Q_MEDIA_NO_EMOJI_FOUND)
                        })
                        .into_any_element()
                } else {
                    list.into_any_element()
                })
                .children(below)
                .into_any_element()
        }
    }

    /// The popover itself (absolutely positioned by the caller above the
    /// composer).
    pub(in crate::ui) fn media_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.sync_media_panel_rows(cx);
        let tab = self.pickers.media_panel.tab;
        let metrics = self.chrome_metrics();
        // A live story comment takes emoji only (tdesktop's video stream
        // field has no sticker or GIF tabs).
        // The send box's caption too (tdesktop `SendFilesBox`).
        // While a text is typed in the editor too: the emoji go into it.
        let emoji_only = (self.live_story_shown().is_some() && self.story_reply_panel_active())
            || self.text_field_emoji_active()
            || self.send_box_shown()
            || self.scene_text_wants_emoji();
        // The business start page takes a sticker (`Mode::ChatIntro`).
        let sticker_only = self.start_page_sticker_active();
        let in_editor = self.pickers.media_panel.for_editor();
        let inks = self.panel_inks(cx);
        // One rounded track across the panel, three equal segments; the
        // shown tab filled with the accent.
        let tabs = super::segment_track(cx.theme())
            .flex_1()
            .min_w_0()
            .when(in_editor, |track| track.bg(inks.hover))
            .children(
                [
                    (PanelTab::Emoji, tr(keys::SWITCH_EMOJI)),
                    (PanelTab::Stickers, tr(keys::Q_MEDIA_STICKERS_2)),
                    (PanelTab::Gifs, tr(keys::MEDIA_ANIMATION_TITLE)),
                    (PanelTab::Masks, tr(keys::SWITCH_MASKS)),
                ]
                .into_iter()
                .filter(|(value, _)| !emoji_only || *value == PanelTab::Emoji)
                .filter(|(value, _)| !sticker_only || *value == PanelTab::Stickers)
                .filter(|(value, _)| match value {
                    PanelTab::Masks => in_editor,
                    PanelTab::Emoji => !in_editor || emoji_only,
                    PanelTab::Gifs => !in_editor,
                    PanelTab::Stickers => true,
                })
                .map(|(value, label)| {
                    super::segment_pill_inked(
                        SharedString::from(format!("panel-tab-{label}")),
                        label.into(),
                        tab == value,
                        if in_editor {
                            (inks.weak, inks.text)
                        } else {
                            (cx.theme().muted_foreground, cx.theme().foreground)
                        },
                        cx.theme(),
                    )
                    .flex_1()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_media_panel_tab(value, false, cx);
                    }))
                }),
            );
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .pt_2()
            .child(if self.pickers.media_panel.status().is_some() {
                div()
                    .px_1()
                    .text_sm()
                    .font_semibold()
                    .child(tr(keys::Q_EMOJI_STATUS_SELECTOR))
                    .into_any_element()
            } else if self.pickers.media_panel.reaction().is_some() {
                div()
                    .px_1()
                    .text_sm()
                    .font_semibold()
                    .child(tr(keys::Q_MEDIA_REACTIONS))
                    .into_any_element()
            } else {
                tabs.into_any_element()
            })
            .child(
                Button::new("media-panel-close")
                    .icon(gpui_kit::assets::IconName::X)
                    .ghost()
                    .small()
                    .when(in_editor, |close| {
                        close.custom(
                            ButtonCustomVariant::new(cx)
                                .foreground(inks.weak)
                                .hover(inks.hover)
                                .active(inks.chosen)
                                .shadow(false),
                        )
                    })
                    .tooltip(tr(keys::CLOSE))
                    .accessibility_label(tr(keys::CLOSE))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_media_panel(cx);
                    })),
            );
        let body = self.media_panel_body(tab, cx);
        // The panel occludes what is under it, the chat's region tag too,
        // so it carries the tag itself: the UI driver treats it as part of
        // the chat it opens over (the surface check already allowed that
        // chat; sticker and GIF sends are refused while an agent drives).
        div()
            .id("media-panel")
            .occlude()
            .w(px(PANEL_WIDTH))
            .h(px(PANEL_HEIGHT))
            .flex()
            .flex_col()
            .map(|this| crate::ui::chrome::dropdown::corners(this, metrics))
            // mokaGram's panel has no outline, only its shadow.
            .map(|this| {
                if in_editor {
                    return crate::ui::story_editor::on_menu_card(this);
                }
                this.glass_or(GlassRole::Panel, cx, |this| {
                    crate::ui::chrome::dropdown::shadow(
                        this.bg(cx.theme().popover),
                        metrics,
                        cx.theme(),
                    )
                })
            })
            .overflow_hidden()
            .child(header)
            .child(body)
            .into_any_element()
    }
}

/// The panel's search (emoji, stickers, GIFs): magnifier, then the field
/// on a filled plate, radius 12, 34 high, full width.
pub(in crate::ui) fn panel_search_field(field: impl IntoElement, cx: &App) -> Div {
    panel_search_plate(field, &PanelInks::theme(cx))
}

fn panel_search_plate(field: impl IntoElement, inks: &PanelInks) -> Div {
    div()
        .w_full()
        .h(px(34.))
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .rounded(px(12.))
        .bg(inks.plate)
        .child(
            Icon::new(gpui_kit::assets::IconName::Search)
                .size(px(16.))
                .text_color(inks.weak),
        )
        .child(div().flex_1().min_w_0().child(field))
}

/// A button of a tab's footer strip (the emoji, sticker and GIF sections):
/// its icon, highlighted when `selected`, named `label` (shown as a tooltip
/// when `tooltip`; an emoji is its own name).
pub(in crate::ui) fn section_chip(
    id: impl Into<ElementId>,
    icon: AnyElement,
    label: SharedString,
    tooltip: bool,
    selected: bool,
    hover: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(30.))
        .h(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(16.))
        .cursor_pointer()
        // Qiro: icons `emojiIconFg`, the shown one `emojiSubIconFgActive`.
        .text_color(cx.theme().muted_foreground)
        .when(selected, |this| {
            this.bg(cx.theme().accent).text_color(cx.theme().primary)
        })
        .hover(move |style| style.bg(hover))
        .role(gpui_kit::Role::Button)
        .aria_label(label.clone())
        .aria_selected(selected)
        .tab_index(0)
        .when(tooltip, |this| {
            this.tooltip(move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(window, cx)
            })
        })
        .on_click(on_click)
        .child(icon)
}

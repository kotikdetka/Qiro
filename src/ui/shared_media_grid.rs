//! The Media, Photos, Videos and GIFs tabs as a thumbnail grid under month
//! headers (tdesktop `Info::Media` with `Overview::Layout::{Photo, Video,
//! Gif}`): the minithumbnail blur shows at once, the downloaded thumbnail
//! replaces it, and videos carry their length. The grid is a virtual list of
//! rows (month header, row of tiles, Load more), so only the tiles on screen
//! are built and ask for their pictures.
#![deny(clippy::indexing_slicing)]

use super::app::QiroApp;
use super::mini_image::mini_image;
use super::shared_media_grid_state::PageKey;
use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::*;
use gpui_kit::gpui::Size as ItemSize;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use qiro::local_path::sandboxed_display_path;
use qiro::message_a11y::format_duration_text;
use qiro::state::{
    GRID_GAP, GRID_PAD, GridLayout, GridRow, SharedMediaAction, SharedMediaItem, SharedMediaTab,
    SharedMediaTile, TileBadge, grid_rows, month_sections,
};
use std::path::PathBuf;
use std::rc::Rc;

/// The shared-media panel's width (`shell_layout`).
const PANEL_WIDTH: f32 = super::shell_layout::SHARED_MEDIA_PANEL_WIDTH;

impl QiroApp {
    /// The `Ready` body of a photo, video or GIF tab.
    pub(super) fn shared_media_tile_grid(
        &self,
        tab: SharedMediaTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(session) = self.session() else {
            return div().into_any_element();
        };
        let Some(state) = session.media.shared_media.tab_at(tab) else {
            return div().into_any_element();
        };
        // 3 square tiles a row that fill the box (or column) less the month
        // labels' inset (Qiro's info layer shows 3 a row, gap 2).
        let (width, pad) = grid_frame(self.profile_modal_shows_media());
        let layout = GridLayout {
            per_row: 3,
            tile: (width - 2. * pad + GRID_GAP) / 3. - GRID_GAP,
        };
        let rows = Rc::new(grid_rows(
            &month_sections(&state.items),
            layout.per_row,
            state.more_askable(),
        ));
        let sizes: Rc<Vec<ItemSize<Pixels>>> = Rc::new(
            rows.iter()
                .map(|row| ItemSize::new(px(0.), px(row.height(&layout))))
                .collect(),
        );
        let mut list = v_virtual_list(
            cx.entity(),
            ("shared-media-items", tab.index() as u64),
            sizes,
            move |this: &mut QiroApp, range, _window, cx| {
                let roots = this.media_display_roots();
                range
                    .filter_map(|ix| rows.get(ix).copied().map(|row| (ix, row)))
                    .map(|(ix, row)| this.shared_media_grid_row(tab, ix, row, &layout, &roots, cx))
                    .collect::<Vec<_>>()
            },
        )
        .flex_1()
        .min_h_0()
        .w_full();
        let key = PageKey::of(session.media.shared_media.chat_id(), state);
        if let Some(handle) = self.shared_media_grid.scroll(tab, key) {
            list = list.track_scroll(handle);
        }
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(self.shared_media_date_bar(tab, cx))
            .child(list)
            .into_any_element()
    }

    fn shared_media_grid_row(
        &self,
        tab: SharedMediaTab,
        ix: usize,
        row: GridRow,
        layout: &GridLayout,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let in_modal = self.profile_modal_shows_media();
        let (_, pad) = grid_frame(in_modal);
        match row {
            GridRow::Header(month) => div()
                .id(("shared-media-month", ix as u64))
                .role(gpui_kit::Role::Heading)
                .aria_label(month.heading(qiro::local_time::now_unix()))
                .h(px(row.height(layout)))
                .flex()
                .items_end()
                .pb_1()
                .font_semibold()
                // Qiro `infoMediaHeaderStyle`: semibold 13 in the text
                // colour, in line with the tiles (the box's inset).
                .map(|this| {
                    if in_modal {
                        this.px(px(pad))
                            .text_size(px(13.))
                            .text_color(cx.theme().foreground)
                    } else {
                        this.px(px(pad))
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                    }
                })
                .child(month.heading(qiro::local_time::now_unix()))
                .into_any_element(),
            GridRow::Tiles { start, end } => {
                let items = self
                    .session()
                    .and_then(|session| session.media.shared_media.tab_at(tab))
                    .and_then(|state| state.items.get(start..end))
                    .unwrap_or(&[]);
                div()
                    .id(("shared-media-tiles", ix as u64))
                    .flex()
                    .gap(px(GRID_GAP))
                    .px(px(pad))
                    .h(px(row.height(layout)))
                    .children(
                        items
                            .iter()
                            .map(|item| self.shared_media_tile_view(item, layout.tile, roots, cx)),
                    )
                    .into_any_element()
            }
            // The virtual list builds this row only once it scrolls into
            // view: the next page is asked for then, as tdesktop does; the
            // button stays only for a failed page.
            GridRow::LoadMore => {
                let (due, failed) = self
                    .session()
                    .and_then(|session| session.media.shared_media.tab_at(tab))
                    .map_or((false, false), |state| {
                        (state.can_load_more(), state.more_error().is_some())
                    });
                let live = self.live.is_some();
                if due && live {
                    super::scroll_load::after_layout(cx, move |this, cx| {
                        this.load_more_shared_media_ui(tab, cx)
                    });
                }
                div()
                    .h(px(row.height(layout)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .map(|this| {
                        if failed || !live {
                            this.child(self.shared_media_load_more(tab, cx))
                        } else {
                            this.child(super::scroll_load::loading_row(
                                ("shared-media-grid-loading", tab.index() as u64),
                                cx,
                            ))
                        }
                    })
                    .into_any_element()
            }
        }
    }

    fn shared_media_tile_view(
        &self,
        item: &SharedMediaItem,
        side: f32,
        roots: &[PathBuf],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let message_id = item.message_id;
        let action = item.action;
        let tile = item.meta.tile();
        let is_message = action == SharedMediaAction::Message;
        let selected = self.shared_media_is_selected(message_id);
        let selecting = self.shared_media_selecting();
        let files = self.session().map(|session| &session.media.files);
        let path = tile.and_then(|tile| {
            tile.thumbs.iter().find_map(|id| {
                let file = files.and_then(|files| files.get(&id.0))?;
                sandboxed_display_path(file.usable_path()?, roots)
            })
        });
        let base = div()
            .id(("shared-media-tile", message_id.0 as u64))
            .debug_selector(move || format!("shared-media-tile-{}", message_id.0))
            .relative()
            .size(px(side))
            .flex_none()
            .overflow_hidden()
            .bg(cx.theme().secondary)
            .role(gpui_kit::Role::Button)
            .aria_label(tile_label(item, tile))
            .tab_index(0)
            .cursor_pointer();
        // The blur lies under the picture, so a tile that scrolled back in
        // shows it while the picture decodes.
        let blur = tile
            .and_then(|tile| tile.mini.as_ref())
            .filter(|mini| !mini.data.is_empty())
            .map(|mini| {
                img(mini_image(mini))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element()
            });
        let picture = path.map(|path| {
            img(super::image_budget::sized_media(
                &path,
                (px(side), px(side)),
                tile.map(|t| (t.width, t.height))
                    .filter(|(w, h)| *w > 0 && *h > 0),
                super::image_budget::Fit::Cover,
            ))
            .absolute()
            .inset_0()
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element()
        });
        let badge = tile.and_then(|tile| badge_text(tile.badge));
        let tile_view = base
            .children(blur)
            .children(picture)
            .when_some(badge, |this, text| {
                this.child(
                    div()
                        .absolute()
                        .left_1()
                        .bottom_1()
                        .px_1()
                        .rounded(px(16.))
                        .bg(gpui_kit::black().opacity(0.55))
                        .text_xs()
                        .text_color(gpui_kit::white())
                        .child(text),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.shared_media_selecting() && is_message {
                    this.toggle_shared_media_selection(message_id, cx);
                } else {
                    this.activate_shared_media_item(action, message_id, cx);
                }
            }))
            .when(is_message, |this| {
                this.on_hover(self.shared_media_hover_listener(message_id, cx))
                    .when(selecting, |this| {
                        let mark = crate::ui::select_check::Mark::settled(selected);
                        this.children(crate::ui::select_check::picked_tile(
                            mark,
                            Corners::default(),
                            cx,
                        ))
                        .children(crate::ui::select_check::tile_check(mark, cx))
                    })
            });
        if is_message {
            tile_view
                .context_menu(self.shared_media_context_menu(item, cx))
                .into_any_element()
        } else {
            tile_view.into_any_element()
        }
    }
}

fn badge_text(badge: TileBadge) -> Option<String> {
    match badge {
        TileBadge::None => None,
        TileBadge::Duration(secs) => Some(format_duration_text(i64::from(secs))),
    }
}

/// The accessible name of a tile: its kind and, for a video, its length.
fn tile_label(item: &SharedMediaItem, tile: Option<&SharedMediaTile>) -> String {
    match tile.and_then(|tile| badge_text(tile.badge)) {
        Some(badge) => format!("{}, {badge}", item.label),
        None => item.label.clone(),
    }
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "shared_media_grid_tests.rs"]
mod tests;

/// The grid's width and side inset: the profile box less its body inset,
/// or the column with the month labels' 12.
fn grid_frame(in_modal: bool) -> (f32, f32) {
    if in_modal {
        (
            super::profile_modal::MODAL_WIDTH
                - 2. * (super::shared_media::MODAL_BODY_INSET - GRID_PAD),
            GRID_PAD,
        )
    } else {
        (PANEL_WIDTH, 12.)
    }
}

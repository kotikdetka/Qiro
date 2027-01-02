//! The panel's rows of cells, and one section per custom emoji pack.

use super::*;

pub(super) fn push_grid(
    rows: &mut Vec<PanelRow>,
    cells: impl IntoIterator<Item = PanelCell>,
    cols: usize,
    sticker: bool,
) {
    let mut row = Vec::with_capacity(cols);
    for cell in cells {
        row.push(cell);
        if row.len() == cols {
            rows.push(PanelRow::Cells {
                cells: std::mem::take(&mut row),
                sticker,
            });
        }
    }
    if !row.is_empty() {
        rows.push(PanelRow::Cells {
            cells: row,
            sticker,
        });
    }
}

/// One section per installed custom emoji pack. With `matches` (a search),
/// only emoji whose associated emoji matched, and only loaded packs.
pub(super) fn push_custom_packs(
    rows: &mut Vec<PanelRow>,
    sections: &mut Vec<PanelSection>,
    session: &qiro::state::Session,
    matches: Option<&std::collections::HashSet<String>>,
) {
    for set in session.stickers.emoji.lists.installed.items() {
        let title: SharedString = if set.title.is_empty() {
            set.name.clone().into()
        } else {
            set.title.clone().into()
        };
        let items = session.media.media_library.get(&set.id);
        let cells: Vec<PanelCell> = match (items, matches) {
            (Some(items), matches) => items
                .iter()
                .enumerate()
                .filter(|(_, item)| {
                    matches.is_none_or(|set| set.contains(&item.emoji.replace('\u{fe0f}', "")))
                })
                .map(|(ix, _)| PanelCell::Custom {
                    source: StickerSource::Set(set.id),
                    ix,
                })
                .collect(),
            (None, Some(_)) => Vec::new(),
            (None, None) => (0..set.size.max(1) as usize)
                .map(|_| PanelCell::Placeholder { set_id: set.id })
                .collect(),
        };
        if cells.is_empty() {
            continue;
        }
        sections.push(PanelSection {
            label: title.clone(),
            icon: SectionIcon::Set(StickerSource::Set(set.id)),
            first_row: rows.len(),
        });
        rows.push(PanelRow::Header {
            label: title,
            set_id: Some(set.id),
        });
        push_grid(rows, cells, EMOJI_COLS, false);
    }
}

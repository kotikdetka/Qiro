//! Received rich blocks as Telegram Desktop draws them in a message
//! (`iv/markdown`, the `messageMarkdown*` styles): quotes, details, lists,
//! tables, media, maps, posts and chat links.

use super::rich_button::rich_buttons;
use super::*;
use crate::ui::history::bubble_width::BubbleRoom;
use crate::ui::playback::SeekBarView;
use qiro::rich::{
    ReceivedArticle, ReceivedBlock, ReceivedCell, RichAlign, RichCaption, RichLine, RichPiece,
    RichVAlign, rich_custom_emoji_ids, visit_rich,
};

/// What every block of one rich message is drawn with.
#[derive(Clone, Copy)]
pub(in crate::ui) struct RichLook<'a> {
    pub(in crate::ui) msg_key: (i64, u64),
    pub(in crate::ui) chat_id: ChatId,
    pub(in crate::ui) message_id: MessageId,
    pub(in crate::ui) revealed: &'a revealed::Revealed,
    /// Settings → Appearance: message font size.
    pub(in crate::ui) font: Pixels,
    pub(in crate::ui) emoji: &'a HashMap<i64, ImageSource>,
    pub(in crate::ui) layered: &'a HashMap<i64, StickerView>,
    /// `None` in the editor's previews, whose blocks carry no media.
    pub(in crate::ui) session: Option<&'a Session>,
    pub(in crate::ui) media_roots: &'a [PathBuf],
    pub(in crate::ui) outgoing: bool,
    pub(in crate::ui) room: BubbleRoom,
    /// The track of this message that plays, if one does.
    pub(in crate::ui) track: Option<&'a SeekBarView>,
    /// What the blocks around take off the width.
    pub(in crate::ui) inset: i32,
}

impl<'a> RichLook<'a> {
    /// A block of the editor: no message, no media.
    pub(in crate::ui) fn draft(
        font: Pixels,
        revealed: &'a revealed::Revealed,
        emoji: &'a HashMap<i64, ImageSource>,
        layered: &'a HashMap<i64, StickerView>,
    ) -> Self {
        Self {
            msg_key: (0, 0),
            chat_id: ChatId(0),
            message_id: MessageId(0),
            revealed,
            font,
            emoji,
            layered,
            session: None,
            media_roots: &[],
            outgoing: false,
            room: BubbleRoom::wide(true),
            track: None,
            inset: 0,
        }
    }

    fn inside(self, inset: i32) -> Self {
        Self {
            inset: self.inset + inset,
            ..self
        }
    }

    pub(super) fn width(&self) -> i32 {
        (self.room.widget(false) - self.inset).max(80)
    }

    pub(super) fn id(&self, what: &str, index: usize) -> ElementId {
        ElementId::from(SharedString::from(format!(
            "rich-{what}-{}-{index}",
            self.msg_key.1
        )))
    }

    fn key(&self, index: usize) -> revealed::RunKey {
        let run = RichPart {
            block: index,
            part: 0,
        };
        (
            self.msg_key.0,
            self.msg_key.1,
            run.first_run() as u64,
            false,
        )
    }
}

/// The custom emoji pictures the blocks name.
pub(in crate::ui) fn rich_emoji(
    blocks: &[RichBlock],
    session: Option<&Session>,
    media_roots: &[PathBuf],
) -> HashMap<i64, ImageSource> {
    let Some(session) = session else {
        return HashMap::new();
    };
    let entities: Vec<TextEntity> = rich_custom_emoji_ids(blocks)
        .into_iter()
        .map(|custom_emoji_id| TextEntity {
            utf8_start: 0,
            utf8_end: 0,
            kind: TextEntityKind::CustomEmoji { custom_emoji_id },
        })
        .collect();
    message_emoji_paths(
        &entities,
        Some(&session.stickers.emoji.custom_emoji_stickers),
        &session.media.files,
        media_roots,
    )
}

/// How many block numbers `block` takes with the blocks inside it, so each
/// text of the message keeps its own run numbers.
fn span(block: &RichBlock) -> usize {
    let all = |blocks: &[RichBlock]| blocks.iter().map(span).sum::<usize>();
    let RichBlock::Received { shown, .. } = block else {
        return 1;
    };
    1 + match &**shown {
        ReceivedBlock::Quote { blocks, .. }
        | ReceivedBlock::Details { blocks, .. }
        | ReceivedBlock::Post { blocks, .. }
        | ReceivedBlock::Group { items: blocks, .. } => all(blocks),
        ReceivedBlock::List { items, .. } => items.iter().map(|item| all(&item.blocks)).sum(),
        _ => 0,
    }
}

/// The space above a block (`messageMarkdown*` skips).
fn skip_above(block: &RichBlock) -> f32 {
    match block {
        RichBlock::Paragraph { .. } => 4.,
        RichBlock::Heading { .. } => 10.,
        _ => 8.,
    }
}

/// The blocks one under another, numbered from `first`.
pub(in crate::ui) fn rich_stack(
    blocks: &[RichBlock],
    first: usize,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Div {
    let mut stack = div().flex().flex_col().min_w_0();
    let mut index = first;
    let mut any = false;
    for block in blocks {
        if let Some(element) = rich_block_element(index, block, look, cx) {
            stack = stack.child(
                div()
                    .min_w_0()
                    .when(any, |this| this.mt(px(skip_above(block))))
                    .child(element),
            );
            any = true;
        }
        index += span(block);
    }
    stack
}

/// A line of text with its buttons as chips under it.
/// shortcut: Telegram sets the buttons inside the text, move them there when
/// the paragraph layout can hold elements.
pub(super) fn rich_line(
    (index, part): (usize, usize),
    line: &RichLine,
    font: Pixels,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    line_with_buttons(
        (index, part),
        &line.text,
        &line.entities,
        &line.buttons,
        font,
        look,
        cx,
    )
}

pub(super) fn line_with_buttons(
    (index, part): (usize, usize),
    text: &str,
    entities: &[TextEntity],
    buttons: &[qiro::telegram::envelope::InlineKeyboardButton],
    font: Pixels,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    if text.is_empty() && buttons.is_empty() {
        return None;
    }
    let place = RichPart { block: index, part };
    let text = (!text.is_empty()).then(|| rich_part_line(place, text, entities, font, look, cx));
    let chips = (!buttons.is_empty())
        .then(|| rich_buttons((index, part), buttons, Some(RichAlign::Left), look, cx));
    Some(
        div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .children(text)
            .children(chips)
            .into_any_element(),
    )
}

/// The text and credit under a media block; parts 0 and 1.
fn rich_caption(
    index: usize,
    caption: &RichCaption,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let text = rich_line((index, 0), &caption.text, look.font, look, cx);
    let credit = rich_line((index, 1), &caption.credit, look.font * 0.92, look, cx);
    if text.is_none() && credit.is_none() {
        return None;
    }
    Some(
        div()
            .mt(px(8.))
            .flex()
            .flex_col()
            .gap_1()
            .children(text)
            .children(credit.map(|line| div().text_color(message_muted()).child(line)))
            .into_any_element(),
    )
}

fn captioned(id: ElementId, body: impl IntoElement, caption: Option<AnyElement>) -> AnyElement {
    div()
        .id(id)
        .min_w_0()
        .flex()
        .flex_col()
        .child(body)
        .children(caption)
        .into_any_element()
}

/// One block that only a received message has. `flat` is its plain form.
pub(super) fn received_block(
    index: usize,
    flat: &RichBlock,
    shown: &ReceivedBlock,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> Option<AnyElement> {
    let font = look.font;
    let ink = quote_ink();
    match shown {
        ReceivedBlock::Quote {
            blocks,
            credit,
            expandable,
        } => {
            let long = match flat {
                RichBlock::Collapsible { body, .. } => quote_collapses(body),
                _ => false,
            };
            let folds = *expandable && long;
            let key = look.key(index);
            let open = !folds || look.revealed.quote_expanded(&key);
            let body = rich_stack(blocks, index + 1, &look.inside(26), cx);
            let credit = rich_line((index, 1), credit, font, look, cx);
            let toggle = folds.then(|| {
                let label = tr(if open {
                    keys::Q_MISC_SHOW_LESS
                } else {
                    keys::Q_MISC_SHOW_MORE
                });
                div()
                    .id("quote-toggle")
                    .role(Role::Button)
                    .aria_label(label)
                    .tab_index(0)
                    .cursor_pointer()
                    .text_size(font)
                    .text_color(ink)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.message_ui.revealed.toggle_quote(key);
                        cx.notify();
                    }))
                    .child(label)
            });
            Some(
                div()
                    .id(look.id("quote", index))
                    .min_w_0()
                    .pl(px(QUOTE_PAD_LEFT - QUOTE_BAR))
                    .pr(px(QUOTE_PAD_RIGHT))
                    .py(px(QUOTE_PAD_Y + 2.))
                    .rounded(px(5.))
                    .border_l(px(QUOTE_BAR))
                    .border_color(ink)
                    .bg(ink.opacity(0.12))
                    .child(div().overflow_hidden().child(body).when(!open, |this| {
                        this.max_h(font * (LINE_HEIGHT * qiro::text::QUOTE_COLLAPSE_LINES as f32))
                    }))
                    .children(credit.map(|line| div().mt_1().font_semibold().child(line)))
                    .children(toggle)
                    .into_any_element(),
            )
        }
        ReceivedBlock::PullQuote { text, credit } => {
            let text = rich_line((index, 0), text, font, look, cx);
            let credit = rich_line((index, 1), credit, font * 0.92, look, cx);
            Some(
                div()
                    .id(look.id("pull-quote", index))
                    .w_full()
                    .py(px(8.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .text_center()
                    .children(text.map(|line| div().max_w(px(280.)).italic().child(line)))
                    .children(credit.map(|line| {
                        div()
                            .max_w(px(280.))
                            .text_color(message_muted())
                            .child(line)
                    }))
                    .into_any_element(),
            )
        }
        ReceivedBlock::Details {
            header,
            blocks,
            open,
        } => {
            let key = look.key(index);
            let open = *open != look.revealed.quote_expanded(&key);
            let title = rich_line((index, 0), header, font, look, cx);
            let body = open.then(|| rich_stack(blocks, index + 1, &look.inside(22), cx));
            Some(
                div()
                    .id(look.id("details", index))
                    .min_w_0()
                    .rounded(px(8.))
                    .bg(ink.opacity(0.08))
                    .child(
                        div()
                            .id("details-header")
                            .role(Role::Button)
                            .aria_label(SharedString::from(header.text.clone()))
                            .aria_expanded(open)
                            .tab_index(0)
                            .cursor_pointer()
                            .rounded(px(8.))
                            .hover(|this| this.bg(ink.opacity(0.08)))
                            .px(px(11.))
                            .py(px(4.))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .font_semibold()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.message_ui.revealed.toggle_quote(key);
                                cx.notify();
                            }))
                            .child(div().flex_1().min_w_0().children(title))
                            .child(
                                Icon::new(if open {
                                    gpui_kit::assets::IconName::ChevronUp
                                } else {
                                    gpui_kit::assets::IconName::ChevronDown
                                })
                                .size(px(14.))
                                .text_color(ink),
                            ),
                    )
                    .children(body.map(|body| div().px(px(11.)).pt(px(4.)).pb(px(6.)).child(body)))
                    .into_any_element(),
            )
        }
        ReceivedBlock::List { ordered, items } => {
            let rtl = match flat {
                RichBlock::List { items, .. } => list_is_rtl(items),
                _ => false,
            };
            let mut col = div()
                .id(look.id("list", index))
                .min_w_0()
                .flex()
                .flex_col()
                .gap_1();
            let mut first = index + 1;
            for (number, item) in items.iter().enumerate() {
                let marker = list_marker(item.checked, &item.label, *ordered, number, rtl, font);
                col = col.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .when(rtl, |this| this.flex_row_reverse())
                        .child(marker)
                        .child(
                            rich_stack(&item.blocks, first, &look.inside(30), cx)
                                .flex_1()
                                .when(rtl, |this| this.items_end()),
                        ),
                );
                first += item.blocks.iter().map(span).sum::<usize>();
            }
            Some(col.into_any_element())
        }
        ReceivedBlock::AuthorDate { author, unix_time } => {
            let author = rich_line((index, 0), author, font * 0.92, look, cx);
            let date = (*unix_time > 0).then(|| format_unix_date_time(*unix_time));
            Some(
                div()
                    .id(look.id("author", index))
                    .flex()
                    .flex_wrap()
                    .gap_x_2()
                    .text_size(font * 0.92)
                    .text_color(message_muted())
                    .children(author)
                    .children(date)
                    .into_any_element(),
            )
        }
        ReceivedBlock::Footer(line) => {
            let line = rich_line((index, 0), line, font * 0.92, look, cx)?;
            Some(
                div()
                    .text_color(message_muted())
                    .child(line)
                    .into_any_element(),
            )
        }
        ReceivedBlock::Thinking(line) => {
            let line = rich_line((index, 0), line, font, look, cx)
                .unwrap_or_else(|| tr(keys::Q_LEFTOVERS_THINKING).into_any_element());
            Some(
                div()
                    .text_size(font)
                    .text_color(message_muted())
                    .child(line)
                    .into_any_element(),
            )
        }
        // shortcut: the formula's source, draw it when a LaTeX renderer is bundled.
        ReceivedBlock::Math(source) => Some(
            div()
                .id(look.id("math", index))
                .px(px(10.))
                .py(px(8.))
                .rounded(px(8.))
                .bg(ink.opacity(0.08))
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(font)
                .child(source.clone())
                .into_any_element(),
        ),
        ReceivedBlock::Media { content, caption } => {
            let media = rich_media::media(index, content, look, cx)?;
            let caption = rich_caption(index, caption, look, cx);
            Some(captioned(look.id("media", index), media, caption))
        }
        ReceivedBlock::Group {
            slideshow,
            items,
            caption,
        } => {
            let group = rich_media::group(index, *slideshow, items, look, cx);
            let caption = rich_caption(index, caption, look, cx);
            Some(captioned(look.id("group", index), group, caption))
        }
        ReceivedBlock::Embedded {
            url,
            poster,
            caption,
        } => {
            let link = url.clone();
            let label = tr(keys::Q_MISC_OPEN);
            let picture = poster.as_ref().and_then(|photo| {
                rich_media::still(index, &MessageContent::Photo(photo.clone()), look, cx)
            });
            let plate = picture.is_none().then(|| {
                div()
                    .min_h(px(48.))
                    .px(px(24.))
                    .py(px(16.))
                    .rounded(px(16.))
                    .bg(ink.opacity(0.12))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .text_color(ink)
                            .child(label),
                    )
                    .child(
                        div()
                            .max_w_full()
                            .truncate()
                            .text_size(font * 0.92)
                            .text_color(message_muted())
                            .child(url.clone()),
                    )
            });
            let body = div()
                .id("embedded")
                .role(Role::Link)
                .aria_label(SharedString::from(url.clone()))
                .tab_index(0)
                .cursor_pointer()
                .children(picture)
                .children(plate)
                .when(!url.is_empty(), |this| {
                    this.on_click(cx.listener(move |this, _, _, cx| this.open_link(&link, cx)))
                });
            let caption = rich_caption(index, caption, look, cx);
            Some(captioned(look.id("embed", index), body, caption))
        }
        ReceivedBlock::Post {
            url,
            author,
            photo,
            unix_time,
            blocks,
            caption,
        } => {
            let link = url.clone();
            let session = look.session;
            let path = photo.as_ref().zip(session).and_then(|(photo, session)| {
                photo_display_path(photo, &session.media.files, look.media_roots)
            });
            let date = (*unix_time > 0).then(|| format_unix_date_time(*unix_time));
            let header = div()
                .id("post-header")
                .flex()
                .items_center()
                .gap(px(10.))
                .when(!url.is_empty(), |this| {
                    this.role(Role::Link)
                        .aria_label(SharedString::from(author.clone()))
                        .tab_index(0)
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.open_link(&link, cx)))
                })
                .child(kit_avatar_element(author, path.as_deref(), px(40.)))
                .child(
                    div()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(16.))
                                .font_semibold()
                                .child(author.clone()),
                        )
                        .children(date.map(|date| {
                            div()
                                .text_size(px(12.))
                                .text_color(message_muted())
                                .child(date)
                        })),
                );
            let body = rich_stack(blocks, index + 1, &look.inside(15), cx);
            let caption = rich_caption(index, caption, look, cx);
            Some(
                div()
                    .id(look.id("post", index))
                    .min_w_0()
                    .pl(px(12.))
                    .border_l(px(3.))
                    .border_color(ink)
                    .child(header)
                    .child(body.mt(px(10.)))
                    .children(caption)
                    .into_any_element(),
            )
        }
        ReceivedBlock::ChatLink {
            title,
            username,
            photo,
        } => {
            let path = photo.zip(look.session).and_then(|(file, session)| {
                let path = session.media.files.get(&file.0)?.usable_path()?;
                sandboxed_display_path(path, look.media_roots)
            });
            let link = format!("https://t.me/{username}");
            Some(
                div()
                    .id(look.id("chat", index))
                    .role(Role::Link)
                    .aria_label(SharedString::from(title.clone()))
                    .tab_index(0)
                    .min_w_0()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(ink.opacity(0.08))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .when(!username.is_empty(), |this| {
                        this.cursor_pointer()
                            .hover(|this| this.bg(ink.opacity(0.14)))
                            .on_click(cx.listener(move |this, _, _, cx| this.open_link(&link, cx)))
                    })
                    .child(kit_avatar_element(title, path.as_deref(), px(40.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(16.))
                                    .font_semibold()
                                    .child(title.clone()),
                            )
                            .when(!username.is_empty(), |this| {
                                this.child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.))
                                        .text_color(message_muted())
                                        .child(format!("@{username}")),
                                )
                            }),
                    )
                    .when(!username.is_empty(), |this| {
                        this.child(
                            div()
                                .flex_none()
                                .font_semibold()
                                .text_size(font)
                                .text_color(ink)
                                .child(tr(keys::Q_MISC_OPEN)),
                        )
                    })
                    .into_any_element(),
            )
        }
        ReceivedBlock::Articles { header, articles } => {
            let title = rich_line((index, 0), header, font, look, cx);
            let rows: Vec<AnyElement> = articles
                .iter()
                .enumerate()
                .map(|(row, article)| article_row(row, article, look, cx))
                .collect();
            Some(
                div()
                    .id(look.id("articles", index))
                    .min_w_0()
                    .rounded(px(8.))
                    .bg(ink.opacity(0.08))
                    .children(
                        title.map(|line| div().px(px(12.)).py(px(8.)).font_semibold().child(line)),
                    )
                    .children(rows)
                    .into_any_element(),
            )
        }
        ReceivedBlock::Map { location, caption } => {
            let session = look.session?;
            let tile = crate::ui::history::map_tile_path(
                Some(session),
                location,
                &session.media.files,
                look.media_roots,
            );
            let map = crate::ui::message_media::location_row(
                rich_media::media_id(look, index, 0),
                location,
                None,
                None,
                tile,
                cx,
            );
            let caption = rich_caption(index, caption, look, cx);
            Some(captioned(look.id("map", index), map, caption))
        }
        ReceivedBlock::Table {
            caption,
            rows,
            bordered,
            striped,
            compact,
        } => {
            let caption = rich_line((index, 0), caption, font, look, cx)
                .map(|line| div().mb(px(6.)).text_center().child(line));
            let table = table(index, rows, (*bordered, *striped, *compact), look, cx);
            Some(
                div()
                    .id(look.id("table", index))
                    .min_w_0()
                    .children(caption)
                    .child(table)
                    .into_any_element(),
            )
        }
    }
}

fn article_row(
    row: usize,
    article: &ReceivedArticle,
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let ink = quote_ink();
    let path = article
        .photo
        .as_ref()
        .zip(look.session)
        .and_then(|(photo, session)| {
            photo_display_path(photo, &session.media.files, look.media_roots)
        });
    let date = (article.publish_date > 0).then(|| format_unix_date_time(article.publish_date));
    let footer = [Some(article.author.clone()), date]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" • ");
    let title = if article.title.is_empty() {
        article.url.clone()
    } else {
        article.title.clone()
    };
    let link = article.url.clone();
    div()
        .id(("article", row))
        .role(Role::Link)
        .aria_label(SharedString::from(title.clone()))
        .tab_index(0)
        .cursor_pointer()
        .rounded(px(8.))
        .hover(|this| this.bg(ink.opacity(0.08)))
        .on_click(cx.listener(move |this, _, _, cx| this.open_link(&link, cx)))
        .px(px(12.))
        .py(px(8.))
        .flex()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(16.))
                        .font_semibold()
                        .line_clamp(2)
                        .child(title),
                )
                .when(!article.description.is_empty(), |this| {
                    this.child(
                        div()
                            .text_size(px(15.))
                            .line_clamp(3)
                            .child(article.description.clone()),
                    )
                })
                .when(!footer.is_empty(), |this| {
                    this.child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(message_muted())
                            .child(footer),
                    )
                }),
        )
        .children(path.map(|path| {
            let edge = px(87.);
            img(crate::ui::image_budget::sized_media(
                &path,
                (edge, edge),
                None,
                crate::ui::image_budget::Fit::Cover,
            ))
            .flex_none()
            .size(edge)
            .rounded(px(8.))
            .object_fit(ObjectFit::Cover)
        }))
        .into_any_element()
}

/// Where each cell of a table stands: `(row, column)` per cell in reading
/// order, and how many columns there are. Cells spanning rows push the ones
/// below them to the right.
fn table_places(rows: &[Vec<(u16, u16)>]) -> (Vec<(u16, u16)>, u16) {
    let mut places = Vec::new();
    // For each column, the first row it is free in.
    let mut free_from: Vec<usize> = Vec::new();
    for (row, cells) in rows.iter().enumerate() {
        let mut column = 0_usize;
        for (colspan, rowspan) in cells {
            while free_from.get(column).is_some_and(|free| *free > row) {
                column += 1;
            }
            let end = column + usize::from((*colspan).max(1));
            if free_from.len() < end {
                free_from.resize(end, 0);
            }
            for free in free_from.iter_mut().take(end).skip(column) {
                *free = row + usize::from((*rowspan).max(1));
            }
            places.push((
                u16::try_from(row).unwrap_or(u16::MAX),
                u16::try_from(column).unwrap_or(u16::MAX),
            ));
            column = end;
        }
    }
    let columns = u16::try_from(free_from.len()).unwrap_or(u16::MAX);
    (places, columns)
}

/// The narrowest a column gets before the table scrolls sideways.
const TABLE_COLUMN_MIN: f32 = 72.;

fn table(
    index: usize,
    rows: &[Vec<ReceivedCell>],
    (bordered, striped, compact): (bool, bool, bool),
    look: &RichLook,
    cx: &mut Context<QiroApp>,
) -> AnyElement {
    let ink = quote_ink();
    let line = ink.opacity(0.3);
    let spans: Vec<Vec<(u16, u16)>> = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|cell| (cell.colspan, cell.rowspan))
                .collect()
        })
        .collect();
    let (places, columns) = table_places(&spans);
    if columns == 0 {
        return div().into_any_element();
    }
    let mut grid = div()
        .grid()
        .grid_cols(columns)
        .min_w(px(TABLE_COLUMN_MIN * f32::from(columns)));
    for (number, (cell, (row, column))) in rows.iter().flatten().zip(places).enumerate() {
        let text = rich_line((index, number + 1), &cell.text, look.font, look, cx);
        let grid_line = |at: u16| i16::try_from(at).unwrap_or(i16::MAX - 1) + 1;
        grid = grid.child(
            div()
                .row_start(grid_line(row))
                .col_start(grid_line(column))
                .col_span(cell.colspan.max(1))
                .row_span(cell.rowspan.max(1))
                .min_w_0()
                .px(px(6.))
                .py(px(if compact { 4. } else { 8. }))
                .flex()
                .flex_col()
                .map(|this| match cell.valign {
                    RichVAlign::Top => this.justify_start(),
                    RichVAlign::Middle => this.justify_center(),
                    RichVAlign::Bottom => this.justify_end(),
                })
                .map(|this| match cell.align {
                    RichAlign::Left => this.items_start(),
                    RichAlign::Center => this.items_center().text_center(),
                    RichAlign::Right => this.items_end().text_right(),
                })
                .when(bordered && row > 0, |this| this.border_t_1())
                .when(bordered && column > 0, |this| this.border_l_1())
                .border_color(line)
                .when(striped && row % 2 == 1, |this| this.bg(ink.opacity(0.06)))
                .when(cell.is_header, |this| {
                    this.font_semibold().bg(ink.opacity(0.12))
                })
                .children(text.map(|text| div().max_w_full().child(text))),
        );
    }
    div()
        .id("cells")
        .max_w_full()
        .overflow_x_scroll()
        // The wheel over a wide table belongs to the chat.
        .restrict_scroll_to_axis()
        .rounded(px(8.))
        .when(bordered, |this| this.border_1().border_color(line))
        .child(grid)
        .into_any_element()
}

/// Whether the message has a track of its own (its row needs a seek bar).
pub(in crate::ui) fn rich_track_secs(blocks: &[RichBlock], file: Option<FileId>) -> Option<i32> {
    let mut found = None;
    visit_rich(blocks, &mut |piece| {
        let track = match piece {
            RichPiece::Media(MessageContent::Audio(audio)) => (audio.file_id, audio.duration),
            RichPiece::Media(MessageContent::VoiceNote(note)) => (note.file_id, note.duration),
            _ => return,
        };
        if found.is_none() && file.is_none_or(|file| file == track.0) {
            found = Some(track.1);
        }
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;

    #[test]
    fn cells_spanning_rows_push_the_next_row_right() {
        let rows = vec![vec![(1, 2), (2, 1)], vec![(1, 1), (1, 1)], vec![(3, 1)]];
        let (places, columns) = table_places(&rows);
        assert_eq!(places, [(0, 0), (0, 1), (1, 1), (1, 2), (2, 0)]);
        assert_eq!(columns, 3);
        assert_eq!(table_places(&[]), (Vec::new(), 0));
    }

    #[test]
    fn nested_blocks_take_their_own_numbers() {
        let line = || RichBlock::Paragraph {
            text: "a".into(),
            entities: Vec::new(),
            buttons: Vec::new(),
        };
        let quote = RichBlock::Received {
            flat: Box::new(RichBlock::Empty),
            shown: Box::new(ReceivedBlock::Quote {
                blocks: vec![line(), line()],
                credit: RichLine::default(),
                expandable: false,
            }),
        };
        assert_eq!((span(&line()), span(&quote)), (1, 3));
    }
}

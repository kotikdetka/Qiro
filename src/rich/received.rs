//! Received `pageBlock*` with everything they carry: nested blocks, media,
//! styled captions and cells. [`super::parse_page_block`] keeps the flat
//! form that drafts, copying and previews read; each block here holds both.
use super::parse::{block_type, field_str};
use super::*;
use crate::ids::FileId;
use crate::telegram::envelope::{
    AudioContent, GeoLocation, MessageContent, ParsedFile, PhotoContent, geo_location,
    parse_chat_photo_small, parse_content,
};

/// One text of a block, as it is drawn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RichLine {
    pub text: String,
    pub entities: Vec<TextEntity>,
    pub buttons: Vec<InlineKeyboardButton>,
}

/// `pageBlockCaption`: the text under a media block and its credit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RichCaption {
    pub text: RichLine,
    pub credit: RichLine,
}

/// `PageBlockHorizontalAlignment`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RichAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// `PageBlockVerticalAlignment`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RichVAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedItem {
    pub label: String,
    pub checked: Option<bool>,
    pub blocks: Vec<RichBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedCell {
    pub text: RichLine,
    pub is_header: bool,
    pub colspan: u16,
    pub rowspan: u16,
    pub align: RichAlign,
    pub valign: RichVAlign,
}

/// `pageBlockRelatedArticle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedArticle {
    pub url: String,
    pub title: String,
    pub description: String,
    pub photo: Option<PhotoContent>,
    pub author: String,
    /// 0 when unknown.
    pub publish_date: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceivedBlock {
    Quote {
        blocks: Vec<RichBlock>,
        credit: RichLine,
        expandable: bool,
    },
    PullQuote {
        text: RichLine,
        credit: RichLine,
    },
    Details {
        header: RichLine,
        blocks: Vec<RichBlock>,
        open: bool,
    },
    List {
        ordered: bool,
        items: Vec<ReceivedItem>,
    },
    AuthorDate {
        author: RichLine,
        /// 0 when unknown.
        unix_time: i64,
    },
    Footer(RichLine),
    Thinking(RichLine),
    Math(String),
    Media {
        content: Box<MessageContent>,
        caption: RichCaption,
    },
    /// `pageBlockCollage`, or `pageBlockSlideshow` when `slideshow`.
    Group {
        slideshow: bool,
        items: Vec<RichBlock>,
        caption: RichCaption,
    },
    Embedded {
        url: String,
        poster: Option<PhotoContent>,
        caption: RichCaption,
    },
    Post {
        url: String,
        author: String,
        photo: Option<PhotoContent>,
        /// 0 when unknown.
        unix_time: i64,
        blocks: Vec<RichBlock>,
        caption: RichCaption,
    },
    ChatLink {
        title: String,
        username: String,
        photo: Option<FileId>,
    },
    Articles {
        header: RichLine,
        articles: Vec<ReceivedArticle>,
    },
    Map {
        location: GeoLocation,
        caption: RichCaption,
    },
    Table {
        caption: RichLine,
        rows: Vec<Vec<ReceivedCell>>,
        bordered: bool,
        striped: bool,
        compact: bool,
    },
}

/// Parse a received `richMessage` or `webPageInstantView` as it is drawn →
/// (blocks, is_full, the files its media and pictures name).
pub fn parse_shown_rich_message(value: &Value) -> (Vec<RichBlock>, bool, Vec<ParsedFile>) {
    let mut files = Vec::new();
    let blocks = shown_blocks(value, &mut files);
    let is_full = value
        .get("is_full")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    (blocks, is_full, files)
}

fn shown_blocks(value: &Value, files: &mut Vec<ParsedFile>) -> Vec<RichBlock> {
    value
        .get("blocks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|block| shown_block(block, files))
        .collect()
}

fn shown_block(value: &Value, files: &mut Vec<ParsedFile>) -> RichBlock {
    if block_type(value) == "pageBlockCover" {
        return shown_block(value.get("cover").unwrap_or(&Value::Null), files);
    }
    match received(value, files) {
        Some(shown) => RichBlock::Received {
            flat: Box::new(parse_page_block(value)),
            shown: Box::new(shown),
        },
        None => parse_page_block(value),
    }
}

fn received(value: &Value, files: &mut Vec<ParsedFile>) -> Option<ReceivedBlock> {
    let kind = block_type(value);
    Some(match kind {
        "pageBlockBlockQuote" | "pageBlockExpandableBlockQuote" => ReceivedBlock::Quote {
            blocks: shown_blocks(value, files),
            credit: line(value, "credit"),
            expandable: kind == "pageBlockExpandableBlockQuote",
        },
        "pageBlockPullQuote" => ReceivedBlock::PullQuote {
            text: line(value, "text"),
            credit: line(value, "credit"),
        },
        "pageBlockDetails" => ReceivedBlock::Details {
            header: line(value, "header"),
            blocks: shown_blocks(value, files),
            open: flag(value, "is_open"),
        },
        "pageBlockList" => {
            let items = array(value, "items");
            ReceivedBlock::List {
                // Schema `pageBlockListItem`: `type` is empty for unordered lists.
                ordered: items.iter().any(|item| !field_str(item, "type").is_empty()),
                items: items
                    .iter()
                    .map(|item| ReceivedItem {
                        label: field_str(item, "label"),
                        checked: flag(item, "has_checkbox").then(|| flag(item, "is_checked")),
                        blocks: shown_blocks(item, files),
                    })
                    .collect(),
            }
        }
        "pageBlockAuthorDate" => ReceivedBlock::AuthorDate {
            author: line(value, "author"),
            unix_time: number(value, "publish_date"),
        },
        "pageBlockFooter" => ReceivedBlock::Footer(line(value, "footer")),
        "pageBlockThinking" => ReceivedBlock::Thinking(line(value, "text")),
        "pageBlockMathematicalExpression" => ReceivedBlock::Math(field_str(value, "expression")),
        "pageBlockAnimation" => media(value, "messageAnimation", "animation", files)?,
        "pageBlockAudio" => media(value, "messageAudio", "audio", files)?,
        "pageBlockDocument" => media(value, "messageDocument", "document", files)?,
        "pageBlockPhoto" => media(value, "messagePhoto", "photo", files)?,
        "pageBlockVideo" => media(value, "messageVideo", "video", files)?,
        "pageBlockVoiceNote" => media(value, "messageVoiceNote", "voice_note", files)?,
        "pageBlockCollage" | "pageBlockSlideshow" => ReceivedBlock::Group {
            slideshow: kind == "pageBlockSlideshow",
            items: shown_blocks(value, files),
            caption: caption(value),
        },
        "pageBlockEmbedded" => ReceivedBlock::Embedded {
            url: field_str(value, "url"),
            poster: photo(value.get("poster_photo"), files),
            caption: caption(value),
        },
        "pageBlockEmbeddedPost" => ReceivedBlock::Post {
            url: field_str(value, "url"),
            author: field_str(value, "author"),
            photo: photo(value.get("author_photo"), files),
            unix_time: number(value, "date"),
            blocks: shown_blocks(value, files),
            caption: caption(value),
        },
        "pageBlockChatLink" => {
            let photo = parse_chat_photo_small(value.get("photo"));
            let id = photo.as_ref().map(|file| file.id);
            files.extend(photo);
            ReceivedBlock::ChatLink {
                title: field_str(value, "title"),
                username: field_str(value, "username"),
                photo: id,
            }
        }
        "pageBlockRelatedArticles" => ReceivedBlock::Articles {
            header: line(value, "header"),
            articles: array(value, "articles")
                .iter()
                .map(|article| ReceivedArticle {
                    url: field_str(article, "url"),
                    title: field_str(article, "title"),
                    description: field_str(article, "description"),
                    photo: photo(article.get("photo"), files),
                    author: field_str(article, "author"),
                    publish_date: number(article, "publish_date"),
                })
                .collect(),
        },
        "pageBlockMap" => ReceivedBlock::Map {
            location: geo_location(value.get("location"))?,
            caption: caption(value),
        },
        "pageBlockTable" => ReceivedBlock::Table {
            caption: line(value, "caption"),
            rows: array(value, "cells")
                .iter()
                .map(|row| row.as_array().into_iter().flatten().map(cell).collect())
                .collect(),
            bordered: flag(value, "is_bordered"),
            striped: flag(value, "is_striped"),
            compact: flag(value, "is_compact"),
        },
        _ => return None,
    })
}

fn flag(value: &Value, field: &str) -> bool {
    value.get(field).and_then(Value::as_bool).unwrap_or(false)
}

fn number(value: &Value, field: &str) -> i64 {
    value.get(field).and_then(Value::as_i64).unwrap_or(0)
}

fn array<'a>(value: &'a Value, field: &str) -> &'a [Value] {
    value
        .get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn line(value: &Value, field: &str) -> RichLine {
    let (text, entities, buttons) = rich_text_to_parts(value.get(field).unwrap_or(&Value::Null));
    RichLine {
        text,
        entities,
        buttons,
    }
}

fn caption(value: &Value) -> RichCaption {
    let caption = value.get("caption").unwrap_or(&Value::Null);
    RichCaption {
        text: line(caption, "text"),
        credit: line(caption, "credit"),
    }
}

pub(super) fn align(value: Option<&Value>) -> Option<RichAlign> {
    Some(match block_type(value?) {
        "pageBlockHorizontalAlignmentLeft" => RichAlign::Left,
        "pageBlockHorizontalAlignmentCenter" => RichAlign::Center,
        "pageBlockHorizontalAlignmentRight" => RichAlign::Right,
        _ => return None,
    })
}

fn cell(value: &Value) -> ReceivedCell {
    let span = |field| number(value, field).clamp(1, 1000) as u16;
    ReceivedCell {
        text: line(value, "text"),
        is_header: flag(value, "is_header"),
        colspan: span("colspan"),
        rowspan: span("rowspan"),
        align: align(value.get("align")).unwrap_or_default(),
        valign: match value.get("valign").map(block_type) {
            Some("pageBlockVerticalAlignmentMiddle") => RichVAlign::Middle,
            Some("pageBlockVerticalAlignmentBottom") => RichVAlign::Bottom,
            _ => RichVAlign::Top,
        },
    }
}

/// The media of a block through the message content parser, so a row draws
/// it like the same media in a message. `None` when it does not parse.
fn media_content(
    media: Option<&Value>,
    message_type: &str,
    field: &str,
    has_spoiler: bool,
    files: &mut Vec<ParsedFile>,
) -> Option<MessageContent> {
    let media = media.filter(|media| !media.is_null())?;
    let mut message = json!({ "@type": message_type, "has_spoiler": has_spoiler });
    message
        .as_object_mut()?
        .insert(field.to_string(), media.clone());
    let (content, found) = parse_content(Some(&message));
    if matches!(content, MessageContent::Unsupported { .. }) {
        return None;
    }
    files.extend(found);
    Some(content)
}

fn media(
    value: &Value,
    message_type: &str,
    field: &str,
    files: &mut Vec<ParsedFile>,
) -> Option<ReceivedBlock> {
    let spoiler = flag(value, "has_spoiler");
    Some(ReceivedBlock::Media {
        content: Box::new(media_content(
            value.get(field),
            message_type,
            field,
            spoiler,
            files,
        )?),
        caption: caption(value),
    })
}

fn photo(value: Option<&Value>, files: &mut Vec<ParsedFile>) -> Option<PhotoContent> {
    match media_content(value, "messagePhoto", "photo", false, files)? {
        MessageContent::Photo(photo) => Some(photo),
        _ => None,
    }
}

/// What a walk over a rich message's blocks meets.
pub enum RichPiece<'a> {
    Entities(&'a [TextEntity]),
    Button(&'a InlineKeyboardButton),
    Media(&'a MessageContent),
    /// A small picture: an article's, an embed's poster, an author's photo.
    Thumb(&'a PhotoContent),
    /// A chat's photo.
    Avatar(FileId),
    Place(GeoLocation),
}

/// Every text, button and picture of `blocks`, nested ones too.
pub fn visit_rich<'a>(blocks: &'a [RichBlock], seen: &mut dyn FnMut(RichPiece<'a>)) {
    fn text<'a>(line: &'a RichLine, seen: &mut dyn FnMut(RichPiece<'a>)) {
        seen(RichPiece::Entities(&line.entities));
        for button in &line.buttons {
            seen(RichPiece::Button(button));
        }
    }
    fn under<'a>(caption: &'a RichCaption, seen: &mut dyn FnMut(RichPiece<'a>)) {
        text(&caption.text, seen);
        text(&caption.credit, seen);
    }
    for block in blocks {
        match block {
            RichBlock::Paragraph {
                entities, buttons, ..
            } => {
                seen(RichPiece::Entities(entities));
                for button in buttons {
                    seen(RichPiece::Button(button));
                }
            }
            RichBlock::Heading { entities, .. } => seen(RichPiece::Entities(entities)),
            RichBlock::ButtonRow { buttons, .. } => {
                for button in buttons {
                    seen(RichPiece::Button(button));
                }
            }
            RichBlock::Received { shown, .. } => match &**shown {
                ReceivedBlock::Quote { blocks, credit, .. } => {
                    visit_rich(blocks, seen);
                    text(credit, seen);
                }
                ReceivedBlock::PullQuote { text: line, credit } => {
                    text(line, seen);
                    text(credit, seen);
                }
                ReceivedBlock::Details { header, blocks, .. } => {
                    text(header, seen);
                    visit_rich(blocks, seen);
                }
                ReceivedBlock::List { items, .. } => {
                    for item in items {
                        visit_rich(&item.blocks, seen);
                    }
                }
                ReceivedBlock::AuthorDate { author: line, .. }
                | ReceivedBlock::Footer(line)
                | ReceivedBlock::Thinking(line) => text(line, seen),
                ReceivedBlock::Media { content, caption } => {
                    seen(RichPiece::Media(content));
                    under(caption, seen);
                }
                ReceivedBlock::Group { items, caption, .. } => {
                    visit_rich(items, seen);
                    under(caption, seen);
                }
                ReceivedBlock::Embedded {
                    poster, caption, ..
                } => {
                    if let Some(photo) = poster {
                        seen(RichPiece::Thumb(photo));
                    }
                    under(caption, seen);
                }
                ReceivedBlock::Post {
                    photo,
                    blocks,
                    caption,
                    ..
                } => {
                    if let Some(photo) = photo {
                        seen(RichPiece::Thumb(photo));
                    }
                    visit_rich(blocks, seen);
                    under(caption, seen);
                }
                ReceivedBlock::ChatLink { photo, .. } => {
                    if let Some(photo) = photo {
                        seen(RichPiece::Avatar(*photo));
                    }
                }
                ReceivedBlock::Articles { header, articles } => {
                    text(header, seen);
                    for photo in articles.iter().filter_map(|article| article.photo.as_ref()) {
                        seen(RichPiece::Thumb(photo));
                    }
                }
                ReceivedBlock::Map { location, caption } => {
                    seen(RichPiece::Place(*location));
                    under(caption, seen);
                }
                ReceivedBlock::Table { caption, rows, .. } => {
                    text(caption, seen);
                    for cell in rows.iter().flatten() {
                        text(&cell.text, seen);
                    }
                }
                ReceivedBlock::Math(_) => {}
            },
            // The flat kinds of the editor hold no entities of a server's.
            RichBlock::List { .. }
            | RichBlock::Collapsible { .. }
            | RichBlock::Document { .. }
            | RichBlock::Photo { .. }
            | RichBlock::Video { .. }
            | RichBlock::Table { .. }
            | RichBlock::Divider
            | RichBlock::Empty
            | RichBlock::Unsupported { .. } => {}
        }
    }
}

/// The audio of `blocks` that plays from `file`.
pub fn rich_audio(blocks: &[RichBlock], file: Option<FileId>) -> Option<&AudioContent> {
    let mut found = None;
    visit_rich(blocks, &mut |piece| {
        if let RichPiece::Media(MessageContent::Audio(audio)) = piece
            && Some(audio.file_id) == file
        {
            found = Some(audio);
        }
    });
    found
}

/// Custom emoji ids of `blocks`: in their texts and on their buttons.
pub fn rich_custom_emoji_ids(blocks: &[RichBlock]) -> Vec<i64> {
    let mut ids = Vec::new();
    visit_rich(blocks, &mut |piece| match piece {
        RichPiece::Entities(entities) => {
            ids.extend(entities.iter().filter_map(|entity| match entity.kind {
                TextEntityKind::CustomEmoji { custom_emoji_id } => Some(custom_emoji_id),
                _ => None,
            }))
        }
        RichPiece::Button(button) if button.icon_custom_emoji_id != 0 => {
            ids.push(button.icon_custom_emoji_id)
        }
        _ => {}
    });
    ids
}

/// `blocks` without anything to press: a streaming draft has no message
/// behind its buttons yet.
pub fn drop_buttons(blocks: &mut Vec<RichBlock>) {
    blocks.retain(|block| !matches!(block, RichBlock::ButtonRow { .. }));
    for block in blocks {
        match block {
            RichBlock::Paragraph { buttons, .. } => buttons.clear(),
            RichBlock::Received { shown, .. } => match &mut **shown {
                ReceivedBlock::Quote { blocks, .. }
                | ReceivedBlock::Details { blocks, .. }
                | ReceivedBlock::Group { items: blocks, .. }
                | ReceivedBlock::Post { blocks, .. } => drop_buttons(blocks),
                ReceivedBlock::List { items, .. } => {
                    for item in items {
                        drop_buttons(&mut item.blocks);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(text: &str) -> Value {
        json!({"@type": "richTextPlain", "text": text})
    }

    fn file(id: i32) -> Value {
        json!({"@type": "file", "id": id, "size": 10, "expected_size": 10,
            "local": {"@type": "localFile", "path": "", "is_downloading_completed": false},
            "remote": {"@type": "remoteFile", "id": "r", "unique_id": format!("u{id}")}})
    }

    fn photo_block(id: i32) -> Value {
        json!({"@type": "pageBlockPhoto", "has_spoiler": false, "url": "",
            "photo": {"@type": "photo", "has_stickers": false, "sizes": [
                {"@type": "photoSize", "type": "m", "width": 320, "height": 200, "photo": file(id)}]},
            "caption": {"@type": "pageBlockCaption", "text": plain("cap"), "credit": plain("me")}})
    }

    #[test]
    fn nested_blocks_keep_their_media_emoji_and_files() {
        let message = json!({"@type": "richMessage", "is_full": true, "blocks": [
            {"@type": "pageBlockExpandableBlockQuote", "credit": plain("who"), "blocks": [
                {"@type": "pageBlockParagraph", "text":
                    {"@type": "richTextCustomEmoji", "custom_emoji_id": "77", "alternative_text": "🙂"}},
                photo_block(5),
            ]},
            {"@type": "pageBlockCover", "cover": photo_block(6)},
            {"@type": "pageBlockButtonRow", "buttons": [{"@type": "inlineButton", "text":
                {"@type": "richTexts", "texts": [
                    {"@type": "richTextCustomEmoji", "custom_emoji_id": "78", "alternative_text": "⭐"},
                    plain(" Buy")]},
                "type": {"@type": "inlineKeyboardButtonTypeBuy"}}],
             "align": {"@type": "pageBlockHorizontalAlignmentCenter"}},
        ]});
        let (mut blocks, full, files) = parse_shown_rich_message(&message);
        assert!(full);
        assert_eq!(
            files.iter().map(|f| f.id).collect::<Vec<_>>(),
            [FileId(5), FileId(6)]
        );
        assert_eq!(rich_custom_emoji_ids(&blocks), [77, 78]);
        let mut media = 0;
        visit_rich(&blocks, &mut |piece| {
            media += usize::from(matches!(piece, RichPiece::Media(MessageContent::Photo(_))));
        });
        assert_eq!(media, 2);
        assert!(
            matches!(blocks.get(2), Some(RichBlock::ButtonRow { buttons, align: Some(RichAlign::Center) })
            if buttons.first().is_some_and(|button| button.text == "Buy"))
        );
        drop_buttons(&mut blocks);
        assert_eq!(blocks.len(), 2);
    }

    #[test]
    fn a_broken_media_block_falls_back_to_its_flat_form() {
        let (blocks, _, files) = parse_shown_rich_message(&json!({"blocks": [
            {"@type": "pageBlockVideo", "video": null,
             "caption": {"@type": "pageBlockCaption", "text": plain("cap")}}]}));
        assert!(files.is_empty());
        assert!(
            matches!(blocks.as_slice(), [RichBlock::Video { caption, .. }] if caption == "cap")
        );
    }

    #[test]
    fn a_table_cell_never_spans_nothing() {
        let cell = cell(&json!({"text": plain("x"), "colspan": 0, "rowspan": -4,
            "align": {"@type": "pageBlockHorizontalAlignmentRight"}}));
        assert_eq!(
            (cell.colspan, cell.rowspan, cell.align),
            (1, 1, RichAlign::Right)
        );
    }
}

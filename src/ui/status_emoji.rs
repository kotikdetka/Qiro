//! Premium emoji statuses that move (tdesktop `Ui::PeerBadge`,
//! `HistoryView::Message` from-name status, `Info::Profile::Badge`).
//!
//! tdesktop wraps a status in `LimitedLoopsEmoji` with `kPlayStatusLimit =
//! 2`: the animation plays twice from the moment it is first shown, then
//! rests on its first frame. "Autoplay in premium status" in Battery and
//! animations (`PowerSaving::kEmojiStatus`) keeps every status on its first
//! frame. Each place a status is drawn counts its own two loops, as each
//! tdesktop row or message view owns its emoji instance.
//!
//! Where the content is built inside a slice with an animation layer (the
//! chat list, the conversation) the animation is drawn by that layer, so its
//! frames never rebuild the slice. The profile redraws with its own frames;
//! anywhere else the status stays a still.
#![deny(clippy::indexing_slicing)]

use super::anim_layer;
use super::app::QiroApp;
use super::chat_theme::accent_strong;
use super::emoji_ink;
use super::sticker_player::{HeadId, Part, StickerView, ViewAsk};
use gpui_kit::*;
use qiro::power_saving;
use qiro::premium_hub::premium_box::StatusOf;
use qiro::sticker_playback::player::PlayMode;
use qiro::telegram::envelope::{MessageSender, StickerItem};

/// tdesktop `kPlayStatusLimit`.
pub(super) const PLAY_LOOPS: u32 = 2;

/// Where a status is drawn; each place (and owner) plays its own loops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum StatusSurface {
    /// A chat list row (owner: the chat).
    ListRow,
    /// The open chat's header (owner: the chat).
    Header,
    /// A group message's sender name (owner: the chat and message,
    /// `ChatMessage`: ids repeat across chats).
    MessageName,
    /// The profile panel (owner: the peer).
    Profile,
    /// The owner's row of a gift's box (owner: the peer).
    GiftBox,
    /// Your name in the main menu drawer (owner: you).
    MainMenu,
    /// The big status on top of the Premium page (owner: the page).
    PremiumPage,
}

impl StatusSurface {
    /// The part of the window it shows in. A chat list row stays as it is
    /// when another chat opens (tdesktop's rows keep their emoji); the
    /// header, a sender's name and the profile column show the open chat,
    /// which tdesktop builds again for the next one.
    fn part(self) -> Part {
        match self {
            Self::ListRow | Self::GiftBox | Self::MainMenu | Self::PremiumPage => Part::Chrome,
            Self::Header | Self::MessageName | Self::Profile => Part::Chat,
        }
    }
}

/// What a status shows right now.
pub(super) enum StatusGlyph {
    /// The animation, drawn by the slice's layer (two loops, then rests).
    Layered(StickerView),
    /// A still image.
    Still(ImageSource),
    /// The frame due now, where no layer draws (the profile): the view
    /// asks for its own redraws while it plays.
    Frame(ImageSource),
}

impl QiroApp {
    /// The glyph of status `id` for `owner` on `surface`: the animation when
    /// it may play here, else the still, `None` while the file is missing
    /// (the caller then shows the star).
    pub(super) fn status_glyph(
        &self,
        surface: StatusSurface,
        owner: impl std::hash::Hash,
        id: i64,
        cx: &mut Context<Self>,
    ) -> Option<StatusGlyph> {
        self.status_glyph_in(surface, owner, id, accent_strong().into(), cx)
    }

    /// [`Self::status_glyph`] in `ink`, for a status that takes the text
    /// colour (beside a sender's name: the name's).
    fn status_glyph_in(
        &self,
        surface: StatusSurface,
        owner: impl std::hash::Hash,
        id: i64,
        ink: Hsla,
        cx: &mut Context<Self>,
    ) -> Option<StatusGlyph> {
        if surface == StatusSurface::Profile && anim_layer::current().is_none() {
            return self
                .status_image(surface, owner, id, STATUS_SIZE, cx)
                .map(StatusGlyph::Frame);
        }
        let item = self
            .session()?
            .stickers
            .emoji
            .custom_emoji_stickers
            .iter()
            .find(|item| item.custom_emoji_id == Some(id))?
            .clone();
        let may_animate = !power_saving::on(power_saving::Flag::EmojiStatus)
            && anim_layer::current().is_some()
            && (self.slices.in_sidebar() || self.slices.in_conversation());
        // Each place counts its loops from its own first showing (the
        // view's head starts with its first frame on screen).
        let head = status_head(surface, owner, id);
        let ask = ViewAsk::emoji(
            item.file_id,
            item.format,
            head,
            PlayMode::Loops(PLAY_LOOPS),
            STATUS_SIZE,
        )
        .tinted(emoji_ink::tint(&item, ink));
        if may_animate && let Some(view) = self.sticker_view(ask, cx) {
            return Some(StatusGlyph::Layered(view));
        }
        self.status_picture(&item, ink).map(StatusGlyph::Still)
    }

    /// Status `id` as its still picture, never on the animation layer.
    pub(super) fn status_still(&self, id: i64) -> Option<StatusGlyph> {
        let item = self
            .session()?
            .stickers
            .emoji
            .custom_emoji_stickers
            .iter()
            .find(|item| item.custom_emoji_id == Some(id))?
            .clone();
        self.status_picture(&item, accent_strong().into())
            .map(StatusGlyph::Still)
    }

    fn status_picture(&self, item: &StickerItem, ink: Hsla) -> Option<ImageSource> {
        let path = self.panel_still_path(item)?;
        Some(emoji_ink::still_in(item, path, Some(ink)))
    }

    /// Status `id` for an overlay drawn outside any animation layer (the
    /// main menu): the frame due now, two loops then rest, `side` px; the
    /// still under power saving or while the clip opens.
    pub(super) fn status_image(
        &self,
        surface: StatusSurface,
        owner: impl std::hash::Hash,
        id: i64,
        side: f32,
        cx: &mut Context<Self>,
    ) -> Option<ImageSource> {
        let head = status_head(surface, owner, id);
        self.status_frame(head, id, PlayMode::Loops(PLAY_LOOPS), side, cx)
    }

    /// Status `id` big on the Premium page, where it plays on and on.
    pub(super) fn status_cover_image(
        &self,
        id: i64,
        side: f32,
        cx: &mut Context<Self>,
    ) -> Option<ImageSource> {
        let head = status_head(StatusSurface::PremiumPage, 0, id);
        self.status_frame(head, id, PlayMode::Loop, side, cx)
    }

    fn status_frame(
        &self,
        head: HeadId,
        id: i64,
        mode: PlayMode,
        side: f32,
        cx: &mut Context<Self>,
    ) -> Option<ImageSource> {
        let item = self
            .session()?
            .stickers
            .emoji
            .custom_emoji_stickers
            .iter()
            .find(|item| item.custom_emoji_id == Some(id))?
            .clone();
        let ask = ViewAsk::emoji(item.file_id, item.format, head, mode, side)
            .tinted(emoji_ink::tint(&item, accent_strong().into()));
        (!power_saving::on(power_saving::Flag::EmojiStatus))
            .then(|| self.sticker_view(ask, cx)?.frame_now())
            .flatten()
            .map(ImageSource::from)
            .or_else(|| self.status_picture(&item, accent_strong().into()))
    }
}

/// The play head of status `id` for `owner` on `surface`.
pub(super) fn status_head(surface: StatusSurface, owner: impl std::hash::Hash, id: i64) -> HeadId {
    HeadId::of(surface.part(), ("status", surface, owner, id))
}

impl QiroApp {
    /// What follows a group message's sender name (tdesktop
    /// `Message::paintFromName`): the sender's animated status, or the
    /// Premium star in the name's color at 45% opacity until the status
    /// file is there.
    pub(super) fn sender_status_element(
        &self,
        sender: Option<&super::history_row::SenderLabel>,
        message: qiro::ids::ChatMessage,
        from: Option<MessageSender>,
        on_fill: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let label = sender?;
        let id = label.status?;
        let color = match label.accent {
            _ if on_fill => Hsla::from(super::chat_theme::text_on_fill()),
            Some(accent) => super::chat_theme::peer_name_color(accent),
            None => Hsla::from(super::chat_theme::text_bright()),
        };
        let glyph = (id != 0)
            .then(|| self.status_glyph_in(StatusSurface::MessageName, message, id, color, cx))
            .flatten();
        let badge = match glyph {
            Some(glyph) => status_element(glyph),
            None => status_star(color.opacity(STAR_ALPHA)),
        };
        let peer = match from {
            Some(MessageSender::User { user_id }) => user_id,
            Some(MessageSender::Chat { chat_id }) => chat_id,
            None => return Some(badge),
        };
        let of = StatusOf {
            peer,
            name: label.name.clone(),
            emoji: id,
        };
        Some(self.status_click("sender-status", badge, of, cx))
    }
}

/// Side of a status, or the star in its place, after a name: the same in
/// every list, header, message and profile (user's call).
pub(super) const STATUS_SIZE: f32 = 20.;
/// tdesktop paints the name's star with alpha 115 of 255.
const STAR_ALPHA: f32 = 115. / 255.;

/// The box of a mark after a name. It hangs over the text line, so a line
/// with a mark is no taller than one without.
fn mark_box() -> Div {
    div().flex_none().size(px(STATUS_SIZE)).my(px(-3.))
}

/// The status glyph, `STATUS_SIZE` square.
pub(super) fn status_element(glyph: StatusGlyph) -> AnyElement {
    match glyph {
        StatusGlyph::Layered(clip) => mark_box()
            .child(anim_layer::frames(clip).size(px(STATUS_SIZE)))
            .into_any_element(),
        StatusGlyph::Still(picture) => still_mark(picture),
        StatusGlyph::Frame(frame) => still_mark(frame),
    }
}

fn still_mark(source: ImageSource) -> AnyElement {
    mark_box()
        .child(
            img(source)
                .size(px(STATUS_SIZE))
                .aspect_square()
                .object_fit(ObjectFit::Contain),
        )
        .into_any_element()
}

/// The Premium star, as big as the status it stands for.
pub(super) fn status_star(color: Hsla) -> AnyElement {
    mark_box()
        .flex()
        .items_center()
        .justify_center()
        .child(
            gpui_kit::component::Icon::empty()
                .path("icons/premium/star.svg")
                .size(px(16.))
                .text_color(color),
        )
        .into_any_element()
}

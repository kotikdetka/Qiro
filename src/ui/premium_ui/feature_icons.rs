//! The icon of a Premium feature: Telegram Desktop's white glyph
//! (`settings/premium/*.png`, see THIRD_PARTY.md) on a rounded tile, one
//! colour a row down `FullHeightGradientStops`.
#![deny(clippy::indexing_slicing)]

use super::promo::on_brand;
use super::*;
use crate::ui::business::tile_color;
use qiro::premium_hub::PremiumFeature;
use std::sync::{Arc, OnceLock};

macro_rules! glyph {
    ($name:literal) => {{
        static ICON: OnceLock<Arc<Image>> = OnceLock::new();
        ICON.get_or_init(|| {
            Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!(concat!(
                    "../../../assets/icons/telegram/premium_",
                    $name,
                    ".png"
                ))
                .to_vec(),
            ))
        })
        .clone()
    }};
}

/// Telegram's glyph, or a line icon where Telegram Desktop has only an SVG
/// or no row at all.
fn feature_glyph(feature: PremiumFeature) -> Result<Arc<Image>, IconName> {
    use PremiumFeature as F;
    Ok(match feature {
        F::IncreasedLimits => glyph!("double"),
        F::IncreasedUploadFileSize => glyph!("files"),
        F::ImprovedDownloadSpeed => glyph!("speed"),
        F::VoiceRecognition => glyph!("voice"),
        F::DisabledAds => glyph!("no_ads"),
        F::UniqueReactions => glyph!("like"),
        F::UniqueStickers => glyph!("stickers"),
        F::CustomEmoji => glyph!("emoji"),
        F::AdvancedChatManagement => glyph!("chat"),
        F::ProfileBadge => glyph!("star"),
        F::EmojiStatus => glyph!("status"),
        F::AnimatedProfilePhoto => glyph!("play"),
        F::RealTimeChatTranslation => glyph!("translations"),
        F::UpgradedStories => glyph!("stories"),
        F::BackgroundForBoth => glyph!("wallpapers"),
        F::SavedMessagesTags => glyph!("tags"),
        F::MessagePrivacy => glyph!("privacy"),
        F::LastSeenTimes => glyph!("lastseen"),
        F::Business => glyph!("market"),
        F::MessageEffects => glyph!("effects"),
        F::ChatBoost => return Err(IconName::Zap),
        F::ForumTopicIcon => return Err(IconName::MessageCircle),
        F::AppIcons => return Err(IconName::AppWindow),
        F::AccentColor => return Err(IconName::Palette),
        F::PaidMessages => return Err(IconName::Coins),
        F::ProtectPrivateChatContent => return Err(IconName::Shield),
        F::Checklists | F::TextComposition | F::RichMessages => return Err(IconName::FileText),
    })
}

/// The tile of row `index` of `count`.
pub(super) fn feature_icon(index: usize, count: usize, feature: PremiumFeature) -> Div {
    let last = count.saturating_sub(1).max(1) as f32;
    let tile = div()
        .flex_none()
        .size(px(24.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .bg(tile_color(index as f32 / last));
    match feature_glyph(feature) {
        Ok(image) => tile.child(img(ImageSource::Image(image)).size(px(24.))),
        Err(glyph) => tile.child(Icon::new(glyph).with_size(px(16.)).text_color(on_brand())),
    }
}

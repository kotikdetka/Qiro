//! What the open Premium preview downloads depends only on the state, so a
//! slow answer is picked up whenever it lands (no fixed wait).
use super::preview_downloads;
use qiro::ids::FileId;
use qiro::premium_hub::promo::{PremiumAnimation, PreviewOpen, PromoFeature, PromoPage};
use qiro::premium_hub::{PremiumFeature, PremiumHub, PremiumStateInfo};
use qiro::telegram::envelope::{StickerFormat, StickerItem};

fn sticker(file_id: i32) -> StickerItem {
    StickerItem {
        custom_emoji_id: None,
        id: i64::from(file_id),
        set_id: 2,
        emoji: "x".into(),
        width: 100,
        height: 100,
        format: StickerFormat::Webp,
        file_id: FileId(file_id),
        thumb_file_id: None,
        thumb_width: 0,
        thumb_height: 0,
        needs_repainting: false,
        premium: Some(qiro::telegram::envelope::PremiumSticker { animation: None }),
    }
}

fn preview_of(feature: PremiumFeature) -> PremiumHub {
    let mut hub = PremiumHub::default();
    hub.open_premium_box(
        PromoPage::Preview {
            feature: PromoFeature::Premium(feature),
            opened: PreviewOpen::Overview,
        },
        "",
    );
    hub
}

#[test]
fn the_clip_is_downloaded_whenever_the_premium_state_lands() {
    let mut hub = preview_of(PremiumFeature::UniqueReactions);
    assert!(preview_downloads(&hub).is_empty(), "state not known yet");
    hub.premium_state = qiro::state::fetch::Fetch::Ready(PremiumStateInfo {
        animations: [
            (PremiumFeature::VoiceRecognition, 76),
            (PremiumFeature::UniqueReactions, 77),
        ]
        .map(|(feature, file_id)| PremiumAnimation {
            feature: PromoFeature::Premium(feature),
            file_id,
            width: 1,
            height: 1,
            mini: None,
        })
        .into(),
        ..PremiumStateInfo::default()
    });
    // The clip on show first, the rest behind it.
    assert_eq!(preview_downloads(&hub), vec![(77, 32), (76, 8)]);
    // The list already fetches them all, before a feature is opened.
    hub.set_promo_page(PromoPage::Overview);
    assert_eq!(preview_downloads(&hub), vec![(76, 8), (77, 8)]);
}

#[test]
fn the_example_stickers_are_downloaded_whenever_their_answer_lands() {
    let mut hub = preview_of(PremiumFeature::UniqueStickers);
    assert!(preview_downloads(&hub).is_empty());
    hub.premium_stickers.succeed(vec![sticker(5), sticker(6)]);
    assert_eq!(preview_downloads(&hub), vec![(5, 16), (6, 16)]);
    // A closed dialog or another page asks for nothing.
    let open = hub.premium_box.take();
    assert!(preview_downloads(&hub).is_empty());
    hub.premium_box = open;
    hub.set_promo_page(PromoPage::Overview);
    assert!(preview_downloads(&hub).is_empty());
}

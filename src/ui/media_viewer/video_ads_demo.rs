//! The offline demo's ad over a video.

use crate::ui::app::QiroApp;
use gpui_kit::Context;
use qiro::video_ads::VideoAd;

impl QiroApp {
    /// The demo's ad, on screen for `shown_ms`.
    pub(in crate::ui) fn demo_video_ad(&mut self, shown_ms: i64, cx: &mut Context<Self>) {
        let Some(chat_id) = self.viewer_ad_chat() else {
            return;
        };
        let ad = VideoAd {
            unique_id: 1,
            title: "Horizon Travel".into(),
            text: "Weekend trips by train, with a seat by the window every time.".into(),
            min_secs: 5,
            max_secs: 30,
            can_be_reported: true,
            sponsor: qiro::telegram::envelope::AdvertisementSponsor {
                url: "https://example.com".into(),
                photo: None,
                info: "Horizon Travel Ltd".into(),
            },
            additional_info: String::new(),
        };
        if let Some(session) = self.session_mut() {
            let list = qiro::video_ads::VideoAds {
                ads: vec![ad],
                start_delay: 0,
                between_delay: 0,
            };
            session.accept_video_ads(chat_id, list, &[]);
            session.video_ads_played(chat_id, 1000);
            session.video_ads_played(chat_id, shown_ms);
        }
        self.sync_video_ad(chat_id, None, cx);
    }
}

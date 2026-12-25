//! Ads over a channel's videos (`getVideoMessageAdvertisements`): the list
//! and the clock that says which ad shows (Telegram Desktop
//! `PlaybackSponsored`). The clock runs only while the video plays.
use crate::telegram::envelope::AdvertisementSponsor;

/// One `videoMessageAdvertisement`.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoAd {
    pub unique_id: i64,
    pub title: String,
    pub text: String,
    /// Seconds before the ad may be closed.
    pub min_secs: i32,
    pub max_secs: i32,
    pub can_be_reported: bool,
    pub sponsor: AdvertisementSponsor,
    pub additional_info: String,
}

impl VideoAd {
    /// How long it stays: `max(min + 5 s, max)`.
    fn stays_ms(&self) -> i64 {
        1000 * i64::from(self.min_secs.saturating_add(5).max(self.max_secs))
    }
}

/// `videoMessageAdvertisements`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VideoAds {
    pub ads: Vec<VideoAd>,
    pub start_delay: i32,
    pub between_delay: i32,
}

/// The ad on screen and how long it has been there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownVideoAd<'a> {
    pub ad: &'a VideoAd,
    pub shown_ms: i64,
}

impl ShownVideoAd<'_> {
    /// Milliseconds until it may be closed.
    pub fn closes_in_ms(&self) -> i64 {
        (1000 * i64::from(self.ad.min_secs) - self.shown_ms).max(0)
    }
}

/// A list being shown: the next ad's index and the milliseconds left until
/// it shows. Zero and below, it is on screen for that long already. Past
/// the end of the list nothing more shows.
#[derive(Debug, Clone, Default)]
pub struct VideoAdRun {
    pub list: VideoAds,
    index: usize,
    left_ms: i64,
}

impl VideoAdRun {
    pub fn new(list: VideoAds) -> Self {
        let left_ms = delay_ms(list.start_delay);
        Self {
            list,
            index: 0,
            left_ms,
        }
    }

    /// A video opens: a list shown to its end starts over, any other goes on
    /// where it stopped.
    pub fn resume(&mut self) {
        if self.index >= self.list.ads.len() && self.left_ms <= 0 {
            self.index = 0;
            self.left_ms = delay_ms(self.list.start_delay);
        }
    }

    pub fn showing(&self) -> Option<ShownVideoAd<'_>> {
        let ad = self.list.ads.get(self.index)?;
        (self.left_ms <= 0).then_some(ShownVideoAd {
            ad,
            shown_ms: -self.left_ms,
        })
    }

    /// The video played for `ms` more.
    pub fn played(&mut self, ms: i64) {
        let waiting = self.left_ms > 0;
        self.left_ms = self.left_ms.saturating_sub(ms);
        if waiting {
            // An ad is on screen from the moment it is seen to be due.
            self.left_ms = self.left_ms.max(0);
        } else if self
            .showing()
            .is_some_and(|shown| shown.shown_ms >= shown.ad.stays_ms())
        {
            self.next();
        }
    }

    /// The shown ad goes; the next one waits its turn.
    pub fn next(&mut self) {
        if self.showing().is_some() {
            self.index += 1;
            self.left_ms = delay_ms(self.list.between_delay);
        }
    }
}

/// At least a second, as Telegram Desktop waits.
fn delay_ms(secs: i32) -> i64 {
    1000 * i64::from(secs.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ad(unique_id: i64, min_secs: i32, max_secs: i32) -> VideoAd {
        VideoAd {
            unique_id,
            title: String::new(),
            text: String::new(),
            min_secs,
            max_secs,
            can_be_reported: false,
            sponsor: AdvertisementSponsor {
                url: String::new(),
                photo: None,
                info: String::new(),
            },
            additional_info: String::new(),
        }
    }

    fn shown(run: &VideoAdRun) -> Option<i64> {
        run.showing().map(|shown| shown.ad.unique_id)
    }

    #[test]
    fn ads_wait_show_and_follow_each_other() {
        let mut run = VideoAdRun::new(VideoAds {
            ads: vec![ad(1, 5, 30), ad(2, 5, 6)],
            start_delay: 0,
            between_delay: 20,
        });
        run.played(999);
        assert_eq!(shown(&run), None, "at least a second first");
        run.played(500);
        assert_eq!(
            run.showing().map(|s| (s.shown_ms, s.closes_in_ms())),
            Some((0, 5000))
        );
        run.played(29_999);
        assert_eq!(shown(&run), Some(1));
        run.played(1);
        assert_eq!(shown(&run), None);
        run.played(20_000);
        run.played(9_999);
        assert_eq!(shown(&run), Some(2), "five seconds past the minimum");
        run.played(1);
        assert_eq!(shown(&run), None);
        run.played(60_000);
        assert_eq!(shown(&run), None, "the list is over");
        run.resume();
        run.played(1000);
        assert_eq!(shown(&run), Some(1), "and starts over in the next video");
    }

    #[test]
    fn a_closed_ad_gives_way_and_the_next_video_goes_on() {
        let mut run = VideoAdRun::new(VideoAds {
            ads: vec![ad(1, 0, 10), ad(2, 0, 10)],
            start_delay: 2,
            between_delay: 3,
        });
        run.next();
        assert_eq!(shown(&run), None, "nothing to close yet");
        run.played(2000);
        run.next();
        run.resume();
        run.played(3000);
        assert_eq!(shown(&run), Some(2));
        run.played(4000);
        run.resume();
        assert_eq!(run.showing().map(|s| s.shown_ms), Some(4000));
    }
}

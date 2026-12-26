//! A picture file's size in pixels, read from its header. A photo is sent
//! with it: told nothing, TDLib shows the sending bubble small and square
//! until the server answers.
use std::path::Path;

/// The upright size (a camera photo may be stored turned). `None` for a
/// format whose header does not say.
#[cfg(feature = "ui")]
pub fn header_size(path: &Path) -> Option<(u32, u32)> {
    use image::{ImageDecoder, ImageReader, metadata::Orientation};
    // A FIFO or device would block the read forever.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    // A decoder's panic on a broken file costs only the size.
    qiro_panic_guard::guarded(|| {
        let reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
        let mut decoder = reader.into_decoder().ok()?;
        let (width, height) = decoder.dimensions();
        let turned = matches!(
            decoder.orientation().unwrap_or(Orientation::NoTransforms),
            Orientation::Rotate90
                | Orientation::Rotate270
                | Orientation::Rotate90FlipH
                | Orientation::Rotate270FlipH
        );
        Some(if turned {
            (height, width)
        } else {
            (width, height)
        })
    })
    .ok()
    .flatten()
}

#[cfg(not(feature = "ui"))]
pub fn header_size(_: &Path) -> Option<(u32, u32)> {
    None
}

/// `width` and `height` of a photo going out; zeros let TDLib work it out.
pub(crate) fn sent_size(path: &str) -> (i32, i32) {
    header_size(Path::new(path))
        .and_then(|(w, h)| Some((i32::try_from(w).ok()?, i32::try_from(h).ok()?)))
        .unwrap_or_default()
}

#[cfg(test)]
#[cfg(feature = "ui")]
mod tests {
    use crate::poll::PollOptionInput;
    use crate::telegram::requests::{input_message_photo, input_poll_media};

    #[test]
    fn a_photo_goes_out_with_its_size() {
        let file = std::env::temp_dir().join(format!("qiro-size-{}.png", std::process::id()));
        image::RgbaImage::new(12, 7).save(&file).expect("a PNG");
        let path = file.to_string_lossy().into_owned();
        let photo = input_message_photo(&path, "", false, None, false);
        assert_eq!(photo["photo"]["width"], 12);
        assert_eq!(photo["photo"]["height"], 7);
        let poll = input_poll_media(&PollOptionInput::Photo { path: path.clone() });
        assert_eq!(poll["photo"]["width"], 12);
        std::fs::remove_file(&file).expect("removed");
        // A file that is gone still builds: TDLib answers for it.
        assert_eq!(super::sent_size(&path), (0, 0));
    }
}

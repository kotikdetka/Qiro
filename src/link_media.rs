//! Videos and sound by link (mokaGram's Saveinator): a link to TikTok,
//! Instagram, YouTube and so on becomes a file. Qiro's own service gets it
//! (`scripts/site-server/media/`); nothing leaves the machine but the link,
//! and only once the person asked for the download.
#![deny(clippy::indexing_slicing)]

use crate::link_policy::host_of;
use crate::text::{TextEntity, TextEntityKind};

/// Also in the service (`qiro_media.py`): the sites a link may be of.
const HOSTS: [&str; 13] = [
    "tiktok.com",
    "instagram.com",
    "youtube.com",
    "youtu.be",
    "x.com",
    "twitter.com",
    "vk.com",
    "vk.ru",
    "vkvideo.ru",
    "pinterest.com",
    "pin.it",
    "soundcloud.com",
    "twitch.tv",
];

/// The heights of the box's quality row; 0 is the best there is.
pub const HEIGHTS: [u16; 5] = [0, 1080, 720, 480, 360];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    Video,
    Audio,
}

/// Why nothing was downloaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkError {
    Offline,
    Busy,
    Login,
    TooLarge,
    Nothing,
    Failed,
}

/// `text` as a link to one page of a known site, with its scheme.
pub fn media_link(text: &str) -> Option<String> {
    let text = text
        .trim()
        .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
    if text.len() > 2000 || text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (scheme, rest) = text.split_once("://").unwrap_or(("https", text));
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let (authority, page) = rest.split_once('/')?;
    // No user, no port: what the service takes.
    if page.is_empty() || authority.contains(['@', ':', '?', '#']) {
        return None;
    }
    let host = host_of(authority)?;
    HOSTS
        .iter()
        .any(|site| {
            host.strip_suffix(site)
                .is_some_and(|sub| sub.is_empty() || sub.ends_with('.'))
        })
        .then(|| format!("{}://{rest}", scheme.to_ascii_lowercase()))
}

/// The first such link of a message.
pub fn first_media_link(text: &str, entities: &[TextEntity]) -> Option<String> {
    entities.iter().find_map(|entity| match &entity.kind {
        TextEntityKind::Url => media_link(text.get(entity.utf8_start..entity.utf8_end)?),
        TextEntityKind::TextUrl { url } => media_link(url),
        _ => None,
    })
}

/// The site has sound only.
pub fn sound_only(link: &str) -> bool {
    host_of(link).is_some_and(|host| host.ends_with("soundcloud.com"))
}

#[cfg(feature = "ui")]
pub use service::fetch;

#[cfg(feature = "ui")]
mod service {
    use super::{LinkError, Media};
    use serde_json::{Value, json};
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    const SERVICE: &str = "https://qirogram.com/api/v1/downloads";
    const MAX_FILES: usize = 10;
    const MAX_BYTES: u64 = 500 * 1024 * 1024;
    /// The service gives up on a link by itself long before.
    const WAIT: Duration = Duration::from_secs(10 * 60);
    /// What the service makes; anything else is not taken.
    const EXTENSIONS: [&str; 12] = [
        "mp4", "webm", "mkv", "mov", "m4a", "mp3", "ogg", "opus", "jpg", "jpeg", "png", "webp",
    ];

    /// The files' names and sizes in the service's order, once they are ready.
    pub(super) fn read_job(answer: &Value) -> Result<Option<Vec<(String, u64)>>, LinkError> {
        match answer.get("status").and_then(Value::as_str) {
            Some("queued" | "running") => Ok(None),
            Some("ready") => {
                let files = answer.get("files").and_then(Value::as_array);
                let files: Vec<_> = files
                    .into_iter()
                    .flatten()
                    .map(|file| {
                        let name = file.get("name").and_then(Value::as_str)?;
                        let name = crate::export::names::safe_file_name(name);
                        let known = Path::new(&name)
                            .extension()
                            .and_then(|e| e.to_str())
                            .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
                        let size = file.get("size").and_then(Value::as_u64)?;
                        (known && size > 0 && size <= MAX_BYTES).then_some((name, size))
                    })
                    .take(MAX_FILES)
                    .collect::<Option<_>>()
                    .ok_or(LinkError::Failed)?;
                if files.is_empty() {
                    return Err(LinkError::Nothing);
                }
                Ok(Some(files))
            }
            _ => Err(match answer.get("error").and_then(Value::as_str) {
                Some("login_required") => LinkError::Login,
                Some("too_large" | "timeout") => LinkError::TooLarge,
                Some("no_media" | "unsupported_url") => LinkError::Nothing,
                Some("busy") => LinkError::Busy,
                _ => LinkError::Failed,
            }),
        }
    }

    type Response = ureq::http::Response<ureq::Body>;

    fn json_of(mut response: Response) -> Result<Value, LinkError> {
        if response.status().as_u16() == 429 {
            return Err(LinkError::Busy);
        }
        let mut body = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(64 * 1024)
            .read_to_end(&mut body)
            .map_err(|_| LinkError::Offline)?;
        serde_json::from_slice(&body).map_err(|_| LinkError::Failed)
    }

    /// The files behind `link`, each in a folder of its own under `dir`.
    /// Blocks; `stop` ends it at the next answer or piece of a file.
    pub fn fetch(
        link: &str,
        media: Media,
        height: u16,
        dir: &Path,
        stop: &AtomicBool,
    ) -> Result<Vec<PathBuf>, LinkError> {
        let agent = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(40)))
            .timeout_global(Some(WAIT))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let name = format!("qiro/{}", crate::version::APP);
        let offline = |_| LinkError::Offline;
        let kind = match media {
            Media::Video => "video",
            Media::Audio => "audio",
        };
        let asked = json!({ "url": link, "media": kind, "height": height }).to_string();
        let started = agent
            .post(SERVICE)
            .header("User-Agent", &name)
            .header("Content-Type", "application/json")
            .send(asked.as_bytes())
            .map_err(offline)?;
        let started = json_of(started)?;
        read_job(&started)?;
        let id = started
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or(LinkError::Failed)?;

        let until = Instant::now() + WAIT;
        let mut lost = 0;
        let files = loop {
            if stop.load(Ordering::Relaxed) || Instant::now() > until {
                return Err(LinkError::TooLarge);
            }
            // The answer comes when the job ends, or after 20 seconds.
            match agent
                .get(format!("{SERVICE}/{id}"))
                .header("User-Agent", &name)
                .call()
            {
                Ok(response) => {
                    lost = 0;
                    if let Some(files) = read_job(&json_of(response)?)? {
                        break files;
                    }
                }
                Err(_) if lost < 3 => lost += 1,
                Err(_) => return Err(LinkError::Offline),
            }
            std::thread::sleep(Duration::from_millis(500));
        };

        let place = dir.join(id);
        let got = files
            .iter()
            .enumerate()
            .map(|(n, (file, size))| {
                let folder = place.join(n.to_string());
                crate::local_path::secure_create_dir(&folder).map_err(|_| LinkError::Failed)?;
                let path = folder.join(file);
                let response = agent
                    .get(format!("{SERVICE}/{id}/files/{n}"))
                    .header("User-Agent", &name)
                    .call()
                    .map_err(offline)?;
                if response.status().as_u16() != 200 {
                    return Err(LinkError::Failed);
                }
                save(response, &path, *size, stop)?;
                Ok(path)
            })
            .collect::<Result<Vec<_>, _>>();
        if got.is_err() {
            let _ = std::fs::remove_dir_all(&place);
        }
        got
    }

    fn save(
        mut response: Response,
        path: &Path,
        size: u64,
        stop: &AtomicBool,
    ) -> Result<(), LinkError> {
        let mut file = std::fs::File::create(path).map_err(|_| LinkError::Failed)?;
        let mut from = response.body_mut().as_reader().take(size.saturating_add(1));
        let mut piece = vec![0; 256 * 1024];
        let mut got = 0;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(LinkError::Failed);
            }
            let read = from.read(&mut piece).map_err(|_| LinkError::Offline)?;
            let Some(bytes) = piece.get(..read).filter(|bytes| !bytes.is_empty()) else {
                break;
            };
            file.write_all(bytes).map_err(|_| LinkError::Failed)?;
            got += read as u64;
        }
        (got == size).then_some(()).ok_or(LinkError::Offline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_of_known_sites_are_media_links() {
        assert_eq!(
            media_link("https://vm.tiktok.com/abc/."),
            Some("https://vm.tiktok.com/abc/".into())
        );
        assert_eq!(
            media_link(" www.instagram.com/reel/abc "),
            Some("https://www.instagram.com/reel/abc".into())
        );
        for link in [
            "https://tiktok.com",
            "https://tiktok.com/",
            "https://eviltiktok.com/a",
            "https://tiktok.com.evil.example/a",
            "https://tiktok.com@evil.example/a",
            "https://evil.example/tiktok.com/a",
            "https://tiktok.com:80/a",
            "ftp://tiktok.com/a",
            "look https://tiktok.com/a",
            "",
        ] {
            assert_eq!(media_link(link), None, "{link}");
        }
    }

    #[test]
    fn the_first_media_link_of_a_message_is_taken() {
        let text = "t.me/a и https://youtu.be/b";
        let at = |link: &str| {
            let utf8_start = text.find(link).unwrap_or_default();
            TextEntity {
                utf8_start,
                utf8_end: utf8_start + link.len(),
                kind: TextEntityKind::Url,
            }
        };
        let entities = [at("t.me/a"), at("https://youtu.be/b")];
        assert_eq!(
            first_media_link(text, &entities),
            Some("https://youtu.be/b".into())
        );
    }

    #[cfg(feature = "ui")]
    #[test]
    fn the_service_cannot_name_a_program_or_a_folder() {
        use super::service::read_job;
        use serde_json::json;
        let ready = |name: &str| {
            read_job(&json!({"status": "ready", "files": [{"name": name, "size": 5}]}))
        };
        assert_eq!(
            ready("../../clip.mp4"),
            Ok(Some(vec![("clip.mp4".into(), 5)]))
        );
        assert_eq!(ready("clip.exe"), Err(LinkError::Failed));
        assert_eq!(
            read_job(&json!({"status": "failed", "error": "login_required"})),
            Err(LinkError::Login)
        );
        assert_eq!(read_job(&json!({"status": "queued"})), Ok(None));
    }

    /// The whole way through the live service.
    #[cfg(feature = "ui")]
    #[test]
    #[ignore = "asks qirogram.com and YouTube"]
    fn the_live_service_sends_a_video() {
        let dir = std::env::temp_dir().join(format!("qiro-link-{}", std::process::id()));
        let stop = std::sync::atomic::AtomicBool::new(false);
        let link = "https://www.youtube.com/watch?v=jNQXAC9IVRw";
        let files = super::fetch(link, super::Media::Video, 360, &dir, &stop).expect("files");
        let bytes = std::fs::read(files.first().expect("a file")).expect("the video");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(bytes.get(4..8), Some(&b"ftyp"[..]));
    }
}

//! Requests to SoundCloud: the site's `client_id`, the signed-in user's
//! token, and the only hosts anything is asked from.

use super::account::Session;
use super::{Error, Result};
use crate::locks::LockExt as _;
use serde_json::Value;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

pub(super) const API: &str = "https://api-v2.soundcloud.com";
pub(super) const PUBLIC_API: &str = "https://api.soundcloud.com";
const SITE: &str = "https://soundcloud.com/";
/// The site answers a browser; it has no name for other programs.
pub(super) const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0";
const MAX_JSON: u64 = 32 * 1024 * 1024;

/// The connection to SoundCloud: one for the app, shared by its threads.
pub struct Client {
    /// `client_id`, the session and the audio cache live here.
    pub(super) dir: PathBuf,
    agent: ureq::Agent,
    client_id: Mutex<Option<String>>,
    pub(super) session: Mutex<Option<Session>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    Post,
    Put,
    Delete,
}

/// `https`, no user or port, and one of SoundCloud's own hosts.
pub(super) fn safe_url(url: &str) -> bool {
    let Some(host) = host_of(url) else {
        return false;
    };
    matches!(
        host,
        "api-v2.soundcloud.com" | "api.soundcloud.com" | "soundcloud.com"
    ) || host.ends_with(".sndcdn.com")
        || host.ends_with(".soundcloud.cloud")
}

pub(super) fn host_of(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#', '\\']).next()?;
    let plain = host
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.'));
    (plain && !host.is_empty()).then_some(host)
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Failed(error.to_string())
}

fn status_error(status: u16) -> Error {
    match status {
        401 => Error::Unauthorized,
        403 => Error::Forbidden,
        429 => Error::TooMany,
        other => Error::Http(other),
    }
}

impl Client {
    /// `dir` is private to the app; the kept session is read from it.
    pub fn new(dir: PathBuf) -> Self {
        crate::local_path::ensure_private_dir(&dir);
        let agent = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let client_id = std::fs::read_to_string(dir.join("client_id"))
            .ok()
            .map(|id| id.trim().to_string())
            .filter(|id| is_client_id(id));
        let session = Session::load(&dir);
        Self {
            dir,
            agent,
            client_id: Mutex::new(client_id),
            session: Mutex::new(session),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub(super) fn token(&self) -> Option<String> {
        self.session
            .lock_or_recover()
            .as_ref()
            .map(|s| s.token.clone())
    }

    /// One GET: the status and at most `max` bytes.
    pub(super) fn get(
        &self,
        url: &str,
        query: &[(&str, &str)],
        token: Option<&str>,
        max: u64,
    ) -> Result<(u16, Vec<u8>)> {
        if !safe_url(url) {
            return Err(Error::Failed("address".into()));
        }
        let mut request = self.agent.get(url).header("User-Agent", USER_AGENT);
        for (key, value) in query {
            request = request.query(*key, *value);
        }
        if let Some(token) = token {
            request = request.header("Authorization", format!("OAuth {token}"));
        }
        let mut response = request.call().map_err(failed)?;
        let status = response.status().as_u16();
        let mut body = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(max.saturating_add(1))
            .read_to_end(&mut body)
            .map_err(failed)?;
        if body.len() as u64 > max {
            return Err(Error::Failed("size".into()));
        }
        Ok((status, body))
    }

    /// The bytes behind a media address; the token stays off it.
    pub fn bytes(&self, url: &str, max: u64) -> Result<Vec<u8>> {
        match self.get(url, &[], None, max)? {
            (200, body) => Ok(body),
            (status, _) => Err(status_error(status)),
        }
    }

    /// JSON from `url`. A refused `client_id` is renewed once; a refused
    /// token is left out once, as public pages need none.
    pub(super) fn json(&self, url: &str, query: &[(&str, &str)]) -> Result<Value> {
        let public = host_of(url) == host_of(PUBLIC_API);
        let mut token = self.token();
        let mut renewed = false;
        loop {
            let id = if public {
                String::new()
            } else {
                self.client_id(None)?
            };
            let mut all = query.to_vec();
            if !public {
                all.push(("client_id", &id));
            }
            let (status, body) = self.get(url, &all, token.as_deref(), MAX_JSON)?;
            match status {
                200 => return serde_json::from_slice(&body).map_err(failed),
                401 | 403 if !public && token.is_some() => token = None,
                401 | 403 if !public && !renewed => {
                    renewed = true;
                    self.client_id(Some(&id))?;
                }
                _ => return Err(status_error(status)),
            }
        }
    }

    /// A change with no body, such as a like.
    pub(super) fn send(&self, method: Method, url: &str, token: &str) -> Result<()> {
        if !safe_url(url) {
            return Err(Error::Failed("address".into()));
        }
        let request = match method {
            Method::Post => self.agent.post(url),
            Method::Put => self.agent.put(url),
            Method::Delete => self.agent.delete(url).force_send_body(),
        };
        let response = request
            .header("User-Agent", USER_AGENT)
            .header("Authorization", format!("OAuth {token}"))
            .header("Accept", "application/json, text/javascript, */*; q=0.01")
            .header("Content-Type", "application/json")
            .header("Origin", "https://soundcloud.com")
            .header("Referer", SITE)
            .send_empty()
            .map_err(failed)?;
        match response.status().as_u16() {
            200..=299 => Ok(()),
            status => Err(status_error(status)),
        }
    }

    /// The site's `client_id`, found in its scripts and kept; `refused`
    /// asks for another than that one.
    pub(super) fn client_id(&self, refused: Option<&str>) -> Result<String> {
        // Held while asking, so parallel requests renew it once.
        let mut kept = self.client_id.lock_or_recover();
        if let Some(id) = kept.as_ref().filter(|id| Some(id.as_str()) != refused) {
            return Ok(id.clone());
        }
        let page = self.bytes(SITE, MAX_JSON)?;
        let page = String::from_utf8_lossy(&page);
        for script in script_urls(&page).into_iter().rev() {
            let Ok(code) = self.bytes(&script, MAX_JSON) else {
                continue;
            };
            if let Some(id) = find_client_id(&String::from_utf8_lossy(&code)) {
                // Not kept on disk: asked again next time.
                let _ = std::fs::write(self.dir.join("client_id"), &id);
                *kept = Some(id.clone());
                return Ok(id);
            }
        }
        Err(Error::Failed("client_id".into()))
    }
}

fn is_client_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub(super) fn script_urls(page: &str) -> Vec<String> {
    const HEAD: &str = "https://a-v2.sndcdn.com/assets/";
    page.match_indices(HEAD)
        .filter_map(|(at, _)| {
            let url = page.get(at..)?.split(['"', '\'']).next()?;
            (url.ends_with(".js") && safe_url(url)).then(|| url.to_string())
        })
        .collect()
}

/// `client_id:"..."` or `client_id="..."` in a script.
pub(super) fn find_client_id(code: &str) -> Option<String> {
    code.match_indices("client_id").find_map(|(at, mark)| {
        let rest = code.get(at + mark.len()..)?;
        let rest = rest.trim_start_matches(['"', '\'']).trim_start();
        let rest = rest.strip_prefix([':', '='])?.trim_start();
        let rest = rest.strip_prefix(['"', '\''])?;
        let id = rest.split(['"', '\'']).next()?;
        is_client_id(id).then(|| id.to_string())
    })
}

//! The trusted shell pages: served from the `qiro` custom scheme, embedded
//! in the binary. The window splits into the base chrome WebView
//! ([`INDEX_URL`]: header, loading/error stage, bottom buttons, header toast)
//! and a transparent overlay WebView ([`OVERLAY_URL`]: menu and popups,
//! shown only while open). The bot page loads in its own sibling WebView so
//! its origin and DOM remain isolated from the shell.

pub const SCHEME: &str = "qiro";

/// The shell's origin as the web view sees it. wry maps custom schemes to
/// `https://<scheme>.<host>/` on Windows (WebView2 has no custom-scheme
/// handler) and keeps `<scheme>://<host>/` elsewhere.
#[cfg(target_os = "windows")]
pub const ORIGIN: &str = "https://qiro.localhost/";
#[cfg(not(target_os = "windows"))]
pub const ORIGIN: &str = "qiro://localhost/";

#[cfg(target_os = "windows")]
pub const INDEX_URL: &str = "https://qiro.localhost/index.html";
#[cfg(not(target_os = "windows"))]
pub const INDEX_URL: &str = "qiro://localhost/index.html";

#[cfg(target_os = "windows")]
pub const OVERLAY_URL: &str = "https://qiro.localhost/index.html?overlay=1";
#[cfg(not(target_os = "windows"))]
pub const OVERLAY_URL: &str = "qiro://localhost/index.html?overlay=1";

const INDEX_HTML: &str = include_str!("shell/index.html");
const PAGE_CSS: &str = include_str!("shell/page.css");
const ICONS_CSS: &str = include_str!("shell/icons.css");
const PAGE_JS: &str = include_str!("shell/page.js");

/// `(mime, body)` of one shell asset, by path without the leading slash.
pub fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    match path {
        "" | "index.html" => Some(("text/html; charset=utf-8", INDEX_HTML)),
        "page.css" => Some(("text/css; charset=utf-8", PAGE_CSS)),
        "icons.css" => Some(("text/css; charset=utf-8", ICONS_CSS)),
        "page.js" => Some(("text/javascript; charset=utf-8", PAGE_JS)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_and_overlay_urls_are_inside_the_origin() {
        assert!(INDEX_URL.starts_with(ORIGIN));
        assert!(OVERLAY_URL.starts_with(ORIGIN));
        assert!(OVERLAY_URL.ends_with("?overlay=1"));
        assert!(asset("index.html").is_some());
        assert!(asset("").is_some());
        assert!(asset("../Cargo.toml").is_none());
    }

    /// The icons are alpha masks: a PNG with no alpha channel is a square.
    #[test]
    fn every_menu_icon_has_an_alpha_channel() {
        let pictures: Vec<&str> = ICONS_CSS.split("data:image/png;base64,").skip(1).collect();
        assert!(!pictures.is_empty());
        for picture in pictures {
            // Bytes 24..27 of the file: bit depth 8, then colour type 4 or 6.
            let header = picture.get(32..36).unwrap_or_default();
            assert!(
                header.starts_with("CAQ") || header.starts_with("CAY"),
                "{header}"
            );
        }
    }

    #[test]
    fn shell_has_strict_csp_and_no_iframe() {
        assert!(!INDEX_HTML.contains("<iframe"));
        assert!(!INDEX_HTML.contains("frame-src"));
        assert!(!PAGE_JS.contains("<iframe"));
        assert!(!PAGE_JS.contains("createElement('iframe')"));
        assert!(!PAGE_JS.contains("createElement(\"iframe\")"));
        assert!(INDEX_HTML.contains("Content-Security-Policy"));
        assert!(INDEX_HTML.contains("default-src 'none'"));
        assert!(INDEX_HTML.contains("connect-src 'none'"));
    }
}

//! Covers and avatars of the catalog: asked when a page draws them, kept in
//! `soundcloud/art`.
use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Downloads at once; the others are asked as these finish.
const AT_ONCE: usize = 6;
/// Pictures kept on disk (about 30 KB each).
const KEEP: usize = 600;
const MAX_BYTES: u64 = 4 * 1024 * 1024;

pub(super) enum Cover {
    Loading { _task: Task<()> },
    Ready(PathBuf),
    Missing,
}

#[derive(Default)]
pub(super) struct Covers(HashMap<String, Cover>);

impl Covers {
    #[cfg(feature = "demo-capture")]
    pub(super) fn put(&mut self, url: &str, path: PathBuf) {
        self.0.insert(url.to_string(), Cover::Ready(path));
    }

    /// There is no picture at `url`.
    pub(super) fn is_missing(&self, url: &str) -> bool {
        matches!(self.0.get(url), Some(Cover::Missing))
    }

    fn loading(&self) -> usize {
        self.0
            .values()
            .filter(|cover| matches!(cover, Cover::Loading { .. }))
            .count()
    }
}

/// The picture's file name: the address with nothing a path could mean.
pub(super) fn file_name(url: &str) -> Option<String> {
    let last = url.split(['?', '#']).next()?.rsplit('/').next()?;
    let name: String = last
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .take(120)
        .collect();
    let name = name.trim_matches('.').to_string();
    (!name.is_empty()).then_some(name)
}

/// Drop the oldest pictures over the limit, off the UI thread.
pub(super) fn trim(dir: PathBuf) {
    let body = move || {
        let Ok(entries) = std::fs::read_dir(dir.join("art")) else {
            return;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
            .collect();
        files.sort_by_key(|file| std::cmp::Reverse(file.0));
        for (_, path) in files.into_iter().skip(KEEP) {
            let _ = std::fs::remove_file(path);
        }
    };
    let _ = qiro::thread_guard::spawn_guarded("qiro-music-art", body);
}

fn fetch(client: &Client, url: &str) -> Option<PathBuf> {
    let dir = client.dir().join("art");
    let path = dir.join(file_name(url)?);
    if path.is_file() {
        return Some(path);
    }
    let bytes = client.bytes(url, MAX_BYTES).ok()?;
    // Only a picture is kept: the address came from the net.
    image::guess_format(&bytes).ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    qiro::settings::write_bytes_atomic(&path, &bytes).ok()?;
    Some(path)
}

impl QiroApp {
    /// The picture at `url`, asked for unless it is on its way.
    pub(super) fn music_cover(&mut self, url: &str, cx: &mut Context<Self>) -> Option<PathBuf> {
        if url.is_empty() {
            return None;
        }
        match self.music.covers.0.get(url) {
            Some(Cover::Ready(path)) => return Some(path.clone()),
            Some(_) => return None,
            None => {}
        }
        if self.music.covers.loading() >= AT_ONCE {
            return None;
        }
        let client = self.music_client()?;
        let asked = url.to_string();
        // screen-scope: a cover belongs to no account, and the music outlives
        // the screen.
        let task = Self::spawn_app(cx, async move |this, cx| {
            let address = asked.clone();
            let path = cx
                .background_spawn(async move { fetch(&client, &address) })
                .await;
            this.update(cx, |this, cx| {
                let cover = path.map_or(Cover::Missing, Cover::Ready);
                this.music.covers.0.insert(asked, cover);
                cx.notify();
            })
            .ok();
        });
        self.music
            .covers
            .0
            .insert(url.to_string(), Cover::Loading { _task: task });
        None
    }
}

/// A picture cut to a square with rounded corners, or the note on the
/// secondary fill while there is none.
pub(super) fn cover_box(
    path: Option<&Path>,
    side: f32,
    radius: f32,
    theme: &gpui_kit::component::Theme,
) -> Div {
    let base = div()
        .size(px(side))
        .flex_none()
        .rounded(px(radius))
        .overflow_hidden()
        .bg(theme.secondary)
        .flex()
        .items_center()
        .justify_center();
    match path {
        Some(path) => base.child(
            img(crate::ui::image_budget::sized_media(
                path,
                (px(side), px(side)),
                None,
                crate::ui::image_budget::Fit::Cover,
            ))
            .size(px(side))
            .flex_none()
            .rounded(px(radius))
            .object_fit(ObjectFit::Cover),
        ),
        None => base.child(
            Icon::new(IconName::Music)
                .size(px((side * 0.42).clamp(14., 72.)))
                .text_color(theme.muted_foreground),
        ),
    }
}

/// A quarter of a mosaic of four: only its outer corner is round (a
/// parent's rounding does not cut pictures).
pub(super) fn corner_box(
    path: Option<&Path>,
    side: f32,
    radius: f32,
    at: usize,
    theme: &gpui_kit::component::Theme,
) -> Div {
    let base = div().size(px(side)).flex_none().bg(theme.secondary);
    let base = match at {
        0 => base.rounded_tl(px(radius)),
        1 => base.rounded_tr(px(radius)),
        2 => base.rounded_bl(px(radius)),
        _ => base.rounded_br(px(radius)),
    };
    base.when_some(path, |base, path| {
        let picture = img(crate::ui::image_budget::sized_media(
            path,
            (px(side), px(side)),
            None,
            crate::ui::image_budget::Fit::Cover,
        ))
        .size(px(side))
        .object_fit(ObjectFit::Cover);
        base.child(match at {
            0 => picture.rounded_tl(px(radius)),
            1 => picture.rounded_tr(px(radius)),
            2 => picture.rounded_bl(px(radius)),
            _ => picture.rounded_br(px(radius)),
        })
    })
}

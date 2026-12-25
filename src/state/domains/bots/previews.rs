//! The media previews of the bot whose page is open (Telegram Desktop's
//! `info_profile_bot_media_previews`): one language's list and one request
//! at a time.
use crate::ids::{FileId, RequestId};
use crate::telegram::envelope::StoryContentView;
use crate::telegram::requests::PreviewsOf;

/// Previews a language can hold until Telegram names the number.
const LIMIT: usize = 10;

/// One picture or clip.
#[derive(Debug, Clone, PartialEq)]
pub struct BotPreview {
    /// The file that names it in the edit, order and delete requests.
    pub file: FileId,
    pub content: StoryContentView,
}

impl BotPreview {
    /// `None` for content this Telegram version cannot show.
    pub fn new(content: StoryContentView) -> Option<Self> {
        let file = match &content {
            StoryContentView::Photo { sizes } => sizes.iter().max_by_key(|s| s.width)?.file_id,
            StoryContentView::Video { file_id, .. } => (*file_id)?,
            StoryContentView::Live { .. } | StoryContentView::Unsupported => return None,
        };
        Some(Self { file, content })
    }
}

/// Where the shown list stands. Every waiting stage holds its request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewsStage {
    /// Nothing asked yet: just opened, or changed so it has to be asked
    /// again.
    Stale,
    Loading {
        request: RequestId,
    },
    Failed,
    Ready,
    /// The order moved on while the one before it was being saved: it has
    /// to be sent again.
    OrderChanged,
    /// A new preview, or the one that takes the place of `replaces`.
    Uploading {
        request: RequestId,
        replaces: Option<FileId>,
    },
    /// `deleteBotMediaPreviews`. `all`: nothing of the language is left.
    Deleting {
        request: RequestId,
        all: bool,
    },
    /// `reorderBotMediaPreviews` with the order it was sent.
    SavingOrder {
        request: RequestId,
        sent: Vec<FileId>,
    },
}

/// What a press on a preview does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PreviewsMode {
    #[default]
    Opens,
    /// Never empty: unmarking the last one leaves the mode.
    Selecting(Vec<FileId>),
    Reordering,
}

/// How a change ended, for one toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewsNews {
    Published,
    Updated,
    NotUploaded,
    NotSaved,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BotPreviews {
    pub of: PreviewsOf,
    /// The bot is yours: languages, adding, changing.
    pub editable: bool,
    pub items: Vec<BotPreview>,
    /// The languages with a list of their own, then the drafts.
    pub languages: Vec<String>,
    /// Languages added here with nothing published in them yet.
    drafts: Vec<String>,
    pub stage: PreviewsStage,
    pub mode: PreviewsMode,
}

impl BotPreviews {
    pub fn new(bot_user_id: i64, editable: bool) -> Self {
        Self {
            of: PreviewsOf {
                bot_user_id,
                language: String::new(),
            },
            editable,
            items: Vec::new(),
            languages: Vec::new(),
            drafts: Vec::new(),
            stage: PreviewsStage::Stale,
            mode: PreviewsMode::Opens,
        }
    }

    pub fn general(&self) -> bool {
        self.of.language.is_empty()
    }

    pub fn files(&self) -> Vec<FileId> {
        self.items.iter().map(|item| item.file).collect()
    }

    /// The marked previews; empty out of the selection mode.
    pub fn selected(&self) -> &[FileId] {
        match &self.mode {
            PreviewsMode::Selecting(files) => files,
            PreviewsMode::Opens | PreviewsMode::Reordering => &[],
        }
    }

    pub fn reordering(&self) -> bool {
        self.mode == PreviewsMode::Reordering
    }

    /// Whether anything of the list may be changed now.
    pub fn can_change(&self) -> bool {
        self.editable
            && self.mode == PreviewsMode::Opens
            && matches!(self.stage, PreviewsStage::Ready | PreviewsStage::Failed)
    }

    pub fn can_add(&self, limit: usize) -> bool {
        self.can_change() && self.stage == PreviewsStage::Ready && self.items.len() < limit
    }

    /// Whether the previews may be sent off to be deleted: from the list
    /// or from its selection.
    pub fn can_delete(&self) -> bool {
        self.editable && !self.reordering() && self.stage == PreviewsStage::Ready
    }

    /// Marks or unmarks one.
    pub fn toggle_selected(&mut self, file: FileId) {
        let mut files = match std::mem::take(&mut self.mode) {
            PreviewsMode::Opens => Vec::new(),
            PreviewsMode::Selecting(files) => files,
            PreviewsMode::Reordering => {
                self.mode = PreviewsMode::Reordering;
                return;
            }
        };
        if let Some(at) = files.iter().position(|marked| *marked == file) {
            files.remove(at);
        } else {
            files.push(file);
        }
        if !files.is_empty() {
            self.mode = PreviewsMode::Selecting(files);
        }
    }

    pub fn select_all(&mut self) {
        let files = self.files();
        if !files.is_empty() {
            self.mode = PreviewsMode::Selecting(files);
        }
    }

    /// To another language's list; one with nothing published stays a
    /// draft. False when it is the one shown.
    pub fn switch_language(&mut self, language: &str) -> bool {
        let busy = !matches!(
            self.stage,
            PreviewsStage::Stale
                | PreviewsStage::Loading { .. }
                | PreviewsStage::Failed
                | PreviewsStage::Ready
        );
        if busy || self.of.language == language {
            return false;
        }
        if !language.is_empty() && !self.languages.iter().any(|code| code == language) {
            self.languages.push(language.to_string());
            self.drafts.push(language.to_string());
        }
        self.show_language(language);
        true
    }

    fn show_language(&mut self, language: &str) {
        self.of.language = language.to_string();
        self.items.clear();
        self.mode = PreviewsMode::Opens;
        self.stage = PreviewsStage::Stale;
    }

    /// Drops the language shown and goes back to the general list.
    pub fn drop_language(&mut self) {
        let gone = std::mem::take(&mut self.of.language);
        self.languages.retain(|code| *code != gone);
        self.drafts.retain(|code| *code != gone);
        self.show_language("");
    }

    /// Puts the previews in the order of `files`.
    pub fn set_order(&mut self, files: &[FileId]) {
        self.items
            .sort_by_key(|item| files.iter().position(|file| *file == item.file));
    }

    /// The list landed.
    pub fn landed(
        &mut self,
        answered: RequestId,
        items: Vec<BotPreview>,
        languages: Option<Vec<String>>,
    ) {
        if self.stage != (PreviewsStage::Loading { request: answered }) {
            return;
        }
        if let Some(languages) = languages.filter(|_| self.general()) {
            let mut known: Vec<String> = Vec::new();
            for code in languages {
                if !code.is_empty() && !known.contains(&code) {
                    known.push(code);
                }
            }
            self.drafts.retain(|code| !known.contains(code));
            known.extend(self.drafts.iter().cloned());
            self.languages = known;
        }
        self.items = items;
        self.stage = PreviewsStage::Ready;
    }

    /// The preview that was sent is up.
    pub fn uploaded(
        &mut self,
        answered: RequestId,
        preview: Option<BotPreview>,
    ) -> Option<PreviewsNews> {
        let PreviewsStage::Uploading { request, replaces } = self.stage else {
            return None;
        };
        if request != answered {
            return None;
        }
        self.drafts.retain(|code| *code != self.of.language);
        self.stage = PreviewsStage::Ready;
        match preview {
            Some(preview) => {
                let old =
                    replaces.and_then(|old| self.items.iter_mut().find(|item| item.file == old));
                match old {
                    Some(old) => *old = preview,
                    None => self.items.insert(0, preview),
                }
            }
            None => self.stage = PreviewsStage::Stale,
        }
        Some(match replaces {
            Some(_) => PreviewsNews::Updated,
            None => PreviewsNews::Published,
        })
    }

    /// `ok` for a delete or an order.
    pub fn saved(&mut self, answered: RequestId) {
        match &self.stage {
            PreviewsStage::Deleting { request, all } if *request == answered => {
                self.mode = PreviewsMode::Opens;
                if *all && !self.general() {
                    self.drop_language();
                } else {
                    self.stage = PreviewsStage::Stale;
                }
            }
            PreviewsStage::SavingOrder { request, sent } if *request == answered => {
                self.stage = if *sent == self.files() {
                    PreviewsStage::Ready
                } else {
                    PreviewsStage::OrderChanged
                };
            }
            _ => {}
        }
    }

    pub fn refused(&mut self, answered: RequestId) -> Option<PreviewsNews> {
        let (request, next, news) = match &self.stage {
            PreviewsStage::Loading { request } => (*request, PreviewsStage::Failed, None),
            PreviewsStage::Uploading { request, .. } => (
                *request,
                PreviewsStage::Ready,
                Some(PreviewsNews::NotUploaded),
            ),
            PreviewsStage::Deleting { request, .. } => {
                (*request, PreviewsStage::Ready, Some(PreviewsNews::NotSaved))
            }
            PreviewsStage::SavingOrder { request, .. } => {
                (*request, PreviewsStage::Stale, Some(PreviewsNews::NotSaved))
            }
            PreviewsStage::Stale
            | PreviewsStage::Failed
            | PreviewsStage::Ready
            | PreviewsStage::OrderChanged => return None,
        };
        if request != answered {
            return None;
        }
        if next == PreviewsStage::Stale {
            self.mode = PreviewsMode::Opens;
        }
        self.stage = next;
        news
    }
}

/// The open page and Telegram's limit.
#[derive(Debug, Clone, PartialEq)]
pub struct BotPreviewsState {
    pub open: Option<BotPreviews>,
    pub limit: usize,
}

impl Default for BotPreviewsState {
    fn default() -> Self {
        Self {
            open: None,
            limit: LIMIT,
        }
    }
}

impl BotPreviewsState {
    pub fn of(&self, bot_user_id: i64) -> Option<&BotPreviews> {
        self.open
            .as_ref()
            .filter(|open| open.of.bot_user_id == bot_user_id)
    }

    /// `bot_media_preview_count_max`.
    pub(crate) fn apply_option(&mut self, name: &str, value: i64) {
        if name == "bot_media_preview_count_max"
            && let Ok(limit) = usize::try_from(value)
            && limit > 0
        {
            self.limit = limit;
        }
    }
}

#[cfg(test)]
#[path = "previews_tests.rs"]
mod tests;

//! Editing a bot the viewer owns and creating a managed one (see
//! `crate::owned_bots` for what tdesktop does).
use crate::lang::{keys, tr, tr_with};
use crate::state::*;

/// One of the bot's two texts as the server holds it. Each stage names the
/// request it came from, so a dialog takes only the answers of its own
/// loads and saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotText {
    /// Its `get…` request is out as this request; an answer for another
    /// dialog drops.
    Loading(RequestId),
    /// What the load `request` read.
    Loaded { text: String, request: RequestId },
    /// What the save `request` confirmed: the server holds it now.
    Saved { text: String },
    /// The load `request` failed; the dialog says so instead of waiting
    /// forever.
    Failed(RequestId),
}

impl BotText {
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Loaded { text, .. } | Self::Saved { text } => Some(text),
            Self::Loading(_) | Self::Failed(_) => None,
        }
    }

    /// The load this text is about, while it is the load's (a save's
    /// confirmation replaces it).
    fn load(&self) -> Option<RequestId> {
        match self {
            Self::Loading(request) | Self::Failed(request) => Some(*request),
            Self::Loaded { request, .. } => Some(*request),
            Self::Saved { .. } => None,
        }
    }

    fn is_failed(&self) -> bool {
        matches!(self, Self::Failed(_))
    }
}

/// One save of the edit dialog (the name, the about text or the photo).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum BotSave {
    #[default]
    Idle,
    /// Sent as `request` and not yet confirmed by `ok`; `text` is what the
    /// server holds once it is (empty for the photo).
    Saving { request: RequestId, text: String },
    /// Why the last try failed.
    Failed(String),
}

impl BotSave {
    fn waits_for(&self, id: RequestId) -> bool {
        matches!(self, Self::Saving { request, .. } if *request == id)
    }
}

/// The texts of the bot being edited, as the server holds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotEditTexts {
    pub bot_id: i64,
    pub name: BotText,
    pub about: BotText,
    pub name_save: BotSave,
    pub about_save: BotSave,
    pub photo_save: BotSave,
    /// The saves the server confirmed since the dialog opened, each once,
    /// by its request: a later save, started or failed, does not undo what
    /// an earlier one confirmed.
    pub confirmed: Vec<RequestId>,
}

/// Where the typed username's availability check stands. The answer does
/// not echo the username, so it rides in the stage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum BotUsernameCheck {
    #[default]
    Idle,
    /// `checkBotUsername` for `username` is out as `request`; only its
    /// answer or error leaves the stage.
    Checking {
        request: crate::ids::RequestId,
        username: String,
    },
    /// The latest answered check.
    Known {
        username: String,
        result: UsernameCheckResult,
    },
}

/// What a pressed Create needs to report when the bot exists: fixed at the
/// press, so a closed box still reports with its own name and manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSubmission {
    pub name: String,
    pub username: String,
    pub manager_id: i64,
    /// The `keyboardButtonTypeRequestManagedBot` press to answer with the
    /// new bot, if the create came from one.
    pub share: Option<ManagedBotShare>,
}

/// The managed-bot button a create answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManagedBotShare {
    pub chat_id: crate::ids::ChatId,
    pub message_id: crate::ids::MessageId,
    pub button_id: i32,
}

/// Where the Create Bot dialog's `createBot` stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CreateStage {
    #[default]
    Editing,
    /// `createBot` is out as `request`; only its answer or error leaves.
    Creating {
        request: crate::ids::RequestId,
        submission: CreateSubmission,
    },
    /// The new bot exists; the UI reports it once.
    Created {
        submission: CreateSubmission,
        user_id: i64,
    },
    /// The dialog shows the reason and takes another try.
    Failed(String),
}

/// The "Create Bot" dialog's server state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CreateBotState {
    pub check: BotUsernameCheck,
    pub stage: CreateStage,
}

impl CreateBotState {
    pub fn creating(&self) -> bool {
        matches!(self.stage, CreateStage::Creating { .. })
    }

    pub fn error(&self) -> Option<&str> {
        match &self.stage {
            CreateStage::Failed(error) => Some(error),
            _ => None,
        }
    }

    /// The verdict for `username`, if that is the one checked.
    pub fn verdict(&self, username: &str) -> Option<UsernameCheckResult> {
        match &self.check {
            BotUsernameCheck::Known {
                username: checked,
                result,
            } if checked == username => Some(*result),
            _ => None,
        }
    }

    pub fn checking(&self) -> bool {
        matches!(self.check, BotUsernameCheck::Checking { .. })
    }
}

/// The last change of an owned bot's usernames, one at a time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum BotUsernamesChange {
    #[default]
    Idle,
    /// Out as `request`. `order` is the active usernames as a drag left
    /// them, shown until the answer; empty for a show or hide.
    Sending {
        request: RequestId,
        bot_id: i64,
        order: Vec<String>,
    },
    Refused {
        bot_id: i64,
        error: UsernameToggleError,
    },
}

impl BotUsernamesChange {
    fn waits_for(&self, pending: Option<&PendingRequest>) -> bool {
        matches!(self, Self::Sending { request, .. } if pending.is_some_and(|p| p.id == *request))
    }

    /// The order to show for `bot` while a drag is being saved.
    pub fn order_of(&self, bot: i64) -> &[String] {
        match self {
            Self::Sending { bot_id, order, .. } if *bot_id == bot => order,
            _ => &[],
        }
    }

    pub fn error_of(&self, bot: i64) -> Option<UsernameToggleError> {
        match self {
            Self::Refused { bot_id, error } if *bot_id == bot => Some(*error),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OwnedBotsState {
    pub edit: Option<BotEditTexts>,
    pub usernames: BotUsernamesChange,
    pub create: CreateBotState,
}

impl BotEditTexts {
    /// A dialog for `bot_id` whose two loads are out as these requests.
    pub fn new(bot_id: i64, name: RequestId, about: RequestId) -> Self {
        Self {
            bot_id,
            name: BotText::Loading(name),
            about: BotText::Loading(about),
            name_save: BotSave::Idle,
            about_save: BotSave::Idle,
            photo_save: BotSave::Idle,
            confirmed: Vec::new(),
        }
    }

    /// The two loads this dialog started, while its texts still show them
    /// (a save's confirmation replaces a text, and the dialog has moved on
    /// by then).
    pub fn asked(&self) -> Option<(RequestId, RequestId)> {
        Some((self.name.load()?, self.about.load()?))
    }

    /// The server confirmed a save since the dialog opened.
    pub fn has_saved(&self) -> bool {
        !self.confirmed.is_empty()
    }

    /// The saves sent and not yet answered.
    pub fn saving(&self) -> Vec<RequestId> {
        [&self.name_save, &self.about_save, &self.photo_save]
            .into_iter()
            .filter_map(|save| match save {
                BotSave::Saving { request, .. } => Some(*request),
                BotSave::Idle | BotSave::Failed(_) => None,
            })
            .collect()
    }

    /// A load failed.
    pub fn load_failed(&self) -> bool {
        self.name.is_failed() || self.about.is_failed()
    }

    /// The reason of a failed save, if one stands.
    pub fn error(&self) -> Option<&str> {
        [&self.name_save, &self.about_save, &self.photo_save]
            .into_iter()
            .find_map(|save| match save {
                BotSave::Failed(error) => Some(error.as_str()),
                _ => None,
            })
    }

    /// Failed saves are forgotten (a new try starts).
    pub fn forget_failed_saves(&mut self) {
        for save in [
            &mut self.name_save,
            &mut self.about_save,
            &mut self.photo_save,
        ] {
            if matches!(save, BotSave::Failed(_)) {
                *save = BotSave::Idle;
            }
        }
    }

    /// The save `pending` is the request of, if this dialog waits for it.
    fn save_of(
        &mut self,
        purpose: BotsPurpose,
        pending: Option<&PendingRequest>,
    ) -> Option<&mut BotSave> {
        let id = pending?.id;
        let save = match purpose {
            BotsPurpose::SetBotName { .. } => &mut self.name_save,
            BotsPurpose::SetBotAbout { .. } => &mut self.about_save,
            BotsPurpose::SetBotPhoto { .. } => &mut self.photo_save,
            _ => return None,
        };
        save.waits_for(id).then_some(save)
    }
}

impl Session {
    /// A `text` answer for the edit dialog's two loads.
    pub(crate) fn apply_owned_bot_text(
        &mut self,
        purpose: BotsPurpose,
        text: String,
        pending: Option<&PendingRequest>,
    ) {
        let BotsPurpose::GetBotEditText { about, .. } = purpose else {
            return;
        };
        let Some(id) = pending.map(|p| p.id) else {
            return;
        };
        if let Some(edit) = self.bots.owned.edit.as_mut() {
            let slot = if about {
                &mut edit.about
            } else {
                &mut edit.name
            };
            if *slot == BotText::Loading(id) {
                *slot = BotText::Loaded { text, request: id };
            }
        }
    }

    /// `ok` for a save of the name, the about text or the photo.
    pub(crate) fn apply_owned_bots_ok(&mut self, pending: Option<&PendingRequest>) {
        let Some(RequestPurpose::Bots(purpose)) = pending.map(|p| p.purpose) else {
            return;
        };
        if self.bots.owned.usernames.waits_for(pending) {
            self.bots.owned.usernames = BotUsernamesChange::Idle;
            return;
        }
        let Some(edit) = self.bots.owned.edit.as_mut() else {
            return;
        };
        let Some(save) = edit.save_of(purpose, pending) else {
            return;
        };
        let BotSave::Saving { request, text } = std::mem::take(save) else {
            return;
        };
        // Confirmed: the save is done (it holds no stage of its own) and
        // the confirmation is recorded once.
        edit.confirmed.push(request);
        match purpose {
            BotsPurpose::SetBotName { .. } => edit.name = BotText::Saved { text },
            BotsPurpose::SetBotAbout { .. } => edit.about = BotText::Saved { text },
            _ => {}
        }
    }

    /// `checkChatUsernameResult*` answering `checkBotUsername`.
    pub(crate) fn apply_bot_username_check(
        &mut self,
        result: UsernameCheckResult,
        pending: Option<&PendingRequest>,
    ) {
        let Some(pending) = pending else {
            return;
        };
        if !matches!(
            pending.purpose,
            RequestPurpose::Bots(BotsPurpose::CheckBotUsername)
        ) {
            return;
        }
        let create = &mut self.bots.owned.create;
        if let BotUsernameCheck::Checking { request, username } = &create.check
            && *request == pending.id
        {
            create.check = BotUsernameCheck::Known {
                username: username.clone(),
                result,
            };
        }
    }

    /// The `user` answer of `createBot`.
    pub(crate) fn apply_created_bot(&mut self, user_id: i64, pending: Option<&PendingRequest>) {
        if let Some(pending) =
            pending.filter(|p| matches!(p.purpose, RequestPurpose::Bots(BotsPurpose::CreateBot)))
        {
            let create = &mut self.bots.owned.create;
            if let CreateStage::Creating {
                request,
                submission,
            } = &create.stage
                && *request == pending.id
            {
                create.stage = CreateStage::Created {
                    submission: submission.clone(),
                    user_id,
                };
            }
        }
    }

    /// A failed request of this feature; `true` when it was one.
    pub(crate) fn apply_owned_bots_error(
        &mut self,
        err: &TdError,
        pending: Option<&PendingRequest>,
    ) -> bool {
        let Some(RequestPurpose::Bots(purpose)) = pending.map(|p| p.purpose) else {
            return false;
        };
        match purpose {
            BotsPurpose::GetBotEditText { about, .. } => {
                if let Some(edit) = self.bots.owned.edit.as_mut()
                    && let Some(id) = pending.map(|p| p.id)
                {
                    let slot = if about {
                        &mut edit.about
                    } else {
                        &mut edit.name
                    };
                    if *slot == BotText::Loading(id) {
                        *slot = BotText::Failed(id);
                    }
                }
            }
            BotsPurpose::SetBotName { .. }
            | BotsPurpose::SetBotAbout { .. }
            | BotsPurpose::SetBotPhoto { .. } => {
                let what = match purpose {
                    BotsPurpose::SetBotName { .. } => tr(keys::Q_CORE_THE_NAME),
                    BotsPurpose::SetBotAbout { .. } => tr(keys::Q_CORE_THE_ABOUT_TEXT),
                    _ => tr(keys::Q_CORE_THE_PHOTO),
                };
                if let Some(edit) = self.bots.owned.edit.as_mut()
                    && let Some(save) = edit.save_of(purpose, pending)
                {
                    *save = BotSave::Failed(tr_with(
                        keys::Q_CORE_COULD_NOT_SAVE_ERROR,
                        &[("what", what), ("code", &err.code.to_string())],
                    ));
                }
            }
            BotsPurpose::ChangeBotUsernames => {
                let change = &mut self.bots.owned.usernames;
                if change.waits_for(pending)
                    && let BotUsernamesChange::Sending { bot_id, .. } = *change
                {
                    *change = BotUsernamesChange::Refused {
                        bot_id,
                        error: UsernameToggleError::of(err),
                    };
                }
            }
            BotsPurpose::CheckBotUsername => {
                let create = &mut self.bots.owned.create;
                if let BotUsernameCheck::Checking { request, username } = &create.check
                    && pending.is_some_and(|p| p.id == *request)
                {
                    // tdesktop treats a failed check as "taken".
                    create.check = BotUsernameCheck::Known {
                        username: username.clone(),
                        result: UsernameCheckResult::Occupied,
                    };
                }
            }
            BotsPurpose::CreateBot => {
                let create = &mut self.bots.owned.create;
                if let CreateStage::Creating { request, .. } = &create.stage
                    && pending.is_some_and(|p| p.id == *request)
                {
                    if err.premium_limit == Some(crate::premium_limits::PremiumLimitKind::OwnedBots)
                    {
                        create.stage = CreateStage::Editing;
                        self.open_premium_limit(
                            crate::premium_limits::PremiumLimitKind::OwnedBots,
                            0,
                        );
                        return true;
                    }
                    create.stage = CreateStage::Failed(err.flood_notice().unwrap_or_else(|| {
                        tr_with(
                            keys::Q_CORE_COULD_NOT_CREATE_THE_BOT_ERROR,
                            &[
                                ("code", &err.code.to_string()),
                                ("", (crate::owned_bots::CREATE_FAILED_HINT)),
                            ],
                        )
                    }));
                }
            }
            _ => return false,
        }
        true
    }
}

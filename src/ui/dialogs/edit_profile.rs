use super::super::app::QiroApp;
use gpui_kit::component::input::{InputEvent, TextareaState};
use gpui_kit::*;
use qiro::ids::RequestId;
use qiro::lang::{keys, tr};
use qiro::state::{Answer, RequestAcks};
/// One-line fields.
const SINGLE_LINE: (usize, usize) = (1, 1);
/// The bio shows at least three lines and grows with its content, so a
/// long bio is never cut mid-line (a fixed 40 px box showed 1.5 lines).
pub(crate) const BIO_ROWS: (usize, usize) = (3, 8);

/// A5: edit-profile dialog — the profile edit UI entry point
/// (`parity:auth-edit-name`). One form with one Save (tdesktop's
/// `Settings::Information`): the name (`setName`) and bio (`setBio`)
/// fields are saved together, sending only what changed. The username row
/// keeps its availability check and its own button, the photo is chosen
/// with the native file dialog (`setProfilePhoto` / `deleteProfilePhoto`).
pub struct EditProfileDialog {
    pub(crate) first_name_input: Entity<TextareaState>,
    pub(crate) last_name_input: Entity<TextareaState>,
    pub(crate) bio_input: Entity<TextareaState>,
    pub(crate) username_input: Entity<TextareaState>,
    /// The name and bio the form opened with; Save sends only the fields
    /// that differ from these.
    pub(crate) initial: super::super::profile_edit_save::ProfileFields,
    /// The camera, emoji and video avatar panels.
    pub(crate) sources: crate::ui::profile_photo_sources::PhotoSources,
    /// The last Save: the box closes when TDLib has answered the name and
    /// bio requests, and stays with the reason when one is refused.
    pub(crate) save: qiro::state::Submit,
    /// The last username or photo operation of the box.
    pub(crate) op: SectionOp,
    /// Qiro: a row of the account page opens a small box with only
    /// its own field; `None` is the whole profile form.
    pub(crate) focus: Option<ProfileField>,
    /// The focused username box closes once its username is set.
    pub(crate) close_on_username: bool,
}

/// The one field a small profile box edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProfileField {
    Name,
    Bio,
    Username,
}

/// Where the username and photo sections' last operation stands: one
/// operation at a time, settled on its own request's answer (`Session::acks`)
/// so one operation's refusal is never shown for another. A newer operation
/// replaces it whole.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum SectionOp {
    #[default]
    Idle,
    /// Sent as this request; waits for its answer.
    Sending(RequestId),
    /// TDLib refused it, with the reason the box shows.
    Failed(String),
}

#[cfg(test)]
#[cfg(feature = "demo-capture")]
#[path = "edit_profile_tests.rs"]
mod tests;

impl SectionOp {
    pub(crate) fn in_flight(&self) -> Option<RequestId> {
        match self {
            Self::Sending(id) => Some(*id),
            _ => None,
        }
    }

    pub(crate) fn error(&self) -> Option<&str> {
        match self {
            Self::Failed(reason) => Some(reason),
            _ => None,
        }
    }

    /// Take the answer of the request waited for. `true` when it came.
    pub(crate) fn settle(&mut self, acks: &mut RequestAcks) -> bool {
        let Self::Sending(id) = self else {
            return false;
        };
        let Some(answer) = acks.take(*id) else {
            return false;
        };
        *self = match answer {
            Answer::Done => Self::Idle,
            Answer::Failed(reason) => Self::Failed(reason),
        };
        true
    }
}

impl EditProfileDialog {
    pub(crate) fn new(
        window: &mut Window,
        cx: &mut Context<QiroApp>,
        first_name: &str,
        last_name: &str,
        bio: &str,
        username: &str,
    ) -> Self {
        pub(crate) fn field(
            window: &mut Window,
            cx: &mut Context<QiroApp>,
            placeholder: &str,
            value: &str,
            rows: (usize, usize),
        ) -> Entity<TextareaState> {
            cx.new(|cx| {
                let mut state = TextareaState::new(window, cx)
                    .placeholder(placeholder)
                    .auto_grow(rows.0, rows.1)
                    .submit_on_enter(false);
                state.set_value(value, window, cx);
                state
            })
        }
        let dialog = Self {
            first_name_input: field(
                window,
                cx,
                tr(keys::Q_OPS_FIRST_NAME),
                first_name,
                SINGLE_LINE,
            ),
            last_name_input: field(
                window,
                cx,
                tr(keys::Q_OPS_LAST_NAME),
                last_name,
                SINGLE_LINE,
            ),
            bio_input: field(window, cx, tr(keys::INFO_BIO_LABEL), bio, BIO_ROWS),
            username_input: field(window, cx, "username", username, SINGLE_LINE),
            initial: super::super::profile_edit_save::ProfileFields::new(
                first_name, last_name, bio,
            ),
            sources: Default::default(),
            save: Default::default(),
            op: SectionOp::Idle,
            focus: None,
            close_on_username: false,
        };
        // Save's enabled state and the bio counter follow every keystroke.
        for input in [
            &dialog.first_name_input,
            &dialog.last_name_input,
            &dialog.bio_input,
        ] {
            cx.subscribe(input, |_this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
        }
        dialog
    }

    /// The name and bio as typed now.
    pub(crate) fn current_fields(
        &self,
        cx: &App,
    ) -> super::super::profile_edit_save::ProfileFields {
        super::super::profile_edit_save::ProfileFields::new(
            &Self::text(&self.first_name_input, cx),
            &Self::text(&self.last_name_input, cx),
            &Self::text(&self.bio_input, cx),
        )
    }

    pub(crate) fn text(entity: &Entity<TextareaState>, cx: &App) -> String {
        entity.read(cx).value().to_string()
    }

    /// The editable username as typed (a leading `@` is stripped —
    /// TGX shows usernames without it in the editor).
    pub(crate) fn username_text(&self, cx: &App) -> String {
        let text = Self::text(&self.username_input, cx);
        let text = text.trim();
        text.trim_prefix('@').to_string()
    }
}

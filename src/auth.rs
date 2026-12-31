#![deny(clippy::indexing_slicing)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceLoginResult {
    Linked,
    PasswordRequired,
    Failed,
}

/// Accept only Telegram's login-token URI. Decode both padded and unpadded
/// base64url; never accept extra parameters, other schemes or empty tokens.
pub fn is_device_login_qr(link: &str) -> bool {
    use base64::{
        Engine,
        engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
    };
    let Some(token) = link.strip_prefix("tg://login?token=") else {
        return false;
    };
    if token.is_empty() || token.len() > 1400 {
        return false;
    }
    URL_SAFE_NO_PAD
        .decode(token)
        .or_else(|_| URL_SAFE.decode(token))
        .map(zeroize::Zeroizing::new)
        .is_ok_and(|bytes| !bytes.is_empty() && bytes.len() <= 1024)
}

use crate::lang::{keys, tr, tr_with};
use crate::telegram::envelope::{AuthorizationState, ErrorClass};

/// TDLib's message about a database or file it could not open
/// (`TdDb.cpp`, `Binlog.cpp`), with the quoted part removed: that is a
/// path, which names the user. Any other message gives `None`, since free
/// text can carry secrets.
pub fn database_error_detail(message: &str) -> Option<String> {
    let about_storage = message.starts_with("File \"")
        || ["database", "binlog", "PosixError"]
            .iter()
            .any(|word| message.contains(word));
    // An unpaired quote leaves no telling which parts are the paths.
    if !about_storage || message.matches('"').count() % 2 == 1 {
        return None;
    }
    // Everything from the first quote to the last goes, so a quote inside
    // a path cannot let part of the path through.
    let unquoted = match (message.find('"'), message.rfind('"')) {
        (Some(first), Some(last)) => {
            let after = last.saturating_add(1);
            format!("{}{}", message.get(..first)?, message.get(after..)?)
        }
        _ => message.to_string(),
    };
    let detail = unquoted
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" :", ":");
    (!detail.is_empty()).then_some(detail)
}

/// Sign-in errors whose raw message is dropped later but which the UI
/// needs to tell apart (tdesktop `PhoneWidget::phoneSubmitFail`).
pub fn classify_sign_in_message(message: &str) -> Option<ErrorClass> {
    match message {
        "PHONE_NUMBER_BANNED" => Some(ErrorClass::PhoneBanned),
        "PHONE_NUMBER_INVALID" => Some(ErrorClass::PhoneInvalid),
        "PHONE_NUMBER_FLOOD" => Some(ErrorClass::PhoneFlood),
        "TASK_ALREADY_EXISTS" => Some(ErrorClass::TaskAlreadyExists),
        _ => None,
    }
}

/// Why an account's client could not start. TDLib has no state for this: it
/// answers an error and stays in `WaitTdlibParameters`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupFailure {
    /// The system did not hand over the database key: its prompt was
    /// cancelled, or the store is locked.
    KeyLocked,
    KeyUnreadable,
    /// There is a database and no key for it.
    KeyMissing,
    /// TDLib refused the database key.
    WrongKey,
    /// The data folder could not be opened or created. `detail` is TDLib's
    /// own message ([`database_error_detail`]), which tells a read-only
    /// folder from a file in the way or a full disk.
    DataFolder {
        detail: Option<String>,
    },
    /// libtdjson is missing, damaged or the wrong version.
    Library,
    /// The system refused the receive thread.
    NoThread,
    /// The account's previous client stopped before it confirmed its
    /// close, so this run never opens its database again.
    CloseUnconfirmed,
}

impl StartupFailure {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::KeyLocked => tr(keys::Q_STARTUP_KEY_LOCKED),
            Self::KeyUnreadable => tr(keys::Q_STARTUP_KEY_UNREADABLE),
            Self::KeyMissing => tr(keys::Q_STARTUP_KEY_MISSING),
            Self::WrongKey => tr(keys::Q_STARTUP_WRONG_KEY),
            Self::DataFolder { .. } => tr(keys::Q_STARTUP_DATA_FOLDER),
            Self::Library => tr(keys::Q_STARTUP_LIBRARY),
            Self::NoThread => tr(keys::Q_STARTUP_NO_THREAD),
            Self::CloseUnconfirmed => tr(keys::Q_STARTUP_CLOSE_UNCONFIRMED),
        }
    }

    /// The card's text: the reason, and TDLib's words on a line under it.
    pub fn body(&self) -> String {
        match self {
            Self::DataFolder {
                detail: Some(detail),
            } => format!("{}\n{detail}", self.reason()),
            _ => self.reason().into(),
        }
    }
}

/// Screen + permitted actions derived from `updateAuthorizationState`, not from the last click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthView {
    pub title: &'static str,
    pub body: String,
    pub action: AuthAction,
    pub blocking: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthAction {
    ProvideParameters,
    EnterPhone,
    EnterEmail,
    Register,
    EnterCode,
    EnterPassword,
    WaitOtherDevice,
    /// `authorizationStateWaitPremiumPurchase`: explain, offer QR sign-in
    /// and the support address. Qiro takes no store purchase.
    PremiumRequired,
    UnsupportedHalt {
        reason: &'static str,
    },
    Ready,
    LoggingOut,
    /// The client closed without a logout: offer Retry (sign-out restarts
    /// on its own and never lands here).
    Closed,
    Closing,
    /// The client could not start: say why and offer Retry.
    StartupFailed,
}

pub fn view_for(state: &AuthorizationState) -> AuthView {
    match state {
        AuthorizationState::WaitTdlibParameters => AuthView {
            title: tr(keys::Q_CORE_CONNECTING),
            body: tr(keys::Q_MISC_CONNECTING_TO_TELEGRAM).into(),
            action: AuthAction::ProvideParameters,
            blocking: true,
        },
        AuthorizationState::WaitPhoneNumber => AuthView {
            title: tr(keys::Q_CORE_SIGN_IN),
            body: tr(keys::Q_CORE_ENTER_THE_PHONE_NUMBER_FOR_THIS_TELEGRAM).into(),
            action: AuthAction::EnterPhone,
            blocking: true,
        },
        AuthorizationState::WaitCode { code_length, .. } => AuthView {
            title: tr(keys::Q_CORE_ENTER_THE_CODE),
            body: match code_length {
                Some(len) => tr_with(
                    keys::Q_CORE_ENTER_THE_DIGIT_CODE_FROM_TELEGRAM,
                    &[("len", &len.to_string())],
                ),
                None => tr(keys::Q_CORE_ENTER_THE_VERIFICATION_CODE_FROM_TELEGRAM).into(),
            },
            action: AuthAction::EnterCode,
            blocking: true,
        },
        AuthorizationState::WaitPassword { has_recovery_email } => AuthView {
            title: tr(keys::Q_CORE_ENTER_YOUR_PASSWORD),
            body: if *has_recovery_email {
                // Slice A10: recovery runs inside Qiro now — "Forgot
                // password?" emails a recovery code via
                // requestAuthenticationPasswordRecovery.
                tr(keys::Q_CORE_ENTER_YOUR_TWO_STEP_VERIFICATION_PASSWORD_OR).into()
            } else {
                tr(keys::Q_CORE_ENTER_YOUR_TWO_STEP_VERIFICATION_PASSWORD).into()
            },
            action: AuthAction::EnterPassword,
            blocking: true,
        },
        AuthorizationState::WaitOtherDeviceConfirmation { .. } => AuthView {
            title: tr(keys::Q_CORE_CONFIRM_ON_ANOTHER_DEVICE),
            body: tr(keys::Q_CORE_SCAN_THIS_CODE_WITH_TELEGRAM_ON_A).into(),
            action: AuthAction::WaitOtherDevice,
            blocking: true,
        },
        AuthorizationState::WaitPremiumPurchase {
            premium_day_count, ..
        } => AuthView {
            title: tr(keys::Q_CORE_PREMIUM_REQUIRED_TO_SIGN_IN),
            body: crate::signin::premium_explainer(*premium_day_count),
            action: AuthAction::PremiumRequired,
            blocking: true,
        },
        AuthorizationState::WaitEmailAddress => AuthView {
            title: tr(keys::SETTINGS_CLOUD_LOGIN_EMAIL_SECTION_TITLE),
            body: tr(keys::Q_CORE_ENTER_THE_EMAIL_ADDRESS_TO_RECEIVE_YOUR).into(),
            action: AuthAction::EnterEmail,
            blocking: true,
        },
        AuthorizationState::WaitEmailCode {
            email_pattern,
            code_length,
            ..
        } => AuthView {
            title: tr(keys::Q_CORE_EMAIL_VERIFICATION_CODE),
            body: match code_length {
                Some(len) => tr_with(
                    keys::Q_CORE_ENTER_THE_EMAIL_CODE_OF_LENGTH,
                    &[("count", &len.to_string()), ("email", email_pattern)],
                ),
                None => tr_with(
                    keys::Q_CORE_ENTER_THE_EMAIL_CODE,
                    &[("email", email_pattern)],
                ),
            },
            action: AuthAction::EnterCode,
            blocking: true,
        },
        AuthorizationState::WaitRegistration { .. } => AuthView {
            title: tr(keys::Q_CORE_CREATE_TELEGRAM_ACCOUNT),
            body: tr(keys::Q_CORE_ENTER_YOUR_NAME_AND_REVIEW_ANY_TELEGRAM).into(),
            action: AuthAction::Register,
            blocking: true,
        },
        AuthorizationState::Unknown(name) => AuthView {
            title: tr(keys::Q_CORE_UNSUPPORTED_SIGN_IN_STATE),
            body: tr_with(
                keys::Q_CORE_AUTHORIZATION_VARIANT_IS_NOT_SUPPORTED_THE_CLIEN,
                &[("name", &name.to_string())],
            ),
            action: AuthAction::UnsupportedHalt {
                reason: "unknown-auth",
            },
            blocking: true,
        },
        AuthorizationState::Ready => AuthView {
            title: tr(keys::Q_CORE_READY),
            body: tr(keys::Q_CORE_SIGNED_IN).into(),
            action: AuthAction::Ready,
            blocking: false,
        },
        AuthorizationState::LoggingOut => AuthView {
            title: tr(keys::Q_CORE_SIGNING_OUT_TITLE),
            body: tr(keys::Q_CORE_FINISHING_SIGN_OUT).into(),
            action: AuthAction::LoggingOut,
            blocking: true,
        },
        AuthorizationState::Closing => AuthView {
            title: tr(keys::Q_MISC_CLOSING),
            body: tr(keys::Q_MISC_CLOSING).into(),
            action: AuthAction::Closing,
            blocking: true,
        },
        AuthorizationState::Closed => AuthView {
            title: tr(keys::Q_CORE_CONNECTION_CLOSED),
            body: tr(keys::Q_CORE_THE_CONNECTION_TO_TELEGRAM_WAS_CLOSED).into(),
            action: AuthAction::Closed,
            blocking: true,
        },
        AuthorizationState::StartupFailed(failure) => AuthView {
            title: tr(keys::Q_STARTUP_FAILED_TITLE),
            body: failure.body(),
            action: AuthAction::StartupFailed,
            blocking: true,
        },
    }
}

/// TDLib 1.8.67 permits switching these login states to QR authentication.
pub fn can_request_qr_login(state: &AuthorizationState) -> bool {
    matches!(
        state,
        AuthorizationState::WaitPhoneNumber
            | AuthorizationState::WaitPremiumPurchase { .. }
            | AuthorizationState::WaitEmailAddress
            | AuthorizationState::WaitEmailCode { .. }
            | AuthorizationState::WaitCode { .. }
            | AuthorizationState::WaitRegistration { .. }
            | AuthorizationState::WaitPassword { .. }
    )
}

/// Live login is disabled until the owner supplies api_id/api_hash out of tree.
pub fn credentials_ready(api_id: Option<i32>, api_hash: Option<&str>) -> bool {
    matches!(api_id, Some(id) if id > 0)
        && matches!(api_hash, Some(hash) if !hash.is_empty() && hash != "YOUR_API_HASH")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::RequestId;
    use crate::state::{AuthRequestError, RequestPurpose, is_auth_submit};
    use crate::telegram::envelope::ErrorClass;
    use crate::telegram::requests::{
        recover_authentication_password, request_authentication_password_recovery,
    };

    #[test]
    fn closed_view_offers_retry_not_signed_out() {
        let view = view_for(&AuthorizationState::Closed);
        assert_eq!(view.action, AuthAction::Closed);
        assert_eq!(view.title, "Connection closed");
        assert!(!view.body.contains("Signed out"));
    }

    #[test]
    fn unsupported_auth_does_not_auto_act() {
        let state = AuthorizationState::Unknown("authorizationStateWaitSomethingNew".into());
        let view = view_for(&state);
        assert!(matches!(view.action, AuthAction::UnsupportedHalt { .. }));
        assert!(view.blocking);
    }

    #[test]
    fn premium_purchase_state_explains_and_still_allows_qr() {
        let state = AuthorizationState::WaitPremiumPurchase {
            premium_day_count: 30,
            support_email_address: String::new(),
            support_email_subject: String::new(),
        };
        let view = view_for(&state);
        assert_eq!(view.action, AuthAction::PremiumRequired);
        assert!(view.blocking);
        assert!(view.body.contains("30 days"));
        assert!(can_request_qr_login(&state));
    }

    #[test]
    fn sample_credentials_are_rejected() {
        assert!(!credentials_ready(Some(12345), Some("YOUR_API_HASH")));
        assert!(!credentials_ready(None, Some("abc")));
        assert!(credentials_ready(Some(1), Some("not-a-sample")));
    }

    #[test]
    fn qr_state_maps_to_wait_other_device_view() {
        let view = view_for(&AuthorizationState::WaitOtherDeviceConfirmation {
            link: "tg://login/?token=unit-test".into(),
        });
        assert_eq!(view.action, AuthAction::WaitOtherDevice);
        assert!(view.blocking);
        assert!(view.title.contains("Confirm"));
    }
    // Slice A10 (moved from waived src/state.rs / src/telegram/requests.rs:
    // tests must not grow waived files).
    #[test]
    fn recovery_request_and_recover_errors_are_classified() {
        // Both recovery purposes classify through the shared auth-error path;
        // messages stay honest and secret-free.
        for (purpose, class, message) in [
            (
                RequestPurpose::RequestAuthenticationPasswordRecovery,
                ErrorClass::Invalid,
                "Couldn't send the recovery code",
            ),
            (
                RequestPurpose::RequestAuthenticationPasswordRecovery,
                ErrorClass::Flood,
                "Too many recovery requests — wait and try again",
            ),
            (
                RequestPurpose::RecoverAuthenticationPassword,
                ErrorClass::Invalid,
                "Recovery code not accepted",
            ),
            (
                RequestPurpose::RecoverAuthenticationPassword,
                ErrorClass::Flood,
                "Too many recovery attempts — wait and try again",
            ),
        ] {
            let err = AuthRequestError {
                purpose,
                class,
                flood_wait_secs: None,
            };
            assert_eq!(err.user_message(), message);
            assert!(is_auth_submit(purpose));
        }
    }

    #[test]
    fn auth_flood_error_shows_retry_countdown() {
        // Slice parity:platform-flood-errors — a known FLOOD_WAIT becomes
        // "… try again in N seconds"; unknown stays the static line.
        let err = AuthRequestError {
            purpose: RequestPurpose::CheckAuthenticationCode,
            class: ErrorClass::Flood,
            flood_wait_secs: Some(30),
        };
        assert_eq!(
            err.user_message(),
            "Too many code attempts — try again in 30 seconds"
        );
        let err = AuthRequestError {
            purpose: RequestPurpose::CheckAuthenticationCode,
            class: ErrorClass::Flood,
            flood_wait_secs: None,
        };
        assert_eq!(
            err.user_message(),
            "Too many code attempts — wait and try again"
        );
    }

    #[test]
    fn request_authentication_password_recovery_shape() {
        let json = request_authentication_password_recovery(RequestId(7));
        assert!(json.contains("\"@type\":\"requestAuthenticationPasswordRecovery\""));
    }

    #[test]
    fn recover_authentication_password_shape() {
        let json = recover_authentication_password(RequestId(8), "unit-test-code");
        assert!(json.contains("\"@type\":\"recoverAuthenticationPassword\""));
        assert!(json.contains("\"recovery_code\":\"unit-test-code\""));
        assert!(json.contains("\"new_password\":\"\""));
        assert!(json.contains("\"new_hint\":\"\""));
    }
}

#[cfg(test)]
mod device_login_qr_tests {
    #[test]
    fn login_qr_requires_a_bounded_base64url_token() {
        use super::is_device_login_qr;
        assert!(is_device_login_qr("tg://login?token=AQID"));
        assert!(is_device_login_qr("tg://login?token=AQ=="));
        for bad in [
            "",
            "tg://login?token=",
            "https://example.invalid/login?token=AQID",
            "tg://login?token=AQID&x=1",
            "tg://login?token=AQID#x",
            "tg://login?token=+///",
            "tg://login?token=a",
            "tg://login?token=%41QID",
        ] {
            assert!(!is_device_login_qr(bad));
        }
        assert!(!is_device_login_qr(&format!(
            "tg://login?token={}",
            "A".repeat(1404)
        )));
    }

    #[test]
    fn only_storage_messages_reach_the_card_and_without_their_paths() {
        assert_eq!(
            super::database_error_detail(
                "Can't open database \"/home/ana/.local/share/qiro/db.sqlite\": disk I/O error"
            )
            .as_deref(),
            Some("Can't open database: disk I/O error")
        );
        assert_eq!(super::database_error_detail("PHONE_CODE_INVALID"), None);
        assert_eq!(
            super::database_error_detail(
                "Can't open database \"/home/ana/My \"Qiro\" data/db.sqlite\": disk I/O error"
            )
            .as_deref(),
            Some("Can't open database: disk I/O error"),
            "quotes inside the path"
        );
        assert_eq!(
            super::database_error_detail(
                "Can't open database \"/home/ana/it\"s/db.sqlite\": disk I/O error"
            ),
            None,
            "an odd quote count"
        );
        assert_eq!(
            super::database_error_detail(
                "Can't open database \"/home/ana/db.sqlite: disk I/O error"
            ),
            None,
            "an unclosed quote"
        );
        assert_eq!(
            super::database_error_detail("Invalid phone number +44 7700 900123"),
            None
        );
    }
}

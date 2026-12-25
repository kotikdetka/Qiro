//! Signing in on a website or in an app through Telegram
//! (`internalLinkTypeOauth`, tdesktop `url_auth_box.cpp`): one stage from
//! the link to the toast.
use crate::ids::RequestId;
use crate::state::TdError;
use crate::telegram::envelope::{OauthLinkInfo, SecretCode};

/// What the box asks about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OauthAsk {
    /// The link the site gave; it signs in, so `Debug` never prints it.
    pub url: SecretCode,
    pub info: OauthLinkInfo,
    /// The "Allow Messages" switch.
    pub allow_write: bool,
}

/// How it ended, for one toast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OauthOutcome {
    LoggedIn {
        domain: String,
        /// The page to open; empty when the site carries on by itself.
        url: SecretCode,
        /// The site asked for the phone number and did not get it.
        without_phone: bool,
    },
    Failed {
        domain: String,
    },
    Expired,
}

/// Where the sign-in stands. Every request stage holds its request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OauthStage {
    #[default]
    Idle,
    /// `getOauthLinkInfo` is out. `quiet`: TDLib offered it
    /// (`updateNewOauthRequest`), so a failure is not news.
    Asking {
        request: RequestId,
        url: SecretCode,
        quiet: bool,
    },
    /// The emoji is asked for before anything else.
    CodeFirst { ask: OauthAsk },
    /// `checkOauthRequestMatchCode` is out.
    CheckingCode {
        request: RequestId,
        ask: OauthAsk,
        code: String,
    },
    /// The box with the device and the "Log in" button.
    Confirm { ask: OauthAsk, code: String },
    /// The emoji is asked for after "Log in".
    PickCode { ask: OauthAsk },
    /// "{domain} wants to access your phone number".
    AskPhone { ask: OauthAsk, code: String },
    /// `acceptOauthRequest` is out.
    Accepting {
        request: RequestId,
        ask: OauthAsk,
        code: String,
        allow_phone: bool,
    },
    /// For the UI to take on its next poll.
    Finished(OauthOutcome),
}

impl OauthStage {
    /// What the box shows; `None` while there is no box.
    pub fn ask(&self) -> Option<&OauthAsk> {
        match self {
            Self::CodeFirst { ask }
            | Self::CheckingCode { ask, .. }
            | Self::Confirm { ask, .. }
            | Self::PickCode { ask }
            | Self::AskPhone { ask, .. }
            | Self::Accepting { ask, .. } => Some(ask),
            Self::Idle | Self::Asking { .. } | Self::Finished(_) => None,
        }
    }

    pub fn accepting(&self) -> bool {
        matches!(self, Self::Accepting { .. })
    }

    /// The answer of `getOauthLinkInfo`.
    pub fn info_landed(&mut self, answered: Option<RequestId>, info: OauthLinkInfo) {
        match std::mem::take(self) {
            Self::Asking { request, url, .. } if Some(request) == answered => {
                let code_first = info.match_code_first && !info.match_codes.is_empty();
                let ask = OauthAsk {
                    url,
                    info,
                    allow_write: false,
                };
                *self = if code_first {
                    Self::CodeFirst { ask }
                } else {
                    let code = String::new();
                    Self::Confirm { ask, code }
                };
            }
            other => *self = other,
        }
    }

    /// `checkOauthRequestMatchCode` said ok.
    pub fn code_matched(&mut self, answered: RequestId) {
        match std::mem::take(self) {
            Self::CheckingCode { request, ask, code } if request == answered => {
                *self = Self::Confirm { ask, code };
            }
            other => *self = other,
        }
    }

    /// `acceptOauthRequest` answered with the page to open.
    pub fn accepted(&mut self, answered: Option<RequestId>, url: String) {
        match std::mem::take(self) {
            Self::Accepting {
                request,
                ask,
                allow_phone,
                ..
            } if Some(request) == answered => {
                *self = Self::Finished(OauthOutcome::LoggedIn {
                    domain: ask.info.domain,
                    url: SecretCode(url),
                    without_phone: ask.info.request_phone_number_access && !allow_phone,
                });
            }
            other => *self = other,
        }
    }

    /// A request of the sign-in was refused.
    pub fn refused(&mut self, answered: Option<RequestId>, err: &TdError) {
        let expired = err.server_type.as_deref() == Some("URL_EXPIRED");
        match std::mem::take(self) {
            Self::Asking { request, quiet, .. } if Some(request) == answered => {
                if !quiet {
                    *self = Self::Finished(OauthOutcome::Expired);
                }
            }
            Self::CheckingCode { request, ask, .. } | Self::Accepting { request, ask, .. }
                if Some(request) == answered =>
            {
                *self = Self::Finished(if expired {
                    OauthOutcome::Expired
                } else {
                    OauthOutcome::Failed {
                        domain: ask.info.domain,
                    }
                });
            }
            other => *self = other,
        }
    }

    /// The switch of the confirmation box.
    pub fn set_allow_write(&mut self, on: bool) {
        if let Self::Confirm { ask, .. } = self {
            ask.allow_write = on;
        }
    }

    /// "Log in": to the page it still needs. True when nothing more is
    /// asked and the request can go.
    pub fn next_page(&mut self) -> bool {
        match std::mem::take(self) {
            Self::Confirm { ask, code } if code.is_empty() && !ask.info.match_codes.is_empty() => {
                *self = Self::PickCode { ask };
                false
            }
            Self::Confirm { ask, code } if ask.info.request_phone_number_access => {
                *self = Self::AskPhone { ask, code };
                false
            }
            other => {
                *self = other;
                matches!(self, Self::Confirm { .. })
            }
        }
    }

    /// The emoji tapped on the page after "Log in"; true when the request
    /// can go.
    pub fn picked(&mut self, code: String) -> bool {
        match std::mem::take(self) {
            Self::PickCode { ask } => {
                *self = Self::Confirm { ask, code };
                self.next_page()
            }
            other => {
                *self = other;
                false
            }
        }
    }

    /// Cancel on the emoji page after "Log in": back to the box.
    pub fn back(&mut self) {
        match std::mem::take(self) {
            Self::PickCode { ask } => {
                let code = String::new();
                *self = Self::Confirm { ask, code };
            }
            other => *self = other,
        }
    }

    /// The box is closed unanswered: the link to decline. A sign-in already
    /// sent keeps its box for the answer.
    pub fn dismiss(&mut self) -> Option<SecretCode> {
        if self.accepting() {
            return None;
        }
        let url = self.ask().map(|ask| ask.url.clone());
        if url.is_some() || matches!(self, Self::Asking { .. }) {
            *self = Self::Idle;
        }
        url
    }

    pub fn take_outcome(&mut self) -> Option<OauthOutcome> {
        match std::mem::take(self) {
            Self::Finished(outcome) => Some(outcome),
            other => {
                *self = other;
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "oauth_tests.rs"]
mod tests;

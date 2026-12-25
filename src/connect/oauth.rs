//! Connect driver: signing in on websites through Telegram
//! (`state/domains/bots/oauth.rs` holds the stage).
use super::*;
use crate::ids::RequestId;
use crate::state::{BotsPurpose, OauthStage, RequestPurpose};
use crate::telegram::envelope::SecretCode;
use crate::telegram::requests::{
    accept_oauth_request, check_oauth_request_match_code, decline_oauth_request,
    get_oauth_link_info,
};

impl<S: JsonSender> ConnectDriver<S> {
    /// Sends one sign-in request and moves the stage; a request that never
    /// left leaves the stage as it was.
    fn send_oauth(
        &mut self,
        purpose: BotsPurpose,
        json: impl FnOnce(RequestId) -> String,
        stage: impl FnOnce(RequestId, OauthStage) -> OauthStage,
    ) -> Result<RequestId, ConnectSendError> {
        let extra = self.session.request(RequestPurpose::Bots(purpose), None);
        let before = self.session.bots.oauth.clone();
        self.session.bots.oauth = stage(extra, before.clone());
        let sent = self.send_json_request(extra, &json(extra));
        if sent.is_err() {
            self.session.bots.oauth = before;
        }
        sent
    }

    /// `getOauthLinkInfo`. `quiet` for a sign-in TDLib offered. One already
    /// sent off keeps its box until the answer.
    pub fn request_oauth_info(
        &mut self,
        url: SecretCode,
        quiet: bool,
    ) -> Result<RequestId, ConnectSendError> {
        if !self.chats_path_active() || url.0.is_empty() || self.session.bots.oauth.accepting() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let link = url.clone();
        self.send_oauth(
            BotsPurpose::GetOauthLinkInfo,
            move |extra| get_oauth_link_info(extra, &link.0),
            move |request, _| OauthStage::Asking {
                request,
                url,
                quiet,
            },
        )
    }

    /// The emoji tapped where it is asked first.
    pub fn check_oauth_code(&mut self, code: String) -> Result<RequestId, ConnectSendError> {
        let OauthStage::CodeFirst { ask } = &self.session.bots.oauth else {
            return Err(ConnectSendError::InvalidRequest);
        };
        if !self.chats_path_active() || !ask.info.match_codes.contains(&code) {
            return Err(ConnectSendError::InvalidRequest);
        }
        let ask = ask.clone();
        let (url, picked) = (ask.url.clone(), code.clone());
        self.send_oauth(
            BotsPurpose::CheckOauthMatchCode,
            move |extra| check_oauth_request_match_code(extra, &url.0, &picked),
            move |request, _| OauthStage::CheckingCode { request, ask, code },
        )
    }

    /// `acceptOauthRequest`, only from the user's own click.
    pub fn accept_oauth(&mut self, allow_phone: bool) -> Result<RequestId, ConnectSendError> {
        let (OauthStage::Confirm { ask, code } | OauthStage::AskPhone { ask, code }) =
            &self.session.bots.oauth
        else {
            return Err(ConnectSendError::InvalidRequest);
        };
        if !self.chats_path_active() {
            return Err(ConnectSendError::InvalidRequest);
        }
        let (ask, code) = (ask.clone(), code.clone());
        let (sent, sent_code) = (ask.clone(), code.clone());
        self.send_oauth(
            BotsPurpose::AcceptOauthRequest,
            move |extra| {
                let allow_write = sent.info.request_write_access && sent.allow_write;
                accept_oauth_request(extra, &sent.url.0, &sent_code, allow_write, allow_phone)
            },
            move |request, _| OauthStage::Accepting {
                request,
                ask,
                code,
                allow_phone,
            },
        )
    }

    /// The box was closed unanswered: the site is told no.
    pub fn dismiss_oauth(&mut self) {
        if let Some(url) = self.session.bots.oauth.dismiss() {
            // Not sent means offline: the request runs out by itself.
            let _ = self.send_oauth(
                BotsPurpose::DeclineOauthRequest,
                move |extra| decline_oauth_request(extra, &url.0),
                |_, stage| stage,
            );
        }
    }
}

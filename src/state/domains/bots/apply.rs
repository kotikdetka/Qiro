//! Applies TDLib updates and answers for bots: inline queries, callback buttons, commands, games and login URLs.
use crate::lang::{keys, tr};
use crate::state::*;
use crate::telegram::envelope::BotsPayload;

impl Session {
    /// tdesktop `BotMediaPreviews::CanManage`: your own bot with a main
    /// mini app.
    pub fn can_manage_bot_previews(&self, bot_user_id: i64) -> bool {
        self.user(bot_user_id)
            .is_some_and(|user| user.is_bot && user.has_main_web_app && user.can_be_edited)
    }

    /// Whether the bot's profile has a page of previews.
    pub fn has_bot_previews(&self, bot_user_id: i64) -> bool {
        self.can_manage_bot_previews(bot_user_id)
            || matches!(
                self.bots.bot_info.get(&bot_user_id),
                Some(Some(info)) if info.has_media_previews
            )
    }

    fn want_preview_thumbs(&mut self, items: &[BotPreview]) {
        let thumbs: Vec<_> = items
            .iter()
            .filter_map(|item| story_thumbs(&item.content).0.first().copied())
            .collect();
        self.want_profile_thumbs(thumbs);
    }

    /// Says how a change of a bot's previews ended.
    pub(super) fn note_previews_news(&mut self, news: Option<PreviewsNews>) {
        let Some(news) = news else {
            return;
        };
        match news {
            PreviewsNews::Published => {
                self.messages
                    .message_action_note
                    .push(tr(keys::BOT_MEDIA_PREVIEWS_PUBLISHED).to_string());
            }
            PreviewsNews::Updated => {
                self.messages
                    .message_action_note
                    .push(tr(keys::BOT_MEDIA_PREVIEWS_UPDATED).to_string());
            }
            PreviewsNews::NotUploaded => self
                .chats_state
                .chat_action_error
                .push(tr(keys::BOT_MEDIA_PREVIEWS_UPLOAD_FAILED).to_string()),
            PreviewsNews::NotSaved => self
                .chats_state
                .chat_action_error
                .push(tr(keys::BOT_MEDIA_PREVIEWS_SAVE_FAILED).to_string()),
        }
    }

    /// A bot answered an inline button press on a message of `chat_id`.
    pub(crate) fn note_callback_answer(
        &mut self,
        chat_id: Option<ChatId>,
        answer: crate::telegram::envelope::CallbackQueryAnswer,
    ) {
        self.bots.callback_answers.push_back(CallbackAnswer {
            answer,
            chat: chat_id,
        });
    }

    /// Applies one bots payload; called by
    /// [`Session::apply_payload`].
    pub(crate) fn apply_bots_payload(
        &mut self,
        payload: BotsPayload,
        pending: Option<&PendingRequest>,
        extra: Option<RequestId>,
        seq: u64,
    ) {
        match payload {
            BotsPayload::UpdateChatReplyMarkup {
                chat_id,
                message_id,
                reply_markup,
            } => self.set_chat_reply_keyboard(chat_id, message_id, reply_markup),
            // Bots slice: `inlineQueryResults` — the `getInlineQueryResults`
            // answer (schema 1.8.67, line 7716). A first page replaces the
            // slot; a later page appends, deduped by result id, keeping
            // the new page's id/offset.
            // The first page is matched to the slot by the `RequestId` its
            // `Loading` stage holds, so an older query's answer is dropped.
            BotsPayload::InlineQueryResults(page) => {
                self.apply_inline_query_results(page, pending, extra, seq)
            }
            BotsPayload::BotCommands {
                bot_user_id,
                commands,
            } => {
                // Phase 3.3: `getCommands` response — cache the global-scope
                // commands for the bot. Only answers to our own fetch are
                // cached (matched by `@extra`); a user session gets an
                // `error` instead of `botCommands` (schema: "for bots
                // only"), recorded as an empty set by the `Error` arm.
                if pending.map(|p| p.purpose) == Some(RequestPurpose::GetCommands) {
                    self.bots.bot_commands.insert(bot_user_id.0, commands);
                }
            }
            BotsPayload::CallbackQueryAnswer(answer) => {
                // `getCallbackQueryAnswer` response: only answers to our own
                // inline-button presses are surfaced (matched by `@extra`).
                if matches!(
                    pending.map(|p| p.purpose),
                    Some(
                        RequestPurpose::GetCallbackQueryAnswer
                            | RequestPurpose::GetCallbackQueryAnswerWithPassword
                            | RequestPurpose::GetCallbackQueryAnswerGame
                    )
                ) {
                    self.note_callback_answer(pending.and_then(|p| p.chat_id), answer);
                }
            }
            BotsPayload::GameHighScores(scores) => {
                // Slice bots-games: `getGameHighScores` answer to our own
                // Scores press (matched by `@extra`). The message id rides
                // `around_message_id` (`request_for_message`); the panel
                // flips from its loading row to the rows.
                if pending.map(|p| p.purpose) == Some(RequestPurpose::GetGameHighScores)
                    && let Some(pending) = pending
                    && let (Some(chat_id), Some(message_id)) =
                        (pending.chat_id, pending.around_message_id())
                {
                    // Guard: a panel the user closed while the answer was in
                    // flight must stay closed, and only the request the
                    // panel waits for fills it.
                    if let Some(panel) = self.bots.game_scores.get_mut(&(chat_id.0, message_id.0)) {
                        panel.answered(Some(pending.id), scores);
                    }
                }
            }
            payload @ (BotsPayload::WebAppInfo { .. }
            | BotsPayload::WebAppUrl { .. }
            | BotsPayload::MainWebApp { .. }
            | BotsPayload::FoundWebApp(_)
            | BotsPayload::AttachmentMenuBot(_)
            | BotsPayload::UpdateAttachmentMenuBots(_)
            | BotsPayload::UpdateWebAppMessageSent { .. }
            | BotsPayload::CustomRequestResult { .. }) => {
                self.apply_web_app_payload(payload, pending);
            }
            payload @ (BotsPayload::WidgetQueryAnswer { .. }
            | BotsPayload::WidgetPublicData { .. }) => {
                self.apply_widget_answer(payload, pending);
            }
            BotsPayload::LoginUrlInfo(info) => {
                // B1: `getLoginUrlInfo` response to our own login-button
                // press (matched by `@extra`).
                if pending.map(|p| p.purpose) == Some(RequestPurpose::GetLoginUrlInfo) {
                    self.bots.login_url.answer(pending.map(|p| p.id), info);
                }
            }
            BotsPayload::OauthLinkInfo(info) => {
                self.bots.oauth.info_landed(pending.map(|p| p.id), info);
            }
            BotsPayload::UpdateNewOauthRequest { url } => self.bots.oauth_offer = Some(url),
            BotsPayload::MediaPreviews {
                previews,
                languages,
                files,
            } => {
                self.remember_files(&files);
                let items: Vec<_> = previews.into_iter().filter_map(BotPreview::new).collect();
                self.want_preview_thumbs(&items);
                if let (Some(pending), Some(open)) = (pending, self.bots.previews.open.as_mut()) {
                    open.landed(pending.id, items, languages);
                }
            }
            BotsPayload::MediaPreview { preview, files } => {
                self.remember_files(&files);
                let item = BotPreview::new(preview);
                self.want_preview_thumbs(item.as_slice());
                let news = pending.and_then(|pending| {
                    self.bots.previews.open.as_mut()?.uploaded(pending.id, item)
                });
                self.note_previews_news(news);
            }
        }
    }
}

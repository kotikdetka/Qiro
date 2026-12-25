//! Joining a chat whose requests a guard bot checks: the bot's mini app
//! opens for the request, and Telegram tells the decision later
//! (`updateChatJoinResult`). Steps wait here for the window that shows them.

use crate::ids::ChatId;

/// What became of a join request (`ChatJoinRequestResult`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinRequestResult {
    Approved,
    Declined,
    /// The guard bot passed it on: the admins decide.
    Queued,
}

/// One step for a window to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinStep {
    /// The guard bot's mini app opens for the request `query_id`.
    OpenGuard {
        bot_user_id: i64,
        query_id: i64,
        chat_id: Option<ChatId>,
    },
    /// Telegram decided on the request `query_id`.
    Decided {
        query_id: i64,
        chat_id: Option<ChatId>,
        result: JoinRequestResult,
    },
    /// `joinChat` answered without a guard bot.
    Told {
        chat_id: ChatId,
        result: JoinRequestResult,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JoinSteps {
    /// Requests a guard bot checks, with the chat when it is known: a
    /// decision on a request not listed here was asked on another device.
    guarded: Vec<(i64, Option<ChatId>)>,
    steps: Vec<JoinStep>,
}

impl JoinSteps {
    pub fn guard(&mut self, bot_user_id: i64, query_id: i64, chat_id: Option<ChatId>) {
        self.guarded.retain(|(query, _)| *query != query_id);
        self.guarded.push((query_id, chat_id));
        self.steps.push(JoinStep::OpenGuard {
            bot_user_id,
            query_id,
            chat_id,
        });
    }

    /// `chat` is the update's own, known only for an approved request.
    /// Every result ends the bot's check, so a request is decided once.
    pub fn decide(&mut self, query_id: i64, chat: Option<ChatId>, result: JoinRequestResult) {
        let Some(at) = self
            .guarded
            .iter()
            .position(|(query, _)| *query == query_id)
        else {
            return;
        };
        let (_, asked_for) = self.guarded.remove(at);
        self.steps.push(JoinStep::Decided {
            query_id,
            chat_id: chat.or(asked_for),
            result,
        });
    }

    pub fn tell(&mut self, chat_id: ChatId, result: JoinRequestResult) {
        self.steps.push(JoinStep::Told { chat_id, result });
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn take(&mut self) -> Vec<JoinStep> {
        std::mem::take(&mut self.steps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guarded_request_is_decided_once_and_strangers_are_ignored() {
        let mut joins = JoinSteps::default();
        joins.decide(9, None, JoinRequestResult::Approved);
        assert!(joins.is_empty(), "asked on another device");
        joins.guard(42, 7, Some(ChatId(5)));
        joins.decide(7, None, JoinRequestResult::Declined);
        joins.decide(7, None, JoinRequestResult::Declined);
        assert_eq!(
            joins.take(),
            vec![
                JoinStep::OpenGuard {
                    bot_user_id: 42,
                    query_id: 7,
                    chat_id: Some(ChatId(5)),
                },
                JoinStep::Decided {
                    query_id: 7,
                    chat_id: Some(ChatId(5)),
                    result: JoinRequestResult::Declined,
                },
            ]
        );
        assert!(joins.is_empty());
    }
}

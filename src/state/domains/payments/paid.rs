//! Star reactions: what TDLib settled.
use crate::state::{PaymentsPurpose, PendingRequest, RequestPurpose, Session};

impl Session {
    /// `ok` for a commit or an Undo: those Stars are settled with TDLib.
    pub(crate) fn apply_paid_reaction_ok(&mut self, pending: Option<&PendingRequest>) {
        if let Some(p) = pending
            && matches!(
                p.purpose,
                RequestPurpose::Payments(
                    PaymentsPurpose::CommitPaidReaction { .. }
                        | PaymentsPurpose::RemovePendingPaidReaction { .. }
                )
            )
        {
            self.payments.paid.settled(p.id);
        }
    }
}

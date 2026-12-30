use serde::Serialize;

use crate::{
    permissions::approvals::Proposal,
    persistence::{activity::ActivityEntry, conversations::Message},
};

/// Notifications for every open window. Windows never hold the only copy of any state: they can
/// always rebuild it from [`crate::engine::Engine`], so a missed event is not a lost message.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum UiEvent {
    /// `dropped` counts earlier messages that didn't fit in the model's context window.
    RunStarted {
        conversation_id: String,
        message: Message,
        dropped: usize,
    },
    Phase {
        conversation_id: String,
        message_id: String,
        phase: Phase,
    },
    Delta {
        conversation_id: String,
        message_id: String,
        offset: usize,
        text: String,
    },
    Step {
        conversation_id: String,
        message_id: String,
        step: ActivityEntry,
    },
    ApprovalRequested {
        proposal: Proposal,
    },
    ApprovalResolved {
        id: String,
    },
    RunFinished {
        conversation_id: String,
        message: Message,
    },
    ConversationsChanged,
    ContextChanged,
    SettingsChanged,
    DataChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Connecting,
    Thinking,
    Writing,
    UsingTool,
    WaitingForApproval,
}

pub trait EventSink: Send + Sync + 'static {
    fn emit(&self, event: UiEvent);
}

use sidekick_core::events::{EventSink, UiEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::desktop::Desktop;

pub const ENGINE: &str = "engine";
/// A sentence to show briefly, for things that didn't start from a command.
pub const NOTICE: &str = "notice";
/// The main window has somewhere to go; it asks for the route.
pub const NAVIGATE: &str = "navigate";
pub const LAUNCHER_OPENED: &str = "launcher-opened";
pub const LAUNCHER_HIDDEN: &str = "launcher-hidden";
/// Where an update stands.
pub const UPDATE: &str = "update";

/// The launcher should show this conversation, because it needs an answer.
pub const SHOW_CONVERSATION: &str = "show-conversation";

pub struct Events(pub AppHandle);

impl EventSink for Events {
    fn emit(&self, event: UiEvent) {
        let _ = self.0.emit(ENGINE, &event);
        if let UiEvent::ApprovalRequested { proposal } = event {
            let app = self.0.clone();
            tauri::async_runtime::spawn(async move {
                app.state::<Desktop>().windows.surface_approval(&proposal.conversation_id);
            });
        }
    }
}

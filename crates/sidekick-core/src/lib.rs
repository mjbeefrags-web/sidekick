//! Sidekick's privileged core.
//!
//! Everything that touches the system, the network or stored data lives here, behind typed
//! functions, and has no dependency on Tauri. The desktop shell adapts [`engine::Engine`] to IPC
//! commands and nothing more, which keeps the security-relevant code directly testable.

pub mod agent;
pub mod ai;
pub mod context;
pub mod engine;
pub mod error;
pub mod events;
pub mod permissions;
pub mod persistence;
pub mod platform;
pub mod secret;
pub mod settings;
pub mod tools;

pub use error::{CoreError, Result};

/// Milliseconds since the Unix epoch. All stored timestamps use this.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or_default()
}

/// Time-ordered identifier for rows and runs.
pub fn new_id() -> String {
    uuid::Uuid::now_v7().simple().to_string()
}

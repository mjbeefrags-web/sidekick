use serde::{Serialize, Serializer, ser::SerializeStruct};

pub type Result<T, E = CoreError> = std::result::Result<T, E>;

/// Errors that reach the interface. `code` is stable and `message` is written for the user:
/// it says what happened and what to do, and never contains secrets or file contents.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{message}")]
pub struct CoreError {
    pub code: &'static str,
    pub message: String,
}

impl CoreError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid_input", message)
    }
    pub fn not_found(what: &str) -> Self {
        Self::new("not_found", format!("{what} no longer exists."))
    }
    pub fn denied(message: impl Into<String>) -> Self {
        Self::new("not_permitted", message)
    }
    pub fn system(message: impl Into<String>) -> Self {
        Self::new("system", message)
    }
}

impl Serialize for CoreError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("CoreError", 2)?;
        st.serialize_field("code", self.code)?;
        st.serialize_field("message", &self.message)?;
        st.end()
    }
}

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        // SQLite messages can quote values, so only the kind is logged.
        tracing::error!(code = ?e.sqlite_error_code(), "database error");
        Self::new("storage", "Sidekick couldn't read or write its local database.")
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        tracing::error!(line = e.line(), column = e.column(), category = ?e.classify(), "json error");
        Self::new("storage", "Stored data wasn't in the expected format.")
    }
}

#[cfg(windows)]
impl From<windows::core::Error> for CoreError {
    fn from(e: windows::core::Error) -> Self {
        tracing::warn!(hresult = format!("{:#010x}", e.code().0), "windows error");
        Self::system(format!("Windows reported a problem ({:#010x}).", e.code().0))
    }
}

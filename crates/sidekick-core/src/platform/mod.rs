//! What the core needs from the operating system. [`Platform`] is implemented for Windows here
//! and by a fake in tests.

pub mod capture;
pub mod credentials;
pub mod recognise;
pub mod status;
pub mod windows;

use std::path::Path;

use async_trait::async_trait;
use serde::Serialize;
use url::Url;

use crate::{Result, context::Image, secret::Secret};
pub use status::SystemStatus;
pub use windows::final_path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInfo {
    pub title: String,
    pub app: String,
}

pub struct Captured {
    pub label: String,
    /// Scaled to a size models accept.
    pub image: Image,
    /// Text recognised on this PC from the full-size picture. Empty if there was none.
    pub text: String,
}

pub enum Clipboard {
    Text(String),
    Image(Image),
    Empty,
}

pub struct PdfText {
    pub text: String,
    pub read: u32,
    pub total: u32,
}

#[async_trait]
pub trait Platform: Send + Sync + 'static {
    /// The window that was in front before Sidekick was summoned.
    fn active_window(&self) -> Result<WindowInfo>;
    /// Captures that window once.
    async fn capture_active_window(&self) -> Result<Captured>;
    /// Opens the Windows capture picker. `None` if the user closes it.
    async fn pick_and_capture(&self) -> Result<Option<Captured>>;
    /// Recognises text on this PC. Empty if there is none.
    async fn image_text(&self, bytes: Vec<u8>) -> Result<String>;
    async fn pdf_text(&self, bytes: Vec<u8>) -> Result<PdfText>;
    async fn system_status(&self) -> Result<SystemStatus>;
    fn read_clipboard(&self) -> Result<Clipboard>;
    fn write_clipboard(&self, text: &str) -> Result<()>;
    fn open_url(&self, url: &Url) -> Result<()>;
    fn open_file(&self, path: &Path) -> Result<()>;
    fn load_key(&self) -> Result<Option<Secret>>;
    fn save_key(&self, key: &Secret) -> Result<()>;
    fn delete_key(&self) -> Result<()>;
}

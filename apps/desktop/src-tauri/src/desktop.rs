use std::{path::PathBuf, sync::Arc};

use sidekick_core::{engine::Engine, platform::windows::WindowsPlatform};

use crate::windows::Windows;

/// Everything commands can reach.
pub struct Desktop {
    pub engine: Arc<Engine>,
    pub platform: Arc<WindowsPlatform>,
    pub windows: Arc<Windows>,
    pub data_dir: PathBuf,
    /// Running from a folder given with `--data-dir`.
    pub separate: bool,
}

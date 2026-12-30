use std::{path::Path, sync::Mutex};

use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::EnvFilter;

pub const LOG_FOLDER: &str = "logs";

/// Writes technical events to a file on this PC. Messages, attachments, file names and keys are
/// never logged, so a log can be shared when asking for help.
pub fn start(data_dir: &Path) {
    let file = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("sidekick")
        .filename_suffix("log")
        .max_log_files(5)
        .build(data_dir.join(LOG_FOLDER));
    let Ok(file) = file else { return };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new("warn,sidekick=info,sidekick_core=info"))
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .try_init();
    std::panic::set_hook(Box::new(|info| {
        // The payload can quote data, so only the place is recorded.
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        tracing::error!(place, "unexpected failure");
    }));
}

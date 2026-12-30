//! Looks for a newer version on the project's GitHub releases and installs it when the user asks.
//! The check sends nothing about the user, and only an installer signed with the project's key,
//! whose public half is in `tauri.conf.json`, is ever run.

use std::{sync::Mutex, time::Duration};

use serde::Serialize;
use sidekick_core::{CoreError, Result};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::{desktop::Desktop, events::UPDATE};

const FIRST_CHECK: Duration = Duration::from_secs(20);
const BETWEEN_CHECKS: Duration = Duration::from_secs(6 * 60 * 60);
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    #[default]
    Unknown,
    Checking,
    Current,
    Available {
        version: String,
        notes: String,
    },
    /// `percent` is missing while the size isn't known.
    Downloading {
        percent: Option<u8>,
    },
    Installing,
}

#[derive(Default)]
pub struct Updates {
    status: Mutex<Status>,
    found: Mutex<Option<Update>>,
}

impl Updates {
    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
}

fn set(app: &AppHandle, status: Status) {
    *app.state::<Updates>().status.lock().unwrap() = status.clone();
    let _ = app.emit(UPDATE, status);
}

fn sentence(e: &Error) -> &'static str {
    match e {
        Error::Reqwest(_) | Error::Network(_) => "The update server can't be reached. Check your connection and try again.",
        Error::ReleaseNotFound => "There's no published version to compare with yet.",
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) => {
            "The download isn't signed by Sidekick's publisher, so it wasn't installed."
        }
        _ => "The update didn't work. Nothing was changed.",
    }
}

fn failed(step: &'static str, e: &Error) -> CoreError {
    tracing::warn!(step, error = %e, "update failed");
    CoreError::new("update_failed", sentence(e))
}

pub async fn check(app: &AppHandle) -> Result<()> {
    if app.state::<Desktop>().separate {
        return Err(CoreError::invalid("A copy running from its own data folder isn't updated. Update the installed one."));
    }
    let before = app.state::<Updates>().status();
    if matches!(before, Status::Checking | Status::Downloading { .. } | Status::Installing) {
        return Ok(());
    }
    set(app, Status::Checking);
    let handle = app.clone();
    let look = async {
        app.updater_builder()
            .timeout(CHECK_TIMEOUT)
            .on_before_exit(move || {
                let desktop = handle.state::<Desktop>();
                desktop.engine.stop_all();
                desktop.windows.save_main_bounds();
            })
            .build()?
            .check()
            .await
    };
    match look.await {
        Ok(Some(mut update)) => {
            // The limit was for the check. A large download on a slow line is fine.
            update.timeout = None;
            tracing::info!(version = %update.version, "update found");
            let status = Status::Available { version: update.version.clone(), notes: update.body.clone().unwrap_or_default() };
            *app.state::<Updates>().found.lock().unwrap() = Some(update);
            set(app, status);
            Ok(())
        }
        Ok(None) => {
            set(app, Status::Current);
            Ok(())
        }
        Err(e) => {
            set(app, before);
            Err(failed("check", &e))
        }
    }
}

/// Downloads, checks the signature, then closes Sidekick, installs and opens it again. Only returns
/// if something went wrong.
pub async fn install(app: &AppHandle) -> Result<()> {
    let found = app.state::<Updates>().found.lock().unwrap().take();
    let Some(update) = found else { return Err(CoreError::invalid("There's no update to install.")) };
    let available = app.state::<Updates>().status();
    set(app, Status::Downloading { percent: None });
    let (mut done, mut shown) = (0u64, None);
    let downloaded = update
        .download(
            |chunk, total| {
                done += chunk as u64;
                let percent = total.filter(|t| *t > 0).map(|t| (done * 100 / t).min(100) as u8);
                if percent != shown {
                    shown = percent;
                    set(app, Status::Downloading { percent });
                }
            },
            || {},
        )
        .await;
    let result = downloaded.and_then(|bytes| {
        set(app, Status::Installing);
        update.install(bytes)
    });
    // Still here, so it didn't install. Offer it again.
    let e = result.err().unwrap_or(Error::ReleaseNotFound);
    *app.state::<Updates>().found.lock().unwrap() = Some(update);
    set(app, available);
    Err(failed("install", &e))
}

/// Checks by itself from time to time, unless the user turned that off.
pub fn watch(app: &AppHandle) {
    if cfg!(debug_assertions) || app.state::<Desktop>().separate {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            if app.state::<Desktop>().engine.settings().is_ok_and(|s| s.check_for_updates) {
                let _ = check(&app).await;
            }
            tokio::time::sleep(BETWEEN_CHECKS).await;
        }
    });
}

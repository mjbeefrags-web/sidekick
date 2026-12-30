//! The global shortcut. Windows gives each combination to one app, so registering can fail. When
//! it does, the user is told and chooses; Sidekick never picks another one silently.

use std::sync::Mutex;

use serde::Serialize;
use sidekick_core::{CoreError, Result};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::desktop::Desktop;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub shortcut: String,
    pub active: bool,
    pub problem: Option<String>,
}

#[derive(Default)]
pub struct Current(pub Mutex<Status>);

fn parse(text: &str) -> Result<Shortcut> {
    let shortcut: Shortcut = text.parse().map_err(|_| CoreError::invalid("That key combination can't be used as a shortcut."))?;
    if !shortcut.mods.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER) {
        return Err(CoreError::invalid("Include Ctrl, Alt or the Windows key, so normal typing still works."));
    }
    Ok(shortcut)
}

fn register(app: &AppHandle, text: &str) -> Result<()> {
    let shortcut = parse(text)?;
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                app.state::<Desktop>().windows.toggle_launcher();
            }
        })
        .map_err(|_| {
            CoreError::new("shortcut_taken", format!("Another app is already using {text}. Choose a different shortcut."))
        })
}

pub fn register_at_start(app: &AppHandle, text: &str) {
    let problem = register(app, text).err().map(|e| e.message);
    if problem.is_some() {
        tracing::warn!("the shortcut couldn't be registered");
    }
    *app.state::<Current>().0.lock().unwrap() = Status { shortcut: text.into(), active: problem.is_none(), problem };
}

/// Takes the new shortcut before giving up the old one, so a failure changes nothing.
pub fn change(app: &AppHandle, text: &str) -> Result<Status> {
    let current = app.state::<Current>();
    let mut current = current.0.lock().unwrap();
    let new = parse(text)?;
    let old = parse(&current.shortcut).ok().filter(|_| current.active);
    if old != Some(new) {
        register(app, text)?;
        if let Some(old) = old {
            let _ = app.global_shortcut().unregister(old);
        }
    }
    *current = Status { shortcut: text.into(), active: true, problem: None };
    Ok(current.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_need_a_real_modifier() {
        for good in ["Alt+Shift+Space", "Ctrl+Alt+Space", "Ctrl+Alt+Shift+Space", "Super+J", "Ctrl+Shift+KeyK"] {
            assert!(parse(good).is_ok(), "{good}");
        }
        for bad in ["A", "Shift+A", "", "Ctrl+", "Ctrl+Nope", "Ctrl+A+B"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}

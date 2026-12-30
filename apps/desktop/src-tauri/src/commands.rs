//! Everything the interface can ask for. Each window's capability file lists which of these it may
//! call; anything else is refused by Tauri before it gets here.
//!
//! The interface never supplies a file path, a tool call or an approval's contents. It names
//! things by id and the core looks them up.

use rfd::AsyncFileDialog;
use serde::Serialize;
use sidekick_core::{
    CoreError, Result,
    ai::ModelInfo,
    context::{ContextContents, ContextPreview},
    engine::{Agreed, SendInput, Target},
    events::UiEvent,
    permissions::{
        Policy,
        approvals::{Decision, Proposal},
    },
    persistence::{
        activity::ActivityEntry,
        conversations::{Conversation, ConversationSummary},
        library::{Folder, Memory, Note},
    },
    platform::Platform,
    settings::{ProviderKind, Settings},
    tools::{ToolInfo, ToolName, check_url},
};
use tauri::{AppHandle, State, WebviewWindow, ipc::Invoke};
use tauri_plugin_autostart::ManagerExt;

use crate::{desktop::Desktop, logging::LOG_FOLDER, shortcut, updates, windows::Route};

type App<'a> = State<'a, Desktop>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    name: String,
    version: String,
    data_dir: String,
    /// Running from a folder given with `--data-dir`.
    separate: bool,
    last_open_ms: Option<u32>,
    /// The database was damaged and a backup, or nothing, took its place.
    recovered: bool,
}

/// What a window needs to draw itself, in one round trip.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    app: AppInfo,
    settings: Settings,
    shortcut: shortcut::Status,
    has_key: bool,
    running: Vec<String>,
    approvals: Vec<Proposal>,
    context: Vec<ContextPreview>,
    /// How many saved memories would go along with a message.
    memories: usize,
    update: updates::Status,
}

#[tauri::command]
async fn get_snapshot(
    app: AppHandle,
    d: App<'_>,
    current: State<'_, shortcut::Current>,
    u: State<'_, updates::Updates>,
) -> Result<Snapshot> {
    Ok(Snapshot {
        app: AppInfo {
            name: app.package_info().name.clone(),
            version: app.package_info().version.to_string(),
            data_dir: d.data_dir.display().to_string(),
            separate: d.separate,
            last_open_ms: d.windows.last_open_ms(),
            recovered: d.engine.store().was_recovered(),
        },
        settings: d.engine.settings()?,
        shortcut: current.0.lock().unwrap().clone(),
        has_key: d.engine.has_key(),
        running: d.engine.running(),
        approvals: d.engine.approvals(),
        context: d.engine.tray().list(),
        memories: d.engine.store().memories()?.len(),
        update: u.status(),
    })
}

/// Checks the chosen model. Separate from the snapshot because it may wait for the network.
#[tauri::command]
async fn get_target(d: App<'_>) -> Result<Target> {
    d.engine.target().await
}

// Conversations

#[tauri::command]
async fn list_conversations(d: App<'_>, query: String, limit: u32) -> Result<Vec<ConversationSummary>> {
    d.engine.store().conversations(&query, limit.min(500))
}

#[tauri::command]
async fn get_conversation(d: App<'_>, id: String) -> Result<Conversation> {
    d.engine.conversation(&id)
}

#[tauri::command]
async fn send_message(d: App<'_>, input: SendInput) -> Result<ConversationSummary> {
    d.engine.send(input).await
}

#[tauri::command]
async fn regenerate(d: App<'_>, id: String, agreed: Agreed) -> Result<()> {
    d.engine.regenerate(&id, agreed).await
}

#[tauri::command]
async fn stop_reply(d: App<'_>, id: String) -> Result<()> {
    d.engine.stop(&id);
    Ok(())
}

#[tauri::command]
async fn delete_conversation(d: App<'_>, id: String) -> Result<()> {
    d.engine.delete_conversation(&id)
}

#[tauri::command]
async fn delete_all_conversations(d: App<'_>) -> Result<()> {
    d.engine.delete_all_conversations()
}

// Context

#[tauri::command]
async fn read_context(d: App<'_>, id: String) -> Result<ContextContents> {
    d.engine.tray().contents(&id)
}

#[tauri::command]
async fn remove_context(d: App<'_>, id: String) -> Result<()> {
    d.engine.detach(&id);
    Ok(())
}

#[tauri::command]
async fn attach_text(d: App<'_>, text: String) -> Result<()> {
    d.engine.attach_text(&text).map(drop)
}

#[tauri::command]
async fn attach_clipboard(d: App<'_>) -> Result<()> {
    d.engine.attach_clipboard().await.map(drop)
}

#[tauri::command]
async fn attach_active_window(d: App<'_>) -> Result<()> {
    d.engine.attach_active_window().map(drop)
}

#[tauri::command]
async fn attach_window_capture(d: App<'_>) -> Result<()> {
    d.engine.attach_window_capture().await.map(drop)
}

#[tauri::command]
async fn attach_picked_capture(d: App<'_>) -> Result<()> {
    d.engine.attach_picked_capture().await.map(drop)
}

#[tauri::command]
async fn attach_system_status(d: App<'_>) -> Result<()> {
    d.engine.attach_system_status().await.map(drop)
}

/// Opens the Windows file picker. The page never sees or supplies a path.
#[tauri::command]
async fn attach_file(window: WebviewWindow, d: App<'_>) -> Result<()> {
    let _hold = d.windows.hold();
    let picked = AsyncFileDialog::new().set_title("Attach files").set_parent(&window).pick_files().await;
    for file in picked.unwrap_or_default() {
        d.engine.attach_file(file.path()).await?;
    }
    Ok(())
}

// Approvals

#[tauri::command]
async fn respond_to_approval(d: App<'_>, id: String, fingerprint: String, decision: Decision) -> Result<()> {
    d.engine.respond(&id, &fingerprint, decision)
}

// Things the user does directly

#[tauri::command]
async fn copy_text(d: App<'_>, text: String) -> Result<()> {
    d.platform.write_clipboard(&text)
}

/// Opens a link the user clicked and confirmed.
#[tauri::command]
async fn open_link(d: App<'_>, url: String) -> Result<()> {
    d.platform.open_url(&check_url(&url)?)
}

#[tauri::command]
async fn remember(d: App<'_>, text: String) -> Result<Memory> {
    d.engine.remember(&text)
}

// Windows

#[tauri::command]
async fn open_main(d: App<'_>, route: Option<Route>) -> Result<()> {
    d.windows.open_main(route);
    Ok(())
}

#[tauri::command]
async fn take_route(d: App<'_>) -> Result<Option<Route>> {
    Ok(d.windows.take_route())
}

#[tauri::command]
async fn hide_launcher(d: App<'_>) -> Result<()> {
    d.windows.hide_launcher(true);
    Ok(())
}

#[tauri::command]
async fn resize_launcher(d: App<'_>, height: f64) -> Result<()> {
    d.windows.resize_launcher(height);
    Ok(())
}

#[tauri::command]
async fn launcher_drawn(d: App<'_>) -> Result<()> {
    d.windows.launcher_drawn();
    Ok(())
}

// Settings. Main window only.

#[tauri::command]
async fn save_settings(app: AppHandle, d: App<'_>, settings: Settings) -> Result<Settings> {
    let before = d.engine.settings()?;
    // These have their own commands with their own checks.
    let settings = Settings { shortcut: before.shortcut.clone(), policies: before.policies.clone(), ..settings };
    if settings.launch_at_login != before.launch_at_login {
        if d.separate {
            return Err(CoreError::invalid("A copy running from its own data folder can't start with Windows."));
        }
        let autostart = app.autolaunch();
        let changed = if settings.launch_at_login { autostart.enable() } else { autostart.disable() };
        changed.map_err(|_| CoreError::system("Windows didn't accept that startup setting."))?;
    }
    let saved = d.engine.save_settings(settings)?;
    if saved.theme != before.theme {
        d.windows.set_theme(saved.theme);
    }
    Ok(saved)
}

#[tauri::command]
async fn set_shortcut(app: AppHandle, d: App<'_>, shortcut: String) -> Result<shortcut::Status> {
    let status = shortcut::change(&app, &shortcut)?;
    d.engine.save_settings(Settings { shortcut, ..d.engine.settings()? })?;
    Ok(status)
}

#[tauri::command]
async fn list_models(d: App<'_>, provider: ProviderKind) -> Result<Vec<ModelInfo>> {
    d.engine.models(provider).await
}

#[tauri::command]
async fn save_api_key(d: App<'_>, key: String) -> Result<()> {
    d.engine.save_key(&key)
}

#[tauri::command]
async fn delete_api_key(d: App<'_>) -> Result<()> {
    d.engine.delete_key()
}

#[tauri::command]
async fn list_tools(d: App<'_>) -> Result<Vec<ToolInfo>> {
    d.engine.tools()
}

#[tauri::command]
async fn set_tool_policy(d: App<'_>, tool: ToolName, policy: Policy) -> Result<()> {
    d.engine.set_policy(tool, policy)
}

#[tauri::command]
async fn list_folders(d: App<'_>) -> Result<Vec<Folder>> {
    d.engine.store().folders()
}

/// Opens the Windows folder picker. Choosing a folder there is the approval.
#[tauri::command]
async fn approve_folder(window: WebviewWindow, d: App<'_>) -> Result<Option<Folder>> {
    let picked = AsyncFileDialog::new().set_title("Choose a folder Sidekick may search").set_parent(&window).pick_folder().await;
    picked.map(|f| d.engine.approve_folder(f.path())).transpose()
}

#[tauri::command]
async fn remove_folder(d: App<'_>, id: String) -> Result<()> {
    d.engine.remove_folder(&id)
}

#[tauri::command]
async fn list_activity(d: App<'_>) -> Result<Vec<ActivityEntry>> {
    d.engine.store().activity(500)
}

#[tauri::command]
async fn clear_activity(d: App<'_>) -> Result<()> {
    d.engine.store().clear_activity()?;
    d.engine.emit(UiEvent::DataChanged);
    Ok(())
}

#[tauri::command]
async fn list_memories(d: App<'_>) -> Result<Vec<Memory>> {
    d.engine.store().memories()
}

#[tauri::command]
async fn update_memory(d: App<'_>, id: String, content: String) -> Result<()> {
    d.engine.store().update_memory(&id, &content)?;
    d.engine.emit(UiEvent::DataChanged);
    Ok(())
}

#[tauri::command]
async fn delete_memory(d: App<'_>, id: String) -> Result<()> {
    d.engine.store().delete_memory(&id)?;
    d.engine.emit(UiEvent::DataChanged);
    Ok(())
}

#[tauri::command]
async fn list_notes(d: App<'_>) -> Result<Vec<Note>> {
    d.engine.store().notes()
}

#[tauri::command]
async fn delete_note(d: App<'_>, id: String) -> Result<()> {
    d.engine.store().delete_note(&id)?;
    d.engine.emit(UiEvent::DataChanged);
    Ok(())
}

#[tauri::command]
async fn erase_everything(app: AppHandle, d: App<'_>) -> Result<()> {
    if !d.separate {
        let _ = app.autolaunch().disable();
    }
    let erased = d.engine.erase_everything();
    let settings = d.engine.settings()?;
    d.windows.set_theme(settings.theme);
    let _ = shortcut::change(&app, &settings.shortcut);
    erased
}

#[tauri::command]
async fn open_logs(d: App<'_>) -> Result<()> {
    d.platform.open_file(&d.data_dir.join(LOG_FOLDER))
}

#[tauri::command]
async fn check_for_updates(app: AppHandle) -> Result<()> {
    updates::check(&app).await
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<()> {
    updates::install(&app).await
}

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        get_snapshot,
        get_target,
        list_conversations,
        get_conversation,
        send_message,
        regenerate,
        stop_reply,
        delete_conversation,
        delete_all_conversations,
        read_context,
        remove_context,
        attach_text,
        attach_clipboard,
        attach_active_window,
        attach_window_capture,
        attach_picked_capture,
        attach_system_status,
        attach_file,
        respond_to_approval,
        copy_text,
        open_link,
        remember,
        open_main,
        take_route,
        hide_launcher,
        resize_launcher,
        launcher_drawn,
        save_settings,
        set_shortcut,
        list_models,
        save_api_key,
        delete_api_key,
        list_tools,
        set_tool_policy,
        list_folders,
        approve_folder,
        remove_folder,
        list_activity,
        clear_activity,
        list_memories,
        update_memory,
        delete_memory,
        list_notes,
        delete_note,
        erase_everything,
        open_logs,
        check_for_updates,
        install_update,
    ]
}

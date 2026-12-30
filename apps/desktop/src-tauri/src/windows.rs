//! The two windows and how they appear, focus and hide.

use std::{
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU32, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use ::windows::Win32::{
    Foundation::{COLORREF, HWND},
    Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
    },
    UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, SW_SHOWNOACTIVATE, SetForegroundWindow, SetWindowDisplayAffinity,
        ShowWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    },
};
use serde::{Deserialize, Serialize};
use sidekick_core::{platform::windows::Shell, settings};
use tauri::{
    AppHandle, DragDropEvent, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Theme, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Window, WindowEvent, webview::NewWindowResponse, window::Color,
};

use crate::{
    desktop::Desktop,
    events::{LAUNCHER_HIDDEN, LAUNCHER_OPENED, NAVIGATE, NOTICE, SHOW_CONVERSATION},
};

pub const LAUNCHER: &str = "launcher";
pub const MAIN: &str = "main";

const LAUNCHER_WIDTH: f64 = 720.0;
const LAUNCHER_HEIGHT: f64 = 420.0;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum View {
    Conversation,
    Settings,
    Activity,
    Memory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Route {
    pub view: View,
    pub id: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}

pub struct Windows {
    app: AppHandle,
    data_dir: PathBuf,
    theme: Mutex<Option<Theme>>,
    route: Mutex<Option<Route>>,
    /// Keeps the launcher open while a system dialog or picker has the focus.
    holds: AtomicUsize,
    opening: Mutex<Option<Instant>>,
    last_open_ms: AtomicU32,
}

/// Keeps the launcher open for as long as it lives.
pub struct Hold<'a>(&'a Windows);

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        self.0.holds.fetch_sub(1, Ordering::Relaxed);
    }
}

fn hwnd(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok()
}

/// The window in front, unless it's ours.
fn other_app_in_front() -> Option<isize> {
    let mut pid = 0;
    // SAFETY: both calls accept any handle and only write to `pid`.
    let front = unsafe {
        let front = GetForegroundWindow();
        GetWindowThreadProcessId(front, Some(&mut pid));
        front
    };
    (!front.is_invalid() && pid != std::process::id()).then_some(front.0 as isize)
}

impl Windows {
    pub fn new(app: AppHandle, data_dir: &Path) -> Self {
        Self {
            app,
            data_dir: data_dir.to_owned(),
            theme: Mutex::default(),
            route: Mutex::default(),
            holds: AtomicUsize::new(0),
            opening: Mutex::default(),
            last_open_ms: AtomicU32::new(0),
        }
    }

    fn get(&self, label: &str) -> Option<WebviewWindow> {
        self.app.get_webview_window(label)
    }

    fn builder(&self, label: &'static str) -> WebviewWindowBuilder<'_, tauri::Wry, AppHandle> {
        WebviewWindowBuilder::new(&self.app, label, WebviewUrl::App("index.html".into()))
            .title(self.app.package_info().name.clone())
            .visible(false)
            .theme(*self.theme.lock().unwrap())
            .data_directory(self.data_dir.join("webview"))
            .general_autofill_enabled(false)
            .browser_accelerator_keys(cfg!(debug_assertions))
            // The interface is one page. Links open in the browser through a command.
            .on_navigation(|url| {
                matches!((url.scheme(), url.host_str()), ("http" | "https", Some("tauri.localhost")) | ("tauri", _))
                    || (cfg!(debug_assertions) && url.host_str() == Some("localhost"))
            })
            .on_new_window(|_, _| NewWindowResponse::Deny)
    }

    // Appearance

    pub fn set_theme(&self, theme: settings::Theme) {
        let theme = match theme {
            settings::Theme::System => None,
            settings::Theme::Light => Some(Theme::Light),
            settings::Theme::Dark => Some(Theme::Dark),
        };
        *self.theme.lock().unwrap() = theme;
        for window in self.app.webview_windows().values() {
            let _ = window.set_theme(theme);
            self.paint(window);
        }
    }

    /// Matches the parts Windows draws to the page, so there's no white flash and no seam under
    /// the title bar. The colours are the `surface` and `line` tokens in `theme.css`.
    fn paint(&self, window: &WebviewWindow) {
        let dark = window.theme().is_ok_and(|t| t == Theme::Dark);
        let (surface, line) = if dark { ((32, 34, 39), (54, 58, 66)) } else { ((246, 247, 249), (221, 224, 230)) };
        let _ = window.set_background_color(Some(Color(surface.0, surface.1, surface.2, 255)));
        let Some(hwnd) = hwnd(window) else { return };
        let colour = |(r, g, b): (u8, u8, u8)| COLORREF(u32::from_le_bytes([r, g, b, 0]));
        let set = |attribute, value: COLORREF| {
            // SAFETY: the pointer and size describe a live COLORREF. Windows 10 ignores these.
            let _ = unsafe { DwmSetWindowAttribute(hwnd, attribute, (&raw const value).cast(), size_of::<COLORREF>() as u32) };
        };
        set(DWMWA_CAPTION_COLOR, colour(surface));
        set(DWMWA_BORDER_COLOR, colour(line));
    }

    // Launcher

    pub fn create_launcher(&self) -> tauri::Result<()> {
        let window = self
            .builder(LAUNCHER)
            .inner_size(LAUNCHER_WIDTH, LAUNCHER_HEIGHT)
            .decorations(false)
            .shadow(true)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .focused(false)
            .build()?;
        if let Some(hwnd) = hwnd(&window) {
            let corner = DWMWCP_ROUND;
            // SAFETY: the pointer and size describe a live value of the expected type.
            let _ = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    (&raw const corner).cast(),
                    size_of_val(&corner) as u32,
                )
            };
        }
        self.paint(&window);
        Ok(())
    }

    pub fn toggle_launcher(&self) {
        let open = self.get(LAUNCHER).is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false));
        if open { self.hide_launcher(true) } else { self.open_launcher(true) }
    }

    /// Shows the launcher on the screen the pointer is on.
    pub fn open_launcher(&self, focus: bool) {
        let Some(window) = self.get(LAUNCHER) else { return };
        let front = other_app_in_front();
        if let Some(front) = front {
            self.app.state::<Desktop>().platform.remember_active_window(front);
        }
        if !window.is_visible().unwrap_or(false) {
            *self.opening.lock().unwrap() = Some(Instant::now());
            self.place_launcher(&window);
        }
        if focus {
            let _ = window.show();
            let _ = window.set_focus();
        } else if let Some(hwnd) = hwnd(&window) {
            let handle = hwnd.0 as isize;
            let _ = self.app.run_on_main_thread(move || {
                // SAFETY: Windows checks the handle.
                let _ = unsafe { ShowWindow(HWND(handle as *mut _), SW_SHOWNOACTIVATE) };
            });
        }
        let _ = self.app.emit(LAUNCHER_OPENED, ());
    }

    fn place_launcher(&self, window: &WebviewWindow) {
        let monitor = self
            .app
            .cursor_position()
            .ok()
            .and_then(|p| self.app.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(|| self.app.primary_monitor().ok().flatten());
        let Some(monitor) = monitor else { return };
        let area = monitor.work_area();
        let width = LAUNCHER_WIDTH * monitor.scale_factor();
        let x = f64::from(area.position.x) + (f64::from(area.size.width) - width) / 2.0;
        let y = f64::from(area.position.y) + f64::from(area.size.height) * 0.18;
        let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    }

    fn put_away(&self, launcher: &WebviewWindow) {
        if launcher.is_visible().unwrap_or(false) {
            let _ = launcher.hide();
            let _ = launcher.emit_to(LAUNCHER, LAUNCHER_HIDDEN, ());
        }
    }

    /// `return_focus` gives the keyboard back to the app the user came from.
    pub fn hide_launcher(&self, return_focus: bool) {
        let Some(window) = self.get(LAUNCHER) else { return };
        self.put_away(&window);
        if return_focus && let Some(previous) = self.app.state::<Desktop>().platform.remembered_window() {
            // SAFETY: Windows checks the handle.
            let _ = unsafe { SetForegroundWindow(HWND(previous as *mut _)) };
        }
    }

    /// Fits the launcher to its content, within the screen.
    pub fn resize_launcher(&self, height: f64) {
        let Some(window) = self.get(LAUNCHER) else { return };
        let limit = window
            .current_monitor()
            .ok()
            .flatten()
            .map_or(800.0, |m| f64::from(m.work_area().size.height) / m.scale_factor() * 0.72);
        let _ = window.set_size(LogicalSize::new(LAUNCHER_WIDTH, height.clamp(56.0, limit.max(56.0))));
    }

    /// Called when the launcher has drawn its first frame after opening.
    pub fn launcher_drawn(&self) {
        if let Some(started) = self.opening.lock().unwrap().take() {
            let ms = started.elapsed().as_millis() as u32;
            self.last_open_ms.store(ms, Ordering::Relaxed);
            tracing::info!(ms, "launcher opened");
        }
    }

    pub fn last_open_ms(&self) -> Option<u32> {
        Some(self.last_open_ms.load(Ordering::Relaxed)).filter(|ms| *ms > 0)
    }

    pub fn hold(&self) -> Hold<'_> {
        self.holds.fetch_add(1, Ordering::Relaxed);
        Hold(self)
    }

    fn launcher_lost_focus(&self) {
        let app = self.app.clone();
        tauri::async_runtime::spawn(async move {
            // Focus moves through the page inside the window too, so check where it settled.
            tokio::time::sleep(Duration::from_millis(80)).await;
            let desktop = app.state::<Desktop>();
            let held = desktop.windows.holds.load(Ordering::Relaxed) > 0 || !desktop.engine.approvals().is_empty();
            if other_app_in_front().is_some() && !held {
                desktop.windows.hide_launcher(false);
            }
        });
    }

    // Main window

    pub fn open_main(&self, route: Option<Route>) {
        if route.is_some() {
            *self.route.lock().unwrap() = route;
        }
        if let Some(launcher) = self.get(LAUNCHER) {
            self.put_away(&launcher);
        }
        let window = match self.get(MAIN) {
            Some(window) => window,
            None => match self.create_main() {
                Ok(window) => window,
                Err(e) => {
                    tracing::error!(error = %e, "the main window couldn't open");
                    return;
                }
            },
        };
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit_to(MAIN, NAVIGATE, ());
    }

    pub fn take_route(&self) -> Option<Route> {
        self.route.lock().unwrap().take()
    }

    fn create_main(&self) -> tauri::Result<WebviewWindow> {
        let window = self.builder(MAIN).inner_size(1080.0, 720.0).min_inner_size(640.0, 440.0).center().build()?;
        self.paint(&window);
        if let Some(b) = self.saved_bounds() {
            let _ = window.set_size(PhysicalSize::new(b.width, b.height));
            let _ = window.set_position(PhysicalPosition::new(b.x, b.y));
            if b.maximized {
                let _ = window.maximize();
            }
        }
        Ok(window)
    }

    fn bounds_file(&self) -> PathBuf {
        self.data_dir.join("window.json")
    }

    fn saved_bounds(&self) -> Option<Bounds> {
        let b: Bounds = serde_json::from_slice(&std::fs::read(self.bounds_file()).ok()?).ok()?;
        // The screen it was on may be gone.
        let title_bar = (f64::from(b.x) + f64::from(b.width) / 2.0, f64::from(b.y) + 16.0);
        self.app.monitor_from_point(title_bar.0, title_bar.1).ok().flatten()?;
        (b.width >= 300 && b.height >= 300).then_some(b)
    }

    pub fn save_main_bounds(&self) {
        if let Some(main) = self.get(MAIN).filter(|w| w.is_visible().unwrap_or(false)) {
            self.save_bounds(&main.as_ref().window());
        }
    }

    fn save_bounds(&self, window: &Window) {
        if window.is_minimized().unwrap_or(true) {
            return;
        }
        let maximized = window.is_maximized().unwrap_or(false);
        let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) else { return };
        let mut b = Bounds { x: position.x, y: position.y, width: size.width, height: size.height, maximized };
        if maximized && let Some(before) = self.saved_bounds() {
            b = Bounds { maximized, ..before };
        }
        if let Ok(json) = serde_json::to_vec(&b) {
            let _ = std::fs::write(self.bounds_file(), json);
        }
    }

    /// Makes sure a pending approval can be seen, without taking the keyboard from another app.
    pub fn surface_approval(&self, conversation_id: &str) {
        let visible =
            |label| self.get(label).is_some_and(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false));
        if !visible(MAIN) && !visible(LAUNCHER) {
            self.open_launcher(false);
        }
        let _ = self.app.emit_to(LAUNCHER, SHOW_CONVERSATION, conversation_id);
    }
}

impl Shell for Windows {
    fn run_on_ui_thread(&self, work: Box<dyn FnOnce() + Send>) {
        let _ = self.app.run_on_main_thread(work);
    }

    fn owner_window(&self) -> Option<isize> {
        let visible: Vec<_> =
            [LAUNCHER, MAIN].iter().filter_map(|l| self.get(l)).filter(|w| w.is_visible().unwrap_or(false)).collect();
        let window = visible.iter().find(|w| w.is_focused().unwrap_or(false)).or(visible.first())?;
        hwnd(window).map(|h| h.0 as isize)
    }

    fn set_capturing(&self, capturing: bool) {
        if capturing {
            self.holds.fetch_add(1, Ordering::Relaxed);
        } else {
            self.holds.fetch_sub(1, Ordering::Relaxed);
        }
        let handles: Vec<isize> = self.app.webview_windows().values().filter_map(hwnd).map(|h| h.0 as isize).collect();
        let _ = self.app.run_on_main_thread(move || {
            for handle in handles {
                // SAFETY: these are this process's windows, and this is the thread that owns them.
                let _ = unsafe {
                    SetWindowDisplayAffinity(HWND(handle as *mut _), if capturing { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE })
                };
            }
        });
    }
}

pub fn on_event(window: &Window, event: &WindowEvent) {
    let Some(desktop) = window.try_state::<Desktop>() else { return };
    match event {
        WindowEvent::Focused(false) if window.label() == LAUNCHER => desktop.windows.launcher_lost_focus(),
        WindowEvent::ThemeChanged(_) => {
            if let Some(w) = window.get_webview_window(window.label()) {
                desktop.windows.paint(&w);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if window.label() == MAIN {
                desktop.windows.save_bounds(window);
                let _ = window.hide();
            } else {
                desktop.windows.hide_launcher(true);
            }
        }
        // Paths come from Windows, not from the page, so dropping a file is choosing it.
        WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
            let (app, paths, label) = (window.app_handle().clone(), paths.clone(), window.label().to_owned());
            tauri::async_runtime::spawn(async move {
                let desktop = app.state::<Desktop>();
                for path in paths.iter().take(sidekick_core::context::MAX_ITEMS) {
                    if let Err(e) = desktop.engine.attach_file(path).await {
                        let _ = app.emit_to(label.as_str(), NOTICE, e.message);
                    }
                }
            });
        }
        _ => {}
    }
}

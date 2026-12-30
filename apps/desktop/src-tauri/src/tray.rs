use tauri::{
    AppHandle, Manager,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    desktop::Desktop,
    windows::{Route, View},
};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let name = &app.package_info().name;
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("launcher", "Ask something")?,
            &item("main", "Open conversations")?,
            &item("settings", "Settings")?,
            &PredefinedMenuItem::separator(app)?,
            &item("stop", "Stop all replies")?,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", &format!("Quit {name}"))?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip(name)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let desktop = app.state::<Desktop>();
            match event.id.as_ref() {
                "launcher" => desktop.windows.open_launcher(true),
                "main" => desktop.windows.open_main(None),
                "settings" => desktop.windows.open_main(Some(Route { view: View::Settings, id: None })),
                "stop" => desktop.engine.stop_all(),
                "quit" => {
                    desktop.engine.stop_all();
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                tray.app_handle().state::<Desktop>().windows.open_launcher(true);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

//! The desktop shell: windows, tray, shortcut and the command boundary. All decisions about data
//! and permissions are made in `sidekick-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod desktop;
mod events;
mod logging;
mod shortcut;
mod startup;
mod tray;
mod updates;
mod windows;

use std::sync::Arc;

use sidekick_core::{engine::Engine, persistence::Store, platform::windows::WindowsPlatform};
use tauri::{Manager, RunEvent};
use tauri_plugin_autostart::ManagerExt;

use crate::{desktop::Desktop, events::Events, startup::Startup, windows::Windows};

fn main() {
    let startup = Startup::from_args(std::env::args_os().skip(1));
    if startup.bad_data_dir {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Sidekick didn't start")
            .set_description("--data-dir needs a full path, for example --data-dir D:\\SidekickTest")
            .show();
        std::process::exit(2);
    }
    let mut builder = tauri::Builder::default();
    if startup.data_dir.is_none() {
        // A copy running from its own data folder is separate on purpose.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| app.state::<Desktop>().windows.open_main(None)));
    }
    let app = builder
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().arg(startup::HIDDEN_ARG).build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(commands::handler())
        .on_window_event(windows::on_event)
        .setup(move |app| {
            let handle = app.handle();
            let data_dir = match &startup.data_dir {
                Some(dir) => dir.clone(),
                None => app.path().app_local_data_dir()?,
            };
            std::fs::create_dir_all(&data_dir)?;
            logging::start(&data_dir);

            let windows = Arc::new(Windows::new(handle.clone(), &data_dir));
            let platform = Arc::new(WindowsPlatform::new(windows.clone(), &startup.credential_name(&app.package_info().name)));
            let store = Store::open(&data_dir)?;
            let engine = Engine::new(store, platform.clone(), Arc::new(Events(handle.clone())), &data_dir);
            let mut settings = engine.settings()?;
            // Uninstalling an older version, or Windows' own list of startup apps, can turn this off.
            // Settings then has to say so.
            if startup.data_dir.is_none() && settings.launch_at_login && matches!(app.autolaunch().is_enabled(), Ok(false)) {
                settings.launch_at_login = false;
                engine.save_settings(settings.clone())?;
            }
            app.manage(Desktop { engine, platform, windows: windows.clone(), data_dir, separate: startup.data_dir.is_some() });
            app.manage(shortcut::Current::default());
            app.manage(updates::Updates::default());

            tray::create(handle)?;
            windows.set_theme(settings.theme);
            windows.create_launcher()?;
            shortcut::register_at_start(handle, &settings.shortcut);
            // Started by Windows at sign-in: stay out of the way unless setup was never finished.
            if !startup.hidden || !settings.onboarded {
                windows.open_main(None);
            }
            updates::watch(handle);
            tracing::info!(version = %app.package_info().version, "started");
            Ok(())
        })
        .build(tauri::generate_context!());

    match app {
        Ok(app) => app.run(|app, event| match event {
            // Closing the windows leaves Sidekick in the tray. Only Quit ends it.
            RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            RunEvent::Exit => {
                let desktop = app.state::<Desktop>();
                desktop.engine.stop_all();
                desktop.windows.save_main_bounds();
            }
            _ => {}
        }),
        Err(e) => {
            tracing::error!(error = %e, "couldn't start");
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Sidekick couldn't start")
                .set_description(format!("{e}\n\nIf this keeps happening, see the troubleshooting guide."))
                .show();
            std::process::exit(1);
        }
    }
}

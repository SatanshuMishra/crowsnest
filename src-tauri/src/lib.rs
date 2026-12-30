mod arena;
mod body;
mod captain;
mod chart;
mod clan;
mod commands;
mod game;
mod karma;
mod model;
mod modes;
mod monitor;
mod rating;
mod settings;
mod shell;
mod ship_log;
mod wg;

use tauri::Manager;

use crate::chart::catalog::ChartState;
use crate::monitor::Monitor;
use crate::settings::SettingsFile;

pub struct AppState {
    pub monitor: Monitor,
    pub settings_file: SettingsFile,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            shell::show_main_window(app);
        }))
        .plugin(shell::log_plugin())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(shell::persisted_window_state())
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            log::info!("Crowsnest {} started", app.package_info().version);
            let config_dir = app.path().app_config_dir()?;
            let cache_dir = app.path().app_cache_dir()?;
            let settings_file = SettingsFile::in_dir(&config_dir);
            let settings = settings_file.load_or_default();
            app.manage(ChartState::new(&cache_dir, &config_dir));
            let monitor = Monitor::new(
                app.handle().clone(),
                cache_dir,
                config_dir.join("ship-log"),
                settings.clone(),
            );
            app.manage(AppState {
                monitor: monitor.clone(),
                settings_file,
            });
            shell::install_tray(app.handle())?;
            shell::apply_window_preferences(app.handle(), &settings);
            monitor.start();
            shell::show_main_window(app.handle());
            Ok(())
        })
        .on_window_event(shell::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::settings,
            commands::save_settings,
            commands::detect_installs,
            commands::inspect_install,
            commands::verify_application_id,
            commands::refresh,
            commands::captain_report,
            commands::captain_impacts,
            commands::skill_catalog,
            commands::ship_log,
            commands::refresh_ship_log,
            commands::clan_report,
            commands::leave_clan,
            commands::app_info,
            commands::open_log_folder,
            chart::commands::chart_catalog,
            chart::commands::chart_refresh_layouts,
            chart::commands::chart_map_image,
            chart::commands::chart_library,
            chart::commands::chart_save_library,
            chart::commands::chart_save_image,
            chart::commands::chart_save_zip,
        ])
        .run(tauri::generate_context!())
        .expect("Crowsnest failed to start");
}

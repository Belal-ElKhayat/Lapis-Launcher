//! Lapis Launcher Tauri entry point.
//!
//! This crate is a thin shell: the window, the plugins, the command list and
//! event forwarding. All logic lives in `launcher-core`.

mod commands;
mod events;
mod state;

use state::AppState;
use tauri::Manager;
use tracing_subscriber::EnvFilter;

pub fn run() {
    let filter = std::env::var("RUST_LOG").unwrap_or_else(|_| "info,lapis=debug".to_string());
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_new(&filter).unwrap_or_else(|_| EnvFilter::new("info")))
        .with_target(true)
        .try_init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::new())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                let state = window.app_handle().state::<AppState>();
                state.tasks.cancel_all();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::get_settings,
            commands::update_settings,
            commands::detect_java,
            commands::list_versions,
            commands::list_loader_versions,
            commands::accounts_overview,
            commands::ms_login_start,
            commands::ms_login_poll,
            commands::add_offline_account,
            commands::rename_offline_account,
            commands::set_offline_skin,
            commands::refresh_account,
            commands::remove_account,
            commands::list_editions,
            commands::list_instances,
            commands::get_instance,
            commands::create_instance,
            commands::update_instance,
            commands::delete_instance,
            commands::duplicate_instance,
            commands::reorder_instances,
            commands::export_instance,
            commands::import_archive,
            commands::import_prism_folder,
            commands::install_instance,
            commands::launch_instance,
            commands::cancel_task,
            commands::kill_game,
            commands::list_tasks,
            commands::list_mods,
            commands::set_mod_enabled,
            commands::remove_mod,
            commands::install_mod,
            commands::check_mod_updates,
            commands::list_instance_files,
            commands::install_modpack,
            commands::install_extra_file,
            commands::open_external,
            commands::modrinth_search,
            commands::modrinth_project,
            commands::modrinth_versions,
            commands::list_instance_logs,
            commands::read_instance_log,
            commands::open_instance_folder,
            commands::open_data_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lapis Launcher");
}

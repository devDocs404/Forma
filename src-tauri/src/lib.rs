//! Tauri shell: thin command layer over `forma-core`.
//!
//! Threading model:
//! - Commands are `async`, so they run on the async runtime, never the UI thread.
//! - Mesh analysis runs on the rayon pool; one writer thread applies results to
//!   SQLite and emits `file-updated` events to the frontend.
//! - Mesh data goes to the viewer as raw bytes (`ipc::Response`), never JSON.

mod commands;

use forma_core::cache::GeometryCache;
use forma_core::db::Db;
use std::sync::{Arc, Mutex};
use tauri::Manager;

pub struct AppState {
    pub db: Arc<Mutex<Db>>,
    pub cache: GeometryCache,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let db_path = data.join("forma.db");

            // Rolling backup of the last good database, taken before anything changes it.
            if db_path.exists() {
                let _ = Db::backup_file(&db_path, &data.join("forma.backup.db"));
            }

            let db = Db::open(&db_path)?;
            let cache = GeometryCache::new(data.join("cache"))?;
            let state = AppState { db: Arc::new(Mutex::new(db)), cache };
            commands::requeue_stale(app.handle().clone(), &state);
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::project_overviews,
            commands::list_projects,
            commands::create_project,
            commands::update_project,
            commands::set_project_settings,
            commands::delete_project,
            commands::project_summary,
            commands::import_paths,
            commands::remove_files,
            commands::set_file_material,
            commands::set_slicer_weight,
            commands::link_pandora_project,
            commands::pandora_config,
            commands::pandora_save_config,
            commands::pandora_snapshot,
            commands::pandora_sync,
            commands::pandora_bom,
            commands::read_slicer_files,
            commands::apply_slicer,
            commands::set_project_quote,
            commands::get_setting,
            commands::read_text_file,
            commands::put_setting,
            commands::check_files,
            commands::get_mesh,
            commands::list_materials,
            commands::save_material,
            commands::delete_material,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Forma");
}

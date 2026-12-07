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
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let db_path = data.join("forma.db");

            // Rolling backup of the last good database, taken before anything changes it.
            if db_path.exists() {
                if let Ok(db) = Db::open(&db_path) {
                    let _ = db.backup_to(&data.join("forma.backup.db"));
                }
            }

            let db = Db::open(&db_path)?;
            let cache = GeometryCache::new(data.join("cache"))?;
            app.manage(AppState { db: Arc::new(Mutex::new(db)), cache });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::dashboard,
            commands::list_projects,
            commands::create_project,
            commands::update_project,
            commands::set_project_settings,
            commands::delete_project,
            commands::project_summary,
            commands::import_paths,
            commands::remove_files,
            commands::set_file_material,
            commands::check_files,
            commands::get_mesh,
            commands::list_materials,
            commands::save_material,
            commands::delete_material,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Forma");
}

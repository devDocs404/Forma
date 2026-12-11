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
        // Must be first: a second copy of Forma (installed or dev, same app id) would open the
        // same database, so it exits immediately and brings the running window forward instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.webview_windows().values().next() {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        // Remembers size, position and maximized state between launches.
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data)?;
            let db_path = data.join("forma.db");

            let backup_path = data.join("forma.backup.db");

            // A damaged database is set aside (never deleted) and the last good backup restored.
            if db_path.exists() && !Db::is_healthy(&db_path) && Db::is_healthy(&backup_path) {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                for ext in ["", "-wal", "-shm"] {
                    let f = data.join(format!("forma.db{ext}"));
                    if f.exists() {
                        std::fs::rename(&f, data.join(format!("forma.damaged-{stamp}.db{ext}")))?;
                    }
                }
                std::fs::copy(&backup_path, &db_path)?;
                eprintln!("forma: database was damaged; restored from forma.backup.db");
            }

            // Rolling backup of the last good database, taken before anything changes it.
            if db_path.exists() {
                let _ = Db::backup_file(&db_path, &backup_path);
            }

            let db = Db::open(&db_path)?;
            let cache = GeometryCache::new(data.join("cache"))?;
            let state = AppState { db: Arc::new(Mutex::new(db)), cache };
            commands::requeue_stale(app.handle().clone(), &state);
            app.manage(state);
            Ok(())
        })
        // Minimised: let WebView2 trim its memory. Restored: back to normal.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(_) = event {
                let low = window.is_minimized().unwrap_or(false);
                if let Some(w) = window.app_handle().get_webview_window(window.label()) {
                    memory::set_low(&w, low);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::project_overviews,
            commands::list_projects,
            commands::create_project,
            commands::update_project,
            commands::set_project_settings,
            commands::delete_project,
            commands::duplicate_project,
            commands::set_project_template,
            commands::project_summary,
            commands::import_paths,
            commands::remove_files,
            commands::open_file_external,
            commands::get_thickness_map,
            commands::open_data_dir,
            commands::set_file_material,
            commands::set_slicer_weight,
            commands::set_file_quantity,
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

mod memory {
    /// Sets WebView2's memory target. Low makes it drop caches and page out what it can;
    /// it takes effect only while the window is hidden or minimised. Older WebView2
    /// runtimes without the API are left alone.
    #[cfg(windows)]
    pub fn set_low(w: &tauri::WebviewWindow, low: bool) {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        };
        use windows_core::Interface;
        let level = if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
        let _ = w.with_webview(move |wv| unsafe {
            if let Ok(core) = wv.controller().CoreWebView2() {
                if let Ok(c19) = core.cast::<ICoreWebView2_19>() {
                    let _ = c19.SetMemoryUsageTargetLevel(level);
                }
            }
        });
    }

    #[cfg(not(windows))]
    pub fn set_low(_: &tauri::WebviewWindow, _: bool) {}
}

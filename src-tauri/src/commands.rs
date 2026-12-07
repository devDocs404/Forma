use crate::AppState;
use forma_core::analysis::{analyze_file, file_fingerprint};
use forma_core::cache::GeometryCache;
use forma_core::db::Db;
use forma_core::estimate::PrintSettings;
use forma_core::model::{format_of, FileRecord, FileStatus, Material, Project, SUPPORTED_EXTENSIONS};
use forma_core::summary::{self, Dashboard, ProjectSummary};
use rayon::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use tauri::{ipc::Response, AppHandle, Emitter, State};

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn with_db<T>(state: &AppState, f: impl FnOnce(&Db) -> forma_core::Result<T>) -> CmdResult<T> {
    let db = state.db.lock().map_err(err)?;
    f(&db).map_err(err)
}

// ---------- dashboard & projects ----------

#[tauri::command]
pub async fn dashboard(state: State<'_, AppState>) -> CmdResult<Dashboard> {
    with_db(&state, summary::dashboard)
}

#[tauri::command]
pub async fn list_projects(state: State<'_, AppState>, include_archived: bool) -> CmdResult<Vec<Project>> {
    with_db(&state, |db| db.list_projects(include_archived))
}

#[tauri::command]
pub async fn create_project(state: State<'_, AppState>, name: String) -> CmdResult<Project> {
    with_db(&state, |db| db.create_project(name.trim()))
}

#[tauri::command]
pub async fn update_project(
    state: State<'_, AppState>,
    id: i64,
    name: String,
    description: String,
    notes: String,
    archived: bool,
) -> CmdResult<Project> {
    with_db(&state, |db| db.update_project(id, name.trim(), &description, &notes, archived))
}

#[tauri::command]
pub async fn set_project_settings(
    state: State<'_, AppState>,
    id: i64,
    material_id: Option<i64>,
    settings: PrintSettings,
) -> CmdResult<Project> {
    with_db(&state, |db| db.set_project_settings(id, material_id, &settings))
}

/// Removes the project and its file associations. Source files are never deleted.
#[tauri::command]
pub async fn delete_project(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    with_db(&state, |db| db.delete_project(id))
}

#[tauri::command]
pub async fn project_summary(state: State<'_, AppState>, id: i64) -> CmdResult<ProjectSummary> {
    with_db(&state, |db| summary::project_summary(db, id))
}

// ---------- files ----------

/// Expands folders recursively into supported files; plain files are kept as given
/// (an unsupported format gets an error record so the user sees why).
fn expand_paths(paths: &[String]) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if SUPPORTED_EXTENSIONS.contains(&format_of(&p).as_str()) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    for p in paths {
        let p = PathBuf::from(p);
        if p.is_dir() {
            walk(&p, &mut out);
        } else {
            out.push(p);
        }
    }
    out
}

/// Analyses files on the rayon pool; a single thread writes results and notifies the UI.
fn spawn_analysis(app: AppHandle, db: Arc<Mutex<Db>>, cache: GeometryCache, jobs: Vec<(i64, PathBuf)>) {
    if jobs.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        let (tx, rx) = mpsc::channel();
        rayon::spawn(move || {
            jobs.into_par_iter().for_each_with(tx, |tx, (id, path)| {
                let _ = tx.send((id, analyze_file(&path, &cache)));
            });
        });
        for (id, result) in rx {
            let record = {
                let Ok(db) = db.lock() else { return };
                let _ = match &result {
                    Ok(a) => db.set_analysis(id, a),
                    Err(e) => db.set_status(id, FileStatus::Error, Some(&e.to_string())),
                };
                db.get_file(id)
            };
            if let Ok(rec) = record {
                let _ = app.emit("file-updated", rec);
            }
        }
        let _ = app.emit("analysis-idle", ());
    });
}

/// Adds files/folders to a project and queues them for background analysis.
/// Returns the new records immediately (status `pending`).
#[tauri::command]
pub async fn import_paths(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: i64,
    paths: Vec<String>,
) -> CmdResult<Vec<FileRecord>> {
    let files = expand_paths(&paths);
    let added = with_db(&state, |db| {
        let mut added = Vec::new();
        for p in &files {
            if let Some(rec) = db.add_file(project_id, p)? {
                added.push(rec);
            }
        }
        Ok(added)
    })?;
    let jobs = added.iter().map(|r| (r.id, PathBuf::from(&r.path))).collect();
    spawn_analysis(app, state.db.clone(), state.cache.clone(), jobs);
    Ok(added)
}

/// Removes project associations. Never deletes files on disk.
#[tauri::command]
pub async fn remove_files(state: State<'_, AppState>, ids: Vec<i64>) -> CmdResult<()> {
    with_db(&state, |db| db.remove_files(&ids))
}

#[tauri::command]
pub async fn set_file_material(
    state: State<'_, AppState>,
    id: i64,
    material_id: Option<i64>,
) -> CmdResult<()> {
    with_db(&state, |db| db.set_file_material(id, material_id))
}

/// Marks missing files, and re-analyses files whose size or mtime changed
/// (plus anything pending or failed). Cheap: only `stat`s unchanged files.
#[tauri::command]
pub async fn check_files(app: AppHandle, state: State<'_, AppState>, project_id: i64) -> CmdResult<usize> {
    let jobs = with_db(&state, |db| {
        let mut jobs = Vec::new();
        for f in db.list_files(project_id)? {
            let path = PathBuf::from(&f.path);
            match file_fingerprint(&path) {
                Err(_) => {
                    if f.status != FileStatus::Missing {
                        db.set_status(f.id, FileStatus::Missing, Some("source file not found"))?;
                    }
                }
                Ok((size, mtime)) => {
                    let changed = size != f.size_bytes || mtime != f.mtime_ms;
                    if changed || f.status != FileStatus::Ready {
                        db.set_status(f.id, FileStatus::Pending, None)?;
                        jobs.push((f.id, path));
                    }
                }
            }
        }
        Ok(jobs)
    })?;
    let n = jobs.len();
    spawn_analysis(app, state.db.clone(), state.cache.clone(), jobs);
    Ok(n)
}

/// Raw little-endian f32 triangle soup for the viewer.
#[tauri::command]
pub async fn get_mesh(state: State<'_, AppState>, file_id: i64) -> CmdResult<Response> {
    let file = with_db(&state, |db| db.get_file(file_id))?;
    if let Some(bytes) = file.hash.as_deref().and_then(|h| state.cache.load_mesh_bytes(h).ok()) {
        return Ok(Response::new(bytes));
    }
    // Cache was cleared or never written: rebuild it.
    let a = analyze_file(Path::new(&file.path), &state.cache).map_err(err)?;
    with_db(&state, |db| db.set_analysis(file_id, &a))?;
    state.cache.load_mesh_bytes(&a.hash).map(Response::new).map_err(err)
}

// ---------- materials ----------

#[tauri::command]
pub async fn list_materials(state: State<'_, AppState>) -> CmdResult<Vec<Material>> {
    with_db(&state, |db| db.list_materials())
}

#[tauri::command]
pub async fn save_material(state: State<'_, AppState>, material: Material) -> CmdResult<Material> {
    with_db(&state, |db| db.save_material(&material))
}

#[tauri::command]
pub async fn delete_material(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    with_db(&state, |db| db.delete_material(id))
}

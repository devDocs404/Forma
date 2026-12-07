//! SQLite store. One `Db` per connection; WAL mode allows a reader and a writer at once.

use crate::analysis::Analysis;
use crate::estimate::PrintSettings;
use crate::model::{format_of, now_ms, FileRecord, FileStatus, Material, Project};
use crate::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;

/// Append-only. Never edit a migration that has shipped; add a new one.
const MIGRATIONS: &[&str] = &[r#"
CREATE TABLE materials (
    id             INTEGER PRIMARY KEY,
    name           TEXT    NOT NULL,
    kind           TEXT    NOT NULL,
    brand          TEXT    NOT NULL DEFAULT '',
    color          TEXT    NOT NULL DEFAULT '#cccccc',
    density        REAL    NOT NULL,
    spool_weight_g REAL    NOT NULL DEFAULT 1000,
    spool_price    REAL    NOT NULL DEFAULT 0,
    remaining_g    REAL    NOT NULL DEFAULT 1000,
    is_default     INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE projects (
    id            INTEGER PRIMARY KEY,
    name          TEXT    NOT NULL,
    description   TEXT    NOT NULL DEFAULT '',
    notes         TEXT    NOT NULL DEFAULT '',
    archived      INTEGER NOT NULL DEFAULT 0,
    material_id   INTEGER REFERENCES materials(id) ON DELETE SET NULL,
    settings_json TEXT    NOT NULL DEFAULT '{}',
    created_at    INTEGER NOT NULL,
    updated_at    INTEGER NOT NULL
);
CREATE TABLE files (
    id          INTEGER PRIMARY KEY,
    project_id  INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    path        TEXT    NOT NULL,
    name        TEXT    NOT NULL,
    format      TEXT    NOT NULL,
    size_bytes  INTEGER NOT NULL DEFAULT 0,
    mtime_ms    INTEGER NOT NULL DEFAULT 0,
    hash        TEXT,
    status      TEXT    NOT NULL DEFAULT 'pending',
    error       TEXT,
    stats_json  TEXT,
    material_id INTEGER REFERENCES materials(id) ON DELETE SET NULL,
    added_at    INTEGER NOT NULL,
    analyzed_at INTEGER,
    UNIQUE (project_id, path)
);
CREATE INDEX files_project ON files(project_id);
CREATE INDEX files_hash    ON files(hash);

INSERT INTO materials (name, kind, color, density, spool_price, is_default) VALUES
    ('PLA',   'PLA',   '#e8e8e8', 1.24, 20, 1),
    ('PLA+',  'PLA+',  '#f2f2f2', 1.24, 22, 0),
    ('PETG',  'PETG',  '#9fd3ff', 1.27, 22, 0),
    ('ABS',   'ABS',   '#ffd59f', 1.04, 20, 0),
    ('ASA',   'ASA',   '#d0d0d0', 1.07, 25, 0),
    ('TPU',   'TPU',   '#ff9fb0', 1.21, 30, 0),
    ('Nylon', 'Nylon', '#fff8e0', 1.14, 40, 0);
"#];

pub struct Db {
    conn: Connection,
}

const PROJECT_COLS: &str = "p.id, p.name, p.description, p.notes, p.archived, p.material_id, p.settings_json, \
     p.created_at, p.updated_at, (SELECT COUNT(*) FROM files f WHERE f.project_id = p.id)";
const FILE_COLS: &str = "id, project_id, path, name, format, size_bytes, mtime_ms, hash, status, error, \
     stats_json, material_id, added_at, analyzed_at";
const MATERIAL_COLS: &str =
    "id, name, kind, brand, color, density, spool_weight_g, spool_price, remaining_g, is_default";

fn project_from_row(r: &Row) -> rusqlite::Result<Project> {
    let settings: String = r.get(6)?;
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        description: r.get(2)?,
        notes: r.get(3)?,
        archived: r.get(4)?,
        material_id: r.get(5)?,
        settings: serde_json::from_str(&settings).unwrap_or_default(),
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
        file_count: r.get(9)?,
    })
}

fn file_from_row(r: &Row) -> rusqlite::Result<FileRecord> {
    let status: String = r.get(8)?;
    let stats: Option<String> = r.get(10)?;
    Ok(FileRecord {
        id: r.get(0)?,
        project_id: r.get(1)?,
        path: r.get(2)?,
        name: r.get(3)?,
        format: r.get(4)?,
        size_bytes: r.get(5)?,
        mtime_ms: r.get(6)?,
        hash: r.get(7)?,
        status: FileStatus::parse(&status),
        error: r.get(9)?,
        stats: stats.and_then(|s| serde_json::from_str(&s).ok()),
        material_id: r.get(11)?,
        added_at: r.get(12)?,
        analyzed_at: r.get(13)?,
    })
}

fn material_from_row(r: &Row) -> rusqlite::Result<Material> {
    Ok(Material {
        id: r.get(0)?,
        name: r.get(1)?,
        kind: r.get(2)?,
        brand: r.get(3)?,
        color: r.get(4)?,
        density: r.get(5)?,
        spool_weight_g: r.get(6)?,
        spool_price: r.get(7)?,
        remaining_g: r.get(8)?,
        is_default: r.get(9)?,
    })
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        Self::init(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let mut db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&mut self) -> Result<()> {
        let version: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute_batch(&format!("PRAGMA user_version = {}", i + 1))?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Consistent snapshot of the database, for backups.
    pub fn backup_to(&self, dest: &Path) -> Result<()> {
        if dest.exists() {
            std::fs::remove_file(dest)?;
        }
        self.conn
            .execute("VACUUM INTO ?1", params![dest.to_string_lossy()])?;
        Ok(())
    }

    // ---------- projects ----------

    pub fn list_projects(&self, include_archived: bool) -> Result<Vec<Project>> {
        let sql = format!(
            "SELECT {PROJECT_COLS} FROM projects p {} ORDER BY p.updated_at DESC",
            if include_archived { "" } else { "WHERE p.archived = 0" }
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map([], project_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn get_project(&self, id: i64) -> Result<Project> {
        self.conn
            .query_row(
                &format!("SELECT {PROJECT_COLS} FROM projects p WHERE p.id = ?1"),
                [id],
                project_from_row,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("project {id}")))
    }

    pub fn create_project(&self, name: &str) -> Result<Project> {
        let now = now_ms();
        let material = self.default_material()?.map(|m| m.id);
        let settings = serde_json::to_string(&PrintSettings::default())?;
        self.conn.execute(
            "INSERT INTO projects (name, material_id, settings_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![name, material, settings, now],
        )?;
        self.get_project(self.conn.last_insert_rowid())
    }

    pub fn update_project(
        &self,
        id: i64,
        name: &str,
        description: &str,
        notes: &str,
        archived: bool,
    ) -> Result<Project> {
        self.conn.execute(
            "UPDATE projects SET name = ?2, description = ?3, notes = ?4, archived = ?5, updated_at = ?6
             WHERE id = ?1",
            params![id, name, description, notes, archived, now_ms()],
        )?;
        self.get_project(id)
    }

    pub fn set_project_settings(
        &self,
        id: i64,
        material_id: Option<i64>,
        settings: &PrintSettings,
    ) -> Result<Project> {
        self.conn.execute(
            "UPDATE projects SET material_id = ?2, settings_json = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, material_id, serde_json::to_string(settings)?, now_ms()],
        )?;
        self.get_project(id)
    }

    /// Deletes the project and its file *records*. Files on disk are never touched.
    pub fn delete_project(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM projects WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn touch_project(&self, id: i64) -> Result<()> {
        self.conn
            .execute("UPDATE projects SET updated_at = ?2 WHERE id = ?1", params![id, now_ms()])?;
        Ok(())
    }

    // ---------- files ----------

    pub fn list_files(&self, project_id: i64) -> Result<Vec<FileRecord>> {
        let mut st = self.conn.prepare(&format!(
            "SELECT {FILE_COLS} FROM files WHERE project_id = ?1 ORDER BY name COLLATE NOCASE"
        ))?;
        let rows = st.query_map([project_id], file_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn count_files(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM files", [], |r| r.get(0))?)
    }

    pub fn get_file(&self, id: i64) -> Result<FileRecord> {
        self.conn
            .query_row(&format!("SELECT {FILE_COLS} FROM files WHERE id = ?1"), [id], file_from_row)
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("file {id}")))
    }

    /// Associates a file with a project. Returns `None` if it is already in the project.
    pub fn add_file(&self, project_id: i64, path: &Path) -> Result<Option<FileRecord>> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO files (project_id, path, name, format, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![project_id, path.to_string_lossy(), name, format_of(path), now_ms()],
        )?;
        if n == 0 {
            return Ok(None);
        }
        let rec = self.get_file(self.conn.last_insert_rowid())?;
        self.touch_project(project_id)?;
        Ok(Some(rec))
    }

    pub fn set_status(&self, id: i64, status: FileStatus, error: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE files SET status = ?2, error = ?3 WHERE id = ?1",
            params![id, status.as_str(), error],
        )?;
        Ok(())
    }

    pub fn set_analysis(&self, id: i64, a: &Analysis) -> Result<()> {
        self.conn.execute(
            "UPDATE files SET status = 'ready', error = NULL, hash = ?2, size_bytes = ?3, mtime_ms = ?4,
                 stats_json = ?5, analyzed_at = ?6
             WHERE id = ?1",
            params![
                id,
                a.hash,
                a.size_bytes,
                a.mtime_ms,
                serde_json::to_string(&a.stats)?,
                now_ms()
            ],
        )?;
        Ok(())
    }

    /// Removes project associations only.
    pub fn remove_files(&self, ids: &[i64]) -> Result<()> {
        let mut st = self.conn.prepare("DELETE FROM files WHERE id = ?1")?;
        for id in ids {
            st.execute([id])?;
        }
        Ok(())
    }

    pub fn set_file_material(&self, id: i64, material_id: Option<i64>) -> Result<()> {
        self.conn
            .execute("UPDATE files SET material_id = ?2 WHERE id = ?1", params![id, material_id])?;
        Ok(())
    }

    // ---------- materials ----------

    pub fn list_materials(&self) -> Result<Vec<Material>> {
        let mut st = self
            .conn
            .prepare(&format!("SELECT {MATERIAL_COLS} FROM materials ORDER BY name COLLATE NOCASE"))?;
        let rows = st.query_map([], material_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn default_material(&self) -> Result<Option<Material>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {MATERIAL_COLS} FROM materials ORDER BY is_default DESC, id LIMIT 1"),
                [],
                material_from_row,
            )
            .optional()?)
    }

    /// Insert when `m.id == 0`, otherwise update.
    pub fn save_material(&self, m: &Material) -> Result<Material> {
        let id = if m.id == 0 {
            self.conn.execute(
                "INSERT INTO materials (name, kind, brand, color, density, spool_weight_g, spool_price, remaining_g)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![m.name, m.kind, m.brand, m.color, m.density, m.spool_weight_g, m.spool_price, m.remaining_g],
            )?;
            self.conn.last_insert_rowid()
        } else {
            self.conn.execute(
                "UPDATE materials SET name = ?2, kind = ?3, brand = ?4, color = ?5, density = ?6,
                     spool_weight_g = ?7, spool_price = ?8, remaining_g = ?9
                 WHERE id = ?1",
                params![m.id, m.name, m.kind, m.brand, m.color, m.density, m.spool_weight_g, m.spool_price, m.remaining_g],
            )?;
            m.id
        };
        if m.is_default {
            self.set_default_material(id)?;
        }
        self.conn
            .query_row(
                &format!("SELECT {MATERIAL_COLS} FROM materials WHERE id = ?1"),
                [id],
                material_from_row,
            )
            .map_err(Into::into)
    }

    pub fn set_default_material(&self, id: i64) -> Result<()> {
        self.conn
            .execute("UPDATE materials SET is_default = (id = ?1)", [id])?;
        Ok(())
    }

    pub fn delete_material(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM materials WHERE id = ?1", [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::cube;

    #[test]
    fn project_file_lifecycle() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(db.list_materials().unwrap().len(), 7);
        assert_eq!(db.default_material().unwrap().unwrap().name, "PLA");

        let p = db.create_project("Bracket").unwrap();
        assert!(p.material_id.is_some());
        let f = db.add_file(p.id, Path::new("C:/models/a.stl")).unwrap().unwrap();
        assert!(db.add_file(p.id, Path::new("C:/models/a.stl")).unwrap().is_none());
        assert_eq!(f.status, FileStatus::Pending);

        let stats = cube(10.0, 10.0, 10.0).stats();
        db.set_analysis(
            f.id,
            &Analysis { hash: "h".into(), stats: stats.clone(), size_bytes: 1, mtime_ms: 2 },
        )
        .unwrap();
        let f = db.get_file(f.id).unwrap();
        assert_eq!(f.status, FileStatus::Ready);
        assert_eq!(f.stats.unwrap(), stats);

        assert_eq!(db.get_project(p.id).unwrap().file_count, 1);
        db.delete_project(p.id).unwrap();
        assert_eq!(db.count_files().unwrap(), 0);
    }

    #[test]
    fn migrations_are_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("forma.db");
        Db::open(&path).unwrap();
        let db = Db::open(&path).unwrap();
        assert_eq!(db.list_materials().unwrap().len(), 7);
    }
}

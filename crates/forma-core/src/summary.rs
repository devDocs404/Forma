//! Project and dashboard roll-ups. Estimates are computed on demand from cached
//! stats, so changing settings never requires re-reading any mesh.

use crate::db::Db;
use crate::estimate::{estimate, Estimate};
use crate::model::{FileRecord, FileStatus, Material, Project};
use crate::Result;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSummary {
    #[serde(flatten)]
    pub file: FileRecord,
    /// The material actually used: the file override or the project default.
    pub effective_material_id: Option<i64>,
    pub estimate: Option<Estimate>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialTotal {
    pub material_id: Option<i64>,
    pub name: String,
    pub color: String,
    pub weight_g: f64,
    pub cost: f64,
    pub files: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub project: Project,
    pub files: Vec<FileSummary>,
    pub total_files: usize,
    pub analyzed_files: usize,
    pub pending_files: usize,
    pub error_files: usize,
    pub missing_files: usize,
    pub total_volume_mm3: f64,
    pub total_weight_g: f64,
    pub total_cost: f64,
    pub by_material: Vec<MaterialTotal>,
}

pub fn project_summary(db: &Db, project_id: i64) -> Result<ProjectSummary> {
    let project = db.get_project(project_id)?;
    let materials: HashMap<i64, Material> =
        db.list_materials()?.into_iter().map(|m| (m.id, m)).collect();
    let records = db.list_files(project_id)?;

    let mut s = ProjectSummary {
        project,
        files: Vec::with_capacity(records.len()),
        total_files: records.len(),
        analyzed_files: 0,
        pending_files: 0,
        error_files: 0,
        missing_files: 0,
        total_volume_mm3: 0.0,
        total_weight_g: 0.0,
        total_cost: 0.0,
        by_material: Vec::new(),
    };
    let mut by_mat: HashMap<Option<i64>, MaterialTotal> = HashMap::new();

    for file in records {
        match file.status {
            FileStatus::Ready => s.analyzed_files += 1,
            FileStatus::Pending => s.pending_files += 1,
            FileStatus::Error => s.error_files += 1,
            FileStatus::Missing => s.missing_files += 1,
        }
        let mat_id = file.material_id.or(s.project.material_id);
        let mat = mat_id.and_then(|id| materials.get(&id));
        let est = file.stats.as_ref().map(|st| {
            let (density, cpg) = mat.map(|m| (m.density, m.cost_per_gram())).unwrap_or((1.24, 0.0));
            estimate(st, &s.project.settings, density, cpg)
        });

        if let Some(e) = &est {
            s.total_volume_mm3 += e.geometric_volume_mm3;
            s.total_weight_g += e.weight_g;
            s.total_cost += e.cost;
            let t = by_mat.entry(mat_id).or_insert_with(|| MaterialTotal {
                material_id: mat_id,
                name: mat.map(|m| m.name.clone()).unwrap_or_else(|| "(none)".into()),
                color: mat.map(|m| m.color.clone()).unwrap_or_default(),
                weight_g: 0.0,
                cost: 0.0,
                files: 0,
            });
            t.weight_g += e.weight_g;
            t.cost += e.cost;
            t.files += 1;
        }
        s.files.push(FileSummary { file, effective_material_id: mat_id, estimate: est });
    }

    s.by_material = by_mat.into_values().collect();
    s.by_material
        .sort_by(|a, b| b.weight_g.partial_cmp(&a.weight_g).unwrap_or(std::cmp::Ordering::Equal));
    Ok(s)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub project_count: usize,
    pub file_count: i64,
    pub total_weight_g: f64,
    pub total_cost: f64,
    pub recent_projects: Vec<Project>,
}

pub fn dashboard(db: &Db) -> Result<Dashboard> {
    let projects = db.list_projects(false)?;
    let (mut w, mut c) = (0.0, 0.0);
    for p in &projects {
        let s = project_summary(db, p.id)?;
        w += s.total_weight_g;
        c += s.total_cost;
    }
    Ok(Dashboard {
        project_count: projects.len(),
        file_count: db.count_files()?,
        total_weight_g: w,
        total_cost: c,
        recent_projects: projects.into_iter().take(6).collect(),
    })
}

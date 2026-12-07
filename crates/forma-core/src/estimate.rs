//! Printed-material estimation.
//!
//! This is an APPROXIMATION. It models a print as a solid shell (walls plus
//! top/bottom skins) around a partially filled interior. It ignores supports,
//! brims, purge, infill pattern overlap and slicer-specific behaviour. The
//! calibration factor lets users correct it against their slicer.

use crate::mesh::MeshStats;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PrintSettings {
    /// 0–100
    pub infill_percent: f64,
    pub wall_count: u32,
    pub nozzle_diameter_mm: f64,
    pub layer_height_mm: f64,
    pub top_layers: u32,
    pub bottom_layers: u32,
    /// 1.0 = 100 %
    pub scale: f64,
    /// Multiplier applied to the final material volume (1.0 = none).
    pub calibration_factor: f64,
}

impl Default for PrintSettings {
    fn default() -> Self {
        Self {
            infill_percent: 15.0,
            wall_count: 2,
            nozzle_diameter_mm: 0.4,
            layer_height_mm: 0.2,
            top_layers: 4,
            bottom_layers: 3,
            scale: 1.0,
            calibration_factor: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    /// Geometric model volume after scaling, mm³. Not a print weight.
    pub geometric_volume_mm3: f64,
    pub shell_volume_mm3: f64,
    pub infill_volume_mm3: f64,
    /// Estimated extruded material, mm³.
    pub material_volume_mm3: f64,
    pub weight_g: f64,
    pub cost: f64,
}

/// `density` in g/cm³, `cost_per_gram` in the user's currency.
pub fn estimate(stats: &MeshStats, s: &PrintSettings, density: f64, cost_per_gram: f64) -> Estimate {
    let k = s.scale.max(0.0);
    let volume = stats.volume * k * k * k;
    let area = |a: f64| a * k * k;

    let wall = s.wall_count as f64 * s.nozzle_diameter_mm;
    let top = s.top_layers as f64 * s.layer_height_mm;
    let bottom = s.bottom_layers as f64 * s.layer_height_mm;

    let shell = (area(stats.area_side) * wall + area(stats.area_up) * top + area(stats.area_down) * bottom)
        .min(volume)
        .max(0.0);
    let infill = (volume - shell) * (s.infill_percent.clamp(0.0, 100.0) / 100.0);
    let material = (shell + infill) * s.calibration_factor.max(0.0);
    let weight_g = material / 1000.0 * density;

    Estimate {
        geometric_volume_mm3: volume,
        shell_volume_mm3: shell,
        infill_volume_mm3: infill,
        material_volume_mm3: material,
        weight_g,
        cost: weight_g * cost_per_gram,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::cube;

    #[test]
    fn solid_infill_equals_full_volume() {
        let st = cube(20.0, 20.0, 20.0).stats();
        let s = PrintSettings { infill_percent: 100.0, ..Default::default() };
        let e = estimate(&st, &s, 1.24, 0.02);
        assert!((e.material_volume_mm3 - 8000.0).abs() < 1e-6);
        assert!((e.weight_g - 9.92).abs() < 1e-9);
    }

    #[test]
    fn hollow_is_less_than_solid() {
        let st = cube(20.0, 20.0, 20.0).stats();
        let e = estimate(&st, &PrintSettings::default(), 1.24, 0.02);
        assert!(e.material_volume_mm3 < e.geometric_volume_mm3);
        assert!(e.shell_volume_mm3 > 0.0);
    }

    #[test]
    fn scale_is_cubic() {
        let st = cube(10.0, 10.0, 10.0).stats();
        let s = PrintSettings { scale: 2.0, ..Default::default() };
        let e = estimate(&st, &s, 1.0, 0.0);
        assert!((e.geometric_volume_mm3 - 8000.0).abs() < 1e-6);
    }
}

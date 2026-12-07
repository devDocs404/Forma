use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Triangle soup: 9 `f32` per triangle (x0 y0 z0 x1 y1 z1 x2 y2 z2), millimetres, Z up.
#[derive(Debug, Clone, Default)]
pub struct Mesh {
    pub positions: Vec<f32>,
}

/// Geometric facts about a mesh. Nothing here is a print estimate.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MeshStats {
    pub triangles: u64,
    /// Unique vertex positions.
    pub vertices: u64,
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    /// mm²
    pub surface_area: f64,
    /// Enclosed geometric volume, mm³ (absolute value).
    pub volume: f64,
    /// True if the signed volume was negative (inverted winding / normals).
    pub inverted: bool,
    /// Area projected onto the XY plane by upward-facing triangles, mm².
    pub area_up: f64,
    /// Area projected onto the XY plane by downward-facing triangles, mm².
    pub area_down: f64,
    /// Area projected horizontally by side-facing triangles, mm².
    pub area_side: f64,
}

impl MeshStats {
    pub fn size(&self) -> [f64; 3] {
        [
            self.bbox_max[0] - self.bbox_min[0],
            self.bbox_max[1] - self.bbox_min[1],
            self.bbox_max[2] - self.bbox_min[2],
        ]
    }
}

#[inline]
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Mesh {
    pub fn triangle_count(&self) -> usize {
        self.positions.len() / 9
    }

    /// Positions as little-endian bytes, the format of the geometry cache and of the viewer IPC.
    pub fn to_le_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.positions.len() * 4);
        for f in &self.positions {
            out.extend_from_slice(&f.to_le_bytes());
        }
        out
    }

    pub fn stats(&self) -> MeshStats {
        let p = &self.positions;
        if p.len() < 9 {
            return MeshStats::default();
        }

        let mut min = [f64::MAX; 3];
        let mut max = [f64::MIN; 3];
        for v in p.chunks_exact(3) {
            for i in 0..3 {
                let x = v[i] as f64;
                min[i] = min[i].min(x);
                max[i] = max[i].max(x);
            }
        }
        // Centre the mesh before accumulating the signed volume to limit f64 cancellation error.
        let c = [
            (min[0] + max[0]) * 0.5,
            (min[1] + max[1]) * 0.5,
            (min[2] + max[2]) * 0.5,
        ];

        let mut unique: HashSet<[u32; 3]> = HashSet::with_capacity(p.len() / 18 + 1);
        let (mut area, mut vol6, mut up, mut down, mut side) = (0.0, 0.0, 0.0, 0.0, 0.0);

        for t in p.chunks_exact(9) {
            let v = |k: usize| -> [f64; 3] {
                [
                    t[3 * k] as f64 - c[0],
                    t[3 * k + 1] as f64 - c[1],
                    t[3 * k + 2] as f64 - c[2],
                ]
            };
            let (a, b, d) = (v(0), v(1), v(2));
            for k in 0..3 {
                // `+ 0.0` folds -0.0 into 0.0 so they count as one vertex.
                unique.insert([
                    (t[3 * k] + 0.0).to_bits(),
                    (t[3 * k + 1] + 0.0).to_bits(),
                    (t[3 * k + 2] + 0.0).to_bits(),
                ]);
            }

            let n = cross(sub(b, a), sub(d, a));
            let len = dot(n, n).sqrt();
            let tri_area = 0.5 * len;
            area += tri_area;
            vol6 += dot(a, cross(b, d));

            if len > 0.0 {
                let nz = n[2] / len;
                if nz > 0.0 {
                    up += tri_area * nz;
                } else {
                    down += tri_area * -nz;
                }
                side += tri_area * (1.0 - nz * nz).max(0.0).sqrt();
            }
        }

        let signed = vol6 / 6.0;
        MeshStats {
            triangles: (p.len() / 9) as u64,
            vertices: unique.len() as u64,
            bbox_min: min,
            bbox_max: max,
            surface_area: area,
            volume: signed.abs(),
            inverted: signed < 0.0,
            area_up: up,
            area_down: down,
            area_side: side,
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Axis-aligned box from (0,0,0) to (sx,sy,sz), outward winding.
    pub fn cube(sx: f32, sy: f32, sz: f32) -> Mesh {
        let v = [
            [0.0, 0.0, 0.0],
            [sx, 0.0, 0.0],
            [sx, sy, 0.0],
            [0.0, sy, 0.0],
            [0.0, 0.0, sz],
            [sx, 0.0, sz],
            [sx, sy, sz],
            [0.0, sy, sz],
        ];
        let f: [[usize; 3]; 12] = [
            [0, 2, 1],
            [0, 3, 2], // bottom (-z)
            [4, 5, 6],
            [4, 6, 7], // top (+z)
            [0, 1, 5],
            [0, 5, 4], // front (-y)
            [2, 3, 7],
            [2, 7, 6], // back (+y)
            [1, 2, 6],
            [1, 6, 5], // right (+x)
            [3, 0, 4],
            [3, 4, 7], // left (-x)
        ];
        let mut positions = Vec::new();
        for tri in f {
            for i in tri {
                positions.extend_from_slice(&v[i]);
            }
        }
        Mesh { positions }
    }

    #[test]
    fn cube_stats() {
        let s = cube(10.0, 20.0, 30.0).stats();
        assert_eq!(s.triangles, 12);
        assert_eq!(s.vertices, 8);
        assert!((s.volume - 6000.0).abs() < 1e-6);
        assert!((s.surface_area - 2.0 * (200.0 + 300.0 + 600.0)).abs() < 1e-6);
        assert!(!s.inverted);
        assert!((s.area_up - 200.0).abs() < 1e-6);
        assert!((s.area_down - 200.0).abs() < 1e-6);
        assert!((s.area_side - 2.0 * (300.0 + 600.0)).abs() < 1e-6);
        assert_eq!(s.size(), [10.0, 20.0, 30.0]);
    }
}

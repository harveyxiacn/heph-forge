//! Deterministic mesh simplification for automatic LOD generation.
//!
//! LODs are produced with grid-based vertex clustering: vertices are bucketed
//! into cubic cells, each occupied cell collapses to its centroid, degenerate
//! triangles are discarded and unused vertices are compacted. The cell size is
//! scanned in a fixed geometric progression until the triangle budget is met,
//! which makes the result fully deterministic and independent of hash-map
//! iteration order.

use crate::math::Vec3;
use crate::mesh::{RawMesh, RawSubMesh};
use std::collections::BTreeMap;

/// Fraction of LOD0 triangles targeted for LOD1.
pub const LOD1_TARGET_RATIO: f64 = 0.55;
/// Fraction of LOD1 triangles targeted for LOD2 (cascaded decimation).
pub const LOD2_TARGET_RATIO: f64 = 0.50;

/// Collapses vertices of `raw` with one clustering pass at `cell_size`.
fn cluster_raw(raw: &RawMesh, cell_size: f64, origin: Vec3) -> RawMesh {
    let mut out_submeshes = Vec::new();
    for sub in &raw.submeshes {
        if sub.indices.is_empty() || sub.positions.is_empty() {
            continue;
        }
        // Accumulate positions in f64 per spatial cell; BTreeMap gives a
        // deterministic vertex order sorted by cell coordinates.
        let mut cells: BTreeMap<(i64, i64, i64), ([f64; 3], u32)> = BTreeMap::new();
        for &p in &sub.positions {
            let key = (
                ((f64::from(p.x) - f64::from(origin.x)) / cell_size).floor() as i64,
                ((f64::from(p.y) - f64::from(origin.y)) / cell_size).floor() as i64,
                ((f64::from(p.z) - f64::from(origin.z)) / cell_size).floor() as i64,
            );
            let entry = cells.entry(key).or_insert(([0.0; 3], 0));
            entry.0[0] += f64::from(p.x);
            entry.0[1] += f64::from(p.y);
            entry.0[2] += f64::from(p.z);
            entry.1 += 1;
        }

        let mut key_to_new: BTreeMap<(i64, i64, i64), u32> = BTreeMap::new();
        let mut cell_positions: Vec<Vec3> = Vec::with_capacity(cells.len());
        for (key, (sum, count)) in &cells {
            let inv = 1.0 / f64::from(*count);
            let p = Vec3::new(
                (sum[0] * inv) as f32,
                (sum[1] * inv) as f32,
                (sum[2] * inv) as f32,
            );
            key_to_new.insert(*key, cell_positions.len() as u32);
            cell_positions.push(p);
        }

        // Remap vertices to their cell representatives.
        let mut remap: Vec<u32> = Vec::with_capacity(sub.positions.len());
        for &p in &sub.positions {
            let key = (
                ((f64::from(p.x) - f64::from(origin.x)) / cell_size).floor() as i64,
                ((f64::from(p.y) - f64::from(origin.y)) / cell_size).floor() as i64,
                ((f64::from(p.z) - f64::from(origin.z)) / cell_size).floor() as i64,
            );
            remap.push(key_to_new[&key]);
        }

        let mut indices: Vec<u32> = Vec::with_capacity(sub.indices.len());
        for tri in sub.indices.as_chunks::<3>().0 {
            let a = remap[tri[0] as usize];
            let b = remap[tri[1] as usize];
            let c = remap[tri[2] as usize];
            if a == b || b == c || a == c {
                continue;
            }
            let pa = cell_positions[a as usize];
            let pb = cell_positions[b as usize];
            let pc = cell_positions[c as usize];
            let cross = (pb - pa).cross(pc - pa);
            let area2 = cross.length();
            if area2.is_nan() || area2 <= 1.0e-12 {
                continue;
            }
            indices.extend_from_slice(&[a, b, c]);
        }
        if indices.is_empty() {
            continue;
        }

        // Compact away cell representatives that lost all their triangles.
        let mut used = vec![false; cell_positions.len()];
        for &i in &indices {
            used[i as usize] = true;
        }
        let mut compact = vec![u32::MAX; cell_positions.len()];
        let mut positions = Vec::new();
        for (old, &is_used) in used.iter().enumerate() {
            if is_used {
                compact[old] = positions.len() as u32;
                positions.push(cell_positions[old]);
            }
        }
        for i in &mut indices {
            *i = compact[*i as usize];
        }
        out_submeshes.push(RawSubMesh {
            material: sub.material,
            positions,
            indices,
        });
    }
    RawMesh {
        submeshes: out_submeshes,
    }
}

/// Simplifies `raw` until it has at most `target_triangles` triangles (and
/// strictly fewer than the input whenever a non-empty reduction exists).
///
/// Returns the input unchanged when it already satisfies the budget or cannot
/// be reduced without disappearing.
pub(crate) fn simplify_raw(raw: &RawMesh, target_triangles: usize) -> RawMesh {
    let input_tris = raw.triangle_count();
    if input_tris <= target_triangles || input_tris == 0 {
        return raw.clone();
    }
    let Some(bounds) = raw.bounds() else {
        return raw.clone();
    };
    let max_extent = bounds.extent().max_component();
    if !(max_extent.is_finite() && max_extent > 0.0) {
        return raw.clone();
    }
    let origin = bounds.min;
    // Fixed geometric cell-size schedule (fractions of the largest extent).
    const START_FRACTION: f64 = 0.015;
    const GROWTH: f64 = 1.16;
    const STEPS: usize = 52;

    let mut best: Option<RawMesh> = None;
    let mut best_tris = usize::MAX;
    let mut fraction = START_FRACTION;
    for _ in 0..STEPS {
        let cell = max_extent as f64 * fraction;
        let candidate = cluster_raw(raw, cell, origin);
        let tris = candidate.triangle_count();
        if tris == 0 {
            // Everything collapsed; larger cells cannot recover geometry.
            break;
        }
        if tris <= target_triangles && tris < input_tris {
            return candidate;
        }
        if tris < best_tris && tris < input_tris {
            best_tris = tris;
            best = Some(candidate);
        }
        fraction *= GROWTH;
    }
    best.unwrap_or_else(|| raw.clone())
}

/// Computes the triangle budget for LOD1 from the LOD0 triangle count.
pub(crate) fn lod1_budget(lod0_triangles: usize) -> usize {
    ((lod0_triangles as f64) * LOD1_TARGET_RATIO).floor() as usize
}

/// Computes the triangle budget for LOD2 from the LOD1 triangle count.
pub(crate) fn lod2_budget(lod1_triangles: usize) -> usize {
    if lod1_triangles <= 1 {
        return 0;
    }
    let ratio_target = ((lod1_triangles as f64) * LOD2_TARGET_RATIO).floor() as usize;
    ratio_target.min(lod1_triangles - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::finalize_raw;
    use crate::primitives;
    use crate::recipe::SurfaceOptions;

    fn sphere_raw() -> RawMesh {
        let g = primitives::sphere_geometry(1.0, 32, 20);
        RawMesh::single(0, g.positions, g.indices)
    }

    #[test]
    fn clustering_reduces_triangles_and_stays_within_bounds() {
        let raw = sphere_raw();
        let before = raw.triangle_count();
        let target = lod1_budget(before);
        let lod = simplify_raw(&raw, target);
        assert!(lod.triangle_count() > 0);
        assert!(
            lod.triangle_count() <= target,
            "{} > {target}",
            lod.triangle_count()
        );
        let b0 = raw.bounds().unwrap();
        let b1 = lod.bounds().unwrap();
        let pad = 1.0e-4;
        assert!(b1.min.x >= b0.min.x - pad && b1.max.x <= b0.max.x + pad);
        assert!(b1.min.y >= b0.min.y - pad && b1.max.y <= b0.max.y + pad);
        assert!(b1.min.z >= b0.min.z - pad && b1.max.z <= b0.max.z + pad);
    }

    #[test]
    fn simplification_is_deterministic() {
        let raw = sphere_raw();
        let target = lod1_budget(raw.triangle_count());
        let a = simplify_raw(&raw, target);
        let b = simplify_raw(&raw, target);
        assert_eq!(a.submeshes.len(), b.submeshes.len());
        for (sa, sb) in a.submeshes.iter().zip(&b.submeshes) {
            assert_eq!(sa.positions, sb.positions);
            assert_eq!(sa.indices, sb.indices);
        }
    }

    #[test]
    fn cascade_yields_strictly_decreasing_triangle_counts() {
        let lod0 = sphere_raw();
        let t0 = lod0.triangle_count();
        let lod1 = simplify_raw(&lod0, lod1_budget(t0));
        let t1 = lod1.triangle_count();
        let lod2 = simplify_raw(&lod1, lod2_budget(t1));
        let t2 = lod2.triangle_count();
        assert!(t0 > t1, "lod0 {t0} should exceed lod1 {t1}");
        assert!(t1 > t2, "lod1 {t1} should exceed lod2 {t2}");
        assert!(t2 > 0);
        // Finalization (normals + UVs) must still accept the simplified geometry.
        let mesh = finalize_raw(&lod2, SurfaceOptions::default()).unwrap();
        assert_eq!(mesh.triangle_count(), t2);
    }

    #[test]
    fn tiny_mesh_is_returned_unchanged_when_budget_not_reachable() {
        let g = primitives::box_geometry([1.0, 1.0, 1.0]);
        let raw = RawMesh::single(0, g.positions, g.indices);
        // A cube cannot be partially clustered: any cell size either keeps all
        // 12 triangles or collapses every vertex at once, so the input is kept.
        let same = simplify_raw(&raw, 0);
        assert_eq!(same.triangle_count(), raw.triangle_count());
        let reduced = simplify_raw(&raw, 4);
        assert_eq!(reduced.triangle_count(), raw.triangle_count());
    }

    #[test]
    fn multiple_materials_are_kept_separate() {
        let g1 = primitives::box_geometry([1.0, 1.0, 1.0]);
        let g2 = primitives::sphere_geometry(1.5, 24, 16);
        let mut raw = RawMesh::single(0, g1.positions, g1.indices);
        raw.push(RawMesh::single(2, g2.positions, g2.indices));
        let lod = simplify_raw(&raw, 40);
        assert!(lod.triangle_count() <= 40);
        assert_eq!(lod.submeshes.len(), 2);
        assert_eq!(lod.submeshes[0].material, 0);
        assert_eq!(lod.submeshes[1].material, 2);
    }
}

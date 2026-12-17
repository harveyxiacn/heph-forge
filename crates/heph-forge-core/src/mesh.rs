//! Indexed triangle meshes, raw geometry assembly and automatic surface
//! processing (crease-angle normals + box-projected UVs).

use crate::error::{ForgeError, Result};
use crate::math::{Aabb, Mat4, Vec3};
use crate::recipe::SurfaceOptions;
use std::collections::BTreeMap;

/// A single material submesh ready for export.
///
/// All parallel attribute arrays share the same length and `indices` is a
/// triangle list (`len % 3 == 0`) referencing them.
#[derive(Clone, Debug, PartialEq)]
pub struct SubMesh {
    /// Index into the recipe's effective material list.
    pub material: usize,
    /// Vertex positions `[x, y, z]` in world space.
    pub positions: Vec<[f32; 3]>,
    /// Unit vertex normals `[x, y, z]`.
    pub normals: Vec<[f32; 3]>,
    /// Box-projected texture coordinates `[u, v]`.
    pub uvs: Vec<[f32; 2]>,
    /// Triangle index list.
    pub indices: Vec<u32>,
}

impl SubMesh {
    /// Number of triangles in this submesh.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    /// Number of vertices in this submesh.
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }
}

/// A finalized mesh made of one or more material submeshes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Material submeshes, ordered by material index.
    pub submeshes: Vec<SubMesh>,
}

impl Mesh {
    /// Total triangle count over all submeshes.
    pub fn triangle_count(&self) -> usize {
        self.submeshes.iter().map(SubMesh::triangle_count).sum()
    }

    /// Total vertex count over all submeshes.
    pub fn vertex_count(&self) -> usize {
        self.submeshes.iter().map(SubMesh::vertex_count).sum()
    }

    /// Number of material submeshes.
    pub fn submesh_count(&self) -> usize {
        self.submeshes.len()
    }

    /// World-space axis-aligned bounds of every vertex, or `None` when empty.
    pub fn bounds(&self) -> Option<Aabb> {
        let mut bounds: Option<Aabb> = None;
        for sm in &self.submeshes {
            for p in &sm.positions {
                let p = Vec3::from_array(*p);
                bounds = Some(match bounds {
                    None => Aabb { min: p, max: p },
                    Some(b) => Aabb {
                        min: b.min.min(p),
                        max: b.max.max(p),
                    },
                });
            }
        }
        bounds
    }

    /// Checks all structural invariants required by the exporter.
    pub fn validate(&self) -> Result<()> {
        if self.submeshes.is_empty() {
            return Err(ForgeError::Mesh("mesh has no submeshes".to_string()));
        }
        for (si, sm) in self.submeshes.iter().enumerate() {
            let n = sm.positions.len();
            if n == 0 {
                return Err(ForgeError::Mesh(format!("submesh {si} has no vertices")));
            }
            if sm.normals.len() != n || sm.uvs.len() != n {
                return Err(ForgeError::Mesh(format!(
                    "submesh {si} attribute arrays have mismatched lengths"
                )));
            }
            if sm.indices.is_empty() || !sm.indices.len().is_multiple_of(3) {
                return Err(ForgeError::Mesh(format!(
                    "submesh {si} index count must be a non-zero multiple of 3"
                )));
            }
            for (vi, p) in sm.positions.iter().enumerate() {
                if !p.iter().all(|c| c.is_finite()) {
                    return Err(ForgeError::Mesh(format!(
                        "submesh {si} vertex {vi} has a non-finite position"
                    )));
                }
            }
            for (vi, normal) in sm.normals.iter().enumerate() {
                let v = Vec3::from_array(*normal);
                if !v.is_finite() || (v.length() - 1.0).abs() > 1e-3 {
                    return Err(ForgeError::Mesh(format!(
                        "submesh {si} vertex {vi} has a non-unit normal"
                    )));
                }
            }
            for (vi, uv) in sm.uvs.iter().enumerate() {
                if !uv.iter().all(|c| c.is_finite()) {
                    return Err(ForgeError::Mesh(format!(
                        "submesh {si} vertex {vi} has a non-finite UV"
                    )));
                }
            }
            for (ii, idx) in sm.indices.iter().enumerate() {
                if *idx as usize >= n {
                    return Err(ForgeError::Mesh(format!(
                        "submesh {si} index {ii} ({idx}) is out of range (vertex count {n})"
                    )));
                }
            }
        }
        Ok(())
    }
}

/// Unprocessed indexed geometry with one slot per material.
///
/// Primitives, SDF extraction and transforms all operate on raw meshes;
/// normals and UVs are generated once at the end by [`finalize_raw`].
#[derive(Clone, Debug, Default)]
pub(crate) struct RawSubMesh {
    pub material: usize,
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
}

/// A collection of raw submeshes, merged per material and sorted by material.
#[derive(Clone, Debug, Default)]
pub(crate) struct RawMesh {
    pub submeshes: Vec<RawSubMesh>,
}

impl RawMesh {
    /// Creates a raw mesh from one material slot.
    pub fn single(material: usize, positions: Vec<Vec3>, indices: Vec<u32>) -> Self {
        Self {
            submeshes: vec![RawSubMesh {
                material,
                positions,
                indices,
            }],
        }
    }

    /// Number of triangles (degenerate ones included until finalization).
    pub fn triangle_count(&self) -> usize {
        self.submeshes.iter().map(|s| s.indices.len() / 3).sum()
    }

    /// Merges `other` into `self`, concatenating geometry per material.
    pub fn push(&mut self, other: RawMesh) {
        for sub in other.submeshes {
            if sub.indices.is_empty() {
                continue;
            }
            if let Some(existing) = self
                .submeshes
                .iter_mut()
                .find(|s| s.material == sub.material)
            {
                let base = existing.positions.len() as u32;
                existing.positions.extend(sub.positions);
                existing
                    .indices
                    .extend(sub.indices.into_iter().map(|i| i + base));
            } else {
                self.submeshes.push(sub);
            }
        }
        self.submeshes.sort_by_key(|s| s.material);
    }

    /// Axis-aligned bounds of all raw positions.
    pub fn bounds(&self) -> Option<Aabb> {
        let mut bounds: Option<Aabb> = None;
        for sub in &self.submeshes {
            for &p in &sub.positions {
                bounds = Some(match bounds {
                    None => Aabb { min: p, max: p },
                    Some(b) => Aabb {
                        min: b.min.min(p),
                        max: b.max.max(p),
                    },
                });
            }
        }
        bounds
    }

    /// Applies an affine transform to every position.
    ///
    /// Negative-determinant transforms flip triangle winding so that the
    /// resulting faces keep facing outward.
    pub fn transformed(&self, m: &Mat4) -> Result<Self> {
        let det = m.determinant();
        if !det.is_finite() || det.abs() < 1e-20 {
            return Err(ForgeError::Mesh(
                "transform is singular and cannot be applied to geometry".to_string(),
            ));
        }
        let flip = det < 0.0;
        let mut out = Vec::with_capacity(self.submeshes.len());
        for sub in &self.submeshes {
            let mut positions = Vec::with_capacity(sub.positions.len());
            for &p in &sub.positions {
                let q = m.transform_point(p);
                if !q.is_finite() {
                    return Err(ForgeError::Mesh(
                        "transform produced a non-finite position".to_string(),
                    ));
                }
                positions.push(q);
            }
            let mut indices = sub.indices.clone();
            if flip {
                for tri in indices.as_chunks_mut::<3>().0 {
                    tri.swap(1, 2);
                }
            }
            out.push(RawSubMesh {
                material: sub.material,
                positions,
                indices,
            });
        }
        Ok(Self { submeshes: out })
    }
}

/// Maximum incident faces considered when averaging corner normals. Raw
/// primitives rarely exceed this; the cap keeps worst-case cost bounded.
const MAX_INCIDENT_FACES: usize = 64;

#[inline]
fn canonical_bits(v: f32) -> u32 {
    if v == 0.0 {
        0.0f32.to_bits()
    } else {
        v.to_bits()
    }
}

/// Computes smooth/hard normals and box-projected UVs, returning an indexed
/// render mesh.
///
/// Normals: every triangle corner averages the area-weighted normals of all
/// faces sharing its raw vertex whose normal is within `smoothing_angle` of
/// the corner's face normal. Corners with different smoothing groups or UV
/// projections are split into separate vertices, which yields hard edges on
/// boxes/cylinder caps and smooth shading on curved surfaces.
///
/// UVs: per-face box projection along the face normal's dominant axis, scaled
/// by `uv_scale` in world units.
pub(crate) fn finalize_raw(raw: &RawMesh, surface: SurfaceOptions) -> Result<Mesh> {
    let crease_cos = surface.smoothing_angle.to_radians().cos() - 1.0e-6;
    let uv_scale = surface.uv_scale;
    let mut mesh = Mesh {
        submeshes: Vec::new(),
    };

    for (si, raw_sub) in raw.submeshes.iter().enumerate() {
        let vcount = raw_sub.positions.len();
        // Gather non-degenerate triangles and per-face data.
        let mut tris: Vec<[u32; 3]> = Vec::with_capacity(raw_sub.indices.len() / 3);
        let mut face_normals: Vec<Vec3> = Vec::new();
        let mut face_weights: Vec<f32> = Vec::new();
        for (ti, tri) in raw_sub.indices.as_chunks::<3>().0.iter().enumerate() {
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            if a as usize >= vcount || b as usize >= vcount || c as usize >= vcount {
                return Err(ForgeError::Mesh(format!(
                    "submesh {si} triangle {ti} references a missing vertex"
                )));
            }
            if a == b || b == c || a == c {
                continue;
            }
            let pa = raw_sub.positions[a as usize];
            let pb = raw_sub.positions[b as usize];
            let pc = raw_sub.positions[c as usize];
            let cross = (pb - pa).cross(pc - pa);
            let len = cross.length();
            if !len.is_finite() || len <= 1.0e-12 {
                continue;
            }
            tris.push([a, b, c]);
            face_normals.push(cross / len);
            face_weights.push(len * 0.5);
        }
        if tris.is_empty() {
            continue;
        }

        // Vertex -> incident face adjacency (in deterministic face order).
        let mut incident: Vec<Vec<u32>> = vec![Vec::new(); vcount];
        for (fi, tri) in tris.iter().enumerate() {
            for &v in tri {
                let list = &mut incident[v as usize];
                if list.len() < MAX_INCIDENT_FACES {
                    list.push(fi as u32);
                }
            }
        }

        let mut positions: Vec<[f32; 3]> = Vec::new();
        let mut normals: Vec<[f32; 3]> = Vec::new();
        let mut uvs: Vec<[f32; 2]> = Vec::new();
        let mut indices: Vec<u32> = Vec::with_capacity(tris.len() * 3);
        let mut weld: BTreeMap<(u32, u32, u32, u32, u32, u32), u32> = BTreeMap::new();

        for (fi, tri) in tris.iter().enumerate() {
            let fnormal = face_normals[fi];
            let sign_x = if fnormal.x >= 0.0 { 1.0f32 } else { -1.0f32 };
            let sign_y = if fnormal.y >= 0.0 { 1.0f32 } else { -1.0f32 };
            let sign_z = if fnormal.z >= 0.0 { 1.0f32 } else { -1.0f32 };
            let ax = fnormal.x.abs();
            let ay = fnormal.y.abs();
            let az = fnormal.z.abs();

            for &vid in tri {
                let p = raw_sub.positions[vid as usize];
                // Crease-angle smooth normal.
                let mut sum = Vec3::ZERO;
                for &gi in &incident[vid as usize] {
                    let gi = gi as usize;
                    if face_normals[gi].dot(fnormal) >= crease_cos {
                        sum = sum + face_normals[gi] * face_weights[gi];
                    }
                }
                let mut n = sum.try_normalize().unwrap_or(fnormal);
                // Canonicalize signed zero so bit keys are stable.
                if n.x == 0.0 {
                    n.x = 0.0;
                }
                if n.y == 0.0 {
                    n.y = 0.0;
                }
                if n.z == 0.0 {
                    n.z = 0.0;
                }

                // Box projection driven by the geometric face normal.
                let (u, v) = if ax >= ay && ax >= az {
                    (-sign_x * p.z, p.y)
                } else if ay >= ax && ay >= az {
                    (p.x, -sign_y * p.z)
                } else {
                    (sign_z * p.x, p.y)
                };
                let uv = [u * uv_scale, v * uv_scale];
                let uv0 = if uv[0] == 0.0 { 0.0 } else { uv[0] };
                let uv1 = if uv[1] == 0.0 { 0.0 } else { uv[1] };

                let key = (
                    vid,
                    canonical_bits(n.x),
                    canonical_bits(n.y),
                    canonical_bits(n.z),
                    canonical_bits(uv0),
                    canonical_bits(uv1),
                );
                let index = match weld.get(&key) {
                    Some(&idx) => idx,
                    None => {
                        let idx = positions.len() as u32;
                        positions.push(p.to_array());
                        normals.push(n.to_array());
                        uvs.push(uv);
                        weld.insert(key, idx);
                        idx
                    }
                };
                indices.push(index);
            }
        }

        if !indices.is_empty() {
            mesh.submeshes.push(SubMesh {
                material: raw_sub.material,
                positions,
                normals,
                uvs,
                indices,
            });
        }
    }

    if mesh.submeshes.is_empty() {
        return Err(ForgeError::Mesh(
            "geometry produced no renderable triangles".to_string(),
        ));
    }
    mesh.validate()?;
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::SurfaceOptions;

    fn quad_raw() -> RawMesh {
        // Two triangles forming a 2x1 quad in the XY plane facing +Z.
        RawMesh::single(
            0,
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 1.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            ],
            vec![0, 1, 2, 0, 2, 3],
        )
    }

    #[test]
    fn finalize_computes_normals_and_box_uvs() {
        let mesh = finalize_raw(&quad_raw(), SurfaceOptions::default()).unwrap();
        assert_eq!(mesh.triangle_count(), 2);
        let sm = &mesh.submeshes[0];
        assert_eq!(sm.vertex_count(), 4);
        for n in &sm.normals {
            assert!((Vec3::from_array(*n) - Vec3::Z).length() < 1e-6);
        }
        let mut us: Vec<f32> = sm.uvs.iter().map(|uv| uv[0]).collect();
        us.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(us, vec![0.0, 0.0, 2.0, 2.0]);
        let mut vs: Vec<f32> = sm.uvs.iter().map(|uv| uv[1]).collect();
        vs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(vs, vec![0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn finalize_respects_uv_scale_and_drops_degenerate_triangles() {
        let mut raw = quad_raw();
        raw.submeshes[0].indices.extend([0, 0, 1, 0, 2, 2]);
        let surface = SurfaceOptions {
            smoothing_angle: 30.0,
            uv_scale: 0.5,
        };
        let mesh = finalize_raw(&raw, surface).unwrap();
        assert_eq!(mesh.triangle_count(), 2);
        let max_u = mesh.submeshes[0]
            .uvs
            .iter()
            .map(|uv| uv[0])
            .fold(f32::MIN, f32::max);
        assert!((max_u - 1.0).abs() < 1e-6);
    }

    #[test]
    fn hard_edge_splits_vertices_smooth_edge_does_not() {
        // Book-fold: two triangles sharing an edge with a 90 degree crease.
        let raw = RawMesh::single(
            0,
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            vec![0, 1, 2, 0, 3, 1],
        );
        let hard = finalize_raw(&raw, SurfaceOptions::default()).unwrap();
        // Shared vertices 0 and 1 must be duplicated because of the 90 degree crease.
        assert_eq!(hard.submeshes[0].vertex_count(), 6);

        let soft = finalize_raw(
            &raw,
            SurfaceOptions {
                smoothing_angle: 120.0,
                uv_scale: 1.0,
            },
        )
        .unwrap();
        // All corners smooth together; box projection still splits the faces.
        let mut smoothed_shared = 0;
        for n in &soft.submeshes[0].normals {
            let n = Vec3::from_array(*n);
            if n.y.abs() > 0.1 && n.z.abs() > 0.1 {
                smoothed_shared += 1;
            }
        }
        assert!(smoothed_shared >= 2);
        assert!(soft.submeshes[0].vertex_count() <= 8);
    }

    #[test]
    fn transform_flips_winding_for_mirror() {
        let raw = quad_raw();
        let mirrored = raw
            .transformed(&Mat4::mirror(crate::math::Axis::X))
            .unwrap();
        // Triangle (0,1,2) becomes (0,2,1) after both reflection and flip.
        assert_eq!(&mirrored.submeshes[0].indices[0..3], &[0, 2, 1]);
        let mesh = finalize_raw(&mirrored, SurfaceOptions::default()).unwrap();
        for n in &mesh.submeshes[0].normals {
            assert!((Vec3::from_array(*n) - Vec3::Z).length() < 1e-6);
        }
    }

    #[test]
    fn raw_push_merges_by_material() {
        let mut a = RawMesh::single(1, vec![Vec3::ZERO; 3], vec![0, 1, 2]);
        let b = RawMesh::single(0, vec![Vec3::ONE; 3], vec![0, 1, 2]);
        let c = RawMesh::single(1, vec![Vec3::X; 3], vec![0, 1, 2]);
        a.push(b);
        a.push(c);
        assert_eq!(a.submeshes.len(), 2);
        assert_eq!(a.submeshes[0].material, 0);
        assert_eq!(a.submeshes[1].material, 1);
        assert_eq!(a.submeshes[1].positions.len(), 6);
        assert_eq!(a.submeshes[1].indices[3..6], [3, 4, 5]);
    }

    #[test]
    fn mesh_validate_catches_bad_normals_and_indices() {
        let mesh = finalize_raw(&quad_raw(), SurfaceOptions::default()).unwrap();
        mesh.validate().unwrap();
        let mut bad = mesh.clone();
        bad.submeshes[0].indices[0] = 99;
        assert!(bad.validate().is_err());
        let mut bad = mesh.clone();
        bad.submeshes[0].normals[0] = [0.0, 0.0, 0.0];
        assert!(bad.validate().is_err());
    }
}

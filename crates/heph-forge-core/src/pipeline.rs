//! The Forge build pipeline: recipe evaluation -> LOD generation -> surface
//! processing -> colliders -> content hash -> glTF 2.0 binary export.

use crate::collider::{Colliders, DEFAULT_MAX_SIMPLIFIED_VERTICES, generate_colliders};
use crate::error::{ForgeError, Result};
use crate::glb::{GlbInfo, build_glb as build_glb_bytes};
use crate::math::{Mat4, Vec3};
use crate::mesh::{RawMesh, finalize_raw};
use crate::primitives;
use crate::recipe::{ForgeRecipe, MaterialDef, Node, SurfaceOptions};
use crate::rig::BoneDef;
use crate::sdf::{compile_sdf, marching_cubes, sample_sdf};
use crate::simplify::{lod1_budget, lod2_budget, simplify_raw};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// Hard cap on raw triangles before LOD generation (guards against runaway recipes).
pub const MAX_RAW_TRIANGLES: usize = 4_000_000;

/// Number of LOD levels generated for every asset (LOD0, LOD1, LOD2).
pub const LOD_COUNT: usize = 3;

// ---------------------------------------------------------------------------
// Node evaluation
// ---------------------------------------------------------------------------

fn primitive_raw(recipe: &ForgeRecipe, node: &Node, g: primitives::Geometry) -> Result<RawMesh> {
    let material = recipe.material_index(node.material())?;
    Ok(RawMesh::single(material, g.positions, g.indices))
}

fn sdf_raw(recipe: &ForgeRecipe, node: &Node) -> Result<RawMesh> {
    let sampling = node
        .sdf_sampling()
        .ok_or_else(|| ForgeError::Sdf("node is not an SDF operation".to_string()))?;
    let (expr, auto_bounds) = compile_sdf(node)?;
    let grid = sample_sdf(&expr, auto_bounds, sampling)?;
    let mut raw = marching_cubes(&grid)?;
    let material = recipe.material_index(node.material())?;
    for sub in &mut raw.submeshes {
        sub.material = material;
    }
    Ok(raw)
}

/// Evaluates a modeling node tree into raw, per-material indexed geometry.
pub(crate) fn evaluate_node(recipe: &ForgeRecipe, node: &Node) -> Result<RawMesh> {
    match node {
        Node::Box { size, .. } => primitive_raw(recipe, node, primitives::box_geometry(*size)),
        Node::Sphere {
            radius,
            segments,
            rings,
            ..
        } => primitive_raw(
            recipe,
            node,
            primitives::sphere_geometry(*radius, *segments, *rings),
        ),
        Node::Cylinder {
            radius,
            height,
            segments,
            ..
        } => primitive_raw(
            recipe,
            node,
            primitives::cylinder_geometry(*radius, *height, *segments),
        ),
        Node::Cone {
            radius,
            height,
            segments,
            ..
        } => primitive_raw(
            recipe,
            node,
            primitives::cone_geometry(*radius, *height, *segments),
        ),
        Node::Torus {
            radius,
            tube,
            segments,
            tube_segments,
            ..
        } => primitive_raw(
            recipe,
            node,
            primitives::torus_geometry(*radius, *tube, *segments, *tube_segments),
        ),
        Node::Arch {
            width,
            height,
            depth,
            segments,
            ..
        } => primitive_raw(
            recipe,
            node,
            primitives::arch_geometry(*width, *height, *depth, *segments),
        ),
        Node::Transform {
            translation,
            rotation,
            scale,
            child,
        } => {
            let m = Mat4::from_trs(
                Vec3::from_array(*translation),
                Vec3::from_array(*rotation),
                Vec3::from_array(scale.to_array()),
            );
            evaluate_node(recipe, child)?.transformed(&m)
        }
        Node::Array {
            count,
            offset,
            rotation_step,
            child,
        } => {
            let child_raw = evaluate_node(recipe, child)?;
            let offset = Vec3::from_array(*offset);
            let rot = Vec3::from_array(*rotation_step);
            let mut out = RawMesh::default();
            for i in 0..*count {
                let fi = i as f32;
                let m = Mat4::from_translation(offset * fi).mul(&Mat4::from_euler_deg(rot * fi));
                out.push(child_raw.transformed(&m)?);
            }
            Ok(out)
        }
        Node::Mirror { axis, child } => {
            let child_raw = evaluate_node(recipe, child)?;
            let mut out = child_raw.transformed(&Mat4::mirror(*axis))?;
            out.push(child_raw);
            Ok(out)
        }
        Node::Group { children } => {
            let mut out = RawMesh::default();
            for c in children {
                out.push(evaluate_node(recipe, c)?);
            }
            Ok(out)
        }
        Node::SdfUnion { .. }
        | Node::SdfSubtract { .. }
        | Node::SdfIntersect { .. }
        | Node::SdfSmoothUnion { .. } => sdf_raw(recipe, node),
    }
}

// ---------------------------------------------------------------------------
// Public asset types
// ---------------------------------------------------------------------------

/// Deterministic statistics of a forged asset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetStats {
    /// Triangle counts of `[LOD0, LOD1, LOD2]`.
    pub lod_triangles: [usize; 3],
    /// Vertex counts of `[LOD0, LOD1, LOD2]` after normal/UV splitting.
    pub lod_vertices: [usize; 3],
    /// Number of material submeshes in each LOD.
    pub lod_submeshes: [usize; 3],
    /// Number of effective materials.
    pub materials: usize,
    /// Number of convex hull vertices.
    pub hull_vertices: usize,
    /// Number of convex hull triangles.
    pub hull_triangles: usize,
    /// Number of simplified collision vertices.
    pub simplified_vertices: usize,
}

/// Wall-clock phase timings of one build. Never part of the content hash.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuildTimings {
    /// Total build time in microseconds.
    pub total_us: u64,
    /// Recipe validation + node evaluation + SDF meshing.
    pub evaluate_us: u64,
    /// LOD1/LOD2 simplification (including cascade).
    pub simplify_us: u64,
    /// Normal + UV finalization of all LODs.
    pub surface_us: u64,
    /// Collider generation.
    pub collider_us: u64,
    /// Content hashing + GLB export.
    pub export_us: u64,
}

impl BuildTimings {
    /// Total build time in milliseconds.
    pub fn total_ms(&self) -> f64 {
        self.total_us as f64 / 1000.0
    }
}

/// The complete result of forging a [`ForgeRecipe`].
#[derive(Clone, Debug)]
pub struct ForgedAsset {
    /// Logical recipe name.
    pub recipe_name: String,
    /// Effective materials in submesh/GLB material-index order.
    pub materials: Vec<MaterialDef>,
    /// Optional hierarchical skeleton copied from the recipe.
    pub skeleton: Vec<BoneDef>,
    /// Deterministic BLAKE3 content hash (64 lowercase hex chars) covering the
    /// recipe name, materials, skeleton, all three LOD meshes and all colliders.
    pub content_hash: String,
    /// BLAKE3 hash (hex) of [`ForgedAsset::glb`].
    pub glb_hash: String,
    /// Generated meshes for LOD0 (full), LOD1 and LOD2.
    pub lods: [crate::mesh::Mesh; 3],
    /// Automatically generated collision proxies.
    pub colliders: Colliders,
    /// Deterministic geometry statistics.
    pub stats: AssetStats,
    /// Default GLB export (LOD0), byte-identical for identical recipes.
    pub glb: Vec<u8>,
    /// Phase timings from this particular build.
    pub timings: BuildTimings,
}

impl ForgedAsset {
    /// Returns the default LOD0 `.glb` bytes.
    pub fn glb(&self) -> &[u8] {
        &self.glb
    }

    /// Returns one of the generated LOD meshes (`0..=2`).
    pub fn lod(&self, lod: usize) -> Result<&crate::mesh::Mesh> {
        self.lods.get(lod).ok_or(ForgeError::InvalidLod(lod))
    }

    /// Exports the `.glb` bytes for a chosen LOD (`0..=2`). `lod == 0` is
    /// byte-identical to [`ForgedAsset::glb`].
    pub fn export_glb(&self, lod: usize) -> Result<Vec<u8>> {
        export_glb(self, lod)
    }

    /// Validates and summarizes [`ForgedAsset::glb`].
    pub fn inspect_glb(&self) -> Result<GlbInfo> {
        crate::glb::validate_glb(&self.glb)
    }

    /// Returns the raw 32-byte content hash.
    pub fn content_hash_bytes(&self) -> Option<[u8; 32]> {
        decode_hex_32(&self.content_hash)
    }

    /// Total wall-clock build time in milliseconds.
    pub fn build_ms(&self) -> f64 {
        self.timings.total_ms()
    }
}

fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    let bytes = hex.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, chunk) in bytes.as_chunks::<2>().0.iter().enumerate() {
        let hi = (chunk[0] as char).to_digit(16)?;
        let lo = (chunk[1] as char).to_digit(16)?;
        out[i] = ((hi << 4) | lo) as u8;
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Deterministic content hashing
// ---------------------------------------------------------------------------

#[inline]
fn hash_f32(hasher: &mut blake3::Hasher, v: f32) {
    let canonical = if v == 0.0 { 0.0f32 } else { v };
    hasher.update(&canonical.to_bits().to_le_bytes());
}

fn hash_str(hasher: &mut blake3::Hasher, s: &str) {
    hasher.update(&(s.len() as u64).to_le_bytes());
    hasher.update(s.as_bytes());
}

fn hash_mesh(hasher: &mut blake3::Hasher, mesh: &crate::mesh::Mesh) {
    hasher.update(&(mesh.submeshes.len() as u64).to_le_bytes());
    for sm in &mesh.submeshes {
        hasher.update(&(sm.material as u64).to_le_bytes());
        hasher.update(&(sm.positions.len() as u64).to_le_bytes());
        for p in &sm.positions {
            for c in p {
                hash_f32(hasher, *c);
            }
        }
        for n in &sm.normals {
            for c in n {
                hash_f32(hasher, *c);
            }
        }
        for uv in &sm.uvs {
            for c in uv {
                hash_f32(hasher, *c);
            }
        }
        hasher.update(&(sm.indices.len() as u64).to_le_bytes());
        for &i in &sm.indices {
            hasher.update(&i.to_le_bytes());
        }
    }
}

/// Computes the deterministic asset content hash. The domain-separated byte
/// stream covers recipe name, materials, all LOD meshes and all colliders.
fn compute_content_hash(
    recipe_name: &str,
    materials: &[MaterialDef],
    skeleton: &[BoneDef],
    lods: &[crate::mesh::Mesh; 3],
    colliders: &Colliders,
) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"heph-forge.asset.v1\0");
    hash_str(&mut h, recipe_name);
    h.update(&(materials.len() as u64).to_le_bytes());
    for m in materials {
        hash_str(&mut h, &m.name);
        for c in m.base_color {
            hash_f32(&mut h, c);
        }
        hash_f32(&mut h, m.metallic);
        hash_f32(&mut h, m.roughness);
        for c in m.emissive {
            hash_f32(&mut h, c);
        }
        if let Some(strength) = m.emissive_strength {
            h.update(&[1]);
            hash_f32(&mut h, strength);
        } else {
            h.update(&[0]);
        }
        if let Some(pattern) = m.pattern {
            h.update(&[1]);
            hash_str(&mut h, pattern.as_str());
        } else {
            h.update(&[0]);
        }
    }
    if !skeleton.is_empty() {
        h.update(b"skel\0");
        h.update(&(skeleton.len() as u64).to_le_bytes());
        for bone in skeleton {
            hash_str(&mut h, &bone.name);
            match bone.parent {
                Some(p) => {
                    h.update(&[1]);
                    h.update(&(p as u64).to_le_bytes());
                }
                None => {
                    h.update(&[0]);
                }
            }
            for c in bone.head.iter().chain(bone.tail.iter()) {
                hash_f32(&mut h, *c);
            }
        }
    }
    for lod in lods {
        hash_mesh(&mut h, lod);
    }
    for c in colliders.aabb.min.iter().chain(colliders.aabb.max.iter()) {
        hash_f32(&mut h, *c);
    }
    h.update(&(colliders.convex_hull.vertices.len() as u64).to_le_bytes());
    for v in &colliders.convex_hull.vertices {
        for c in v {
            hash_f32(&mut h, *c);
        }
    }
    h.update(&(colliders.convex_hull.triangles.len() as u64).to_le_bytes());
    for t in &colliders.convex_hull.triangles {
        for &i in t {
            h.update(&i.to_le_bytes());
        }
    }
    h.update(&(colliders.simplified_vertices.len() as u64).to_le_bytes());
    for v in &colliders.simplified_vertices {
        for c in v {
            hash_f32(&mut h, *c);
        }
    }
    h.finalize().to_hex().to_string()
}

/// Computes the lowercase hex BLAKE3 hash of arbitrary bytes.
pub fn blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

// ---------------------------------------------------------------------------
// Build entry points
// ---------------------------------------------------------------------------

/// Forges a recipe into a complete [`ForgedAsset`]: evaluated geometry,
/// LOD0/LOD1/LOD2, normals + box UVs, colliders, deterministic content hash
/// and the default LOD0 `.glb`.
pub fn build_asset(recipe: &ForgeRecipe) -> Result<ForgedAsset> {
    let start = Instant::now();
    recipe.validate()?;
    let materials = recipe.effective_materials();

    // 1. Evaluate the node tree into raw geometry.
    let t = Instant::now();
    let raw0 = evaluate_node(recipe, &recipe.root)?;
    let raw_tris = raw0.triangle_count();
    if raw_tris == 0 {
        return Err(ForgeError::Mesh(
            "recipe evaluated to an empty mesh".to_string(),
        ));
    }
    if raw_tris > MAX_RAW_TRIANGLES {
        return Err(ForgeError::Mesh(format!(
            "recipe produced {raw_tris} raw triangles, exceeding the limit of {MAX_RAW_TRIANGLES}"
        )));
    }
    let evaluate_us = t.elapsed().as_micros() as u64;

    // 2. Automatic LOD cascade.
    let t = Instant::now();
    let t0 = raw0.triangle_count();
    let raw1 = simplify_raw(&raw0, lod1_budget(t0));
    let t1 = raw1.triangle_count();
    let raw2 = simplify_raw(&raw1, lod2_budget(t1));
    let simplify_us = t.elapsed().as_micros() as u64;

    // 3. Normals + box-projected UVs for every LOD.
    let t = Instant::now();
    let surface: SurfaceOptions = recipe.surface;
    let lod0 = finalize_raw(&raw0, surface)?;
    let lod1 = finalize_raw(&raw1, surface)?;
    let lod2 = finalize_raw(&raw2, surface)?;
    let surface_us = t.elapsed().as_micros() as u64;

    // 4. Colliders from LOD0.
    let t = Instant::now();
    let colliders = generate_colliders(&lod0, DEFAULT_MAX_SIMPLIFIED_VERTICES)?;
    let collider_us = t.elapsed().as_micros() as u64;

    let stats = AssetStats {
        lod_triangles: [
            lod0.triangle_count(),
            lod1.triangle_count(),
            lod2.triangle_count(),
        ],
        lod_vertices: [
            lod0.vertex_count(),
            lod1.vertex_count(),
            lod2.vertex_count(),
        ],
        lod_submeshes: [
            lod0.submesh_count(),
            lod1.submesh_count(),
            lod2.submesh_count(),
        ],
        materials: materials.len(),
        hull_vertices: colliders.convex_hull.vertex_count(),
        hull_triangles: colliders.convex_hull.triangle_count(),
        simplified_vertices: colliders.simplified_vertices.len(),
    };

    // 5. Deterministic hash + default GLB export.
    let t = Instant::now();
    let lods = [lod0, lod1, lod2];
    let skeleton = recipe.skeleton.clone();
    let content_hash = compute_content_hash(&recipe.name, &materials, &skeleton, &lods, &colliders);
    let glb = build_glb_bytes(
        &recipe.name,
        &materials,
        &skeleton,
        &lods,
        &colliders,
        &stats,
        &content_hash,
        0,
    )?;
    let glb_hash = blake3_hex(&glb);
    let export_us = t.elapsed().as_micros() as u64;

    let timings = BuildTimings {
        total_us: start.elapsed().as_micros() as u64,
        evaluate_us,
        simplify_us,
        surface_us,
        collider_us,
        export_us,
    };

    Ok(ForgedAsset {
        recipe_name: recipe.name.clone(),
        materials,
        skeleton,
        content_hash,
        glb_hash,
        lods,
        colliders,
        stats,
        glb,
        timings,
    })
}

/// Parses a recipe from JSON text and forges it in one call.
pub fn build_asset_json(json: &str) -> Result<ForgedAsset> {
    let recipe = ForgeRecipe::from_json(json)?;
    build_asset(&recipe)
}

/// Forges a recipe and returns its default LOD0 `.glb` bytes.
pub fn build_glb(recipe: &ForgeRecipe) -> Result<Vec<u8>> {
    Ok(build_asset(recipe)?.glb)
}

/// Exports a `.glb` for a chosen LOD of an already forged asset.
pub fn export_glb(asset: &ForgedAsset, lod: usize) -> Result<Vec<u8>> {
    if lod >= LOD_COUNT {
        return Err(ForgeError::InvalidLod(lod));
    }
    build_glb_bytes(
        &asset.recipe_name,
        &asset.materials,
        &asset.skeleton,
        &asset.lods,
        &asset.colliders,
        &asset.stats,
        &asset.content_hash,
        lod,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recipe::Scale;

    fn box_recipe() -> ForgeRecipe {
        ForgeRecipe {
            name: "unit".to_string(),
            version: 1,
            materials: Vec::new(),
            surface: SurfaceOptions::default(),
            skeleton: Vec::new(),
            root: Node::Box {
                size: [1.0, 1.0, 1.0],
                material: None,
            },
        }
    }

    #[test]
    fn build_box_asset_produces_valid_outputs() {
        let asset = build_asset(&box_recipe()).unwrap();
        assert_eq!(asset.lods.len(), 3);
        assert_eq!(asset.stats.lod_triangles[0], 12);
        assert_eq!(asset.lods[0].submeshes.len(), 1);
        assert_eq!(asset.content_hash.len(), 64);
        assert!(asset.content_hash_bytes().is_some());
        assert_eq!(asset.glb_hash, blake3_hex(&asset.glb));
        assert_eq!(export_glb(&asset, 0).unwrap(), asset.glb);
        let info = asset.inspect_glb().unwrap();
        assert_eq!(info.triangles, 12);
        assert_eq!(info.vertices, 24);
        assert_eq!(asset.colliders.aabb.min, [-0.5, -0.5, -0.5]);
        assert_eq!(asset.colliders.aabb.max, [0.5, 0.5, 0.5]);
        assert_eq!(asset.colliders.convex_hull.vertex_count(), 8);
        assert_eq!(asset.colliders.convex_hull.triangle_count(), 12);
    }

    #[test]
    fn identical_builds_are_byte_identical_and_have_equal_hashes() {
        let a = build_asset(&box_recipe()).unwrap();
        let b = build_asset(&box_recipe()).unwrap();
        assert_eq!(a.glb, b.glb);
        assert_eq!(a.content_hash, b.content_hash);
        assert_eq!(a.glb_hash, b.glb_hash);
        assert_eq!(a.glb_hash, blake3_hex(&b.glb));
    }

    #[test]
    fn recipe_changes_change_the_content_hash() {
        let a = build_asset(&box_recipe()).unwrap();
        let mut recipe = box_recipe();
        recipe.root = Node::Transform {
            translation: [1.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: Scale::Uniform(1.0),
            child: Box::new(recipe.root.clone()),
        };
        let b = build_asset(&recipe).unwrap();
        assert_ne!(a.content_hash, b.content_hash);
        assert_ne!(a.glb, b.glb);
    }

    #[test]
    fn invalid_recipe_is_rejected_by_build() {
        let mut recipe = box_recipe();
        recipe.root = Node::Sphere {
            radius: -1.0,
            segments: 8,
            rings: 6,
            material: None,
        };
        assert!(matches!(
            build_asset(&recipe),
            Err(ForgeError::InvalidRecipe(_))
        ));
    }

    #[test]
    fn hexagonal_hash_helpers() {
        assert!(decode_hex_32("zz").is_none());
        assert_eq!(
            decode_hex_32(&blake3_hex(b"heph")),
            Some(*blake3::hash(b"heph").as_bytes())
        );
    }
}

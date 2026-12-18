//! Pure-Rust glTF 2.0 binary (`.glb`) exporter and structural validator.
//!
//! Layout produced:
//! `12-byte header ("glTF", version 2, total length)` + `JSON chunk`
//! (space-padded to 4 bytes) + `BIN chunk` (zero-padded to 4 bytes).
//! Every submesh becomes one glTF primitive with `POSITION`, `NORMAL`,
//! `TEXCOORD_0`, 32-bit `INDICES` and a metallic-roughness PBR material.

use crate::collider::Colliders;
use crate::error::{ForgeError, Result};
use crate::mesh::Mesh;
use crate::pipeline::AssetStats;
use crate::recipe::MaterialDef;
use crate::rig::{
    BoneDef, bone_local_translation, compute_inverse_bind_matrices, compute_skin_weights,
};
use crate::texture::{TexturePattern, bake_pattern_png};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

pub const GLB_MAGIC: [u8; 4] = *b"glTF";
pub const GLB_VERSION: u32 = 2;
pub const CHUNK_JSON: u32 = 0x4E4F_534A;
pub const CHUNK_BIN: u32 = 0x004E_4942;
const TARGET_ARRAY_BUFFER: u32 = 34962;
const TARGET_ELEMENT_ARRAY_BUFFER: u32 = 34963;
const COMPONENT_UNSIGNED_SHORT: u32 = 5123;
const COMPONENT_UNSIGNED_INT: u32 = 5125;
const COMPONENT_FLOAT: u32 = 5126;
const EXT_EMISSIVE_STRENGTH: &str = "KHR_materials_emissive_strength";

// ---------------------------------------------------------------------------
// Serialization model (field order is fixed for byte-identical output).
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct GltfJson {
    asset: AssetJson,
    #[serde(rename = "extensionsUsed", skip_serializing_if = "Vec::is_empty")]
    extensions_used: Vec<&'static str>,
    scene: usize,
    scenes: Vec<SceneJson>,
    nodes: Vec<NodeJson>,
    meshes: Vec<MeshJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    skins: Vec<SkinJson>,
    materials: Vec<MaterialJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    textures: Vec<TextureJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    images: Vec<ImageJson>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    samplers: Vec<SamplerJson>,
    accessors: Vec<AccessorJson>,
    #[serde(rename = "bufferViews")]
    buffer_views: Vec<BufferViewJson>,
    buffers: Vec<BufferJson>,
}

#[derive(Serialize)]
struct AssetJson {
    version: &'static str,
    generator: String,
    extras: ExtrasJson,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExtrasJson {
    recipe: String,
    content_hash: String,
    lod: usize,
    lods: Vec<LodInfoJson>,
    colliders: ColliderExtrasJson,
}

#[derive(Serialize)]
struct LodInfoJson {
    level: usize,
    triangles: usize,
    vertices: usize,
    submeshes: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ColliderExtrasJson {
    aabb_min: [f32; 3],
    aabb_max: [f32; 3],
    hull_vertex_count: usize,
    hull_triangle_count: usize,
    simplified_vertices: Vec<[f32; 3]>,
}

#[derive(Serialize)]
struct SceneJson {
    name: String,
    nodes: Vec<usize>,
}

#[derive(Serialize)]
struct NodeJson {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    mesh: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    skin: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    translation: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    children: Vec<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SkinJson {
    name: String,
    inverse_bind_matrices: usize,
    joints: Vec<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    skeleton: Option<usize>,
}

#[derive(Serialize)]
struct MeshJson {
    name: String,
    primitives: Vec<PrimitiveJson>,
}

#[derive(Serialize)]
struct PrimitiveJson {
    attributes: AttributesJson,
    indices: usize,
    material: usize,
    mode: u32,
}

#[derive(Serialize)]
struct AttributesJson {
    #[serde(rename = "POSITION")]
    position: usize,
    #[serde(rename = "NORMAL")]
    normal: usize,
    #[serde(rename = "TEXCOORD_0")]
    texcoord_0: usize,
    #[serde(rename = "JOINTS_0", skip_serializing_if = "Option::is_none")]
    joints_0: Option<usize>,
    #[serde(rename = "WEIGHTS_0", skip_serializing_if = "Option::is_none")]
    weights_0: Option<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MaterialJson {
    name: String,
    pbr_metallic_roughness: PbrJson,
    emissive_factor: [f32; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    alpha_mode: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    extensions: Option<MaterialExtensionsJson>,
}

#[derive(Serialize)]
struct MaterialExtensionsJson {
    #[serde(rename = "KHR_materials_emissive_strength")]
    khr_materials_emissive_strength: EmissiveStrengthJson,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EmissiveStrengthJson {
    emissive_strength: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PbrJson {
    base_color_factor: [f32; 4],
    #[serde(skip_serializing_if = "Option::is_none")]
    base_color_texture: Option<TextureInfoJson>,
    metallic_factor: f32,
    roughness_factor: f32,
}

#[derive(Serialize)]
struct TextureInfoJson {
    index: usize,
}

#[derive(Serialize)]
struct TextureJson {
    sampler: usize,
    source: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImageJson {
    buffer_view: usize,
    mime_type: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SamplerJson {
    mag_filter: u32,
    min_filter: u32,
    wrap_s: u32,
    wrap_t: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccessorJson {
    buffer_view: usize,
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    min: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max: Option<[f32; 3]>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BufferViewJson {
    buffer: usize,
    byte_offset: usize,
    byte_length: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BufferJson {
    byte_length: usize,
}

// ---------------------------------------------------------------------------
// Export
// ---------------------------------------------------------------------------

struct BinBuilder {
    data: Vec<u8>,
    views: Vec<BufferViewJson>,
}

impl BinBuilder {
    fn new() -> Self {
        Self {
            data: Vec::new(),
            views: Vec::new(),
        }
    }

    fn pad_to_4(&mut self) {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
    }

    fn push_f32x3(&mut self, values: &[[f32; 3]]) {
        self.pad_to_4();
        for v in values {
            for c in v {
                self.data.extend_from_slice(&c.to_le_bytes());
            }
        }
    }

    fn push_f32x2(&mut self, values: &[[f32; 2]]) {
        self.pad_to_4();
        for v in values {
            for c in v {
                self.data.extend_from_slice(&c.to_le_bytes());
            }
        }
    }

    fn push_u32(&mut self, values: &[u32]) {
        self.pad_to_4();
        for v in values {
            self.data.extend_from_slice(&v.to_le_bytes());
        }
    }

    fn push_u16x4(&mut self, values: &[[u16; 4]]) {
        self.pad_to_4();
        for v in values {
            for c in v {
                self.data.extend_from_slice(&c.to_le_bytes());
            }
        }
    }

    fn push_f32x4(&mut self, values: &[[f32; 4]]) {
        self.pad_to_4();
        for v in values {
            for c in v {
                self.data.extend_from_slice(&c.to_le_bytes());
            }
        }
    }

    fn push_mat4(&mut self, values: &[[f32; 16]]) {
        self.pad_to_4();
        for m in values {
            for c in m {
                self.data.extend_from_slice(&c.to_le_bytes());
            }
        }
    }

    fn push_bytes(&mut self, bytes: &[u8]) -> usize {
        self.pad_to_4();
        let start = self.data.len();
        self.data.extend_from_slice(bytes);
        start
    }

    fn add_view(&mut self, start: usize, target: Option<u32>) -> usize {
        let byte_length = self.data.len() - start;
        let index = self.views.len();
        self.views.push(BufferViewJson {
            buffer: 0,
            byte_offset: start,
            byte_length,
            target,
        });
        index
    }
}

fn clean_zero(v: f32) -> f32 {
    if v == 0.0 { 0.0 } else { v }
}

fn clean_array3(v: [f32; 3]) -> [f32; 3] {
    [clean_zero(v[0]), clean_zero(v[1]), clean_zero(v[2])]
}

fn clean_array4(v: [f32; 4]) -> [f32; 4] {
    [
        clean_zero(v[0]),
        clean_zero(v[1]),
        clean_zero(v[2]),
        clean_zero(v[3]),
    ]
}

/// Builds a complete GLB byte vector for one LOD of an asset.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_glb(
    recipe_name: &str,
    materials: &[MaterialDef],
    skeleton: &[BoneDef],
    lods: &[Mesh; 3],
    colliders: &Colliders,
    stats: &AssetStats,
    content_hash: &str,
    lod: usize,
) -> Result<Vec<u8>> {
    if lod >= lods.len() {
        return Err(ForgeError::InvalidLod(lod));
    }
    if materials.is_empty() {
        return Err(ForgeError::Export(
            "cannot export GLB without materials".to_string(),
        ));
    }
    let mesh = &lods[lod];
    mesh.validate()?;
    let lod_name = format!("{recipe_name}_LOD{lod}");

    let mut bin = BinBuilder::new();
    let mut accessors: Vec<AccessorJson> = Vec::new();
    let mut primitives: Vec<PrimitiveJson> = Vec::new();

    for (si, sm) in mesh.submeshes.iter().enumerate() {
        if sm.material >= materials.len() {
            return Err(ForgeError::Export(format!(
                "submesh {si} references material {} but only {} materials exist",
                sm.material,
                materials.len()
            )));
        }
        if sm.positions.is_empty() || sm.indices.is_empty() {
            return Err(ForgeError::Export(format!(
                "submesh {si} is empty and cannot be exported"
            )));
        }
        let vertex_count = sm.positions.len();

        // POSITION (requires min/max by the glTF 2.0 specification).
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for p in &sm.positions {
            for k in 0..3 {
                if !p[k].is_finite() {
                    return Err(ForgeError::Export(format!(
                        "submesh {si} contains a non-finite position"
                    )));
                }
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        let pos_accessor = accessors.len();
        bin.pad_to_4();
        let start = bin.data.len();
        bin.push_f32x3(&sm.positions);
        let view = bin.add_view(start, Some(TARGET_ARRAY_BUFFER));
        accessors.push(AccessorJson {
            buffer_view: view,
            component_type: COMPONENT_FLOAT,
            count: vertex_count,
            kind: "VEC3",
            min: Some(clean_array3(min)),
            max: Some(clean_array3(max)),
        });

        // NORMAL
        for n in &sm.normals {
            if !n.iter().all(|c| c.is_finite()) {
                return Err(ForgeError::Export(format!(
                    "submesh {si} contains a non-finite normal"
                )));
            }
        }
        let nrm_accessor = accessors.len();
        bin.pad_to_4();
        let start = bin.data.len();
        bin.push_f32x3(&sm.normals);
        let view = bin.add_view(start, Some(TARGET_ARRAY_BUFFER));
        accessors.push(AccessorJson {
            buffer_view: view,
            component_type: COMPONENT_FLOAT,
            count: vertex_count,
            kind: "VEC3",
            min: None,
            max: None,
        });

        // TEXCOORD_0
        for uv in &sm.uvs {
            if !uv.iter().all(|c| c.is_finite()) {
                return Err(ForgeError::Export(format!(
                    "submesh {si} contains a non-finite UV"
                )));
            }
        }
        let uv_accessor = accessors.len();
        bin.pad_to_4();
        let start = bin.data.len();
        bin.push_f32x2(&sm.uvs);
        let view = bin.add_view(start, Some(TARGET_ARRAY_BUFFER));
        accessors.push(AccessorJson {
            buffer_view: view,
            component_type: COMPONENT_FLOAT,
            count: vertex_count,
            kind: "VEC2",
            min: None,
            max: None,
        });

        // Optional skinning attributes (JOINTS_0 + WEIGHTS_0) when skeleton is present.
        let (joints_0, weights_0) = if !skeleton.is_empty() {
            let sw = compute_skin_weights(&sm.positions, skeleton);
            let joints_accessor = accessors.len();
            bin.pad_to_4();
            let start = bin.data.len();
            bin.push_u16x4(&sw.joints);
            let view = bin.add_view(start, Some(TARGET_ARRAY_BUFFER));
            accessors.push(AccessorJson {
                buffer_view: view,
                component_type: COMPONENT_UNSIGNED_SHORT,
                count: vertex_count,
                kind: "VEC4",
                min: None,
                max: None,
            });

            let weights_accessor = accessors.len();
            bin.pad_to_4();
            let start = bin.data.len();
            bin.push_f32x4(&sw.weights);
            let view = bin.add_view(start, Some(TARGET_ARRAY_BUFFER));
            accessors.push(AccessorJson {
                buffer_view: view,
                component_type: COMPONENT_FLOAT,
                count: vertex_count,
                kind: "VEC4",
                min: None,
                max: None,
            });
            (Some(joints_accessor), Some(weights_accessor))
        } else {
            (None, None)
        };

        // INDICES (unsigned 32-bit triangle list)
        let idx_accessor = accessors.len();
        bin.pad_to_4();
        let start = bin.data.len();
        bin.push_u32(&sm.indices);
        let view = bin.add_view(start, Some(TARGET_ELEMENT_ARRAY_BUFFER));
        accessors.push(AccessorJson {
            buffer_view: view,
            component_type: COMPONENT_UNSIGNED_INT,
            count: sm.indices.len(),
            kind: "SCALAR",
            min: None,
            max: None,
        });

        primitives.push(PrimitiveJson {
            attributes: AttributesJson {
                position: pos_accessor,
                normal: nrm_accessor,
                texcoord_0: uv_accessor,
                joints_0,
                weights_0,
            },
            indices: idx_accessor,
            material: sm.material,
            mode: 4,
        });
    }

    if primitives.is_empty() {
        return Err(ForgeError::Export(
            "mesh has no primitives to export".to_string(),
        ));
    }

    // Optional skeleton nodes & skin (inverseBindMatrices).
    let mut nodes: Vec<NodeJson> = Vec::with_capacity(1 + skeleton.len());
    let mut scene_nodes: Vec<usize> = vec![0];
    let mut skins: Vec<SkinJson> = Vec::new();
    nodes.push(NodeJson {
        name: lod_name.clone(),
        mesh: Some(0),
        skin: if skeleton.is_empty() { None } else { Some(0) },
        translation: None,
        children: Vec::new(),
    });
    if !skeleton.is_empty() {
        let ibms = compute_inverse_bind_matrices(skeleton);
        let ibm_accessor = accessors.len();
        bin.pad_to_4();
        let start = bin.data.len();
        bin.push_mat4(&ibms);
        let view = bin.add_view(start, None);
        accessors.push(AccessorJson {
            buffer_view: view,
            component_type: COMPONENT_FLOAT,
            count: skeleton.len(),
            kind: "MAT4",
            min: None,
            max: None,
        });

        let mut children_per_bone: Vec<Vec<usize>> = vec![Vec::new(); skeleton.len()];
        let mut first_root: Option<usize> = None;
        for (bi, bone) in skeleton.iter().enumerate() {
            let node_idx = 1 + bi;
            match bone.parent {
                Some(p) => children_per_bone[p].push(node_idx),
                None => {
                    scene_nodes.push(node_idx);
                    if first_root.is_none() {
                        first_root = Some(node_idx);
                    }
                }
            }
        }
        for (bi, bone) in skeleton.iter().enumerate() {
            nodes.push(NodeJson {
                name: bone.name.clone(),
                mesh: None,
                skin: None,
                translation: Some(bone_local_translation(skeleton, bi)),
                children: std::mem::take(&mut children_per_bone[bi]),
            });
        }
        skins.push(SkinJson {
            name: format!("{recipe_name}_skeleton"),
            inverse_bind_matrices: ibm_accessor,
            joints: (1..=skeleton.len()).collect(),
            skeleton: first_root,
        });
    }

    // Optional procedural PBR textures embedded as 64x64 uncompressed PNGs.
    let mut images: Vec<ImageJson> = Vec::new();
    let mut textures: Vec<TextureJson> = Vec::new();
    let mut samplers: Vec<SamplerJson> = Vec::new();
    let mut pattern_to_tex: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut bake_or_get_texture = |pattern: TexturePattern| -> usize {
        let key = pattern.as_str();
        if let Some(&idx) = pattern_to_tex.get(key) {
            return idx;
        }
        if samplers.is_empty() {
            samplers.push(SamplerJson {
                mag_filter: 9729,
                min_filter: 9987,
                wrap_s: 10497,
                wrap_t: 10497,
            });
        }
        let png = bake_pattern_png(pattern);
        let start = bin.push_bytes(&png);
        let view = bin.add_view(start, None);
        let image_idx = images.len();
        images.push(ImageJson {
            buffer_view: view,
            mime_type: "image/png",
        });
        let tex_idx = textures.len();
        textures.push(TextureJson {
            sampler: 0,
            source: image_idx,
        });
        pattern_to_tex.insert(key, tex_idx);
        tex_idx
    };

    let mut uses_emissive_strength = false;
    let materials_json: Vec<MaterialJson> = materials
        .iter()
        .map(|m| {
            let base = clean_array4(m.base_color);
            let emissive = clean_array3(m.emissive);
            let has_alpha = base[3] < 1.0;
            let base_color_texture = m.pattern.map(|p| TextureInfoJson {
                index: bake_or_get_texture(p),
            });
            let extensions = match m.emissive_strength {
                Some(strength) if strength > 1.0 => {
                    uses_emissive_strength = true;
                    Some(MaterialExtensionsJson {
                        khr_materials_emissive_strength: EmissiveStrengthJson {
                            emissive_strength: clean_zero(strength),
                        },
                    })
                }
                _ => None,
            };
            MaterialJson {
                name: m.name.clone(),
                pbr_metallic_roughness: PbrJson {
                    base_color_factor: base,
                    base_color_texture,
                    metallic_factor: clean_zero(m.metallic),
                    roughness_factor: clean_zero(m.roughness),
                },
                emissive_factor: emissive,
                alpha_mode: if has_alpha { Some("BLEND") } else { None },
                extensions,
            }
        })
        .collect();

    // Pad the BIN payload to a 4-byte boundary; the declared buffer length
    // matches the padded BIN chunk so views and chunk sizes agree exactly.
    bin.pad_to_4();

    let mut extensions_used = Vec::new();
    if uses_emissive_strength {
        extensions_used.push(EXT_EMISSIVE_STRENGTH);
    }

    let lods_json: Vec<LodInfoJson> = (0..3)
        .map(|i| LodInfoJson {
            level: i,
            triangles: stats.lod_triangles[i],
            vertices: stats.lod_vertices[i],
            submeshes: stats.lod_submeshes[i],
        })
        .collect();

    let extras = ExtrasJson {
        recipe: recipe_name.to_string(),
        content_hash: content_hash.to_string(),
        lod,
        lods: lods_json,
        colliders: ColliderExtrasJson {
            aabb_min: clean_array3(colliders.aabb.min),
            aabb_max: clean_array3(colliders.aabb.max),
            hull_vertex_count: colliders.convex_hull.vertex_count(),
            hull_triangle_count: colliders.convex_hull.triangle_count(),
            simplified_vertices: colliders
                .simplified_vertices
                .iter()
                .map(|v| clean_array3(*v))
                .collect(),
        },
    };

    let root = GltfJson {
        asset: AssetJson {
            version: "2.0",
            generator: format!("Heph Forge (heph-forge {})", env!("CARGO_PKG_VERSION")),
            extras,
        },
        extensions_used,
        scene: 0,
        scenes: vec![SceneJson {
            name: recipe_name.to_string(),
            nodes: scene_nodes,
        }],
        nodes,
        meshes: vec![MeshJson {
            name: lod_name,
            primitives,
        }],
        skins,
        materials: materials_json,
        textures,
        images,
        samplers,
        accessors,
        buffer_views: bin.views,
        buffers: vec![BufferJson {
            byte_length: bin.data.len(),
        }],
    };

    let mut json = serde_json::to_vec(&root)?;
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    while !bin.data.len().is_multiple_of(4) {
        bin.data.push(0);
    }

    let json_len = u32::try_from(json.len())
        .map_err(|_| ForgeError::Export("JSON chunk exceeds 4 GiB".to_string()))?;
    let bin_len = u32::try_from(bin.data.len())
        .map_err(|_| ForgeError::Export("BIN chunk exceeds 4 GiB".to_string()))?;
    let total_len = 12u64 + 8 + u64::from(json_len) + 8 + u64::from(bin_len);
    let total_len = u32::try_from(total_len)
        .map_err(|_| ForgeError::Export("GLB exceeds the 4 GiB format limit".to_string()))?;

    let mut out = Vec::with_capacity(total_len as usize);
    out.extend_from_slice(&GLB_MAGIC);
    out.extend_from_slice(&GLB_VERSION.to_le_bytes());
    out.extend_from_slice(&total_len.to_le_bytes());
    // JSON chunk
    out.extend_from_slice(&json_len.to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&json);
    // BIN chunk
    out.extend_from_slice(&bin_len.to_le_bytes());
    out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
    out.extend_from_slice(&bin.data);
    debug_assert_eq!(out.len(), total_len as usize);
    debug_assert!(out.len().is_multiple_of(4));
    Ok(out)
}

// ---------------------------------------------------------------------------
// Validation / inspection
// ---------------------------------------------------------------------------

/// Summary of a structurally validated GLB file.
#[derive(Clone, Debug)]
pub struct GlbInfo {
    /// Total file length in bytes (matches the header).
    pub total_length: usize,
    /// JSON chunk payload length including padding.
    pub json_length: usize,
    /// BIN chunk payload length including padding.
    pub bin_length: usize,
    /// `asset.generator` string.
    pub generator: String,
    /// Total triangle count across all mesh primitives.
    pub triangles: usize,
    /// Total vertex count across all mesh primitives.
    pub vertices: usize,
    /// Number of meshes.
    pub mesh_count: usize,
    /// Number of materials.
    pub material_count: usize,
    /// Parsed glTF JSON document.
    pub json: Value,
}

fn invalid(msg: impl Into<String>) -> ForgeError {
    ForgeError::InvalidGlb(msg.into())
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| invalid("unexpected end of GLB data"))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn json_array<'a>(parent: &'a Value, key: &str) -> Result<&'a Vec<Value>> {
    parent
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| invalid(format!("missing or non-array JSON field `{key}`")))
}

fn json_usize(value: &Value, context: &str) -> Result<usize> {
    value
        .as_u64()
        .map(|v| v as usize)
        .ok_or_else(|| invalid(format!("{context} must be a non-negative integer")))
}

fn json_f64(value: &Value, context: &str) -> Result<f64> {
    value
        .as_f64()
        .filter(|v| v.is_finite())
        .ok_or_else(|| invalid(format!("{context} must be a finite number")))
}

fn json_f32_vec(value: &Value, len: usize, context: &str) -> Result<Vec<f32>> {
    let arr = value
        .as_array()
        .ok_or_else(|| invalid(format!("{context} must be an array")))?;
    if arr.len() != len {
        return Err(invalid(format!(
            "{context} must have {len} components, found {}",
            arr.len()
        )));
    }
    arr.iter()
        .map(|v| json_f64(v, context).map(|f| f as f32))
        .collect()
}

#[derive(Clone, Copy)]
struct AccessorLayout {
    view: usize,
    rel_offset: usize,
    stride: usize,
    component_type: u32,
    components: usize,
    count: usize,
    kind: &'static str,
}

impl AccessorLayout {
    fn element_size(&self) -> usize {
        component_size(self.component_type) * self.components
    }

    fn read_element(&self, bin: &[u8], views: &[(usize, usize)], index: usize) -> Result<Vec<f64>> {
        if index >= self.count {
            return Err(invalid("accessor read out of range"));
        }
        let (view_offset, view_len) = views[self.view];
        let rel = self.rel_offset + index * self.stride;
        if rel + self.element_size() > view_len {
            return Err(invalid("accessor element exceeds its bufferView"));
        }
        let base = view_offset + rel;
        let mut out = Vec::with_capacity(self.components);
        for c in 0..self.components {
            let off = base + c * component_size(self.component_type);
            let bytes = bin
                .get(off..off + component_size(self.component_type))
                .ok_or_else(|| invalid("accessor element exceeds BIN chunk"))?;
            let value = match self.component_type {
                5120 => f64::from(bytes[0] as i8),
                5121 => f64::from(bytes[0]),
                5122 => f64::from(i16::from_le_bytes([bytes[0], bytes[1]])),
                5123 => f64::from(u16::from_le_bytes([bytes[0], bytes[1]])),
                5125 => f64::from(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
                5126 => f64::from(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])),
                other => return Err(invalid(format!("unknown accessor componentType {other}"))),
            };
            out.push(value);
        }
        Ok(out)
    }
}

fn component_size(component_type: u32) -> usize {
    match component_type {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => 0,
    }
}

fn type_components(kind: &str) -> Option<usize> {
    match kind {
        "SCALAR" => Some(1),
        "VEC2" => Some(2),
        "VEC3" => Some(3),
        "VEC4" | "MAT2" => Some(4),
        "MAT3" => Some(9),
        "MAT4" => Some(16),
        _ => None,
    }
}

/// Validates a GLB byte stream against the glTF 2.0 binary container rules
/// and the geometry/accessor invariants relied on by Three.js and Blender.
pub fn validate_glb(bytes: &[u8]) -> Result<GlbInfo> {
    if bytes.len() < 20 {
        return Err(invalid(
            "file is shorter than the GLB header plus one chunk",
        ));
    }
    if bytes[0..4] != GLB_MAGIC {
        return Err(invalid("magic is not `glTF`"));
    }
    let version = read_u32_le(bytes, 4)?;
    if version != GLB_VERSION {
        return Err(invalid(format!(
            "unsupported GLB container version {version} (expected 2)"
        )));
    }
    let total_length = read_u32_le(bytes, 8)? as usize;
    if total_length != bytes.len() {
        return Err(invalid(format!(
            "header length {total_length} does not match file length {}",
            bytes.len()
        )));
    }

    // Chunk 0: JSON.
    let json_len = read_u32_le(bytes, 12)? as usize;
    let json_type = read_u32_le(bytes, 16)?;
    if json_type != CHUNK_JSON {
        return Err(invalid("first chunk is not JSON"));
    }
    if !json_len.is_multiple_of(4) {
        return Err(invalid("JSON chunk length is not 4-byte aligned"));
    }
    let json_start = 20usize;
    let json_end = json_start
        .checked_add(json_len)
        .ok_or_else(|| invalid("JSON chunk length overflow"))?;
    if json_end > bytes.len() {
        return Err(invalid("JSON chunk extends past end of file"));
    }
    let json: Value = serde_json::from_slice(&bytes[json_start..json_end])
        .map_err(|e| invalid(format!("JSON chunk is not valid JSON: {e}")))?;

    // Chunk 1: BIN.
    let mut bin: &[u8] = &[];
    let mut bin_length = 0usize;
    if json_end < bytes.len() {
        if json_end + 8 > bytes.len() {
            return Err(invalid("truncated BIN chunk header"));
        }
        let bin_len = read_u32_le(bytes, json_end)? as usize;
        let bin_type = read_u32_le(bytes, json_end + 4)?;
        if bin_type != CHUNK_BIN {
            return Err(invalid("second chunk is not BIN"));
        }
        if !bin_len.is_multiple_of(4) {
            return Err(invalid("BIN chunk length is not 4-byte aligned"));
        }
        let bin_start = json_end + 8;
        let bin_end = bin_start
            .checked_add(bin_len)
            .ok_or_else(|| invalid("BIN chunk length overflow"))?;
        if bin_end != bytes.len() {
            return Err(invalid(
                "BIN chunk does not end at end of file (trailing data or length mismatch)",
            ));
        }
        bin = &bytes[bin_start..bin_end];
        bin_length = bin_len;
    }

    // Asset header.
    let asset = json
        .get("asset")
        .ok_or_else(|| invalid("missing `asset` object"))?;
    let asset_version = asset
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("missing `asset.version`"))?;
    if asset_version != "2.0" {
        return Err(invalid(format!(
            "asset.version is `{asset_version}`, expected `2.0`"
        )));
    }
    let generator = asset
        .get("generator")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    // Buffers.
    let buffers = json_array(&json, "buffers")?;
    if buffers.len() != 1 {
        return Err(invalid("expected exactly one buffer"));
    }
    let buffer_len = json_usize(
        buffers[0]
            .get("byteLength")
            .ok_or_else(|| invalid("buffer missing byteLength"))?,
        "buffer.byteLength",
    )?;
    if buffer_len > bin_length {
        return Err(invalid(format!(
            "buffer.byteLength {buffer_len} exceeds BIN chunk length {bin_length}"
        )));
    }
    if buffer_len == 0 {
        return Err(invalid("buffer.byteLength must be positive"));
    }

    // Buffer views.
    let views_json = json_array(&json, "bufferViews")?;
    let mut views: Vec<(usize, usize, Option<usize>)> = Vec::with_capacity(views_json.len());
    for (vi, view) in views_json.iter().enumerate() {
        let buffer = view
            .get("buffer")
            .map(|v| json_usize(v, "bufferView.buffer"))
            .transpose()?
            .ok_or_else(|| invalid(format!("bufferView {vi} missing buffer")))?;
        if buffer != 0 {
            return Err(invalid(format!(
                "bufferView {vi} references missing buffer {buffer}"
            )));
        }
        let offset = match view.get("byteOffset") {
            Some(v) => json_usize(v, "bufferView.byteOffset")?,
            None => 0,
        };
        let length = json_usize(
            view.get("byteLength")
                .ok_or_else(|| invalid(format!("bufferView {vi} missing byteLength")))?,
            "bufferView.byteLength",
        )?;
        if length == 0 {
            return Err(invalid(format!("bufferView {vi} has zero length")));
        }
        let end = offset
            .checked_add(length)
            .ok_or_else(|| invalid(format!("bufferView {vi} offset overflow")))?;
        if end > buffer_len || end > bin_length {
            return Err(invalid(format!(
                "bufferView {vi} range {offset}..{end} exceeds buffer length {buffer_len}"
            )));
        }
        let stride = match view.get("byteStride") {
            Some(v) => Some(json_usize(v, "bufferView.byteStride")?),
            None => None,
        };
        if let Some(s) = stride
            && (!(4..=252).contains(&s) || !s.is_multiple_of(4))
        {
            return Err(invalid(format!(
                "bufferView {vi} byteStride {s} must be a multiple of 4 within 4..=252"
            )));
        }
        views.push((offset, length, stride));
    }

    // Accessors.
    let accessors_json = json_array(&json, "accessors")?;
    let mut accessors: Vec<AccessorLayout> = Vec::with_capacity(accessors_json.len());
    for (ai, acc) in accessors_json.iter().enumerate() {
        let view = json_usize(
            acc.get("bufferView")
                .ok_or_else(|| invalid(format!("accessor {ai} missing bufferView")))?,
            "accessor.bufferView",
        )?;
        if view >= views.len() {
            return Err(invalid(format!(
                "accessor {ai} references missing bufferView {view}"
            )));
        }
        let component_type = json_usize(
            acc.get("componentType")
                .ok_or_else(|| invalid(format!("accessor {ai} missing componentType")))?,
            "accessor.componentType",
        )? as u32;
        let csize = component_size(component_type);
        if csize == 0 {
            return Err(invalid(format!(
                "accessor {ai} has unsupported componentType {component_type}"
            )));
        }
        let count = json_usize(
            acc.get("count")
                .ok_or_else(|| invalid(format!("accessor {ai} missing count")))?,
            "accessor.count",
        )?;
        if count == 0 {
            return Err(invalid(format!("accessor {ai} has count 0")));
        }
        let kind_raw = acc
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid(format!("accessor {ai} missing type")))?;
        let kind: &'static str = match kind_raw {
            "SCALAR" => "SCALAR",
            "VEC2" => "VEC2",
            "VEC3" => "VEC3",
            "VEC4" => "VEC4",
            "MAT2" => "MAT2",
            "MAT3" => "MAT3",
            "MAT4" => "MAT4",
            other => return Err(invalid(format!("accessor {ai} has unknown type `{other}`"))),
        };
        let components = type_components(kind).unwrap_or(0);
        let element_size = components * csize;
        let rel_offset = match acc.get("byteOffset") {
            Some(v) => json_usize(v, "accessor.byteOffset")?,
            None => 0,
        };
        let (view_offset, view_len, view_stride) = views[view];
        let stride = view_stride.unwrap_or(element_size);
        if stride < element_size {
            return Err(invalid(format!(
                "accessor {ai} byteStride {stride} is smaller than element size {element_size}"
            )));
        }
        let required = rel_offset
            .checked_add(
                stride
                    .checked_mul(count - 1)
                    .and_then(|v| v.checked_add(element_size))
                    .ok_or_else(|| invalid(format!("accessor {ai} size overflow")))?,
            )
            .ok_or_else(|| invalid(format!("accessor {ai} size overflow")))?;
        if required > view_len {
            return Err(invalid(format!(
                "accessor {ai} needs {required} bytes but bufferView {view} has {view_len}"
            )));
        }
        if (view_offset + rel_offset) % csize != 0 {
            return Err(invalid(format!(
                "accessor {ai} data is not aligned to its component size {csize}"
            )));
        }
        accessors.push(AccessorLayout {
            view,
            rel_offset,
            stride,
            component_type,
            components,
            count,
            kind,
        });
    }
    let plain_views: Vec<(usize, usize)> = views.iter().map(|(o, l, _)| (*o, *l)).collect();

    // Materials.
    let materials_json = json_array(&json, "materials")?;
    for (mi, material) in materials_json.iter().enumerate() {
        let pbr = material
            .get("pbrMetallicRoughness")
            .ok_or_else(|| invalid(format!("material {mi} missing pbrMetallicRoughness")))?;
        let base = json_f32_vec(
            pbr.get("baseColorFactor")
                .ok_or_else(|| invalid(format!("material {mi} missing baseColorFactor")))?,
            4,
            "baseColorFactor",
        )?;
        if base.iter().any(|c| !(0.0..=1.0).contains(c)) {
            return Err(invalid(format!(
                "material {mi} baseColorFactor outside [0, 1]"
            )));
        }
        for key in ["metallicFactor", "roughnessFactor"] {
            let v = json_f64(
                pbr.get(key)
                    .ok_or_else(|| invalid(format!("material {mi} missing {key}")))?,
                key,
            )?;
            if !(0.0..=1.0).contains(&v) {
                return Err(invalid(format!("material {mi} {key} outside [0, 1]")));
            }
        }
        if let Some(emissive) = material.get("emissiveFactor") {
            let e = json_f32_vec(emissive, 3, "emissiveFactor")?;
            if e.iter().any(|c| !(0.0..=1.0).contains(c)) {
                return Err(invalid(format!(
                    "material {mi} emissiveFactor outside [0, 1]"
                )));
            }
        }
        if let Some(ext) = material
            .get("extensions")
            .and_then(|e| e.get(EXT_EMISSIVE_STRENGTH))
        {
            let strength = json_f64(
                ext.get("emissiveStrength").ok_or_else(|| {
                    invalid(format!(
                        "material {mi} KHR_materials_emissive_strength missing emissiveStrength"
                    ))
                })?,
                "emissiveStrength",
            )?;
            if strength < 0.0 {
                return Err(invalid(format!(
                    "material {mi} emissiveStrength must be non-negative"
                )));
            }
        }
    }

    // Optional images, samplers and textures.
    let image_count = if let Some(images_val) = json.get("images") {
        let images_arr = images_val
            .as_array()
            .ok_or_else(|| invalid("`images` must be an array"))?;
        for (ii, img) in images_arr.iter().enumerate() {
            let view = json_usize(
                img.get("bufferView")
                    .ok_or_else(|| invalid(format!("image {ii} missing bufferView")))?,
                "image.bufferView",
            )?;
            if view >= views.len() {
                return Err(invalid(format!(
                    "image {ii} references missing bufferView {view}"
                )));
            }
            let (off, len, _) = views[view];
            let payload = bin
                .get(off..off + len)
                .ok_or_else(|| invalid(format!("image {ii} exceeds BIN chunk")))?;
            if img.get("mimeType").and_then(Value::as_str) == Some("image/png")
                && (payload.len() < 8 || payload[0..8] != [137, 80, 78, 71, 13, 10, 26, 10])
            {
                return Err(invalid(format!(
                    "image {ii} does not have a valid PNG header"
                )));
            }
        }
        images_arr.len()
    } else {
        0
    };
    let sampler_count = json
        .get("samplers")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    let texture_count = if let Some(textures_val) = json.get("textures") {
        let textures_arr = textures_val
            .as_array()
            .ok_or_else(|| invalid("`textures` must be an array"))?;
        for (ti, tex) in textures_arr.iter().enumerate() {
            if let Some(src) = tex.get("source") {
                let si = json_usize(src, "texture.source")?;
                if si >= image_count {
                    return Err(invalid(format!(
                        "texture {ti} references missing image {si}"
                    )));
                }
            }
            if let Some(samp) = tex.get("sampler") {
                let si = json_usize(samp, "texture.sampler")?;
                if si >= sampler_count {
                    return Err(invalid(format!(
                        "texture {ti} references missing sampler {si}"
                    )));
                }
            }
        }
        textures_arr.len()
    } else {
        0
    };
    for (mi, material) in materials_json.iter().enumerate() {
        if let Some(tex_info) = material
            .get("pbrMetallicRoughness")
            .and_then(|p| p.get("baseColorTexture"))
        {
            let ti = json_usize(
                tex_info.get("index").ok_or_else(|| {
                    invalid(format!("material {mi} baseColorTexture missing index"))
                })?,
                "baseColorTexture.index",
            )?;
            if ti >= texture_count {
                return Err(invalid(format!(
                    "material {mi} baseColorTexture references missing texture {ti}"
                )));
            }
        }
    }

    // Nodes, scenes and meshes.
    let nodes = json_array(&json, "nodes")?;
    let scenes = json_array(&json, "scenes")?;
    if scenes.is_empty() {
        return Err(invalid("scenes array is empty"));
    }
    let scene_index = json_usize(
        json.get("scene")
            .ok_or_else(|| invalid("missing default `scene` index"))?,
        "scene",
    )?;
    if scene_index >= scenes.len() {
        return Err(invalid("default scene index is out of range"));
    }
    for (si, scene) in scenes.iter().enumerate() {
        let scene_nodes = json_array(scene, "nodes")
            .map_err(|_| invalid(format!("scene {si} missing `nodes` array")))?;
        for n in scene_nodes {
            let ni = json_usize(n, "scene.nodes[]")?;
            if ni >= nodes.len() {
                return Err(invalid(format!("scene {si} references missing node {ni}")));
            }
        }
    }
    let meshes_json = json_array(&json, "meshes")?;
    if meshes_json.is_empty() {
        return Err(invalid("meshes array is empty"));
    }
    for (ni, node) in nodes.iter().enumerate() {
        if let Some(mesh_idx) = node.get("mesh") {
            let mi = json_usize(mesh_idx, "node.mesh")?;
            if mi >= meshes_json.len() {
                return Err(invalid(format!("node {ni} references missing mesh {mi}")));
            }
        }
        if let Some(children) = node.get("children") {
            let arr = children
                .as_array()
                .ok_or_else(|| invalid(format!("node {ni} children must be an array")))?;
            for c in arr {
                let ci = json_usize(c, "node.children[]")?;
                if ci >= nodes.len() {
                    return Err(invalid(format!("node {ni} references missing child {ci}")));
                }
            }
        }
    }
    let skin_count = if let Some(skins_val) = json.get("skins") {
        let skins_arr = skins_val
            .as_array()
            .ok_or_else(|| invalid("`skins` must be an array"))?;
        for (si, skin) in skins_arr.iter().enumerate() {
            let joints = json_array(skin, "joints")
                .map_err(|_| invalid(format!("skin {si} missing `joints` array")))?;
            if joints.is_empty() {
                return Err(invalid(format!("skin {si} has no joints")));
            }
            for j in joints {
                let ji = json_usize(j, "skin.joints[]")?;
                if ji >= nodes.len() {
                    return Err(invalid(format!(
                        "skin {si} references missing joint node {ji}"
                    )));
                }
            }
            if let Some(ibm) = skin.get("inverseBindMatrices") {
                let ai = json_usize(ibm, "skin.inverseBindMatrices")?;
                let acc = accessors.get(ai).ok_or_else(|| {
                    invalid(format!("skin {si} references missing IBM accessor {ai}"))
                })?;
                if acc.kind != "MAT4" || acc.component_type != COMPONENT_FLOAT {
                    return Err(invalid(format!(
                        "skin {si} inverseBindMatrices must be FLOAT MAT4"
                    )));
                }
                if acc.count != joints.len() {
                    return Err(invalid(format!(
                        "skin {si} inverseBindMatrices count {} != joints count {}",
                        acc.count,
                        joints.len()
                    )));
                }
            }
        }
        skins_arr.len()
    } else {
        0
    };
    for (ni, node) in nodes.iter().enumerate() {
        if let Some(skin_idx) = node.get("skin") {
            let si = json_usize(skin_idx, "node.skin")?;
            if si >= skin_count {
                return Err(invalid(format!("node {ni} references missing skin {si}")));
            }
        }
    }
    let mut triangles = 0usize;
    let mut vertices = 0usize;
    for (mi, mesh) in meshes_json.iter().enumerate() {
        let primitives = json_array(mesh, "primitives")
            .map_err(|_| invalid(format!("mesh {mi} missing `primitives` array")))?;
        if primitives.is_empty() {
            return Err(invalid(format!("mesh {mi} has no primitives")));
        }
        for (pi, prim) in primitives.iter().enumerate() {
            let ctx = format!("mesh {mi} primitive {pi}");
            let mode = match prim.get("mode") {
                Some(v) => json_usize(v, "primitive.mode")?,
                None => 4,
            };
            if mode != 4 {
                return Err(invalid(format!(
                    "{ctx}: only TRIANGLES (mode 4) is supported, found {mode}"
                )));
            }
            let attrs = prim
                .get("attributes")
                .and_then(Value::as_object)
                .ok_or_else(|| invalid(format!("{ctx}: missing attributes")))?;
            let attr_accessor = |name: &str,
                                 expected_kind: &str,
                                 expected_comp: u32|
             -> Result<usize> {
                let idx = attrs
                    .get(name)
                    .ok_or_else(|| invalid(format!("{ctx}: missing attribute {name}")))?;
                let ai = json_usize(idx, name)?;
                let acc = accessors.get(ai).ok_or_else(|| {
                    invalid(format!("{ctx}: {name} references missing accessor {ai}"))
                })?;
                if acc.kind != expected_kind || acc.component_type != expected_comp {
                    return Err(invalid(format!(
                        "{ctx}: {name} must be {expected_kind} componentType {expected_comp}, found {} {}",
                        acc.kind, acc.component_type
                    )));
                }
                Ok(ai)
            };
            let pos_ai = attr_accessor("POSITION", "VEC3", COMPONENT_FLOAT)?;
            let nrm_ai = attr_accessor("NORMAL", "VEC3", COMPONENT_FLOAT)?;
            let uv_ai = attr_accessor("TEXCOORD_0", "VEC2", COMPONENT_FLOAT)?;
            let vcount = accessors[pos_ai].count;
            if accessors[nrm_ai].count != vcount || accessors[uv_ai].count != vcount {
                return Err(invalid(format!(
                    "{ctx}: POSITION/NORMAL/TEXCOORD_0 counts differ"
                )));
            }

            // POSITION min/max must exist and match the actual data.
            let acc_json = &accessors_json[pos_ai];
            let stated_min = json_f32_vec(
                acc_json
                    .get("min")
                    .ok_or_else(|| invalid(format!("{ctx}: POSITION accessor missing min")))?,
                3,
                "POSITION.min",
            )?;
            let stated_max = json_f32_vec(
                acc_json
                    .get("max")
                    .ok_or_else(|| invalid(format!("{ctx}: POSITION accessor missing max")))?,
                3,
                "POSITION.max",
            )?;
            let mut actual_min = [f64::INFINITY; 3];
            let mut actual_max = [f64::NEG_INFINITY; 3];
            for vi in 0..vcount {
                let p = accessors[pos_ai].read_element(bin, &plain_views, vi)?;
                if p.iter().any(|c| !c.is_finite()) {
                    return Err(invalid(format!(
                        "{ctx}: POSITION vertex {vi} is not finite"
                    )));
                }
                for k in 0..3 {
                    actual_min[k] = actual_min[k].min(p[k]);
                    actual_max[k] = actual_max[k].max(p[k]);
                    if p[k] < f64::from(stated_min[k]) - 1.0e-5
                        || p[k] > f64::from(stated_max[k]) + 1.0e-5
                    {
                        return Err(invalid(format!(
                            "{ctx}: POSITION min/max does not bound vertex {vi}"
                        )));
                    }
                }
            }
            for k in 0..3 {
                if (f64::from(stated_min[k]) - actual_min[k]).abs() > 1.0e-5
                    || (f64::from(stated_max[k]) - actual_max[k]).abs() > 1.0e-5
                {
                    return Err(invalid(format!(
                        "{ctx}: POSITION min/max is not tight on axis {k}"
                    )));
                }
            }
            // NORMAL unit length.
            for vi in 0..vcount {
                let n = accessors[nrm_ai].read_element(bin, &plain_views, vi)?;
                if n.iter().any(|c| !c.is_finite()) {
                    return Err(invalid(format!("{ctx}: NORMAL vertex {vi} is not finite")));
                }
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if (len - 1.0).abs() > 2.0e-3 {
                    return Err(invalid(format!(
                        "{ctx}: NORMAL vertex {vi} has length {len}"
                    )));
                }
            }
            // TEXCOORD_0 finite.
            for vi in 0..vcount {
                let uv = accessors[uv_ai].read_element(bin, &plain_views, vi)?;
                if uv.iter().any(|c| !c.is_finite()) {
                    return Err(invalid(format!(
                        "{ctx}: TEXCOORD_0 vertex {vi} is not finite"
                    )));
                }
            }
            // Optional JOINTS_0 / WEIGHTS_0 skinning attributes.
            if attrs.contains_key("JOINTS_0") || attrs.contains_key("WEIGHTS_0") {
                let j_ai = attr_accessor("JOINTS_0", "VEC4", COMPONENT_UNSIGNED_SHORT)?;
                let w_ai = attr_accessor("WEIGHTS_0", "VEC4", COMPONENT_FLOAT)?;
                if accessors[j_ai].count != vcount || accessors[w_ai].count != vcount {
                    return Err(invalid(format!(
                        "{ctx}: JOINTS_0/WEIGHTS_0 counts differ from POSITION"
                    )));
                }
                for vi in 0..vcount {
                    let w = accessors[w_ai].read_element(bin, &plain_views, vi)?;
                    let sum: f64 = w.iter().sum();
                    if !sum.is_finite() || (sum - 1.0).abs() > 1.0e-3 {
                        return Err(invalid(format!(
                            "{ctx}: WEIGHTS_0 vertex {vi} sum {sum} is not normalized"
                        )));
                    }
                }
            }

            // Indices.
            let idx_ai = json_usize(
                prim.get("indices")
                    .ok_or_else(|| invalid(format!("{ctx}: missing indices accessor")))?,
                "primitive.indices",
            )?;
            let idx_acc = accessors
                .get(idx_ai)
                .ok_or_else(|| invalid(format!("{ctx}: indices accessor {idx_ai} missing")))?;
            if idx_acc.kind != "SCALAR" || !matches!(idx_acc.component_type, 5121 | 5123 | 5125) {
                return Err(invalid(format!(
                    "{ctx}: indices must be an unsigned SCALAR accessor"
                )));
            }
            if idx_acc.count == 0 || !idx_acc.count.is_multiple_of(3) {
                return Err(invalid(format!(
                    "{ctx}: index count {} is not a non-zero multiple of 3",
                    idx_acc.count
                )));
            }
            for ii in 0..idx_acc.count {
                let v = idx_acc.read_element(bin, &plain_views, ii)?[0];
                if v < 0.0 || v >= vcount as f64 {
                    return Err(invalid(format!(
                        "{ctx}: index {ii} value {v} is out of range (vertex count {vcount})"
                    )));
                }
            }

            // Material reference.
            if let Some(mat_idx) = prim.get("material") {
                let m = json_usize(mat_idx, "primitive.material")?;
                if m >= materials_json.len() {
                    return Err(invalid(format!(
                        "{ctx}: material {m} is out of range ({} materials)",
                        materials_json.len()
                    )));
                }
            }
            triangles += idx_acc.count / 3;
            vertices += vcount;
        }
    }

    Ok(GlbInfo {
        total_length,
        json_length: json_len,
        bin_length,
        generator,
        triangles,
        vertices,
        mesh_count: meshes_json.len(),
        material_count: materials_json.len(),
        json,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collider::generate_colliders;
    use crate::math::Vec3;
    use crate::mesh::{RawMesh, finalize_raw};
    use crate::primitives;
    use crate::recipe::{MaterialDef, SurfaceOptions};

    fn sample_parts() -> ([Mesh; 3], Colliders, AssetStats, Vec<MaterialDef>) {
        let g1 = primitives::box_geometry([1.0, 2.0, 0.5]);
        let g2 = primitives::sphere_geometry(0.5, 12, 8);
        let mut raw = RawMesh::single(0, g1.positions, g1.indices);
        raw.push(RawMesh::single(1, g2.positions, g2.indices));
        let mesh = finalize_raw(&raw, SurfaceOptions::default()).unwrap();
        let colliders = generate_colliders(&mesh, 32).unwrap();
        let stats = AssetStats {
            lod_triangles: [
                mesh.triangle_count(),
                mesh.triangle_count(),
                mesh.triangle_count(),
            ],
            lod_vertices: [mesh.vertex_count(), 0, 0],
            lod_submeshes: [mesh.submesh_count(), 0, 0],
            materials: 2,
            hull_vertices: colliders.convex_hull.vertex_count(),
            hull_triangles: colliders.convex_hull.triangle_count(),
            simplified_vertices: colliders.simplified_vertices.len(),
        };
        let mats = vec![
            MaterialDef::default(),
            MaterialDef {
                name: "glow".to_string(),
                base_color: [0.1, 0.2, 0.3, 1.0],
                metallic: 0.25,
                roughness: 0.4,
                emissive: [0.5, 0.25, 0.0],
                emissive_strength: None,
                pattern: None,
            },
        ];
        ([mesh.clone(), mesh.clone(), mesh], colliders, stats, mats)
    }

    #[test]
    fn glb_header_chunks_and_padding_are_valid() {
        let (lods, colliders, stats, mats) = sample_parts();
        let glb = build_glb(
            "sample",
            &mats,
            &[],
            &lods,
            &colliders,
            &stats,
            "deadbeef",
            0,
        )
        .unwrap();
        assert_eq!(&glb[0..4], b"glTF");
        assert_eq!(u32::from_le_bytes([glb[4], glb[5], glb[6], glb[7]]), 2);
        assert_eq!(
            u32::from_le_bytes([glb[8], glb[9], glb[10], glb[11]]) as usize,
            glb.len()
        );
        assert!(glb.len().is_multiple_of(4));
        let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        assert!(json_len.is_multiple_of(4));
        assert_eq!(&glb[16..20], &CHUNK_JSON.to_le_bytes());
        let json_bytes = &glb[20..20 + json_len];
        // Padding bytes must be spaces (0x20).
        let parsed: Value = serde_json::from_slice(json_bytes).unwrap();
        let reserialized = serde_json::to_vec(&parsed).unwrap();
        assert!(json_bytes[reserialized.len()..].iter().all(|&b| b == b' '));
        let bin_hdr = 20 + json_len;
        let bin_len = u32::from_le_bytes([
            glb[bin_hdr],
            glb[bin_hdr + 1],
            glb[bin_hdr + 2],
            glb[bin_hdr + 3],
        ]) as usize;
        assert!(bin_len.is_multiple_of(4));
        assert_eq!(&glb[bin_hdr + 4..bin_hdr + 8], &CHUNK_BIN.to_le_bytes());
        assert_eq!(bin_hdr + 8 + bin_len, glb.len());

        let info = validate_glb(&glb).unwrap();
        assert_eq!(info.triangles, lods[0].triangle_count());
        assert_eq!(info.vertices, lods[0].vertex_count());
        assert_eq!(info.material_count, 2);
        assert_eq!(info.mesh_count, 1);
        assert_eq!(
            info.json["asset"]["extras"]["contentHash"].as_str(),
            Some("deadbeef")
        );
    }

    #[test]
    fn glb_is_byte_identical_across_exports_and_lod_switch() {
        let (lods, colliders, stats, mats) = sample_parts();
        let a = build_glb("sample", &mats, &[], &lods, &colliders, &stats, "h", 0).unwrap();
        let b = build_glb("sample", &mats, &[], &lods, &colliders, &stats, "h", 0).unwrap();
        assert_eq!(a, b);
        let lod2 = build_glb("sample", &mats, &[], &lods, &colliders, &stats, "h", 2).unwrap();
        let info = validate_glb(&lod2).unwrap();
        assert_eq!(info.json["asset"]["extras"]["lod"], 2);
        assert!(build_glb("sample", &mats, &[], &lods, &colliders, &stats, "h", 3).is_err());
    }

    #[test]
    fn validate_glb_rejects_corruption() {
        let (lods, colliders, stats, mats) = sample_parts();
        let glb = build_glb("sample", &mats, &[], &lods, &colliders, &stats, "h", 0).unwrap();

        let mut bad_magic = glb.clone();
        bad_magic[0] = b'X';
        assert!(validate_glb(&bad_magic).is_err());

        let mut bad_len = glb.clone();
        bad_len[8] = bad_len[8].wrapping_add(4);
        assert!(validate_glb(&bad_len).is_err());

        let mut truncated = glb.clone();
        truncated.truncate(glb.len() - 4);
        assert!(validate_glb(&truncated).is_err());

        // Corrupt the declared index accessor count to exceed its view.
        let json_len = u32::from_le_bytes([glb[12], glb[13], glb[14], glb[15]]) as usize;
        let mut json: Value = serde_json::from_slice(&glb[20..20 + json_len]).unwrap();
        let accessor_pos = json["meshes"][0]["primitives"][0]["indices"]
            .as_u64()
            .unwrap() as usize;
        json["accessors"][accessor_pos]["count"] = Value::from(999_999u64);
        let bad_json = serde_json::to_vec(&json).unwrap();
        let padded_len = bad_json.len().div_ceil(4) * 4;
        let mut rebuilt = Vec::new();
        rebuilt.extend_from_slice(&glb[0..12]);
        let total = 12 + 8 + padded_len + (glb.len() - 20 - json_len);
        rebuilt[8..12].copy_from_slice(&(total as u32).to_le_bytes());
        rebuilt.extend_from_slice(&(padded_len as u32).to_le_bytes());
        rebuilt.extend_from_slice(&CHUNK_JSON.to_le_bytes());
        rebuilt.extend_from_slice(&bad_json);
        rebuilt.resize(20 + padded_len, b' ');
        rebuilt.extend_from_slice(&glb[20 + json_len..]);
        assert!(validate_glb(&rebuilt).is_err());

        let _ = Vec3::ZERO;
    }

    #[test]
    fn export_rejects_out_of_range_material() {
        let (mut lods, colliders, stats, mats) = sample_parts();
        lods[0].submeshes[0].material = 7;
        assert!(build_glb("sample", &mats, &[], &lods, &colliders, &stats, "h", 0).is_err());
    }
}

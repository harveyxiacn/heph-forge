//! Declarative, AI-authored modeling recipes.
//!
//! A [`ForgeRecipe`] is a plain JSON document describing a node tree of
//! primitives, transforms, arrays, mirrors and SDF boolean operations plus
//! PBR materials. The same schema is used for the built-in recipes in
//! [`crate::assets`].
//!
//! # Example
//!
//! ```
//! use heph_forge::ForgeRecipe;
//!
//! let recipe = ForgeRecipe::from_json(r#"{
//!   "name": "crate",
//!   "materials": [
//!     { "name": "wood", "baseColor": [0.55, 0.36, 0.2, 1.0], "roughness": 0.8 }
//!   ],
//!   "root": {
//!     "kind": "box",
//!     "size": [1.0, 1.0, 1.0],
//!     "material": "wood"
//!   }
//! }"#).expect("valid recipe");
//! assert_eq!(recipe.name, "crate");
//! ```

use crate::error::{ForgeError, Result};
use crate::math::Axis;
use crate::rig::{BoneDef, validate_skeleton};
use crate::texture::TexturePattern;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Maximum nesting depth of the node tree.
pub const MAX_NODE_DEPTH: usize = 64;
/// Maximum total number of nodes in one recipe.
pub const MAX_NODE_COUNT: usize = 100_000;
/// Maximum number of elements produced by a single `array` node.
pub const MAX_ARRAY_COUNT: u32 = 1024;

/// A complete procedural asset recipe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForgeRecipe {
    /// Logical asset name (for example `gate_arch`).
    pub name: String,
    /// Recipe schema version. Only version `1` is understood.
    #[serde(default = "default_version")]
    pub version: u32,
    /// PBR materials. When omitted or empty a single default material is used.
    #[serde(default)]
    pub materials: Vec<MaterialDef>,
    /// Automatic surface processing options (normals, UV projection).
    #[serde(default)]
    pub surface: SurfaceOptions,
    /// Optional hierarchical skeleton for automatic skinning and glTF `skins` export.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skeleton: Vec<BoneDef>,
    /// Root of the modeling node tree.
    pub root: Node,
}

/// A physically based metallic-roughness material.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MaterialDef {
    /// Unique material name referenced by nodes.
    pub name: String,
    /// Linear RGBA base color, each component in `[0, 1]`.
    #[serde(default = "default_base_color")]
    pub base_color: [f32; 4],
    /// Metalness in `[0, 1]`.
    #[serde(default)]
    pub metallic: f32,
    /// Perceptual roughness in `[0, 1]`.
    #[serde(default = "default_roughness")]
    pub roughness: f32,
    /// Linear RGB emissive color, each component in `[0, 1]`.
    #[serde(default)]
    pub emissive: [f32; 3],
    /// Optional HDR emissive multiplier (`0.0..=20.0`). Values `> 1.0` emit
    /// glTF `KHR_materials_emissive_strength`.
    #[serde(
        default,
        rename = "emissiveStrength",
        skip_serializing_if = "Option::is_none"
    )]
    pub emissive_strength: Option<f32>,
    /// Optional procedural 64x64 RGBA texture pattern baked and embedded into `.glb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<TexturePattern>,
}

impl Default for MaterialDef {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            base_color: default_base_color(),
            metallic: 0.0,
            roughness: default_roughness(),
            emissive: [0.0; 3],
            emissive_strength: None,
            pattern: None,
        }
    }
}

/// Automatic surface processing options applied to every mesh.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SurfaceOptions {
    /// Crease angle in degrees. Edges whose adjacent face normals differ by
    /// more than this angle become hard edges; shallower edges stay smooth.
    #[serde(default = "default_smoothing_angle")]
    pub smoothing_angle: f32,
    /// Multiplier applied to automatically generated box-projected UVs.
    #[serde(default = "default_uv_scale")]
    pub uv_scale: f32,
}

impl Default for SurfaceOptions {
    fn default() -> Self {
        Self {
            smoothing_angle: default_smoothing_angle(),
            uv_scale: default_uv_scale(),
        }
    }
}

/// Uniform or per-axis scale factor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Scale {
    /// Same scale on X, Y and Z.
    Uniform(f32),
    /// Per-axis scale `[x, y, z]`.
    NonUniform([f32; 3]),
}

impl Default for Scale {
    fn default() -> Self {
        Self::Uniform(1.0)
    }
}

impl Scale {
    /// Expands the scale into a 3-component vector.
    pub fn to_array(self) -> [f32; 3] {
        match self {
            Self::Uniform(s) => [s, s, s],
            Self::NonUniform(v) => v,
        }
    }
}

impl From<f32> for Scale {
    fn from(value: f32) -> Self {
        Self::Uniform(value)
    }
}

impl From<[f32; 3]> for Scale {
    fn from(value: [f32; 3]) -> Self {
        Self::NonUniform(value)
    }
}

/// Explicit world-space bounds for an SDF grid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SdfBounds {
    /// Minimum corner `[x, y, z]`.
    pub min: [f32; 3],
    /// Maximum corner `[x, y, z]`.
    pub max: [f32; 3],
}

/// A node in the modeling tree.
///
/// The `kind` discriminator selects the operation. Rotation vectors are Euler
/// angles in degrees, applied X then Y then Z. All primitives are centred at
/// the local origin except `arch`, whose base rests on the `y = 0` plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Node {
    /// Axis-aligned box.
    Box {
        /// Full extents `[x, y, z]`.
        #[serde(default = "default_unit3")]
        size: [f32; 3],
        #[serde(default)]
        material: Option<String>,
    },
    /// UV sphere with smooth poles.
    Sphere {
        #[serde(default = "default_half")]
        radius: f32,
        /// Longitude subdivisions (3..=256).
        #[serde(default = "default_radial_segments")]
        segments: u32,
        /// Latitude subdivisions (2..=128).
        #[serde(default = "default_sphere_rings")]
        rings: u32,
        #[serde(default)]
        material: Option<String>,
    },
    /// Capped cylinder aligned with the Y axis.
    Cylinder {
        #[serde(default = "default_half")]
        radius: f32,
        #[serde(default = "default_one")]
        height: f32,
        #[serde(default = "default_radial_segments")]
        segments: u32,
        #[serde(default)]
        material: Option<String>,
    },
    /// Cone aligned with the Y axis: base at `-height / 2`, apex at `+height / 2`.
    Cone {
        #[serde(default = "default_half")]
        radius: f32,
        #[serde(default = "default_one")]
        height: f32,
        #[serde(default = "default_radial_segments")]
        segments: u32,
        #[serde(default)]
        material: Option<String>,
    },
    /// Torus lying in the XZ plane around the Y axis.
    Torus {
        /// Distance from the centre to the tube centre.
        #[serde(default = "default_half")]
        radius: f32,
        /// Tube radius (must be smaller than `radius`).
        #[serde(default = "default_tube")]
        tube: f32,
        #[serde(default = "default_torus_segments")]
        segments: u32,
        #[serde(default = "default_torus_tube_segments")]
        tube_segments: u32,
        #[serde(default)]
        material: Option<String>,
    },
    /// Extruded round-top arch block. Centred on X/Z, base at `y = 0`.
    Arch {
        /// Outer width along X.
        #[serde(default = "default_arch_width")]
        width: f32,
        /// Total height along Y (must be at least `width / 2`).
        #[serde(default = "default_arch_height")]
        height: f32,
        /// Extrusion depth along Z.
        #[serde(default = "default_half")]
        depth: f32,
        /// Number of segments in the semicircular crown.
        #[serde(default = "default_arch_segments")]
        segments: u32,
        #[serde(default)]
        material: Option<String>,
    },
    /// Applies translation, Euler XYZ rotation (degrees) and scale to a child.
    Transform {
        #[serde(default)]
        translation: [f32; 3],
        #[serde(default)]
        rotation: [f32; 3],
        #[serde(default)]
        scale: Scale,
        child: Box<Node>,
    },
    /// Repeats a child `count` times. Copy `i` is rotated about the origin by
    /// `rotationStep * i` and then translated by `offset * i`.
    Array {
        /// Number of copies (1..=1024).
        count: u32,
        /// Translation added per copy.
        #[serde(default)]
        offset: [f32; 3],
        /// Euler XYZ rotation added per copy, in degrees.
        #[serde(default)]
        rotation_step: [f32; 3],
        child: Box<Node>,
    },
    /// Mirrors a child across the plane through the origin perpendicular to `axis`.
    Mirror { axis: Axis, child: Box<Node> },
    /// Evaluates a list of children and merges them into one multi-material mesh.
    Group { children: Vec<Node> },
    /// SDF union (min) of implicit children, extracted with Marching Cubes.
    SdfUnion {
        children: Vec<Node>,
        /// Voxels along the longest axis of the SDF bounds (4..=160, default 40).
        #[serde(default)]
        resolution: Option<u32>,
        /// Explicit voxel edge length. Mutually exclusive with `resolution`.
        #[serde(default)]
        voxel_size: Option<f32>,
        /// Explicit sampling bounds. Derived automatically when omitted.
        #[serde(default)]
        bounds: Option<SdfBounds>,
        #[serde(default)]
        material: Option<String>,
    },
    /// SDF difference: `children[0]` is the base, every further child is subtracted.
    SdfSubtract {
        children: Vec<Node>,
        #[serde(default)]
        resolution: Option<u32>,
        #[serde(default)]
        voxel_size: Option<f32>,
        #[serde(default)]
        bounds: Option<SdfBounds>,
        #[serde(default)]
        material: Option<String>,
    },
    /// SDF intersection (max) of implicit children.
    SdfIntersect {
        children: Vec<Node>,
        #[serde(default)]
        resolution: Option<u32>,
        #[serde(default)]
        voxel_size: Option<f32>,
        #[serde(default)]
        bounds: Option<SdfBounds>,
        #[serde(default)]
        material: Option<String>,
    },
    /// Smooth polynomial union of implicit children with blend radius `smoothing`.
    SdfSmoothUnion {
        children: Vec<Node>,
        /// Blend radius; must be positive.
        #[serde(default = "default_smoothing")]
        smoothing: f32,
        #[serde(default)]
        resolution: Option<u32>,
        #[serde(default)]
        voxel_size: Option<f32>,
        #[serde(default)]
        bounds: Option<SdfBounds>,
        #[serde(default)]
        material: Option<String>,
    },
}

/// SDF grid configuration shared by all SDF nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SdfSampling {
    /// Explicit voxel edge length, when provided.
    pub voxel_size: Option<f32>,
    /// Requested resolution along the longest axis, when provided.
    pub resolution: Option<u32>,
    /// Explicit world-space bounds, when provided.
    pub bounds: Option<SdfBounds>,
    /// Blend radius (`0` for non-smooth operations).
    pub smoothing: f32,
}

impl Node {
    /// Returns the material reference attached to the node, if any.
    pub fn material(&self) -> Option<&str> {
        match self {
            Self::Box { material, .. }
            | Self::Sphere { material, .. }
            | Self::Cylinder { material, .. }
            | Self::Cone { material, .. }
            | Self::Torus { material, .. }
            | Self::Arch { material, .. }
            | Self::SdfUnion { material, .. }
            | Self::SdfSubtract { material, .. }
            | Self::SdfIntersect { material, .. }
            | Self::SdfSmoothUnion { material, .. } => material.as_deref(),
            Self::Transform { .. }
            | Self::Array { .. }
            | Self::Mirror { .. }
            | Self::Group { .. } => None,
        }
    }

    /// True for SDF boolean nodes (which evaluate children as implicit fields).
    pub fn is_sdf(&self) -> bool {
        matches!(
            self,
            Self::SdfUnion { .. }
                | Self::SdfSubtract { .. }
                | Self::SdfIntersect { .. }
                | Self::SdfSmoothUnion { .. }
        )
    }

    /// Sampling settings for SDF nodes.
    pub fn sdf_sampling(&self) -> Option<SdfSampling> {
        let (resolution, voxel_size, bounds, smoothing) = match self {
            Self::SdfUnion {
                resolution,
                voxel_size,
                bounds,
                ..
            }
            | Self::SdfSubtract {
                resolution,
                voxel_size,
                bounds,
                ..
            }
            | Self::SdfIntersect {
                resolution,
                voxel_size,
                bounds,
                ..
            } => (*resolution, *voxel_size, *bounds, 0.0),
            Self::SdfSmoothUnion {
                smoothing,
                resolution,
                voxel_size,
                bounds,
                ..
            } => (*resolution, *voxel_size, *bounds, *smoothing),
            _ => return None,
        };
        Some(SdfSampling {
            voxel_size,
            resolution,
            bounds,
            smoothing,
        })
    }

    /// Short name used in validation errors.
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Box { .. } => "box",
            Self::Sphere { .. } => "sphere",
            Self::Cylinder { .. } => "cylinder",
            Self::Cone { .. } => "cone",
            Self::Torus { .. } => "torus",
            Self::Arch { .. } => "arch",
            Self::Transform { .. } => "transform",
            Self::Array { .. } => "array",
            Self::Mirror { .. } => "mirror",
            Self::Group { .. } => "group",
            Self::SdfUnion { .. } => "sdfUnion",
            Self::SdfSubtract { .. } => "sdfSubtract",
            Self::SdfIntersect { .. } => "sdfIntersect",
            Self::SdfSmoothUnion { .. } => "sdfSmoothUnion",
        }
    }
}

impl ForgeRecipe {
    /// Parses and validates a recipe from a JSON string.
    pub fn from_json(json: &str) -> Result<Self> {
        let recipe: Self = serde_json::from_str(json)?;
        recipe.validate()?;
        Ok(recipe)
    }

    /// Parses and validates a recipe from a JSON value.
    pub fn from_json_value(value: serde_json::Value) -> Result<Self> {
        let recipe: Self = serde_json::from_value(value)?;
        recipe.validate()?;
        Ok(recipe)
    }

    /// Serializes the recipe as compact JSON.
    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string(self)?)
    }

    /// Serializes the recipe as pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Materials actually used for building and export.
    ///
    /// A recipe without declared materials implicitly uses one default
    /// material, so primitives never need boilerplate materials.
    pub fn effective_materials(&self) -> Vec<MaterialDef> {
        if self.materials.is_empty() {
            vec![MaterialDef::default()]
        } else {
            self.materials.clone()
        }
    }

    /// Resolves a node material reference to an index in [`Self::effective_materials`].
    pub fn material_index(&self, name: Option<&str>) -> Result<usize> {
        match name {
            None => Ok(0),
            Some(name) => self
                .materials
                .iter()
                .position(|m| m.name == name)
                .ok_or_else(|| ForgeError::UnknownMaterial(name.to_string())),
        }
    }

    /// Validates structure, parameter ranges, materials and resource limits.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(ForgeError::InvalidRecipe(
                "recipe `name` must not be empty".to_string(),
            ));
        }
        if self.name.len() > 256 {
            return Err(ForgeError::InvalidRecipe(
                "recipe `name` must be at most 256 bytes".to_string(),
            ));
        }
        if self.version != 1 {
            return Err(ForgeError::InvalidRecipe(format!(
                "unsupported recipe version {} (expected 1)",
                self.version
            )));
        }

        let mut seen = BTreeSet::new();
        for (i, m) in self.materials.iter().enumerate() {
            if m.name.trim().is_empty() {
                return Err(ForgeError::InvalidRecipe(format!(
                    "material[{i}] has an empty name"
                )));
            }
            if !seen.insert(m.name.as_str()) {
                return Err(ForgeError::InvalidRecipe(format!(
                    "duplicate material name `{}`",
                    m.name
                )));
            }
            if !m
                .base_color
                .iter()
                .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
            {
                return Err(ForgeError::InvalidRecipe(format!(
                    "material `{}` baseColor components must be finite and within [0, 1]",
                    m.name
                )));
            }
            if !(m.metallic.is_finite() && (0.0..=1.0).contains(&m.metallic)) {
                return Err(ForgeError::InvalidRecipe(format!(
                    "material `{}` metallic must be within [0, 1]",
                    m.name
                )));
            }
            if !(m.roughness.is_finite() && (0.0..=1.0).contains(&m.roughness)) {
                return Err(ForgeError::InvalidRecipe(format!(
                    "material `{}` roughness must be within [0, 1]",
                    m.name
                )));
            }
            if !m
                .emissive
                .iter()
                .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
            {
                return Err(ForgeError::InvalidRecipe(format!(
                    "material `{}` emissive components must be finite and within [0, 1]",
                    m.name
                )));
            }
            if let Some(strength) = m.emissive_strength
                && !(strength.is_finite() && (0.0..=20.0).contains(&strength))
            {
                return Err(ForgeError::InvalidRecipe(format!(
                    "material `{}` emissiveStrength must be finite and within [0, 20]",
                    m.name
                )));
            }
        }

        validate_skeleton(&self.skeleton)?;

        if !(self.surface.smoothing_angle.is_finite()
            && self.surface.smoothing_angle > 0.0
            && self.surface.smoothing_angle <= 180.0)
        {
            return Err(ForgeError::InvalidRecipe(
                "surface.smoothingAngle must be within (0, 180] degrees".to_string(),
            ));
        }
        if !(self.surface.uv_scale.is_finite() && self.surface.uv_scale > 0.0) {
            return Err(ForgeError::InvalidRecipe(
                "surface.uvScale must be finite and positive".to_string(),
            ));
        }

        let mut count = 0usize;
        self.validate_node(&self.root, 0, &mut count)
    }

    fn validate_node(&self, node: &Node, depth: usize, count: &mut usize) -> Result<()> {
        if depth > MAX_NODE_DEPTH {
            return Err(ForgeError::InvalidRecipe(format!(
                "node tree exceeds the maximum depth of {MAX_NODE_DEPTH}"
            )));
        }
        *count += 1;
        if *count > MAX_NODE_COUNT {
            return Err(ForgeError::InvalidRecipe(format!(
                "node tree exceeds the maximum of {MAX_NODE_COUNT} nodes"
            )));
        }
        if let Some(mat) = node.material()
            && !self.materials.iter().any(|m| m.name == mat)
        {
            return Err(ForgeError::UnknownMaterial(mat.to_string()));
        }

        let finite3 = |v: [f32; 3]| v.iter().all(|c| c.is_finite());
        let positive3 = |v: [f32; 3]| finite3(v) && v.iter().all(|c| *c > 0.0 && *c <= 1.0e6);
        let positive = |v: f32| v.is_finite() && v > 0.0 && v <= 1.0e6;

        match node {
            Node::Box { size, .. } => {
                if !positive3(*size) {
                    return Err(ForgeError::InvalidRecipe(
                        "box size components must be finite and positive".to_string(),
                    ));
                }
            }
            Node::Sphere {
                radius,
                segments,
                rings,
                ..
            } => {
                if !positive(*radius) {
                    return Err(ForgeError::InvalidRecipe(
                        "sphere radius must be finite and positive".to_string(),
                    ));
                }
                if !(3..=256).contains(segments) {
                    return Err(ForgeError::InvalidRecipe(
                        "sphere segments must be within 3..=256".to_string(),
                    ));
                }
                if !(2..=128).contains(rings) {
                    return Err(ForgeError::InvalidRecipe(
                        "sphere rings must be within 2..=128".to_string(),
                    ));
                }
            }
            Node::Cylinder {
                radius,
                height,
                segments,
                ..
            } => {
                if !positive(*radius) || !positive(*height) {
                    return Err(ForgeError::InvalidRecipe(
                        "cylinder radius and height must be finite and positive".to_string(),
                    ));
                }
                if !(3..=256).contains(segments) {
                    return Err(ForgeError::InvalidRecipe(
                        "cylinder segments must be within 3..=256".to_string(),
                    ));
                }
            }
            Node::Cone {
                radius,
                height,
                segments,
                ..
            } => {
                if !positive(*radius) || !positive(*height) {
                    return Err(ForgeError::InvalidRecipe(
                        "cone radius and height must be finite and positive".to_string(),
                    ));
                }
                if !(3..=256).contains(segments) {
                    return Err(ForgeError::InvalidRecipe(
                        "cone segments must be within 3..=256".to_string(),
                    ));
                }
            }
            Node::Torus {
                radius,
                tube,
                segments,
                tube_segments,
                ..
            } => {
                if !positive(*radius) || !positive(*tube) || radius <= tube {
                    return Err(ForgeError::InvalidRecipe(
                        "torus requires finite radius > tube > 0".to_string(),
                    ));
                }
                if !(3..=256).contains(segments) {
                    return Err(ForgeError::InvalidRecipe(
                        "torus segments must be within 3..=256".to_string(),
                    ));
                }
                if !(3..=128).contains(tube_segments) {
                    return Err(ForgeError::InvalidRecipe(
                        "torus tubeSegments must be within 3..=128".to_string(),
                    ));
                }
            }
            Node::Arch {
                width,
                height,
                depth,
                segments,
                ..
            } => {
                if !positive(*width) || !positive(*height) || !positive(*depth) {
                    return Err(ForgeError::InvalidRecipe(
                        "arch width, height and depth must be finite and positive".to_string(),
                    ));
                }
                if *height < *width * 0.5 {
                    return Err(ForgeError::InvalidRecipe(
                        "arch height must be at least width / 2".to_string(),
                    ));
                }
                if !(3..=128).contains(segments) {
                    return Err(ForgeError::InvalidRecipe(
                        "arch segments must be within 3..=128".to_string(),
                    ));
                }
            }
            Node::Transform {
                translation,
                rotation,
                scale,
                child,
            } => {
                if !finite3(*translation) || !finite3(*rotation) {
                    return Err(ForgeError::InvalidRecipe(
                        "transform translation and rotation must be finite".to_string(),
                    ));
                }
                let s = scale.to_array();
                if !finite3(s) || s.iter().any(|c| c.abs() < 1.0e-6 || c.abs() > 1.0e6) {
                    return Err(ForgeError::InvalidRecipe(
                        "transform scale components must be finite, non-zero and at most 1e6 in magnitude"
                            .to_string(),
                    ));
                }
                self.validate_node(child, depth + 1, count)?;
            }
            Node::Array {
                count: array_count,
                offset,
                rotation_step,
                child,
            } => {
                if !(1..=MAX_ARRAY_COUNT).contains(array_count) {
                    return Err(ForgeError::InvalidRecipe(format!(
                        "array count must be within 1..={MAX_ARRAY_COUNT}"
                    )));
                }
                if !finite3(*offset) || !finite3(*rotation_step) {
                    return Err(ForgeError::InvalidRecipe(
                        "array offset and rotationStep must be finite".to_string(),
                    ));
                }
                self.validate_node(child, depth + 1, count)?;
            }
            Node::Mirror { child, .. } => {
                self.validate_node(child, depth + 1, count)?;
            }
            Node::Group { children } => {
                if children.is_empty() {
                    return Err(ForgeError::InvalidRecipe(
                        "group must contain at least one child".to_string(),
                    ));
                }
                for c in children {
                    self.validate_node(c, depth + 1, count)?;
                }
            }
            Node::SdfUnion {
                children,
                resolution,
                voxel_size,
                bounds,
                ..
            }
            | Node::SdfIntersect {
                children,
                resolution,
                voxel_size,
                bounds,
                ..
            } => {
                if children.is_empty() {
                    return Err(ForgeError::InvalidRecipe(format!(
                        "{} requires at least one child",
                        node.kind_name()
                    )));
                }
                Self::validate_sdf_sampling(node.kind_name(), *resolution, *voxel_size, *bounds)?;
                for c in children {
                    self.validate_node(c, depth + 1, count)?;
                }
            }
            Node::SdfSubtract {
                children,
                resolution,
                voxel_size,
                bounds,
                ..
            } => {
                if children.len() < 2 {
                    return Err(ForgeError::InvalidRecipe(
                        "sdfSubtract requires at least two children: [base, cutter...]".to_string(),
                    ));
                }
                Self::validate_sdf_sampling(node.kind_name(), *resolution, *voxel_size, *bounds)?;
                for c in children {
                    self.validate_node(c, depth + 1, count)?;
                }
            }
            Node::SdfSmoothUnion {
                children,
                smoothing,
                resolution,
                voxel_size,
                bounds,
                ..
            } => {
                if children.is_empty() {
                    return Err(ForgeError::InvalidRecipe(
                        "sdfSmoothUnion requires at least one child".to_string(),
                    ));
                }
                if !positive(*smoothing) {
                    return Err(ForgeError::InvalidRecipe(
                        "sdfSmoothUnion smoothing must be finite and positive".to_string(),
                    ));
                }
                Self::validate_sdf_sampling(node.kind_name(), *resolution, *voxel_size, *bounds)?;
                for c in children {
                    self.validate_node(c, depth + 1, count)?;
                }
            }
        }
        Ok(())
    }

    fn validate_sdf_sampling(
        kind: &str,
        resolution: Option<u32>,
        voxel_size: Option<f32>,
        bounds: Option<SdfBounds>,
    ) -> Result<()> {
        if resolution.is_some() && voxel_size.is_some() {
            return Err(ForgeError::InvalidRecipe(format!(
                "{kind}: specify either `resolution` or `voxelSize`, not both"
            )));
        }
        if let Some(r) = resolution
            && !(4..=160).contains(&r)
        {
            return Err(ForgeError::InvalidRecipe(format!(
                "{kind} resolution must be within 4..=160"
            )));
        }
        if let Some(v) = voxel_size
            && !(v.is_finite() && v > 0.0 && v <= 1.0e6)
        {
            return Err(ForgeError::InvalidRecipe(format!(
                "{kind} voxelSize must be finite and positive"
            )));
        }
        if let Some(b) = bounds {
            let min = b.min;
            let max = b.max;
            let ok = min.iter().chain(max.iter()).all(|c| c.is_finite())
                && (0..3).all(|i| min[i] < max[i]);
            if !ok {
                return Err(ForgeError::InvalidRecipe(format!(
                    "{kind} bounds must be finite with min < max on every axis"
                )));
            }
        }
        Ok(())
    }
}

fn default_version() -> u32 {
    1
}
fn default_base_color() -> [f32; 4] {
    [0.8, 0.8, 0.8, 1.0]
}
fn default_roughness() -> f32 {
    0.5
}
fn default_smoothing_angle() -> f32 {
    30.0
}
fn default_uv_scale() -> f32 {
    1.0
}
fn default_unit3() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}
fn default_half() -> f32 {
    0.5
}
fn default_one() -> f32 {
    1.0
}
fn default_tube() -> f32 {
    0.2
}
fn default_radial_segments() -> u32 {
    24
}
fn default_sphere_rings() -> u32 {
    16
}
fn default_torus_segments() -> u32 {
    32
}
fn default_torus_tube_segments() -> u32 {
    16
}
fn default_arch_width() -> f32 {
    2.0
}
fn default_arch_height() -> f32 {
    2.0
}
fn default_arch_segments() -> u32 {
    16
}
fn default_smoothing() -> f32 {
    0.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal(json: &str) -> Result<ForgeRecipe> {
        ForgeRecipe::from_json(json)
    }

    #[test]
    fn minimal_recipe_uses_defaults() {
        let r = minimal(r#"{"name":"unit","root":{"kind":"box"}}"#).unwrap();
        assert_eq!(r.version, 1);
        assert!(r.materials.is_empty());
        assert_eq!(r.surface, SurfaceOptions::default());
        assert_eq!(r.effective_materials().len(), 1);
        match &r.root {
            Node::Box { size, material } => {
                assert_eq!(*size, [1.0, 1.0, 1.0]);
                assert!(material.is_none());
            }
            other => panic!("unexpected node: {other:?}"),
        }
    }

    #[test]
    fn roundtrip_all_node_kinds() {
        let json = r#"{
          "name": "everything",
          "version": 1,
          "materials": [
            {"name": "a", "baseColor": [1, 0, 0, 1], "metallic": 0.5, "roughness": 0.25, "emissive": [0.1, 0.2, 0.3]}
          ],
          "surface": {"smoothingAngle": 42, "uvScale": 2.5},
          "root": {"kind": "group", "children": [
            {"kind": "box", "size": [1, 2, 3], "material": "a"},
            {"kind": "sphere"},
            {"kind": "cylinder"},
            {"kind": "cone"},
            {"kind": "torus"},
            {"kind": "arch"},
            {"kind": "transform", "translation": [1, 2, 3], "rotation": [4, 5, 6], "scale": 2, "child": {"kind": "box"}},
            {"kind": "transform", "scale": [1, 2, 3], "child": {"kind": "box"}},
            {"kind": "array", "count": 3, "offset": [1, 0, 0], "rotationStep": [0, 15, 0], "child": {"kind": "sphere"}},
            {"kind": "mirror", "axis": "x", "child": {"kind": "cone"}},
            {"kind": "sdfUnion", "children": [{"kind": "sphere"}]},
            {"kind": "sdfSubtract", "children": [{"kind": "box"}, {"kind": "sphere"}], "resolution": 24},
            {"kind": "sdfIntersect", "children": [{"kind": "box"}, {"kind": "sphere"}], "voxelSize": 0.1, "bounds": {"min": [-1, -1, -1], "max": [1, 1, 1]}},
            {"kind": "sdfSmoothUnion", "children": [{"kind": "sphere"}, {"kind": "box"}], "smoothing": 0.2}
          ]}
        }"#;
        let r = minimal(json).unwrap();
        let text = r.to_json_pretty().unwrap();
        let r2 = minimal(&text).unwrap();
        assert_eq!(r, r2);
    }

    #[test]
    fn rejects_unknown_material() {
        let err =
            minimal(r#"{"name":"x","root":{"kind":"box","material":"missing"}}"#).unwrap_err();
        assert!(matches!(err, ForgeError::UnknownMaterial(m) if m == "missing"));
    }

    #[test]
    fn rejects_unknown_kind_and_unknown_field() {
        assert!(minimal(r#"{"name":"x","root":{"kind":"IcoSphere"}}"#).is_err());
        assert!(minimal(r#"{"name":"x","root":{"kind":"box","bogus":1}}"#).is_err());
        assert!(minimal(r#"{"name":"x","extra":1,"root":{"kind":"box"}}"#).is_err());
    }

    #[test]
    fn rejects_out_of_range_parameters() {
        let bad = [
            r#"{"name":"x","root":{"kind":"sphere","radius":0}}"#,
            r#"{"name":"x","root":{"kind":"sphere","segments":2}}"#,
            r#"{"name":"x","root":{"kind":"torus","radius":0.2,"tube":0.2}}"#,
            r#"{"name":"x","root":{"kind":"arch","width":4,"height":1}}"#,
            r#"{"name":"x","root":{"kind":"array","count":0,"child":{"kind":"box"}}}"#,
            r#"{"name":"x","root":{"kind":"array","count":9999,"child":{"kind":"box"}}}"#,
            r#"{"name":"x","root":{"kind":"group","children":[]}}"#,
            r#"{"name":"x","root":{"kind":"transform","scale":0,"child":{"kind":"box"}}}"#,
            r#"{"name":"x","root":{"kind":"sdfSubtract","children":[{"kind":"box"}]}}"#,
            r#"{"name":"x","root":{"kind":"sdfUnion","children":[{"kind":"box"}],"resolution":2}}"#,
            r#"{"name":"x","root":{"kind":"sdfUnion","children":[{"kind":"box"}],"resolution":16,"voxelSize":0.1}}"#,
            r#"{"name":"x","root":{"kind":"sdfUnion","children":[{"kind":"box"}],"bounds":{"min":[1,0,0],"max":[0,1,1]}}}"#,
            r#"{"name":"x","materials":[{"name":"m","baseColor":[2,0,0,1]}],"root":{"kind":"box"}}"#,
            r#"{"name":"x","materials":[{"name":"m","roughness":-0.1}],"root":{"kind":"box"}}"#,
            r#"{"name":"x","materials":[{"name":"m"},{"name":"m"}],"root":{"kind":"box"}}"#,
            r#"{"name":"x","surface":{"smoothingAngle":0},"root":{"kind":"box"}}"#,
            r#"{"name":"","root":{"kind":"box"}}"#,
            r#"{"name":"x","version":2,"root":{"kind":"box"}}"#,
        ];
        for json in bad {
            assert!(minimal(json).is_err(), "expected rejection for {json}");
        }
    }

    #[test]
    fn rejects_deep_nesting() {
        let mut node = String::from(r#"{"kind":"box"}"#);
        for _ in 0..=MAX_NODE_DEPTH {
            node = format!(r#"{{"kind":"mirror","axis":"x","child":{node}}}"#);
        }
        let json = format!(r#"{{"name":"deep","root":{node}}}"#);
        let err = minimal(&json).unwrap_err();
        assert!(matches!(err, ForgeError::InvalidRecipe(msg) if msg.contains("depth")));
    }

    #[test]
    fn material_index_resolution() {
        let r = minimal(
            r#"{"name":"x","materials":[{"name":"a"},{"name":"b"}],"root":{"kind":"box"}}"#,
        )
        .unwrap();
        assert_eq!(r.material_index(None).unwrap(), 0);
        assert_eq!(r.material_index(Some("b")).unwrap(), 1);
        assert!(matches!(
            r.material_index(Some("c")),
            Err(ForgeError::UnknownMaterial(_))
        ));
    }
}

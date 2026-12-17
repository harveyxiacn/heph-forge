//! # Heph Forge
//!
//! An AI-native, deterministic procedural modeling kernel written in pure Rust.
//! Heph Forge turns declarative JSON recipes ([`ForgeRecipe`]) into standard
//! glTF 2.0 binary (`.glb`) assets in milliseconds with a tiny memory
//! footprint and no `unsafe` code.
//!
//! ## Features
//!
//! - **Declarative recipes**: node trees of [`Box`](recipe::Node::Box),
//!   [`Sphere`](recipe::Node::Sphere), [`Cylinder`](recipe::Node::Cylinder),
//!   [`Cone`](recipe::Node::Cone), [`Torus`](recipe::Node::Torus) and
//!   [`Arch`](recipe::Node::Arch) primitives, `transform`, `array`, `mirror`
//!   and `group` composition nodes.
//! - **Implicit modeling**: `sdfUnion`, `sdfSubtract`, `sdfIntersect` and
//!   `sdfSmoothUnion` with deterministic Marching Cubes extraction at a
//!   configurable resolution or voxel size.
//! - **PBR materials**: linear base color, metallic, roughness and emissive
//!   factors with per-submesh multi-material assignment.
//! - **Automatic asset pipeline**: crease-angle smooth/hard normals,
//!   box-projected UVs, LOD0/LOD1/LOD2 generation, exact AABB + deterministic
//!   3D convex hull + simplified collision vertices.
//! - **Deterministic output**: BLAKE3 content hashes and byte-identical `.glb`
//!   exports for identical recipes.
//!
//! ## Quick start
//!
//! ```
//! use heph_forge::{assets, build_asset, validate_glb};
//!
//! let recipe = assets::gate_arch_recipe();
//! let asset = build_asset(&recipe).unwrap();
//!
//! assert_eq!(&asset.glb[..4], b"glTF");
//! assert!(asset.stats.lod_triangles[0] > asset.stats.lod_triangles[1]);
//! assert!(asset.stats.lod_triangles[1] > asset.stats.lod_triangles[2]);
//! assert_eq!(asset.content_hash.len(), 64);
//! let info = validate_glb(&asset.glb).unwrap();
//! assert_eq!(info.triangles, asset.stats.lod_triangles[0]);
//! ```
//!
//! Built-in recipes: [`assets::gate_arch_recipe`],
//! [`assets::kart_chassis_recipe`], [`assets::spatial_pedestal_recipe`],
//! [`assets::sci_fi_crate_recipe`], [`assets::medieval_tower_recipe`],
//! [`assets::mech_drone_recipe`].
//!
//! Besides `.glb` ([`export_glb`]) the kernel exports Wavefront OBJ+MTL
//! ([`export_obj`]) and OpenUSD ASCII ([`export_usda`]).

#![forbid(unsafe_code)]

pub mod assets;
pub mod collider;
pub mod error;
pub mod glb;
pub mod math;
pub mod mesh;
pub mod obj;
pub mod pipeline;
pub mod recipe;
pub mod usda;

mod primitives;
mod sdf;
mod simplify;

pub use collider::{
    AabbCollider, Colliders, ConvexHull, DEFAULT_MAX_SIMPLIFIED_VERTICES, generate_colliders,
};
pub use error::{ForgeError, Result};
pub use glb::{GlbInfo, validate_glb};
pub use math::Axis;
pub use mesh::{Mesh, SubMesh};
pub use obj::export_obj;
pub use pipeline::{
    AssetStats, BuildTimings, ForgedAsset, LOD_COUNT, MAX_RAW_TRIANGLES, blake3_hex, build_asset,
    build_asset_json, build_glb, export_glb,
};
pub use recipe::{
    ForgeRecipe, MAX_ARRAY_COUNT, MAX_NODE_COUNT, MAX_NODE_DEPTH, MaterialDef, Node, Scale,
    SdfBounds, SdfSampling, SurfaceOptions,
};
pub use sdf::DEFAULT_SDF_RESOLUTION;
pub use usda::export_usda;

//! Error types for the Heph Forge modeling kernel.

use thiserror::Error;

/// Convenience result alias used across the crate.
pub type Result<T> = std::result::Result<T, ForgeError>;

/// Every fallible operation in `heph-forge` reports a [`ForgeError`].
#[derive(Debug, Error)]
pub enum ForgeError {
    /// The recipe failed structural or semantic validation.
    #[error("invalid recipe: {0}")]
    InvalidRecipe(String),
    /// JSON decoding or encoding failed.
    #[error("recipe JSON error: {0}")]
    Json(#[from] serde_json::Error),
    /// A node referenced a material that is not declared in the recipe.
    #[error("unknown material `{0}`")]
    UnknownMaterial(String),
    /// An SDF implicit surface could not be sampled or meshed.
    #[error("SDF meshing error: {0}")]
    Sdf(String),
    /// A mesh operation failed (usually invalid geometry).
    #[error("mesh error: {0}")]
    Mesh(String),
    /// glTF/GLB export failed.
    #[error("export error: {0}")]
    Export(String),
    /// A GLB byte stream failed structural validation.
    #[error("invalid GLB: {0}")]
    InvalidGlb(String),
    /// A requested built-in recipe does not exist.
    #[error(
        "unknown built-in recipe `{0}` (available: gate_arch, kart_chassis, spatial_pedestal, sci_fi_crate, medieval_tower, mech_drone, rust_spider, patrol_hound, elemental_fox, ash_trainer, pikachu, charmander, charmeleon, charizard, squirtle, bulbasaur, pidgey, rattata, pallet_house)"
    )]
    UnknownBuiltin(String),
    /// A requested LOD index is out of range.
    #[error("LOD index {0} is out of range (valid: 0..=2)")]
    InvalidLod(usize),
}

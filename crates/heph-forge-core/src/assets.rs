//! Built-in standard procedural asset recipes.
//!
//! Nine built-in recipes cover every modeling feature of the kernel:
//! - [`gate_arch`](GATE_ARCH_JSON): race-track arch gate (SDF subtraction, arrays, mirrors, PBR materials).
//! - [`kart_chassis`](KART_CHASSIS_JSON): low-poly kart body (SDF boolean cut-outs, composition, mirrored wheels).
//! - [`spatial_pedestal`](SPATIAL_PEDESTAL_JSON): XR spatial interaction pedestal (SDF smooth union, rotational array, glow materials).
//! - [`sci_fi_crate`](SCI_FI_CRATE_JSON): chamfered supply crate (SDF intersect + subtract, recessed panels, ribs, glow strips).
//! - [`medieval_tower`](MEDIEVAL_TOWER_JSON): tower with arched doorway, crenellation ring and conical roof.
//! - [`mech_drone`](MECH_DRONE_JSON): quad-rotor drone (sphere core, rotational arm array, lens, thruster).
//! - [`rust_spider`](RUST_SPIDER_JSON): rust-orange armored quadruped mech spider with a circular mono-eye lens and four mirrored two-segment legs.
//! - [`patrol_hound`](PATROL_HOUND_JSON): silver-and-charcoal quadruped patrol mech hound with fin ears, diamond glow eyes and brass shoulder bearings.
//! - [`elemental_fox`](ELEMENTAL_FOX_JSON): stylized quadruped elemental fox sculpted from SDF smooth unions (ear inner, cream ruff, glossy eyes, forehead gem, raised tail).
//!
//! The three character presets are grounded on `y = 0`, face `+Z`, are symmetric about `x = 0`
//! and measure roughly 0.8 m to 1.5 m so they can be dropped straight into a battle scene. Their
//! glow materials store the intended HDR emissive hue as a normalized `[0, 1]` ratio (the recipe
//! schema and glTF `emissiveFactor` both require `[0, 1]`): `[1.0, 0.2333, 0.05]` for the
//! spider's orange-red core (ratio 3.0 : 0.7 : 0.15) and `[1.0, 0.25, 0.03125]` for the hound's
//! orange-red eyes (ratio 3.2 : 0.8 : 0.1).

use crate::error::{ForgeError, Result};
use crate::recipe::ForgeRecipe;

pub use crate::assets_v2::{
    ASH_TRAINER_JSON, BULBASAUR_JSON, CHARIZARD_JSON, CHARMANDER_JSON, CHARMELEON_JSON,
    PALLET_HOUSE_JSON, PIDGEY_JSON, PIKACHU_JSON, RATTATA_JSON, SQUIRTLE_JSON,
};

/// Names of all built-in recipes in their canonical order.
pub const BUILTIN_RECIPE_NAMES: [&str; 19] = [
    "gate_arch",
    "kart_chassis",
    "spatial_pedestal",
    "sci_fi_crate",
    "medieval_tower",
    "mech_drone",
    "rust_spider",
    "patrol_hound",
    "elemental_fox",
    "ash_trainer",
    "pikachu",
    "charmander",
    "charmeleon",
    "charizard",
    "squirtle",
    "bulbasaur",
    "pidgey",
    "rattata",
    "pallet_house",
];

/// Race-track gate arch.
pub const GATE_ARCH_JSON: &str = r#"{
  "name": "gate_arch",
  "version": 1,
  "materials": [
    { "name": "gate_frame", "baseColor": [0.12, 0.16, 0.22, 1.0], "metallic": 0.85, "roughness": 0.35 },
    { "name": "gate_panel", "baseColor": [0.88, 0.90, 0.92, 1.0], "metallic": 0.20, "roughness": 0.40 },
    { "name": "gate_accent", "baseColor": [0.92, 0.32, 0.08, 1.0], "metallic": 0.35, "roughness": 0.45 },
    { "name": "gate_emissive", "baseColor": [0.35, 0.22, 0.04, 1.0], "metallic": 0.10, "roughness": 0.30, "emissive": [1.0, 0.72, 0.12] }
  ],
  "surface": { "smoothingAngle": 32.0, "uvScale": 1.0 },
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "sdfSubtract",
        "resolution": 46,
        "material": "gate_frame",
        "children": [
          { "kind": "transform", "translation": [0.0, 3.5, 0.0], "child": { "kind": "box", "size": [8.0, 7.0, 1.0] } },
          { "kind": "transform", "translation": [0.0, 1.75, 0.0], "child": { "kind": "box", "size": [5.0, 3.5, 2.0] } },
          { "kind": "transform", "translation": [0.0, 3.5, 0.0], "rotation": [90.0, 0.0, 0.0], "child": { "kind": "cylinder", "radius": 2.5, "height": 2.0 } }
        ]
      },
      {
        "kind": "transform",
        "translation": [0.0, 7.45, 0.0],
        "child": { "kind": "box", "size": [6.4, 0.9, 1.15], "material": "gate_panel" }
      },
      {
        "kind": "transform",
        "translation": [-1.61, 7.45, 0.615],
        "child": {
          "kind": "array",
          "count": 6,
          "offset": [0.56, 0.0, 0.0],
          "child": { "kind": "box", "size": [0.42, 0.46, 0.08], "material": "gate_emissive" }
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [3.25, 0.20, 0.0],
          "child": { "kind": "box", "size": [1.5, 0.4, 1.6], "material": "gate_accent" }
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [2.65, 7.45, 0.58],
          "child": { "kind": "sphere", "radius": 0.20, "segments": 16, "rings": 12, "material": "gate_emissive" }
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [4.15, 4.6, 0.0],
          "child": { "kind": "box", "size": [0.30, 2.0, 0.7], "material": "gate_accent" }
        }
      }
    ]
  }
}"#;

/// Low-poly kart chassis with boolean cut-outs, seat, steering and four wheels.
pub const KART_CHASSIS_JSON: &str = r#"{
  "name": "kart_chassis",
  "version": 1,
  "materials": [
    { "name": "kart_body", "baseColor": [0.86, 0.14, 0.06, 1.0], "metallic": 0.35, "roughness": 0.32 },
    { "name": "kart_frame", "baseColor": [0.08, 0.09, 0.10, 1.0], "metallic": 0.85, "roughness": 0.40 },
    { "name": "kart_tire", "baseColor": [0.035, 0.035, 0.04, 1.0], "metallic": 0.0, "roughness": 0.90 },
    { "name": "kart_seat", "baseColor": [0.10, 0.10, 0.12, 1.0], "metallic": 0.0, "roughness": 0.75 },
    { "name": "kart_accent", "baseColor": [0.92, 0.92, 0.94, 1.0], "metallic": 0.70, "roughness": 0.25 }
  ],
  "surface": { "smoothingAngle": 30.0, "uvScale": 1.0 },
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "sdfSubtract",
        "resolution": 44,
        "material": "kart_body",
        "children": [
          {
            "kind": "sdfUnion",
            "children": [
              { "kind": "transform", "translation": [0.0, 0.50, 0.0], "child": { "kind": "box", "size": [2.5, 0.34, 0.95] } },
              { "kind": "transform", "translation": [1.35, 0.44, 0.0], "child": { "kind": "box", "size": [0.9, 0.22, 0.7] } },
              {
                "kind": "mirror",
                "axis": "z",
                "child": { "kind": "transform", "translation": [-0.10, 0.43, 0.57], "child": { "kind": "box", "size": [1.2, 0.18, 0.26] } }
              }
            ]
          },
          { "kind": "transform", "translation": [-0.38, 0.72, 0.0], "child": { "kind": "box", "size": [0.92, 0.50, 0.54] } },
          { "kind": "transform", "translation": [1.42, 0.57, 0.0], "child": { "kind": "box", "size": [0.50, 0.14, 0.42] } },
          {
            "kind": "mirror",
            "axis": "z",
            "child": { "kind": "transform", "translation": [0.25, 0.54, 0.575], "child": { "kind": "box", "size": [0.50, 0.12, 0.20] } }
          }
        ]
      },
      {
        "kind": "transform",
        "translation": [-0.74, 0.86, 0.0],
        "rotation": [0.0, 0.0, 12.0],
        "child": { "kind": "box", "size": [0.14, 0.55, 0.50], "material": "kart_seat" }
      },
      {
        "kind": "transform",
        "translation": [-0.42, 0.58, 0.0],
        "child": { "kind": "box", "size": [0.55, 0.10, 0.48], "material": "kart_seat" }
      },
      {
        "kind": "transform",
        "translation": [0.20, 0.86, 0.0],
        "rotation": [0.0, 0.0, 32.0],
        "child": { "kind": "cylinder", "radius": 0.035, "height": 0.56, "segments": 12, "material": "kart_frame" }
      },
      {
        "kind": "transform",
        "translation": [0.05, 1.10, 0.0],
        "rotation": [0.0, 0.0, 32.0],
        "child": { "kind": "torus", "radius": 0.17, "tube": 0.032, "segments": 20, "tubeSegments": 10, "material": "kart_frame" }
      },
      {
        "kind": "transform",
        "translation": [1.92, 0.38, 0.0],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.055, "height": 1.30, "segments": 14, "material": "kart_frame" }
      },
      {
        "kind": "transform",
        "translation": [-1.34, 0.40, 0.0],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.055, "height": 1.20, "segments": 14, "material": "kart_frame" }
      },
      {
        "kind": "mirror",
        "axis": "z",
        "child": {
          "kind": "transform",
          "translation": [0.05, 0.30, 0.52],
          "rotation": [0.0, 0.0, 90.0],
          "child": { "kind": "cylinder", "radius": 0.045, "height": 2.70, "segments": 12, "material": "kart_frame" }
        }
      },
      {
        "kind": "transform",
        "translation": [1.12, 0.32, 0.0],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.04, "height": 1.74, "segments": 12, "material": "kart_frame" }
      },
      {
        "kind": "transform",
        "translation": [-1.12, 0.32, 0.0],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.04, "height": 1.74, "segments": 12, "material": "kart_frame" }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [1.12, 0.32, 0.0],
          "child": {
            "kind": "mirror",
            "axis": "z",
            "child": {
              "kind": "transform",
              "translation": [0.0, 0.0, 0.86],
              "child": {
                "kind": "group",
                "children": [
                  {
                    "kind": "transform",
                    "rotation": [90.0, 0.0, 0.0],
                    "child": { "kind": "cylinder", "radius": 0.32, "height": 0.26, "segments": 24, "material": "kart_tire" }
                  },
                  {
                    "kind": "transform",
                    "rotation": [90.0, 0.0, 0.0],
                    "child": { "kind": "cylinder", "radius": 0.13, "height": 0.28, "segments": 16, "material": "kart_accent" }
                  }
                ]
              }
            }
          }
        }
      },
      {
        "kind": "mirror",
        "axis": "z",
        "child": {
          "kind": "transform",
          "translation": [-1.25, 0.50, 0.24],
          "rotation": [0.0, 0.0, 75.0],
          "child": { "kind": "cylinder", "radius": 0.045, "height": 0.50, "segments": 10, "material": "kart_accent" }
        }
      }
    ]
  }
}"#;

/// XR spatial interaction pedestal with SDF-filleted transitions and glow rings.
pub const SPATIAL_PEDESTAL_JSON: &str = r#"{
  "name": "spatial_pedestal",
  "version": 1,
  "materials": [
    { "name": "pedestal_shell", "baseColor": [0.10, 0.12, 0.16, 1.0], "metallic": 0.85, "roughness": 0.30 },
    { "name": "pedestal_glow", "baseColor": [0.04, 0.22, 0.30, 1.0], "metallic": 0.10, "roughness": 0.25, "emissive": [0.08, 0.78, 0.95] },
    { "name": "pedestal_accent", "baseColor": [0.92, 0.96, 1.0, 1.0], "metallic": 0.50, "roughness": 0.20, "emissive": [0.35, 0.60, 1.0] }
  ],
  "surface": { "smoothingAngle": 35.0, "uvScale": 1.0 },
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "sdfSmoothUnion",
        "smoothing": 0.16,
        "resolution": 44,
        "material": "pedestal_shell",
        "children": [
          { "kind": "transform", "translation": [0.0, 0.06, 0.0], "child": { "kind": "cylinder", "radius": 0.90, "height": 0.12 } },
          { "kind": "transform", "translation": [0.0, 0.37, 0.0], "child": { "kind": "cylinder", "radius": 0.32, "height": 0.54 } },
          { "kind": "transform", "translation": [0.0, 0.69, 0.0], "child": { "kind": "cylinder", "radius": 0.72, "height": 0.15 } }
        ]
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.78, 0.0],
        "child": { "kind": "cylinder", "radius": 0.50, "height": 0.03, "segments": 32, "material": "pedestal_glow" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.795, 0.0],
        "child": { "kind": "torus", "radius": 0.60, "tube": 0.03, "segments": 40, "tubeSegments": 12, "material": "pedestal_glow" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 1.14, 0.0],
        "child": { "kind": "sphere", "radius": 0.14, "segments": 24, "rings": 16, "material": "pedestal_glow" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 1.14, 0.0],
        "rotation": [75.0, 0.0, 18.0],
        "child": { "kind": "torus", "radius": 0.25, "tube": 0.018, "segments": 36, "tubeSegments": 10, "material": "pedestal_accent" }
      },
      {
        "kind": "array",
        "count": 4,
        "offset": [0.0, 0.0, 0.0],
        "rotationStep": [0.0, 90.0, 0.0],
        "child": {
          "kind": "transform",
          "translation": [0.66, 0.90, 0.0],
          "child": { "kind": "sphere", "radius": 0.055, "segments": 16, "rings": 10, "material": "pedestal_accent" }
        }
      }
    ]
  }
}"#;

/// Sci-fi supply crate: chamfered body, recessed panels with reinforcing ribs, glowing status strips.
pub const SCI_FI_CRATE_JSON: &str = r#"{
  "name": "sci_fi_crate",
  "version": 1,
  "materials": [
    { "name": "crate_hull", "baseColor": [0.16, 0.19, 0.22, 1.0], "metallic": 0.80, "roughness": 0.45 },
    { "name": "crate_trim", "baseColor": [0.78, 0.50, 0.12, 1.0], "metallic": 0.65, "roughness": 0.40 },
    { "name": "crate_glow", "baseColor": [0.04, 0.20, 0.10, 1.0], "metallic": 0.10, "roughness": 0.30, "emissive": [0.15, 1.0, 0.45] }
  ],
  "surface": { "smoothingAngle": 28.0, "uvScale": 1.0 },
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "sdfSubtract",
        "resolution": 60,
        "material": "crate_hull",
        "children": [
          {
            "kind": "sdfIntersect",
            "children": [
              { "kind": "box", "size": [1.2, 0.8, 0.8] },
              { "kind": "transform", "rotation": [0.0, 0.0, 45.0], "child": { "kind": "box", "size": [1.27, 1.27, 2.0] } },
              { "kind": "transform", "rotation": [45.0, 0.0, 0.0], "child": { "kind": "box", "size": [2.0, 0.92, 0.92] } },
              { "kind": "transform", "rotation": [0.0, 45.0, 0.0], "child": { "kind": "box", "size": [1.2, 2.0, 1.2] } }
            ]
          },
          {
            "kind": "mirror",
            "axis": "z",
            "child": { "kind": "transform", "translation": [0.0, 0.0, 0.40], "child": { "kind": "box", "size": [0.90, 0.46, 0.10] } }
          },
          {
            "kind": "mirror",
            "axis": "x",
            "child": { "kind": "transform", "translation": [0.60, 0.0, 0.0], "child": { "kind": "box", "size": [0.10, 0.46, 0.46] } }
          }
        ]
      },
      {
        "kind": "mirror",
        "axis": "z",
        "child": {
          "kind": "transform",
          "translation": [-0.30, 0.0, 0.372],
          "child": {
            "kind": "array",
            "count": 3,
            "offset": [0.30, 0.0, 0.0],
            "child": { "kind": "box", "size": [0.06, 0.44, 0.05], "material": "crate_trim" }
          }
        }
      },
      {
        "kind": "mirror",
        "axis": "y",
        "child": {
          "kind": "mirror",
          "axis": "z",
          "child": { "kind": "transform", "translation": [0.0, 0.33, 0.30], "child": { "kind": "box", "size": [1.04, 0.07, 0.16], "material": "crate_trim" } }
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "mirror",
          "axis": "z",
          "child": { "kind": "transform", "translation": [0.52, -0.34, 0.31], "child": { "kind": "box", "size": [0.16, 0.12, 0.16], "material": "crate_trim" } }
        }
      },
      {
        "kind": "mirror",
        "axis": "z",
        "child": { "kind": "transform", "translation": [0.0, 0.26, 0.405], "child": { "kind": "box", "size": [0.70, 0.045, 0.02], "material": "crate_glow" } }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": { "kind": "transform", "translation": [0.605, 0.0, 0.0], "rotation": [0.0, 90.0, 0.0], "child": { "kind": "box", "size": [0.40, 0.045, 0.02], "material": "crate_glow" } }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [0.0, 0.43, 0.0],
          "child": { "kind": "transform", "translation": [0.30, 0.0, 0.0], "child": { "kind": "box", "size": [0.22, 0.05, 0.10], "material": "crate_trim" } }
        }
      }
    ]
  }
}"#;

/// Medieval tower: cylindrical shaft with arched doorway, crenellation ring, conical roof.
pub const MEDIEVAL_TOWER_JSON: &str = r#"{
  "name": "medieval_tower",
  "version": 1,
  "materials": [
    { "name": "tower_stone", "baseColor": [0.52, 0.50, 0.46, 1.0], "metallic": 0.0, "roughness": 0.92 },
    { "name": "tower_stone_dark", "baseColor": [0.30, 0.29, 0.28, 1.0], "metallic": 0.0, "roughness": 0.95 },
    { "name": "tower_roof", "baseColor": [0.55, 0.14, 0.10, 1.0], "metallic": 0.0, "roughness": 0.70 },
    { "name": "tower_wood", "baseColor": [0.26, 0.15, 0.07, 1.0], "metallic": 0.0, "roughness": 0.80 },
    { "name": "tower_window", "baseColor": [0.30, 0.20, 0.05, 1.0], "metallic": 0.0, "roughness": 0.40, "emissive": [1.0, 0.70, 0.25] }
  ],
  "surface": { "smoothingAngle": 40.0, "uvScale": 0.5 },
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "sdfSubtract",
        "resolution": 72,
        "material": "tower_stone",
        "children": [
          { "kind": "transform", "translation": [0.0, 2.5, 0.0], "child": { "kind": "cylinder", "radius": 1.2, "height": 5.0, "segments": 32 } },
          { "kind": "transform", "translation": [0.0, 0.6, 1.0], "child": { "kind": "box", "size": [0.9, 1.2, 1.0] } },
          { "kind": "transform", "translation": [0.0, 1.2, 1.0], "rotation": [90.0, 0.0, 0.0], "child": { "kind": "cylinder", "radius": 0.45, "height": 1.0, "segments": 24 } }
        ]
      },
      {
        "kind": "transform",
        "translation": [0.0, 5.1, 0.0],
        "child": { "kind": "cylinder", "radius": 1.32, "height": 0.2, "segments": 32, "material": "tower_stone_dark" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 5.425, 0.0],
        "child": {
          "kind": "array",
          "count": 10,
          "rotationStep": [0.0, 36.0, 0.0],
          "child": { "kind": "transform", "translation": [1.15, 0.0, 0.0], "child": { "kind": "box", "size": [0.26, 0.45, 0.46], "material": "tower_stone" } }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 6.0, 0.0],
        "child": { "kind": "cone", "radius": 0.95, "height": 1.8, "segments": 24, "material": "tower_roof" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 7.15, 0.0],
        "child": { "kind": "sphere", "radius": 0.08, "segments": 12, "rings": 8, "material": "tower_stone_dark" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.5, 0.60],
        "child": { "kind": "box", "size": [0.82, 1.0, 0.08], "material": "tower_wood" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 1.0, 0.60],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.41, "height": 0.08, "segments": 24, "material": "tower_wood" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 3.2, 0.0],
        "child": {
          "kind": "array",
          "count": 3,
          "rotationStep": [0.0, 120.0, 0.0],
          "child": { "kind": "transform", "translation": [0.0, 0.0, 1.19], "child": { "kind": "box", "size": [0.14, 0.55, 0.06], "material": "tower_window" } }
        }
      }
    ]
  }
}"#;

/// Mechanical quad-rotor drone: spherical core, four arms with rotors, camera lens and thruster.
pub const MECH_DRONE_JSON: &str = r#"{
  "name": "mech_drone",
  "version": 1,
  "materials": [
    { "name": "drone_shell", "baseColor": [0.86, 0.88, 0.90, 1.0], "metallic": 0.55, "roughness": 0.30 },
    { "name": "drone_frame", "baseColor": [0.07, 0.08, 0.09, 1.0], "metallic": 0.85, "roughness": 0.40 },
    { "name": "drone_lens", "baseColor": [0.02, 0.03, 0.06, 1.0], "metallic": 0.20, "roughness": 0.08 },
    { "name": "drone_glow", "baseColor": [0.20, 0.04, 0.04, 1.0], "metallic": 0.10, "roughness": 0.30, "emissive": [1.0, 0.25, 0.10] }
  ],
  "surface": { "smoothingAngle": 35.0, "uvScale": 1.0 },
  "root": {
    "kind": "group",
    "children": [
      { "kind": "sphere", "radius": 0.35, "segments": 32, "rings": 20, "material": "drone_shell" },
      {
        "kind": "transform",
        "translation": [0.0, -0.04, 0.0],
        "child": { "kind": "torus", "radius": 0.36, "tube": 0.03, "segments": 40, "tubeSegments": 10, "material": "drone_frame" }
      },
      {
        "kind": "transform",
        "translation": [0.0, -0.04, 0.0],
        "rotation": [0.0, 45.0, 0.0],
        "child": {
          "kind": "array",
          "count": 4,
          "rotationStep": [0.0, 90.0, 0.0],
          "child": {
            "kind": "group",
            "children": [
              {
                "kind": "transform",
                "translation": [0.55, 0.0, 0.0],
                "rotation": [0.0, 0.0, 90.0],
                "child": { "kind": "cylinder", "radius": 0.04, "height": 0.70, "segments": 12, "material": "drone_frame" }
              },
              {
                "kind": "transform",
                "translation": [0.92, 0.0, 0.0],
                "child": { "kind": "cylinder", "radius": 0.09, "height": 0.14, "segments": 20, "material": "drone_shell" }
              },
              {
                "kind": "transform",
                "translation": [0.92, 0.11, 0.0],
                "child": { "kind": "torus", "radius": 0.26, "tube": 0.012, "segments": 32, "tubeSegments": 8, "material": "drone_frame" }
              },
              {
                "kind": "transform",
                "translation": [0.92, 0.11, 0.0],
                "child": { "kind": "box", "size": [0.50, 0.012, 0.05], "material": "drone_frame" }
              },
              {
                "kind": "transform",
                "translation": [0.92, 0.085, 0.0],
                "child": { "kind": "sphere", "radius": 0.035, "segments": 12, "rings": 8, "material": "drone_glow" }
              }
            ]
          }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, -0.02, 0.34],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.11, "height": 0.10, "segments": 24, "material": "drone_frame" }
      },
      {
        "kind": "transform",
        "translation": [0.0, -0.02, 0.395],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.075, "height": 0.02, "segments": 24, "material": "drone_lens" }
      },
      {
        "kind": "transform",
        "translation": [0.0, -0.42, 0.0],
        "child": { "kind": "cone", "radius": 0.14, "height": 0.22, "segments": 20, "material": "drone_frame" }
      },
      {
        "kind": "transform",
        "translation": [0.0, -0.545, 0.0],
        "child": { "kind": "cylinder", "radius": 0.10, "height": 0.03, "segments": 20, "material": "drone_glow" }
      }
    ]
  }
}"#;

/// Armored rust-orange quadruped mech spider: matte painted dome, dark armor belt and side skirts,
/// circular black lens housing with a glowing orange-red mono-eye core and four mirrored
/// two-segment legs ending in rubber cone feet planted on `y = 0`.
pub const RUST_SPIDER_JSON: &str = r#"{
  "name": "rust_spider",
  "version": 1,
  "materials": [
    { "name": "spider_shell", "baseColor": [0.78, 0.16, 0.035, 1.0], "metallic": 0.65, "roughness": 0.35 },
    { "name": "spider_armor", "baseColor": [0.07, 0.075, 0.085, 1.0], "metallic": 0.82, "roughness": 0.4 },
    { "name": "spider_joint", "baseColor": [0.72, 0.75, 0.79, 1.0], "metallic": 0.92, "roughness": 0.24 },
    { "name": "spider_lens", "baseColor": [0.012, 0.015, 0.022, 1.0], "metallic": 0.35, "roughness": 0.08 },
    { "name": "spider_glow", "baseColor": [0.55, 0.11, 0.02, 1.0], "metallic": 0.0, "roughness": 0.25, "emissive": [1.0, 0.2333, 0.05] },
    { "name": "spider_rubber", "baseColor": [0.025, 0.026, 0.03, 1.0], "metallic": 0.0, "roughness": 0.88 }
  ],
  "surface": { "smoothingAngle": 34.0, "uvScale": 1.0 },
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "transform",
        "translation": [0.0, 0.68, 0.0],
        "scale": [1.15, 0.86, 1.08],
        "child": { "kind": "sphere", "radius": 0.36, "segments": 44, "rings": 28, "material": "spider_shell" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.43, 0.0],
        "child": { "kind": "cylinder", "radius": 0.295, "height": 0.17, "segments": 32, "material": "spider_armor" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.345, 0.0],
        "child": { "kind": "cylinder", "radius": 0.22, "height": 0.09, "segments": 28, "material": "spider_armor" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.615, 0.0],
        "child": {
          "kind": "torus",
          "radius": 0.392,
          "tube": 0.042,
          "segments": 52,
          "tubeSegments": 14,
          "material": "spider_armor"
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.992, -0.075],
        "child": {
          "kind": "torus",
          "radius": 0.14,
          "tube": 0.024,
          "segments": 36,
          "tubeSegments": 10,
          "material": "spider_armor"
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.998, -0.075],
        "child": { "kind": "cylinder", "radius": 0.068, "height": 0.036, "segments": 24, "material": "spider_armor" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 1.022, -0.075],
        "child": { "kind": "sphere", "radius": 0.036, "segments": 16, "rings": 10, "material": "spider_joint" }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            {
              "kind": "transform",
              "translation": [0.383, 0.665, -0.015],
              "rotation": [0.0, 0.0, 10.0],
              "child": { "kind": "box", "size": [0.105, 0.25, 0.47], "material": "spider_armor" }
            },
            {
              "kind": "transform",
              "translation": [0.432, 0.735, -0.015],
              "rotation": [0.0, 0.0, 10.0],
              "child": { "kind": "box", "size": [0.045, 0.05, 0.34], "material": "spider_shell" }
            },
            {
              "kind": "transform",
              "translation": [0.405, 0.525, 0.0],
              "rotation": [0.0, 0.0, 4.0],
              "child": { "kind": "box", "size": [0.05, 0.085, 0.3], "material": "spider_armor" }
            }
          ]
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.865, 0.305],
        "rotation": [30.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.5, 0.105, 0.16], "material": "spider_armor" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.445, 0.315],
        "rotation": [-16.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.34, 0.09, 0.15], "material": "spider_armor" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.67, -0.385],
        "child": { "kind": "box", "size": [0.36, 0.25, 0.16], "material": "spider_armor" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.84, -0.355],
        "rotation": [-26.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.24, 0.1, 0.08], "material": "spider_armor" }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [0.155, 0.735, -0.37],
          "rotation": [-58.0, 0.0, 0.0],
          "child": {
            "kind": "group",
            "children": [
              {
                "kind": "transform",
                "translation": [0, 0.09, 0],
                "child": { "kind": "cylinder", "radius": 0.05, "height": 0.18, "segments": 16, "material": "spider_armor" }
              },
              {
                "kind": "transform",
                "translation": [0, 0.182, 0],
                "child": { "kind": "cylinder", "radius": 0.034, "height": 0.03, "segments": 14, "material": "spider_glow" }
              },
              {
                "kind": "transform",
                "translation": [0, 0.1476, 0],
                "child": {
                  "kind": "torus",
                  "radius": 0.052,
                  "tube": 0.014,
                  "segments": 18,
                  "tubeSegments": 8,
                  "material": "spider_joint"
                }
              }
            ]
          }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.65, 0.365],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.225, "height": 0.13, "segments": 44, "material": "spider_armor" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.65, 0.432],
        "rotation": [90.0, 0.0, 0.0],
        "child": {
          "kind": "torus",
          "radius": 0.205,
          "tube": 0.032,
          "segments": 44,
          "tubeSegments": 12,
          "material": "spider_armor"
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.65, 0.452],
        "rotation": [90.0, 0.0, 0.0],
        "child": {
          "kind": "torus",
          "radius": 0.168,
          "tube": 0.014,
          "segments": 40,
          "tubeSegments": 10,
          "material": "spider_shell"
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.65, 0.452],
        "rotation": [90.0, 0.0, 0.0],
        "child": { "kind": "cylinder", "radius": 0.178, "height": 0.032, "segments": 44, "material": "spider_lens" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.65, 0.478],
        "rotation": [90.0, 0.0, 0.0],
        "child": {
          "kind": "torus",
          "radius": 0.118,
          "tube": 0.016,
          "segments": 36,
          "tubeSegments": 10,
          "material": "spider_lens"
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.65, 0.472],
        "child": { "kind": "sphere", "radius": 0.098, "segments": 30, "rings": 20, "material": "spider_glow" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.65, 0.535],
        "child": { "kind": "sphere", "radius": 0.052, "segments": 24, "rings": 16, "material": "spider_glow" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.65, 0.448],
        "child": {
          "kind": "array",
          "count": 4,
          "rotationStep": [0.0, 0.0, 90.0],
          "child": {
            "kind": "transform",
            "translation": [0.222, 0.0, 0.0],
            "child": { "kind": "sphere", "radius": 0.019, "segments": 12, "rings": 8, "material": "spider_joint" }
          }
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            {
              "kind": "transform",
              "translation": [0.335, 0.76, 0.215],
              "rotation": [0.0, -20.0, 0.0],
              "child": {
                "kind": "group",
                "children": [
                  {
                    "kind": "transform",
                    "translation": [0, 0, 0],
                    "child": { "kind": "sphere", "radius": 0.1, "segments": 22, "rings": 14, "material": "spider_joint" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0, 0, 0],
                    "rotation": [90.0, 0.0, 0.0],
                    "child": { "kind": "cylinder", "radius": 0.108, "height": 0.07, "segments": 18, "material": "spider_armor" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, -38.0],
                    "child": {
                      "kind": "group",
                      "children": [
                        {
                          "kind": "transform",
                          "translation": [0, 0.16, 0],
                          "child": {
                            "kind": "cylinder",
                            "radius": 0.052,
                            "height": 0.3072,
                            "segments": 14,
                            "material": "spider_armor"
                          }
                        },
                        {
                          "kind": "transform",
                          "translation": [0, 0.1472, 0],
                          "child": {
                            "kind": "cylinder",
                            "radius": 0.078,
                            "height": 0.2176,
                            "segments": 18,
                            "material": "spider_shell"
                          }
                        },
                        {
                          "kind": "transform",
                          "translation": [0.012, 0.176, 0.072],
                          "child": { "kind": "box", "size": [0.15, 0.1472, 0.055], "material": "spider_armor" }
                        },
                        {
                          "kind": "transform",
                          "translation": [0.012, 0.176, 0.102],
                          "child": { "kind": "box", "size": [0.1, 0.0768, 0.03], "material": "spider_shell" }
                        },
                        {
                          "kind": "transform",
                          "translation": [0.0, 0.1472, -0.072],
                          "child": { "kind": "box", "size": [0.11, 0.1088, 0.045], "material": "spider_armor" }
                        },
                        {
                          "kind": "transform",
                          "translation": [0.0, 0.32, 0.0],
                          "child": {
                            "kind": "group",
                            "children": [
                              {
                                "kind": "transform",
                                "translation": [0, 0, 0],
                                "child": {
                                  "kind": "sphere",
                                  "radius": 0.072,
                                  "segments": 20,
                                  "rings": 14,
                                  "material": "spider_joint"
                                }
                              },
                              {
                                "kind": "transform",
                                "translation": [0, 0, 0],
                                "rotation": [90.0, 0.0, 0.0],
                                "child": {
                                  "kind": "cylinder",
                                  "radius": 0.085,
                                  "height": 0.06,
                                  "segments": 16,
                                  "material": "spider_armor"
                                }
                              },
                              {
                                "kind": "transform",
                                "translation": [0.0, 0.0, 0.0],
                                "rotation": [0.0, 0.0, -134.0],
                                "child": {
                                  "kind": "group",
                                  "children": [
                                    {
                                      "kind": "transform",
                                      "translation": [0, 0.4303, 0],
                                      "child": {
                                        "kind": "cylinder",
                                        "radius": 0.046,
                                        "height": 0.8347,
                                        "segments": 14,
                                        "material": "spider_armor"
                                      }
                                    },
                                    {
                                      "kind": "transform",
                                      "translation": [0, 0.2582, 0],
                                      "child": {
                                        "kind": "cone",
                                        "radius": 0.072,
                                        "height": 0.3614,
                                        "segments": 16,
                                        "material": "spider_shell"
                                      }
                                    },
                                    {
                                      "kind": "mirror",
                                      "axis": "z",
                                      "child": {
                                        "kind": "transform",
                                        "translation": [0.0, 0.2582, 0.058],
                                        "child": {
                                          "kind": "transform",
                                          "translation": [0, 0, 0],
                                          "child": {
                                            "kind": "cylinder",
                                            "radius": 0.018,
                                            "height": 0.3098,
                                            "segments": 10,
                                            "material": "spider_joint"
                                          }
                                        }
                                      }
                                    },
                                    {
                                      "kind": "transform",
                                      "translation": [-0.048, 0.5335, 0.0],
                                      "child": { "kind": "box", "size": [0.085, 0.2582, 0.035], "material": "spider_armor" }
                                    }
                                  ]
                                }
                              }
                            ]
                          }
                        }
                      ]
                    }
                  }
                ]
              }
            },
            {
              "kind": "transform",
              "translation": [0.6327, 0.075, 0.3233],
              "child": { "kind": "cone", "radius": 0.085, "height": 0.15, "segments": 20, "material": "spider_rubber" }
            },
            {
              "kind": "transform",
              "translation": [0.6327, 0.165, 0.3233],
              "child": { "kind": "cylinder", "radius": 0.058, "height": 0.045, "segments": 16, "material": "spider_joint" }
            }
          ]
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            {
              "kind": "transform",
              "translation": [0.335, 0.76, -0.215],
              "rotation": [0.0, 20.0, 0.0],
              "child": {
                "kind": "group",
                "children": [
                  {
                    "kind": "transform",
                    "translation": [0, 0, 0],
                    "child": { "kind": "sphere", "radius": 0.1, "segments": 22, "rings": 14, "material": "spider_joint" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0, 0, 0],
                    "rotation": [90.0, 0.0, 0.0],
                    "child": { "kind": "cylinder", "radius": 0.108, "height": 0.07, "segments": 18, "material": "spider_armor" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, -38.0],
                    "child": {
                      "kind": "group",
                      "children": [
                        {
                          "kind": "transform",
                          "translation": [0, 0.16, 0],
                          "child": {
                            "kind": "cylinder",
                            "radius": 0.052,
                            "height": 0.3072,
                            "segments": 14,
                            "material": "spider_armor"
                          }
                        },
                        {
                          "kind": "transform",
                          "translation": [0, 0.1472, 0],
                          "child": {
                            "kind": "cylinder",
                            "radius": 0.078,
                            "height": 0.2176,
                            "segments": 18,
                            "material": "spider_shell"
                          }
                        },
                        {
                          "kind": "transform",
                          "translation": [0.012, 0.176, 0.072],
                          "child": { "kind": "box", "size": [0.15, 0.1472, 0.055], "material": "spider_armor" }
                        },
                        {
                          "kind": "transform",
                          "translation": [0.012, 0.176, 0.102],
                          "child": { "kind": "box", "size": [0.1, 0.0768, 0.03], "material": "spider_shell" }
                        },
                        {
                          "kind": "transform",
                          "translation": [0.0, 0.1472, -0.072],
                          "child": { "kind": "box", "size": [0.11, 0.1088, 0.045], "material": "spider_armor" }
                        },
                        {
                          "kind": "transform",
                          "translation": [0.0, 0.32, 0.0],
                          "child": {
                            "kind": "group",
                            "children": [
                              {
                                "kind": "transform",
                                "translation": [0, 0, 0],
                                "child": {
                                  "kind": "sphere",
                                  "radius": 0.072,
                                  "segments": 20,
                                  "rings": 14,
                                  "material": "spider_joint"
                                }
                              },
                              {
                                "kind": "transform",
                                "translation": [0, 0, 0],
                                "rotation": [90.0, 0.0, 0.0],
                                "child": {
                                  "kind": "cylinder",
                                  "radius": 0.085,
                                  "height": 0.06,
                                  "segments": 16,
                                  "material": "spider_armor"
                                }
                              },
                              {
                                "kind": "transform",
                                "translation": [0.0, 0.0, 0.0],
                                "rotation": [0.0, 0.0, -134.0],
                                "child": {
                                  "kind": "group",
                                  "children": [
                                    {
                                      "kind": "transform",
                                      "translation": [0, 0.4303, 0],
                                      "child": {
                                        "kind": "cylinder",
                                        "radius": 0.046,
                                        "height": 0.8347,
                                        "segments": 14,
                                        "material": "spider_armor"
                                      }
                                    },
                                    {
                                      "kind": "transform",
                                      "translation": [0, 0.2582, 0],
                                      "child": {
                                        "kind": "cone",
                                        "radius": 0.072,
                                        "height": 0.3614,
                                        "segments": 16,
                                        "material": "spider_shell"
                                      }
                                    },
                                    {
                                      "kind": "mirror",
                                      "axis": "z",
                                      "child": {
                                        "kind": "transform",
                                        "translation": [0.0, 0.2582, 0.058],
                                        "child": {
                                          "kind": "transform",
                                          "translation": [0, 0, 0],
                                          "child": {
                                            "kind": "cylinder",
                                            "radius": 0.018,
                                            "height": 0.3098,
                                            "segments": 10,
                                            "material": "spider_joint"
                                          }
                                        }
                                      }
                                    },
                                    {
                                      "kind": "transform",
                                      "translation": [-0.048, 0.5335, 0.0],
                                      "child": { "kind": "box", "size": [0.085, 0.2582, 0.035], "material": "spider_armor" }
                                    }
                                  ]
                                }
                              }
                            ]
                          }
                        }
                      ]
                    }
                  }
                ]
              }
            },
            {
              "kind": "transform",
              "translation": [0.6327, 0.075, -0.3233],
              "child": { "kind": "cone", "radius": 0.085, "height": 0.15, "segments": 20, "material": "spider_rubber" }
            },
            {
              "kind": "transform",
              "translation": [0.6327, 0.165, -0.3233],
              "child": { "kind": "cylinder", "radius": 0.058, "height": 0.045, "segments": 16, "material": "spider_joint" }
            }
          ]
        }
      }
    ]
  }
}"#;

/// Silver-and-charcoal quadruped patrol mech hound: hard-surface armored torso, angular wolf
/// head with fin ears and glowing orange-red diamond eyes, brass shoulder drums, spine plates
/// and braced mechanical fore and hind legs standing on `y = 0`.
pub const PATROL_HOUND_JSON: &str = r#"{
  "name": "patrol_hound",
  "version": 1,
  "materials": [
    { "name": "hound_silver", "baseColor": [0.8, 0.83, 0.87, 1.0], "metallic": 0.78, "roughness": 0.3 },
    { "name": "hound_charcoal", "baseColor": [0.055, 0.06, 0.07, 1.0], "metallic": 0.72, "roughness": 0.44 },
    { "name": "hound_brass", "baseColor": [0.85, 0.61, 0.16, 1.0], "metallic": 0.95, "roughness": 0.24 },
    { "name": "hound_lens", "baseColor": [0.012, 0.015, 0.022, 1.0], "metallic": 0.35, "roughness": 0.08 },
    { "name": "hound_glow", "baseColor": [0.55, 0.12, 0.02, 1.0], "metallic": 0.0, "roughness": 0.25, "emissive": [1.0, 0.25, 0.03125] }
  ],
  "surface": { "smoothingAngle": 32.0, "uvScale": 1.0 },
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "transform",
        "translation": [0.0, 0.67, 0.0],
        "child": { "kind": "box", "size": [0.3, 0.26, 0.76], "material": "hound_charcoal" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.53, 0.02],
        "child": { "kind": "box", "size": [0.24, 0.12, 0.62], "material": "hound_charcoal" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.82, -0.07],
        "child": { "kind": "box", "size": [0.14, 0.13, 0.55], "material": "hound_charcoal" }
      },
      {
        "kind": "array",
        "count": 3,
        "offset": [0.0, 0.0, -0.15],
        "child": {
          "kind": "transform",
          "translation": [0.0, 0.895, 0.06],
          "child": {
            "kind": "transform",
            "translation": [0, 0, 0],
            "child": { "kind": "box", "size": [0.2, 0.05, 0.1], "material": "hound_silver" }
          }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.71, 0.25],
        "child": { "kind": "box", "size": [0.42, 0.32, 0.36], "material": "hound_silver" }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [0.222, 0.695, 0.245],
          "rotation": [0.0, -8.0, 0.0],
          "child": { "kind": "box", "size": [0.075, 0.27, 0.33], "material": "hound_silver" }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.705, 0.415],
        "rotation": [16.0, 0.0, 0.0],
        "child": {
          "kind": "group",
          "children": [
            {
              "kind": "transform",
              "translation": [0, 0, 0],
              "child": { "kind": "box", "size": [0.36, 0.24, 0.11], "material": "hound_silver" }
            },
            {
              "kind": "transform",
              "translation": [0.0, 0.0, 0.062],
              "child": { "kind": "box", "size": [0.055, 0.13, 0.025], "material": "hound_glow" }
            },
            {
              "kind": "transform",
              "translation": [0.0, 0.085, 0.06],
              "child": { "kind": "box", "size": [0.13, 0.035, 0.025], "material": "hound_charcoal" }
            }
          ]
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [0.2, 0.82, 0.26],
          "rotation": [0.0, 0.0, -26.0],
          "child": { "kind": "box", "size": [0.085, 0.17, 0.24], "material": "hound_silver" }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.69, -0.28],
        "child": { "kind": "box", "size": [0.38, 0.28, 0.3], "material": "hound_silver" }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [0.205, 0.685, -0.28],
          "rotation": [0.0, 8.0, 0.0],
          "child": { "kind": "box", "size": [0.075, 0.23, 0.26], "material": "hound_silver" }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.79, -0.39],
        "rotation": [22.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.1, 0.1, 0.1], "material": "hound_charcoal" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.8324, -0.4906],
        "rotation": [-64.9, 0.0, 0.0],
        "child": { "kind": "cone", "radius": 0.062, "height": 0.2, "segments": 16, "material": "hound_charcoal" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.868, -0.475],
        "rotation": [22.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.042, 0.075, 0.225], "material": "hound_silver" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.92, -0.572],
        "child": { "kind": "sphere", "radius": 0.026, "segments": 12, "rings": 8, "material": "hound_glow" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.85, 0.42],
        "rotation": [24.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.16, 0.2, 0.17], "material": "hound_charcoal" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.9, 0.455],
        "rotation": [24.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.205, 0.07, 0.15], "material": "hound_silver" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.965, 0.545],
        "rotation": [6.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.27, 0.2, 0.27], "material": "hound_silver" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 1.072, 0.535],
        "rotation": [6.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.07, 0.055, 0.235], "material": "hound_charcoal" }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [0.152, 0.945, 0.568],
          "rotation": [6.0, -12.0, -10.0],
          "child": { "kind": "box", "size": [0.055, 0.14, 0.21], "material": "hound_silver" }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.915, 0.745],
        "rotation": [8.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.175, 0.115, 0.22], "material": "hound_silver" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.952, 0.85],
        "rotation": [8.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.082, 0.052, 0.05], "material": "hound_charcoal" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.825, 0.725],
        "rotation": [2.0, 0.0, 0.0],
        "child": { "kind": "box", "size": [0.135, 0.05, 0.19], "material": "hound_charcoal" }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "transform",
          "translation": [0.052, 0.872, 0.835],
          "rotation": [180.0, 0.0, 0.0],
          "child": { "kind": "cone", "radius": 0.018, "height": 0.06, "segments": 12, "material": "hound_silver" }
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            {
              "kind": "transform",
              "translation": [0.088, 0.992, 0.682],
              "rotation": [6.0, 0.0, 45.0],
              "child": { "kind": "box", "size": [0.074, 0.074, 0.024], "material": "hound_lens" }
            },
            {
              "kind": "transform",
              "translation": [0.088, 0.994, 0.694],
              "rotation": [6.0, 0.0, 45.0],
              "child": { "kind": "box", "size": [0.048, 0.048, 0.022], "material": "hound_glow" }
            }
          ]
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            {
              "kind": "transform",
              "translation": [0.125, 1.1353, 0.4624],
              "rotation": [-20.0, 0.0, -14.0],
              "scale": [1.0, 1.0, 0.48],
              "child": { "kind": "cone", "radius": 0.075, "height": 0.22, "segments": 18, "material": "hound_silver" }
            },
            {
              "kind": "transform",
              "translation": [0.1246, 1.1336, 0.4928],
              "rotation": [-20.0, 0.0, -14.0],
              "scale": [1.0, 1.0, 0.5],
              "child": { "kind": "cone", "radius": 0.043, "height": 0.145, "segments": 14, "material": "hound_charcoal" }
            }
          ]
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            {
              "kind": "transform",
              "translation": [0.275, 0.61, 0.255],
              "rotation": [0.0, 0.0, 90.0],
              "child": { "kind": "cylinder", "radius": 0.105, "height": 0.13, "segments": 28, "material": "hound_brass" }
            },
            {
              "kind": "transform",
              "translation": [0.349, 0.61, 0.255],
              "rotation": [0.0, 0.0, 90.0],
              "child": { "kind": "cylinder", "radius": 0.048, "height": 0.035, "segments": 20, "material": "hound_charcoal" }
            },
            {
              "kind": "transform",
              "translation": [0.369, 0.61, 0.255],
              "child": { "kind": "sphere", "radius": 0.024, "segments": 14, "rings": 10, "material": "hound_brass" }
            },
            {
              "kind": "transform",
              "translation": [0.275, 0.61, 0.255],
              "rotation": [-19.6687, 0.0, -173.1572],
              "child": {
                "kind": "group",
                "children": [
                  {
                    "kind": "transform",
                    "translation": [0, 0.1337, 0],
                    "child": { "kind": "box", "size": [0.116, 0.2594, 0.1218], "material": "hound_charcoal" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.0, 0.1337, 0.0],
                    "child": { "kind": "box", "size": [0.132, 0.2139, 0.152], "material": "hound_silver" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.0, 0.139, 0.0],
                    "child": { "kind": "box", "size": [0.055, 0.1337, 0.165], "material": "hound_charcoal" }
                  }
                ]
              }
            },
            {
              "kind": "transform",
              "translation": [0.305, 0.36, 0.165],
              "rotation": [0.0, 0.0, 90.0],
              "child": { "kind": "cylinder", "radius": 0.074, "height": 0.112, "segments": 22, "material": "hound_silver" }
            },
            {
              "kind": "transform",
              "translation": [0.305, 0.36, 0.165],
              "rotation": [36.2817, 0.0, -177.6627],
              "child": {
                "kind": "group",
                "children": [
                  {
                    "kind": "transform",
                    "translation": [0, 0.1521, 0],
                    "child": { "kind": "box", "size": [0.09, 0.2951, 0.0945], "material": "hound_charcoal" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.0, 0.1582, 0.052],
                    "child": { "kind": "box", "size": [0.112, 0.1886, 0.072], "material": "hound_silver" }
                  },
                  {
                    "kind": "transform",
                    "translation": [-0.064, 0.1095, 0.02],
                    "child": { "kind": "cylinder", "radius": 0.022, "height": 0.1764, "segments": 12, "material": "hound_silver" }
                  }
                ]
              }
            },
            {
              "kind": "transform",
              "translation": [0.315, 0.115, 0.345],
              "child": { "kind": "sphere", "radius": 0.058, "segments": 18, "rings": 12, "material": "hound_charcoal" }
            },
            {
              "kind": "transform",
              "translation": [0.315, 0.04, 0.36],
              "child": { "kind": "box", "size": [0.13, 0.08, 0.19], "material": "hound_charcoal" }
            },
            {
              "kind": "transform",
              "translation": [0.315, 0.035, 0.447],
              "child": { "kind": "box", "size": [0.105, 0.05, 0.055], "material": "hound_silver" }
            }
          ]
        }
      },
      {
        "kind": "mirror",
        "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            {
              "kind": "transform",
              "translation": [0.248, 0.63, -0.285],
              "rotation": [0.0, 0.0, 90.0],
              "child": { "kind": "cylinder", "radius": 0.094, "height": 0.12, "segments": 26, "material": "hound_charcoal" }
            },
            {
              "kind": "transform",
              "translation": [0.318, 0.63, -0.285],
              "rotation": [0.0, 0.0, 90.0],
              "child": { "kind": "cylinder", "radius": 0.042, "height": 0.032, "segments": 18, "material": "hound_silver" }
            },
            {
              "kind": "transform",
              "translation": [0.336, 0.63, -0.285],
              "child": { "kind": "sphere", "radius": 0.02, "segments": 12, "rings": 8, "material": "hound_silver" }
            },
            {
              "kind": "transform",
              "translation": [0.248, 0.63, -0.285],
              "rotation": [23.7653, 0.0, -172.197],
              "child": {
                "kind": "group",
                "children": [
                  {
                    "kind": "transform",
                    "translation": [0, 0.1489, 0],
                    "child": { "kind": "box", "size": [0.112, 0.2888, 0.1176], "material": "hound_charcoal" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.0, 0.1429, 0.0],
                    "child": { "kind": "box", "size": [0.142, 0.2204, 0.172], "material": "hound_silver" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.0, 0.1489, 0.0],
                    "child": { "kind": "box", "size": [0.06, 0.1548, 0.19], "material": "hound_charcoal" }
                  }
                ]
              }
            },
            {
              "kind": "transform",
              "translation": [0.285, 0.36, -0.165],
              "rotation": [0.0, 0.0, 90.0],
              "child": { "kind": "cylinder", "radius": 0.078, "height": 0.118, "segments": 22, "material": "hound_silver" }
            },
            {
              "kind": "transform",
              "translation": [0.285, 0.36, -0.165],
              "rotation": [-45.5449, 0.0, -176.3478],
              "child": {
                "kind": "group",
                "children": [
                  {
                    "kind": "transform",
                    "translation": [0, 0.1681, 0],
                    "child": { "kind": "box", "size": [0.094, 0.3261, 0.0987], "material": "hound_charcoal" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.0, 0.1748, 0.06],
                    "child": { "kind": "box", "size": [0.116, 0.2085, 0.078], "material": "hound_silver" }
                  },
                  {
                    "kind": "transform",
                    "translation": [0.058, 0.1278, 0.02],
                    "child": { "kind": "cylinder", "radius": 0.02, "height": 0.1816, "segments": 12, "material": "hound_silver" }
                  }
                ]
              }
            },
            {
              "kind": "transform",
              "translation": [0.3, 0.125, -0.405],
              "rotation": [0.0, 0.0, 90.0],
              "child": { "kind": "cylinder", "radius": 0.058, "height": 0.095, "segments": 18, "material": "hound_silver" }
            },
            {
              "kind": "transform",
              "translation": [0.3, 0.04, -0.445],
              "child": { "kind": "box", "size": [0.13, 0.08, 0.19], "material": "hound_charcoal" }
            },
            {
              "kind": "transform",
              "translation": [0.3, 0.035, -0.337],
              "child": { "kind": "box", "size": [0.105, 0.05, 0.055], "material": "hound_silver" }
            }
          ]
        }
      }
    ]
  }
}"#;

/// Stylized quadruped elemental fox sculpted from SDF smooth unions: amber coat, tall ears
/// with dark-brown inner, fluffy cream ruff collar, big glossy eyes, forehead spark gem and a
/// full raised tail with cream tip.
pub const ELEMENTAL_FOX_JSON: &str = r#"{
  "name": "elemental_fox",
  "version": 1,
  "materials": [
    { "name": "fox_coat", "baseColor": [0.64, 0.34, 0.13, 1.0], "metallic": 0.0, "roughness": 0.72 },
    { "name": "fox_cream", "baseColor": [0.94, 0.86, 0.68, 1.0], "metallic": 0.0, "roughness": 0.84 },
    { "name": "fox_inner_ear", "baseColor": [0.22, 0.11, 0.06, 1.0], "metallic": 0.0, "roughness": 0.8 },
    { "name": "fox_eye", "baseColor": [0.025, 0.018, 0.015, 1.0], "metallic": 0.1, "roughness": 0.1 },
    { "name": "fox_spark", "baseColor": [0.12, 0.38, 0.5, 1.0], "metallic": 0.1, "roughness": 0.25, "emissive": [0.35, 0.85, 1.0] }
  ],
  "surface": { "smoothingAngle": 55.0, "uvScale": 1.0 },
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "sdfSmoothUnion",
        "smoothing": 0.05,
        "children": [
          {
            "kind": "transform",
            "translation": [0.0, 0.43, -0.02],
            "scale": [0.21, 0.185, 0.34],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.47, 0.21],
            "scale": [0.185, 0.17, 0.19],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.55, 0.3],
            "scale": [0.13, 0.14, 0.14],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.665, 0.4],
            "scale": [0.205, 0.19, 0.195],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.59, 0.575],
            "scale": [0.088, 0.072, 0.105],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.12, 0.595, 0.47],
            "scale": [0.1, 0.08, 0.085],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.12, 0.595, 0.47],
            "scale": [0.1, 0.08, 0.085],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.14, 0.935, 0.385],
            "rotation": [-8.0, 0.0, -14.0],
            "scale": [0.082, 0.225, 0.06],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.14, 0.935, 0.385],
            "rotation": [-8.0, -0.0, 14.0],
            "scale": [0.082, 0.225, 0.06],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.132, 0.315, 0.195],
            "rotation": [-10.0, 0.0, 0.0],
            "scale": [0.075, 0.125, 0.088],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.132, 0.315, 0.195],
            "rotation": [-10.0, 0.0, 0.0],
            "scale": [0.075, 0.125, 0.088],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.142, 0.165, 0.222],
            "rotation": [-8.0, 0.0, 0.0],
            "scale": [0.058, 0.105, 0.062],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.142, 0.165, 0.222],
            "rotation": [-8.0, 0.0, 0.0],
            "scale": [0.058, 0.105, 0.062],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.148, 0.057, 0.268],
            "scale": [0.064, 0.047, 0.088],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.148, 0.057, 0.268],
            "scale": [0.064, 0.047, 0.088],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.145, 0.325, -0.185],
            "rotation": [12.0, 0.0, 0.0],
            "scale": [0.09, 0.145, 0.115],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.145, 0.325, -0.185],
            "rotation": [12.0, 0.0, 0.0],
            "scale": [0.09, 0.145, 0.115],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.152, 0.16, -0.205],
            "rotation": [-8.0, 0.0, 0.0],
            "scale": [0.058, 0.105, 0.064],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.152, 0.16, -0.205],
            "rotation": [-8.0, 0.0, 0.0],
            "scale": [0.058, 0.105, 0.064],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.152, 0.057, -0.2],
            "scale": [0.064, 0.047, 0.09],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.152, 0.057, -0.2],
            "scale": [0.064, 0.047, 0.09],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.46, -0.34],
            "scale": [0.115, 0.115, 0.13],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.55, -0.49],
            "scale": [0.15, 0.155, 0.16],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.715, -0.555],
            "rotation": [10.0, 0.0, 0.0],
            "scale": [0.165, 0.17, 0.15],
            "child": { "kind": "sphere", "radius": 1.0 }
          }
        ],
        "resolution": 58,
        "bounds": { "min": [-0.26, 0.0, -0.73], "max": [0.26, 1.17, 0.7] },
        "material": "fox_coat"
      },
      {
        "kind": "sdfSmoothUnion",
        "smoothing": 0.05,
        "children": [
          {
            "kind": "transform",
            "translation": [0.0, 0.555, 0.315],
            "rotation": [42.0, 0.0, 0.0],
            "child": {
              "kind": "array",
              "count": 8,
              "rotationStep": [0.0, 45.0, 0.0],
              "child": { "kind": "transform", "translation": [0.15, 0.0, 0.0], "child": { "kind": "sphere", "radius": 0.078 } }
            }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.455, 0.4],
            "scale": [0.12, 0.095, 0.078],
            "child": { "kind": "sphere", "radius": 1.0 }
          }
        ],
        "resolution": 25,
        "bounds": { "min": [-0.28, 0.33, 0.1], "max": [0.28, 0.78, 0.53] },
        "material": "fox_cream"
      },
      {
        "kind": "sdfSmoothUnion",
        "smoothing": 0.05,
        "children": [
          {
            "kind": "transform",
            "translation": [0.0, 0.865, -0.515],
            "rotation": [18.0, 0.0, 0.0],
            "scale": [0.14, 0.155, 0.13],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.955, -0.44],
            "scale": [0.075, 0.085, 0.075],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [0.0, 0.975, -0.365],
            "scale": [0.042, 0.048, 0.045],
            "child": { "kind": "sphere", "radius": 1.0 }
          }
        ],
        "resolution": 26,
        "bounds": { "min": [-0.2, 0.66, -0.7], "max": [0.2, 1.06, -0.26] },
        "material": "fox_cream"
      },
      {
        "kind": "sdfSmoothUnion",
        "smoothing": 0.02,
        "children": [
          {
            "kind": "transform",
            "translation": [0.1378, 0.926, 0.4267],
            "rotation": [-8.0, 0.0, -14.0],
            "scale": [0.047, 0.166, 0.034],
            "child": { "kind": "sphere", "radius": 1.0 }
          },
          {
            "kind": "transform",
            "translation": [-0.1378, 0.926, 0.4267],
            "rotation": [-8.0, -0.0, 14.0],
            "scale": [0.047, 0.166, 0.034],
            "child": { "kind": "sphere", "radius": 1.0 }
          }
        ],
        "resolution": 24,
        "material": "fox_inner_ear"
      },
      {
        "kind": "transform",
        "translation": [0.095, 0.685, 0.572],
        "rotation": [0.0, 14.0, 0.0],
        "scale": [0.05, 0.062, 0.036],
        "child": { "kind": "sphere", "radius": 1.0, "segments": 24, "rings": 16, "material": "fox_eye" }
      },
      {
        "kind": "transform",
        "translation": [0.078, 0.712, 0.603],
        "scale": [0.014, 0.014, 0.012],
        "child": { "kind": "sphere", "radius": 1.0, "segments": 12, "rings": 8, "material": "fox_cream" }
      },
      {
        "kind": "transform",
        "translation": [0.112, 0.665, 0.601],
        "scale": [0.007, 0.007, 0.006],
        "child": { "kind": "sphere", "radius": 1.0, "segments": 10, "rings": 6, "material": "fox_cream" }
      },
      {
        "kind": "transform",
        "translation": [-0.095, 0.685, 0.572],
        "rotation": [0.0, -14.0, 0.0],
        "scale": [0.05, 0.062, 0.036],
        "child": { "kind": "sphere", "radius": 1.0, "segments": 24, "rings": 16, "material": "fox_eye" }
      },
      {
        "kind": "transform",
        "translation": [-0.078, 0.712, 0.603],
        "scale": [0.014, 0.014, 0.012],
        "child": { "kind": "sphere", "radius": 1.0, "segments": 12, "rings": 8, "material": "fox_cream" }
      },
      {
        "kind": "transform",
        "translation": [-0.112, 0.665, 0.601],
        "scale": [0.007, 0.007, 0.006],
        "child": { "kind": "sphere", "radius": 1.0, "segments": 10, "rings": 6, "material": "fox_cream" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.605, 0.675],
        "scale": [0.037, 0.028, 0.03],
        "child": { "kind": "sphere", "radius": 1.0, "segments": 20, "rings": 12, "material": "fox_eye" }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.805, 0.53],
        "rotation": [-44.0, 0.0, 0.0],
        "child": {
          "kind": "transform",
          "translation": [0.0, 0.0, 0.0],
          "rotation": [0.0, 0.0, 45.0],
          "child": {
            "kind": "transform",
            "translation": [0, 0, 0],
            "child": { "kind": "box", "size": [0.072, 0.072, 0.018], "material": "fox_inner_ear" }
          }
        }
      },
      {
        "kind": "transform",
        "translation": [0.0, 0.805, 0.53],
        "rotation": [-44.0, 0.0, 0.0],
        "child": {
          "kind": "transform",
          "translation": [0.0, 0.0, 0.0],
          "rotation": [0.0, 0.0, 45.0],
          "child": {
            "kind": "transform",
            "translation": [0, 0, 0],
            "child": { "kind": "box", "size": [0.055, 0.055, 0.026], "material": "fox_spark" }
          }
        }
      }
    ]
  }
}"#;

/// Returns the raw JSON text of a built-in recipe.
pub fn builtin_recipe_json(name: &str) -> Result<&'static str> {
    match name {
        "gate_arch" => Ok(GATE_ARCH_JSON),
        "kart_chassis" => Ok(KART_CHASSIS_JSON),
        "spatial_pedestal" => Ok(SPATIAL_PEDESTAL_JSON),
        "sci_fi_crate" => Ok(SCI_FI_CRATE_JSON),
        "medieval_tower" => Ok(MEDIEVAL_TOWER_JSON),
        "mech_drone" => Ok(MECH_DRONE_JSON),
        "rust_spider" => Ok(RUST_SPIDER_JSON),
        "patrol_hound" => Ok(PATROL_HOUND_JSON),
        "elemental_fox" => Ok(ELEMENTAL_FOX_JSON),
        "ash_trainer" => Ok(ASH_TRAINER_JSON),
        "pikachu" => Ok(PIKACHU_JSON),
        "charmander" => Ok(CHARMANDER_JSON),
        "charmeleon" => Ok(CHARMELEON_JSON),
        "charizard" => Ok(CHARIZARD_JSON),
        "squirtle" => Ok(SQUIRTLE_JSON),
        "bulbasaur" => Ok(BULBASAUR_JSON),
        "pidgey" => Ok(PIDGEY_JSON),
        "rattata" => Ok(RATTATA_JSON),
        "pallet_house" => Ok(PALLET_HOUSE_JSON),
        other => Err(ForgeError::UnknownBuiltin(other.to_string())),
    }
}

/// Parses a built-in recipe by name.
pub fn builtin_recipe(name: &str) -> Result<ForgeRecipe> {
    ForgeRecipe::from_json(builtin_recipe_json(name)?)
}

/// Parses all built-in recipes in canonical order.
pub fn builtin_recipes() -> Result<Vec<ForgeRecipe>> {
    BUILTIN_RECIPE_NAMES
        .iter()
        .map(|n| builtin_recipe(n))
        .collect()
}

/// Recipe for the race-track gate arch.
pub fn gate_arch_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(GATE_ARCH_JSON).expect("built-in gate_arch recipe is valid")
}

/// Recipe for the low-poly kart chassis.
pub fn kart_chassis_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(KART_CHASSIS_JSON).expect("built-in kart_chassis recipe is valid")
}

/// Recipe for the XR spatial interaction pedestal.
pub fn spatial_pedestal_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(SPATIAL_PEDESTAL_JSON)
        .expect("built-in spatial_pedestal recipe is valid")
}

/// Recipe for the sci-fi supply crate.
pub fn sci_fi_crate_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(SCI_FI_CRATE_JSON).expect("built-in sci_fi_crate recipe is valid")
}

/// Recipe for the medieval tower.
pub fn medieval_tower_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(MEDIEVAL_TOWER_JSON).expect("built-in medieval_tower recipe is valid")
}

/// Recipe for the mechanical quad-rotor drone.
pub fn mech_drone_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(MECH_DRONE_JSON).expect("built-in mech_drone recipe is valid")
}

/// Recipe for the armored rust-orange quadruped mech spider.
pub fn rust_spider_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(RUST_SPIDER_JSON).expect("built-in rust_spider recipe is valid")
}

/// Recipe for the silver-and-charcoal quadruped patrol mech hound.
pub fn patrol_hound_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(PATROL_HOUND_JSON).expect("built-in patrol_hound recipe is valid")
}

/// Recipe for the stylized quadruped elemental fox.
pub fn elemental_fox_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(ELEMENTAL_FOX_JSON).expect("built-in elemental_fox recipe is valid")
}

/// Recipe for the stylized trainer (`ash_trainer`).
pub fn ash_trainer_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(ASH_TRAINER_JSON).expect("built-in ash_trainer recipe is valid")
}

/// Recipe for the electric mouse (`pikachu`).
pub fn pikachu_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(PIKACHU_JSON).expect("built-in pikachu recipe is valid")
}

/// Recipe for the flame lizard (`charmander`).
pub fn charmander_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(CHARMANDER_JSON).expect("built-in charmander recipe is valid")
}

/// Recipe for the crimson flame lizard (`charmeleon`).
pub fn charmeleon_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(CHARMELEON_JSON).expect("built-in charmeleon recipe is valid")
}

/// Recipe for the flame dragon (`charizard`).
pub fn charizard_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(CHARIZARD_JSON).expect("built-in charizard recipe is valid")
}

/// Recipe for the tiny turtle (`squirtle`).
pub fn squirtle_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(SQUIRTLE_JSON).expect("built-in squirtle recipe is valid")
}

/// Recipe for the seed quadruped (`bulbasaur`).
pub fn bulbasaur_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(BULBASAUR_JSON).expect("built-in bulbasaur recipe is valid")
}

/// Recipe for the tiny bird (`pidgey`).
pub fn pidgey_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(PIDGEY_JSON).expect("built-in pidgey recipe is valid")
}

/// Recipe for the violet mouse (`rattata`).
pub fn rattata_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(RATTATA_JSON).expect("built-in rattata recipe is valid")
}

/// Recipe for the Pallet Town cottage (`pallet_house`).
pub fn pallet_house_recipe() -> ForgeRecipe {
    ForgeRecipe::from_json(PALLET_HOUSE_JSON).expect("built-in pallet_house recipe is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_recipes_parse_and_roundtrip() {
        let recipes = builtin_recipes().unwrap();
        assert_eq!(recipes.len(), BUILTIN_RECIPE_NAMES.len());
        for (recipe, name) in recipes.iter().zip(BUILTIN_RECIPE_NAMES) {
            assert_eq!(recipe.name, name);
            let json = recipe.to_json_pretty().unwrap();
            let again = ForgeRecipe::from_json(&json).unwrap();
            assert_eq!(recipe, &again);
        }
    }

    #[test]
    fn unknown_builtin_is_reported() {
        assert!(matches!(
            builtin_recipe("nope"),
            Err(ForgeError::UnknownBuiltin(name)) if name == "nope"
        ));
    }

    #[test]
    fn builtins_exercise_the_documented_feature_set() {
        let gate = gate_arch_recipe();
        let text = gate.to_json().unwrap();
        assert!(text.contains("sdfSubtract"));
        assert!(text.contains("array"));
        assert!(text.contains("mirror"));

        let kart = kart_chassis_recipe();
        let text = kart.to_json().unwrap();
        assert!(text.contains("sdfUnion"));
        assert!(text.contains("sdfSubtract"));
        assert_eq!(kart.materials.len(), 5);

        let pedestal = spatial_pedestal_recipe();
        let text = pedestal.to_json().unwrap();
        assert!(text.contains("sdfSmoothUnion"));
        assert!(text.contains("rotationStep"));
        assert_eq!(pedestal.materials.len(), 3);

        assert!(
            sci_fi_crate_recipe()
                .to_json()
                .unwrap()
                .contains("sdfIntersect")
        );
        let tower = medieval_tower_recipe().to_json().unwrap();
        assert!(tower.contains("cone") && tower.contains("sdfSubtract"));
        assert!(
            mech_drone_recipe()
                .to_json()
                .unwrap()
                .contains("rotationStep")
        );

        let spider = rust_spider_recipe();
        let text = spider.to_json().unwrap();
        assert!(text.contains("mirror"));
        assert!(text.contains("array"));
        assert_eq!(spider.materials.len(), 6);

        let hound = patrol_hound_recipe();
        let text = hound.to_json().unwrap();
        assert!(text.contains("mirror"));
        assert!(text.contains("array"));
        assert_eq!(hound.materials.len(), 5);

        let fox = elemental_fox_recipe();
        let text = fox.to_json().unwrap();
        assert!(text.contains("sdfSmoothUnion"));
        assert!(text.contains("\"bounds\""));
        assert_eq!(fox.materials.len(), 5);
    }
}

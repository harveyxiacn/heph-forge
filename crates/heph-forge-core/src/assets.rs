//! Built-in standard procedural asset recipes.
//!
//! Six built-in recipes cover every modeling feature of the kernel:
//! - [`gate_arch`](GATE_ARCH_JSON): race-track arch gate (SDF subtraction, arrays, mirrors, PBR materials).
//! - [`kart_chassis`](KART_CHASSIS_JSON): low-poly kart body (SDF boolean cut-outs, composition, mirrored wheels).
//! - [`spatial_pedestal`](SPATIAL_PEDESTAL_JSON): XR spatial interaction pedestal (SDF smooth union, rotational array, glow materials).
//! - [`sci_fi_crate`](SCI_FI_CRATE_JSON): chamfered supply crate (SDF intersect + subtract, recessed panels, ribs, glow strips).
//! - [`medieval_tower`](MEDIEVAL_TOWER_JSON): tower with arched doorway, crenellation ring and conical roof.
//! - [`mech_drone`](MECH_DRONE_JSON): quad-rotor drone (sphere core, rotational arm array, lens, thruster).

use crate::error::{ForgeError, Result};
use crate::recipe::ForgeRecipe;

/// Names of all built-in recipes in their canonical order.
pub const BUILTIN_RECIPE_NAMES: [&str; 6] = [
    "gate_arch",
    "kart_chassis",
    "spatial_pedestal",
    "sci_fi_crate",
    "medieval_tower",
    "mech_drone",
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

/// Returns the raw JSON text of a built-in recipe.
pub fn builtin_recipe_json(name: &str) -> Result<&'static str> {
    match name {
        "gate_arch" => Ok(GATE_ARCH_JSON),
        "kart_chassis" => Ok(KART_CHASSIS_JSON),
        "spatial_pedestal" => Ok(SPATIAL_PEDESTAL_JSON),
        "sci_fi_crate" => Ok(SCI_FI_CRATE_JSON),
        "medieval_tower" => Ok(MEDIEVAL_TOWER_JSON),
        "mech_drone" => Ok(MECH_DRONE_JSON),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_recipes_parse_and_roundtrip() {
        let recipes = builtin_recipes().unwrap();
        assert_eq!(recipes.len(), 6);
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
    }
}

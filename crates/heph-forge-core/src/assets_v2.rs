//! Heph Forge v0.2 built-in asset recipes (10 new presets: 9 rigged creatures/trainer + Pallet Town house).

/// Stylized trainer (`ash_trainer`): red/white cap, blue/white jacket, red/white shoes, waist sphere, humanoid skeleton.
pub const ASH_TRAINER_JSON: &str = r#"{
  "name": "ash_trainer",
  "version": 1,
  "materials": [
    { "name": "ash_cap_red", "baseColor": [0.88, 0.12, 0.14, 1.0], "metallic": 0.05, "roughness": 0.55 },
    { "name": "ash_white", "baseColor": [0.94, 0.95, 0.96, 1.0], "metallic": 0.04, "roughness": 0.50 },
    { "name": "ash_jacket_blue", "baseColor": [0.10, 0.34, 0.80, 1.0], "metallic": 0.05, "roughness": 0.60 },
    { "name": "ash_denim", "baseColor": [0.14, 0.22, 0.42, 1.0], "metallic": 0.02, "roughness": 0.78 },
    { "name": "ash_skin", "baseColor": [0.94, 0.76, 0.62, 1.0], "metallic": 0.0, "roughness": 0.65 },
    { "name": "ash_hair_dark", "baseColor": [0.06, 0.07, 0.09, 1.0], "metallic": 0.08, "roughness": 0.42 }
  ],
  "surface": { "smoothingAngle": 40.0, "uvScale": 1.5 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.54, 0.0], "tail": [0.0, 0.66, 0.0] },
    { "name": "spine", "parent": 0, "head": [0.0, 0.66, 0.0], "tail": [0.0, 1.06, 0.0] },
    { "name": "head", "parent": 1, "head": [0.0, 1.06, 0.0], "tail": [0.0, 1.44, 0.0] },
    { "name": "arm_l", "parent": 1, "head": [0.22, 0.98, 0.0], "tail": [0.32, 0.58, 0.04] },
    { "name": "arm_r", "parent": 1, "head": [-0.22, 0.98, 0.0], "tail": [-0.32, 0.58, 0.04] },
    { "name": "leg_l", "parent": 0, "head": [0.11, 0.54, 0.0], "tail": [0.11, 0.05, 0.04] },
    { "name": "leg_r", "parent": 0, "head": [-0.11, 0.54, 0.0], "tail": [-0.11, 0.05, 0.04] }
  ],
  "root": {
    "kind": "group",
    "children": [
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.11, 0.31, 0.0], "child": { "kind": "cylinder", "radius": 0.072, "height": 0.44, "segments": 12, "material": "ash_denim" } },
            { "kind": "transform", "translation": [0.11, 0.045, 0.04], "child": { "kind": "box", "size": [0.13, 0.09, 0.23], "material": "ash_cap_red" } },
            { "kind": "transform", "translation": [0.11, 0.015, 0.045], "child": { "kind": "box", "size": [0.14, 0.03, 0.24], "material": "ash_white" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 0.78, 0.0], "child": { "kind": "box", "size": [0.36, 0.46, 0.22], "material": "ash_jacket_blue" } },
      { "kind": "transform", "translation": [0.0, 0.78, 0.09], "child": { "kind": "box", "size": [0.13, 0.44, 0.07], "material": "ash_hair_dark" } },
      { "kind": "transform", "translation": [0.0, 0.99, 0.0], "child": { "kind": "box", "size": [0.32, 0.08, 0.24], "material": "ash_white" } },
      { "kind": "transform", "translation": [0.0, 0.57, 0.0], "child": { "kind": "box", "size": [0.37, 0.06, 0.23], "material": "ash_white" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.25, 0.80, 0.01], "rotation": [8.0, 0.0, -12.0], "child": { "kind": "cylinder", "radius": 0.058, "height": 0.34, "segments": 10, "material": "ash_jacket_blue" } },
            { "kind": "transform", "translation": [0.29, 0.62, 0.04], "child": { "kind": "sphere", "radius": 0.056, "segments": 12, "rings": 8, "material": "ash_skin" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 1.06, 0.0], "child": { "kind": "cylinder", "radius": 0.058, "height": 0.08, "segments": 10, "material": "ash_skin" } },
      { "kind": "transform", "translation": [0.0, 1.21, 0.0], "scale": [0.95, 1.0, 0.96], "child": { "kind": "sphere", "radius": 0.165, "segments": 18, "rings": 14, "material": "ash_skin" } },
      { "kind": "transform", "translation": [0.0, 1.24, -0.04], "scale": [1.02, 0.92, 0.95], "child": { "kind": "sphere", "radius": 0.162, "segments": 14, "rings": 10, "material": "ash_hair_dark" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "transform", "translation": [0.062, 1.22, 0.145],
          "child": { "kind": "sphere", "radius": 0.024, "segments": 10, "rings": 8, "material": "ash_hair_dark" }
        }
      },
      { "kind": "transform", "translation": [0.0, 1.31, -0.01], "scale": [1.06, 0.68, 1.08], "child": { "kind": "sphere", "radius": 0.168, "segments": 16, "rings": 12, "material": "ash_cap_red" } },
      { "kind": "transform", "translation": [0.0, 1.32, 0.11], "scale": [0.72, 0.48, 0.45], "child": { "kind": "sphere", "radius": 0.15, "segments": 12, "rings": 8, "material": "ash_white" } },
      { "kind": "transform", "translation": [0.0, 1.29, 0.19], "rotation": [8.0, 0.0, 0.0], "child": { "kind": "box", "size": [0.24, 0.028, 0.16], "material": "ash_cap_red" } },
      {
        "kind": "group",
        "children": [
          { "kind": "transform", "translation": [0.21, 0.56, 0.08], "child": { "kind": "sphere", "radius": 0.052, "segments": 12, "rings": 8, "material": "ash_cap_red" } },
          { "kind": "transform", "translation": [0.21, 0.545, 0.08], "scale": [1.0, 0.72, 1.0], "child": { "kind": "sphere", "radius": 0.050, "segments": 12, "rings": 8, "material": "ash_white" } },
          { "kind": "transform", "translation": [0.21, 0.56, 0.132], "child": { "kind": "sphere", "radius": 0.016, "segments": 8, "rings": 6, "material": "ash_hair_dark" } }
        ]
      }
    ]
  }
}"#;

/// Electric mouse (`pikachu`): bright yellow body, black-tipped ears, HDR glowing red cheeks, lightning tail, skeleton.
pub const PIKACHU_JSON: &str = r#"{
  "name": "pikachu",
  "version": 1,
  "materials": [
    { "name": "pika_yellow", "baseColor": [0.98, 0.84, 0.10, 1.0], "metallic": 0.02, "roughness": 0.55 },
    { "name": "pika_black", "baseColor": [0.04, 0.04, 0.05, 1.0], "metallic": 0.10, "roughness": 0.25 },
    { "name": "pika_cheek_glow", "baseColor": [0.95, 0.14, 0.08, 1.0], "metallic": 0.05, "roughness": 0.30, "emissive": [1.0, 0.16, 0.08], "emissiveStrength": 3.5 },
    { "name": "pika_brown", "baseColor": [0.42, 0.22, 0.08, 1.0], "metallic": 0.02, "roughness": 0.72 }
  ],
  "surface": { "smoothingAngle": 48.0, "uvScale": 1.5 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.28, 0.0], "tail": [0.0, 0.48, 0.0] },
    { "name": "spine", "parent": 0, "head": [0.0, 0.48, 0.0], "tail": [0.0, 0.66, 0.02] },
    { "name": "head", "parent": 1, "head": [0.0, 0.66, 0.02], "tail": [0.0, 0.94, 0.04] },
    { "name": "ear_l", "parent": 2, "head": [0.12, 0.90, 0.0], "tail": [0.24, 1.24, -0.02] },
    { "name": "ear_r", "parent": 2, "head": [-0.12, 0.90, 0.0], "tail": [-0.24, 1.24, -0.02] },
    { "name": "arm_l", "parent": 1, "head": [0.18, 0.50, 0.08], "tail": [0.26, 0.38, 0.18] },
    { "name": "arm_r", "parent": 1, "head": [-0.18, 0.50, 0.08], "tail": [-0.26, 0.38, 0.18] },
    { "name": "leg_l", "parent": 0, "head": [0.12, 0.18, 0.0], "tail": [0.12, 0.02, 0.08] },
    { "name": "leg_r", "parent": 0, "head": [-0.12, 0.18, 0.0], "tail": [-0.12, 0.02, 0.08] },
    { "name": "tail", "parent": 0, "head": [0.0, 0.24, -0.18], "tail": [0.0, 0.66, -0.56] }
  ],
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.36, 0.0], "scale": [0.95, 1.12, 0.90], "child": { "kind": "sphere", "radius": 0.24, "segments": 20, "rings": 14, "material": "pika_yellow" } },
      { "kind": "transform", "translation": [0.0, 0.72, 0.04], "scale": [1.02, 0.95, 0.96], "child": { "kind": "sphere", "radius": 0.21, "segments": 20, "rings": 14, "material": "pika_yellow" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.16, 1.02, -0.01], "rotation": [-6.0, 0.0, -24.0], "child": { "kind": "cylinder", "radius": 0.048, "height": 0.28, "segments": 12, "material": "pika_yellow" } },
            { "kind": "transform", "translation": [0.22, 1.18, -0.02], "rotation": [-6.0, 0.0, -24.0], "child": { "kind": "cone", "radius": 0.048, "height": 0.14, "segments": 12, "material": "pika_black" } },
            { "kind": "transform", "translation": [0.085, 0.76, 0.215], "child": { "kind": "sphere", "radius": 0.034, "segments": 12, "rings": 8, "material": "pika_black" } },
            { "kind": "transform", "translation": [0.145, 0.69, 0.18], "child": { "kind": "sphere", "radius": 0.048, "segments": 12, "rings": 8, "material": "pika_cheek_glow" } },
            { "kind": "transform", "translation": [0.21, 0.45, 0.13], "rotation": [35.0, 0.0, -28.0], "child": { "kind": "cylinder", "radius": 0.046, "height": 0.20, "segments": 10, "material": "pika_yellow" } },
            { "kind": "transform", "translation": [0.13, 0.055, 0.05], "scale": [1.0, 0.55, 1.65], "child": { "kind": "sphere", "radius": 0.095, "segments": 12, "rings": 8, "material": "pika_yellow" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 0.72, 0.24], "child": { "kind": "sphere", "radius": 0.018, "segments": 8, "rings": 6, "material": "pika_black" } },
      { "kind": "transform", "translation": [0.0, 0.42, -0.21], "child": { "kind": "box", "size": [0.22, 0.05, 0.04], "material": "pika_brown" } },
      { "kind": "transform", "translation": [0.0, 0.30, -0.22], "child": { "kind": "box", "size": [0.20, 0.05, 0.04], "material": "pika_brown" } },
      { "kind": "transform", "translation": [0.0, 0.24, -0.25], "rotation": [-40.0, 0.0, 0.0], "child": { "kind": "box", "size": [0.05, 0.18, 0.05], "material": "pika_brown" } },
      { "kind": "transform", "translation": [0.0, 0.38, -0.34], "rotation": [28.0, 0.0, 0.0], "child": { "kind": "box", "size": [0.045, 0.20, 0.08], "material": "pika_yellow" } },
      { "kind": "transform", "translation": [0.0, 0.56, -0.45], "rotation": [-34.0, 0.0, 0.0], "child": { "kind": "box", "size": [0.04, 0.28, 0.16], "material": "pika_yellow" } }
    ]
  }
}"#;

/// Flame lizard (`charmander`): orange-red body, cream belly, HDR glowing tail flame, skeleton.
pub const CHARMANDER_JSON: &str = r#"{
  "name": "charmander",
  "version": 1,
  "materials": [
    { "name": "char_orange", "baseColor": [0.92, 0.34, 0.10, 1.0], "metallic": 0.02, "roughness": 0.58 },
    { "name": "char_belly", "baseColor": [0.96, 0.88, 0.62, 1.0], "metallic": 0.02, "roughness": 0.65 },
    { "name": "char_eye", "baseColor": [0.04, 0.14, 0.18, 1.0], "metallic": 0.15, "roughness": 0.15 },
    { "name": "char_flame", "baseColor": [1.0, 0.72, 0.12, 1.0], "metallic": 0.0, "roughness": 0.20, "emissive": [1.0, 0.48, 0.08], "emissiveStrength": 4.5 }
  ],
  "surface": { "smoothingAngle": 46.0, "uvScale": 1.5 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.30, 0.0], "tail": [0.0, 0.54, 0.0] },
    { "name": "spine", "parent": 0, "head": [0.0, 0.54, 0.0], "tail": [0.0, 0.74, 0.05] },
    { "name": "head", "parent": 1, "head": [0.0, 0.74, 0.05], "tail": [0.0, 1.02, 0.18] },
    { "name": "arm_l", "parent": 1, "head": [0.18, 0.58, 0.08], "tail": [0.30, 0.44, 0.18] },
    { "name": "arm_r", "parent": 1, "head": [-0.18, 0.58, 0.08], "tail": [-0.30, 0.44, 0.18] },
    { "name": "leg_l", "parent": 0, "head": [0.14, 0.26, 0.0], "tail": [0.14, 0.02, 0.08] },
    { "name": "leg_r", "parent": 0, "head": [-0.14, 0.26, 0.0], "tail": [-0.14, 0.02, 0.08] },
    { "name": "tail", "parent": 0, "head": [0.0, 0.24, -0.16], "tail": [0.0, 0.46, -0.58] }
  ],
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.44, 0.0], "scale": [0.92, 1.15, 0.90], "child": { "kind": "sphere", "radius": 0.24, "segments": 18, "rings": 14, "material": "char_orange" } },
      { "kind": "transform", "translation": [0.0, 0.42, 0.10], "scale": [0.74, 0.96, 0.68], "child": { "kind": "sphere", "radius": 0.21, "segments": 16, "rings": 12, "material": "char_belly" } },
      { "kind": "transform", "translation": [0.0, 0.84, 0.07], "scale": [0.94, 0.94, 1.02], "child": { "kind": "sphere", "radius": 0.19, "segments": 18, "rings": 14, "material": "char_orange" } },
      { "kind": "transform", "translation": [0.0, 0.79, 0.23], "scale": [0.78, 0.56, 0.86], "child": { "kind": "sphere", "radius": 0.11, "segments": 14, "rings": 10, "material": "char_orange" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.088, 0.87, 0.22], "scale": [0.9, 1.2, 0.7], "child": { "kind": "sphere", "radius": 0.036, "segments": 10, "rings": 8, "material": "char_eye" } },
            { "kind": "transform", "translation": [0.23, 0.52, 0.12], "rotation": [32.0, 0.0, -32.0], "child": { "kind": "cylinder", "radius": 0.048, "height": 0.22, "segments": 10, "material": "char_orange" } },
            { "kind": "transform", "translation": [0.14, 0.16, 0.02], "child": { "kind": "cylinder", "radius": 0.072, "height": 0.24, "segments": 10, "material": "char_orange" } },
            { "kind": "transform", "translation": [0.14, 0.05, 0.07], "scale": [1.0, 0.55, 1.55], "child": { "kind": "sphere", "radius": 0.09, "segments": 12, "rings": 8, "material": "char_orange" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 0.26, -0.32], "rotation": [-62.0, 0.0, 0.0], "child": { "kind": "cone", "radius": 0.11, "height": 0.48, "segments": 14, "material": "char_orange" } },
      { "kind": "transform", "translation": [0.0, 0.46, -0.54], "scale": [0.85, 1.35, 0.85], "child": { "kind": "sphere", "radius": 0.085, "segments": 12, "rings": 10, "material": "char_flame" } },
      { "kind": "transform", "translation": [0.0, 0.60, -0.54], "child": { "kind": "cone", "radius": 0.068, "height": 0.18, "segments": 10, "material": "char_flame" } }
    ]
  }
}"#;

/// Crimson flame lizard (`charmeleon`): crimson body, swept head horn, HDR intense tail flame, skeleton.
pub const CHARMELEON_JSON: &str = r#"{
  "name": "charmeleon",
  "version": 1,
  "materials": [
    { "name": "meleon_crimson", "baseColor": [0.78, 0.14, 0.10, 1.0], "metallic": 0.04, "roughness": 0.54 },
    { "name": "meleon_belly", "baseColor": [0.95, 0.86, 0.60, 1.0], "metallic": 0.02, "roughness": 0.64 },
    { "name": "meleon_eye", "baseColor": [0.05, 0.09, 0.12, 1.0], "metallic": 0.15, "roughness": 0.14 },
    { "name": "meleon_flame", "baseColor": [1.0, 0.60, 0.10, 1.0], "metallic": 0.0, "roughness": 0.18, "emissive": [1.0, 0.36, 0.06], "emissiveStrength": 5.5 }
  ],
  "surface": { "smoothingAngle": 45.0, "uvScale": 1.5 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.36, 0.0], "tail": [0.0, 0.64, 0.0] },
    { "name": "spine", "parent": 0, "head": [0.0, 0.64, 0.0], "tail": [0.0, 0.90, 0.08] },
    { "name": "head", "parent": 1, "head": [0.0, 0.90, 0.08], "tail": [0.0, 1.18, 0.24] },
    { "name": "arm_l", "parent": 1, "head": [0.22, 0.72, 0.08], "tail": [0.36, 0.52, 0.22] },
    { "name": "arm_r", "parent": 1, "head": [-0.22, 0.72, 0.08], "tail": [-0.36, 0.52, 0.22] },
    { "name": "leg_l", "parent": 0, "head": [0.16, 0.32, 0.0], "tail": [0.16, 0.02, 0.08] },
    { "name": "leg_r", "parent": 0, "head": [-0.16, 0.32, 0.0], "tail": [-0.16, 0.02, 0.08] },
    { "name": "tail", "parent": 0, "head": [0.0, 0.30, -0.18], "tail": [0.0, 0.58, -0.72] }
  ],
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.54, 0.0], "scale": [0.94, 1.24, 0.92], "child": { "kind": "sphere", "radius": 0.26, "segments": 18, "rings": 14, "material": "meleon_crimson" } },
      { "kind": "transform", "translation": [0.0, 0.52, 0.11], "scale": [0.74, 1.02, 0.68], "child": { "kind": "sphere", "radius": 0.22, "segments": 16, "rings": 12, "material": "meleon_belly" } },
      { "kind": "transform", "translation": [0.0, 1.00, 0.09], "scale": [0.90, 0.92, 1.10], "child": { "kind": "sphere", "radius": 0.19, "segments": 18, "rings": 14, "material": "meleon_crimson" } },
      { "kind": "transform", "translation": [0.0, 0.96, 0.27], "scale": [0.72, 0.56, 1.05], "child": { "kind": "sphere", "radius": 0.115, "segments": 14, "rings": 10, "material": "meleon_crimson" } },
      { "kind": "transform", "translation": [0.0, 1.16, -0.06], "rotation": [-42.0, 0.0, 0.0], "child": { "kind": "cone", "radius": 0.068, "height": 0.24, "segments": 12, "material": "meleon_crimson" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.09, 1.03, 0.24], "scale": [0.9, 1.1, 0.7], "child": { "kind": "sphere", "radius": 0.035, "segments": 10, "rings": 8, "material": "meleon_eye" } },
            { "kind": "transform", "translation": [0.27, 0.64, 0.14], "rotation": [36.0, 0.0, -34.0], "child": { "kind": "cylinder", "radius": 0.054, "height": 0.28, "segments": 10, "material": "meleon_crimson" } },
            { "kind": "transform", "translation": [0.16, 0.20, 0.02], "child": { "kind": "cylinder", "radius": 0.082, "height": 0.30, "segments": 12, "material": "meleon_crimson" } },
            { "kind": "transform", "translation": [0.16, 0.055, 0.08], "scale": [1.0, 0.55, 1.6], "child": { "kind": "sphere", "radius": 0.10, "segments": 12, "rings": 8, "material": "meleon_crimson" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 0.34, -0.38], "rotation": [-58.0, 0.0, 0.0], "child": { "kind": "cone", "radius": 0.12, "height": 0.62, "segments": 14, "material": "meleon_crimson" } },
      { "kind": "transform", "translation": [0.0, 0.58, -0.68], "scale": [0.9, 1.4, 0.9], "child": { "kind": "sphere", "radius": 0.098, "segments": 14, "rings": 10, "material": "meleon_flame" } },
      { "kind": "transform", "translation": [0.0, 0.74, -0.68], "child": { "kind": "cone", "radius": 0.08, "height": 0.22, "segments": 10, "material": "meleon_flame" } }
    ]
  }
}"#;

/// Flame dragon (`charizard`): orange-red dragon, teal-blue winged skeleton, twin horns, HDR blazing tail flame.
pub const CHARIZARD_JSON: &str = r#"{
  "name": "charizard",
  "version": 1,
  "materials": [
    { "name": "zard_orange", "baseColor": [0.90, 0.36, 0.10, 1.0], "metallic": 0.04, "roughness": 0.54 },
    { "name": "zard_belly", "baseColor": [0.96, 0.88, 0.60, 1.0], "metallic": 0.02, "roughness": 0.66 },
    { "name": "zard_wing_teal", "baseColor": [0.08, 0.44, 0.52, 1.0], "metallic": 0.06, "roughness": 0.48 },
    { "name": "zard_eye", "baseColor": [0.05, 0.18, 0.22, 1.0], "metallic": 0.18, "roughness": 0.14 },
    { "name": "zard_flame", "baseColor": [1.0, 0.68, 0.10, 1.0], "metallic": 0.0, "roughness": 0.16, "emissive": [1.0, 0.42, 0.05], "emissiveStrength": 6.5 }
  ],
  "surface": { "smoothingAngle": 45.0, "uvScale": 1.2 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.46, 0.0], "tail": [0.0, 0.84, 0.0] },
    { "name": "spine", "parent": 0, "head": [0.0, 0.84, 0.0], "tail": [0.0, 1.22, 0.10] },
    { "name": "head", "parent": 1, "head": [0.0, 1.22, 0.10], "tail": [0.0, 1.56, 0.34] },
    { "name": "wing_l", "parent": 1, "head": [0.22, 1.06, -0.18], "tail": [1.18, 1.48, -0.44] },
    { "name": "wing_r", "parent": 1, "head": [-0.22, 1.06, -0.18], "tail": [-1.18, 1.48, -0.44] },
    { "name": "arm_l", "parent": 1, "head": [0.26, 0.94, 0.12], "tail": [0.44, 0.72, 0.28] },
    { "name": "arm_r", "parent": 1, "head": [-0.26, 0.94, 0.12], "tail": [-0.44, 0.72, 0.28] },
    { "name": "leg_l", "parent": 0, "head": [0.22, 0.42, 0.02], "tail": [0.22, 0.02, 0.12] },
    { "name": "leg_r", "parent": 0, "head": [-0.22, 0.42, 0.02], "tail": [-0.22, 0.02, 0.12] },
    { "name": "tail", "parent": 0, "head": [0.0, 0.36, -0.24], "tail": [0.0, 0.74, -1.04] }
  ],
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.66, 0.0], "scale": [1.08, 1.32, 1.02], "child": { "kind": "sphere", "radius": 0.36, "segments": 20, "rings": 14, "material": "zard_orange" } },
      { "kind": "transform", "translation": [0.0, 0.62, 0.16], "scale": [0.85, 1.12, 0.74], "child": { "kind": "sphere", "radius": 0.30, "segments": 16, "rings": 12, "material": "zard_belly" } },
      { "kind": "transform", "translation": [0.0, 1.18, 0.08], "rotation": [12.0, 0.0, 0.0], "child": { "kind": "cylinder", "radius": 0.135, "height": 0.38, "segments": 14, "material": "zard_orange" } },
      { "kind": "transform", "translation": [0.0, 1.44, 0.16], "scale": [0.92, 0.88, 1.18], "child": { "kind": "sphere", "radius": 0.21, "segments": 18, "rings": 14, "material": "zard_orange" } },
      { "kind": "transform", "translation": [0.0, 1.38, 0.36], "scale": [0.76, 0.56, 1.10], "child": { "kind": "sphere", "radius": 0.13, "segments": 14, "rings": 10, "material": "zard_orange" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.10, 1.62, 0.02], "rotation": [-36.0, 0.0, -14.0], "child": { "kind": "cone", "radius": 0.052, "height": 0.26, "segments": 10, "material": "zard_orange" } },
            { "kind": "transform", "translation": [0.105, 1.47, 0.32], "scale": [0.9, 1.1, 0.7], "child": { "kind": "sphere", "radius": 0.036, "segments": 10, "rings": 8, "material": "zard_eye" } },
            { "kind": "transform", "translation": [0.34, 0.86, 0.18], "rotation": [32.0, 0.0, -34.0], "child": { "kind": "cylinder", "radius": 0.068, "height": 0.34, "segments": 10, "material": "zard_orange" } },
            { "kind": "transform", "translation": [0.23, 0.24, 0.02], "child": { "kind": "cylinder", "radius": 0.115, "height": 0.36, "segments": 12, "material": "zard_orange" } },
            { "kind": "transform", "translation": [0.23, 0.065, 0.10], "scale": [1.0, 0.55, 1.55], "child": { "kind": "sphere", "radius": 0.12, "segments": 12, "rings": 8, "material": "zard_orange" } },
            { "kind": "transform", "translation": [0.68, 1.24, -0.32], "rotation": [12.0, -24.0, 24.0], "child": { "kind": "box", "size": [0.94, 0.62, 0.036], "material": "zard_wing_teal" } },
            { "kind": "transform", "translation": [0.66, 1.54, -0.30], "rotation": [12.0, -24.0, 24.0], "child": { "kind": "box", "size": [0.98, 0.075, 0.068], "material": "zard_orange" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 0.44, -0.54], "rotation": [-60.0, 0.0, 0.0], "child": { "kind": "cone", "radius": 0.17, "height": 0.92, "segments": 14, "material": "zard_orange" } },
      { "kind": "transform", "translation": [0.0, 0.72, -0.98], "scale": [0.9, 1.45, 0.9], "child": { "kind": "sphere", "radius": 0.125, "segments": 14, "rings": 10, "material": "zard_flame" } },
      { "kind": "transform", "translation": [0.0, 0.92, -0.98], "child": { "kind": "cone", "radius": 0.095, "height": 0.28, "segments": 10, "material": "zard_flame" } }
    ]
  }
}"#;

/// Tiny turtle (`squirtle`): sky-blue body, procedural `shell_hex` dorsal shell, spiral tail, skeleton.
pub const SQUIRTLE_JSON: &str = r#"{
  "name": "squirtle",
  "version": 1,
  "materials": [
    { "name": "squirtle_blue", "baseColor": [0.34, 0.72, 0.92, 1.0], "metallic": 0.02, "roughness": 0.52 },
    { "name": "squirtle_shell", "baseColor": [0.66, 0.36, 0.16, 1.0], "metallic": 0.05, "roughness": 0.60, "pattern": "shell_hex" },
    { "name": "squirtle_plastron", "baseColor": [0.96, 0.88, 0.62, 1.0], "metallic": 0.02, "roughness": 0.64 },
    { "name": "squirtle_rim", "baseColor": [0.95, 0.96, 0.98, 1.0], "metallic": 0.02, "roughness": 0.48 },
    { "name": "squirtle_eye", "baseColor": [0.16, 0.05, 0.05, 1.0], "metallic": 0.15, "roughness": 0.12 }
  ],
  "surface": { "smoothingAngle": 46.0, "uvScale": 1.8 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.30, 0.0], "tail": [0.0, 0.52, 0.0] },
    { "name": "spine", "parent": 0, "head": [0.0, 0.52, 0.0], "tail": [0.0, 0.70, 0.04] },
    { "name": "head", "parent": 1, "head": [0.0, 0.70, 0.04], "tail": [0.0, 0.98, 0.10] },
    { "name": "arm_l", "parent": 1, "head": [0.22, 0.52, 0.08], "tail": [0.34, 0.42, 0.18] },
    { "name": "arm_r", "parent": 1, "head": [-0.22, 0.52, 0.08], "tail": [-0.34, 0.42, 0.18] },
    { "name": "leg_l", "parent": 0, "head": [0.14, 0.24, 0.0], "tail": [0.14, 0.02, 0.08] },
    { "name": "leg_r", "parent": 0, "head": [-0.14, 0.24, 0.0], "tail": [-0.14, 0.02, 0.08] },
    { "name": "tail", "parent": 0, "head": [0.0, 0.24, -0.22], "tail": [0.0, 0.44, -0.50] }
  ],
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.42, -0.06], "scale": [1.02, 1.16, 0.84], "child": { "kind": "sphere", "radius": 0.26, "segments": 20, "rings": 14, "material": "squirtle_shell" } },
      { "kind": "transform", "translation": [0.0, 0.42, 0.08], "scale": [0.92, 1.08, 0.72], "child": { "kind": "sphere", "radius": 0.24, "segments": 18, "rings": 12, "material": "squirtle_plastron" } },
      { "kind": "transform", "translation": [0.0, 0.42, 0.01], "rotation": [90.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.15], "child": { "kind": "torus", "radius": 0.25, "tube": 0.032, "segments": 24, "tubeSegments": 10, "material": "squirtle_rim" } },
      { "kind": "transform", "translation": [0.0, 0.80, 0.07], "scale": [0.98, 0.94, 0.98], "child": { "kind": "sphere", "radius": 0.20, "segments": 18, "rings": 14, "material": "squirtle_blue" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.088, 0.83, 0.23], "scale": [0.9, 1.2, 0.7], "child": { "kind": "sphere", "radius": 0.036, "segments": 10, "rings": 8, "material": "squirtle_eye" } },
            { "kind": "transform", "translation": [0.25, 0.48, 0.12], "rotation": [28.0, 0.0, -34.0], "child": { "kind": "cylinder", "radius": 0.056, "height": 0.22, "segments": 10, "material": "squirtle_blue" } },
            { "kind": "transform", "translation": [0.14, 0.15, 0.02], "child": { "kind": "cylinder", "radius": 0.074, "height": 0.22, "segments": 10, "material": "squirtle_blue" } },
            { "kind": "transform", "translation": [0.14, 0.05, 0.07], "scale": [1.0, 0.55, 1.5], "child": { "kind": "sphere", "radius": 0.09, "segments": 12, "rings": 8, "material": "squirtle_blue" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 0.24, -0.32], "rotation": [-60.0, 0.0, 0.0], "child": { "kind": "cylinder", "radius": 0.078, "height": 0.28, "segments": 12, "material": "squirtle_blue" } },
      { "kind": "transform", "translation": [0.0, 0.36, -0.44], "rotation": [0.0, 90.0, 0.0], "child": { "kind": "torus", "radius": 0.11, "tube": 0.055, "segments": 18, "tubeSegments": 10, "material": "squirtle_blue" } }
    ]
  }
}"#;

/// Seed quadruped (`bulbasaur`): blue-green quadruped with `spots` pattern, layered deep-green onion bulb, skeleton.
pub const BULBASAUR_JSON: &str = r#"{
  "name": "bulbasaur",
  "version": 1,
  "materials": [
    { "name": "bulba_teal", "baseColor": [0.36, 0.78, 0.68, 1.0], "metallic": 0.02, "roughness": 0.58, "pattern": "spots" },
    { "name": "bulba_bulb", "baseColor": [0.14, 0.54, 0.24, 1.0], "metallic": 0.03, "roughness": 0.62 },
    { "name": "bulba_eye_red", "baseColor": [0.82, 0.12, 0.14, 1.0], "metallic": 0.12, "roughness": 0.18 },
    { "name": "bulba_claw", "baseColor": [0.94, 0.95, 0.92, 1.0], "metallic": 0.05, "roughness": 0.45 }
  ],
  "surface": { "smoothingAngle": 46.0, "uvScale": 2.0 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.30, 0.0], "tail": [0.0, 0.34, 0.22] },
    { "name": "bulb", "parent": 0, "head": [0.0, 0.48, -0.06], "tail": [0.0, 0.92, -0.08] },
    { "name": "head", "parent": 0, "head": [0.0, 0.36, 0.22], "tail": [0.0, 0.44, 0.52] },
    { "name": "leg_fl", "parent": 0, "head": [0.20, 0.24, 0.18], "tail": [0.20, 0.0, 0.18] },
    { "name": "leg_fr", "parent": 0, "head": [-0.20, 0.24, 0.18], "tail": [-0.20, 0.0, 0.18] },
    { "name": "leg_bl", "parent": 0, "head": [0.20, 0.24, -0.20], "tail": [0.20, 0.0, -0.20] },
    { "name": "leg_br", "parent": 0, "head": [-0.20, 0.24, -0.20], "tail": [-0.20, 0.0, -0.20] }
  ],
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.30, 0.0], "scale": [1.14, 0.84, 1.34], "child": { "kind": "sphere", "radius": 0.28, "segments": 20, "rings": 14, "material": "bulba_teal" } },
      { "kind": "transform", "translation": [0.0, 0.56, -0.06], "scale": [1.18, 0.92, 1.18], "child": { "kind": "sphere", "radius": 0.25, "segments": 20, "rings": 14, "material": "bulba_bulb" } },
      { "kind": "transform", "translation": [0.0, 0.72, -0.07], "scale": [0.92, 0.85, 0.92], "child": { "kind": "sphere", "radius": 0.21, "segments": 16, "rings": 12, "material": "bulba_bulb" } },
      { "kind": "transform", "translation": [0.0, 0.86, -0.08], "child": { "kind": "cone", "radius": 0.16, "height": 0.26, "segments": 14, "material": "bulba_bulb" } },
      { "kind": "transform", "translation": [0.0, 0.40, 0.34], "scale": [1.18, 0.86, 0.96], "child": { "kind": "sphere", "radius": 0.21, "segments": 18, "rings": 14, "material": "bulba_teal" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.15, 0.56, 0.30], "rotation": [0.0, 0.0, -24.0], "child": { "kind": "cone", "radius": 0.056, "height": 0.14, "segments": 10, "material": "bulba_teal" } },
            { "kind": "transform", "translation": [0.115, 0.44, 0.51], "scale": [0.9, 1.15, 0.65], "child": { "kind": "sphere", "radius": 0.042, "segments": 10, "rings": 8, "material": "bulba_eye_red" } },
            { "kind": "transform", "translation": [0.20, 0.13, 0.18], "child": { "kind": "cylinder", "radius": 0.084, "height": 0.26, "segments": 12, "material": "bulba_teal" } },
            { "kind": "transform", "translation": [0.20, 0.13, -0.20], "child": { "kind": "cylinder", "radius": 0.088, "height": 0.26, "segments": 12, "material": "bulba_teal" } },
            { "kind": "transform", "translation": [0.20, 0.025, 0.26], "rotation": [90.0, 0.0, 0.0], "child": { "kind": "cone", "radius": 0.025, "height": 0.06, "segments": 8, "material": "bulba_claw" } }
          ]
        }
      }
    ]
  }
}"#;

/// Tiny bird (`pidgey`): warm brown plumage, cream chest, twin wings with wing bones, swept crest.
pub const PIDGEY_JSON: &str = r#"{
  "name": "pidgey",
  "version": 1,
  "materials": [
    { "name": "pidgey_brown", "baseColor": [0.64, 0.42, 0.22, 1.0], "metallic": 0.02, "roughness": 0.68 },
    { "name": "pidgey_cream", "baseColor": [0.95, 0.90, 0.76, 1.0], "metallic": 0.02, "roughness": 0.64 },
    { "name": "pidgey_beak", "baseColor": [0.88, 0.64, 0.42, 1.0], "metallic": 0.05, "roughness": 0.45 },
    { "name": "pidgey_eye", "baseColor": [0.05, 0.05, 0.06, 1.0], "metallic": 0.12, "roughness": 0.15 }
  ],
  "surface": { "smoothingAngle": 45.0, "uvScale": 1.6 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.34, 0.0], "tail": [0.0, 0.50, 0.08] },
    { "name": "spine", "parent": 0, "head": [0.0, 0.50, 0.08], "tail": [0.0, 0.64, 0.14] },
    { "name": "head", "parent": 1, "head": [0.0, 0.64, 0.14], "tail": [0.0, 0.84, 0.26] },
    { "name": "wing_l", "parent": 1, "head": [0.16, 0.44, 0.0], "tail": [0.58, 0.52, -0.06] },
    { "name": "wing_r", "parent": 1, "head": [-0.16, 0.44, 0.0], "tail": [-0.58, 0.52, -0.06] },
    { "name": "leg_l", "parent": 0, "head": [0.085, 0.20, 0.02], "tail": [0.085, 0.0, 0.05] },
    { "name": "leg_r", "parent": 0, "head": [-0.085, 0.20, 0.02], "tail": [-0.085, 0.0, 0.05] },
    { "name": "tail", "parent": 0, "head": [0.0, 0.32, -0.18], "tail": [0.0, 0.26, -0.50] }
  ],
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.38, 0.0], "rotation": [18.0, 0.0, 0.0], "scale": [0.88, 0.92, 1.15], "child": { "kind": "sphere", "radius": 0.23, "segments": 18, "rings": 14, "material": "pidgey_brown" } },
      { "kind": "transform", "translation": [0.0, 0.36, 0.11], "rotation": [16.0, 0.0, 0.0], "scale": [0.74, 0.78, 0.86], "child": { "kind": "sphere", "radius": 0.20, "segments": 16, "rings": 12, "material": "pidgey_cream" } },
      { "kind": "transform", "translation": [0.0, 0.66, 0.15], "scale": [0.94, 0.90, 0.98], "child": { "kind": "sphere", "radius": 0.165, "segments": 16, "rings": 12, "material": "pidgey_brown" } },
      { "kind": "transform", "translation": [0.0, 0.65, 0.21], "scale": [0.80, 0.65, 0.68], "child": { "kind": "sphere", "radius": 0.14, "segments": 12, "rings": 8, "material": "pidgey_cream" } },
      { "kind": "transform", "translation": [0.0, 0.82, 0.06], "rotation": [-42.0, 0.0, 0.0], "scale": [0.75, 1.1, 1.0], "child": { "kind": "cone", "radius": 0.08, "height": 0.22, "segments": 10, "material": "pidgey_cream" } },
      { "kind": "transform", "translation": [0.0, 0.63, 0.34], "rotation": [90.0, 0.0, 0.0], "child": { "kind": "cone", "radius": 0.052, "height": 0.14, "segments": 10, "material": "pidgey_beak" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.088, 0.69, 0.26], "child": { "kind": "sphere", "radius": 0.028, "segments": 10, "rings": 8, "material": "pidgey_eye" } },
            { "kind": "transform", "translation": [0.34, 0.46, -0.02], "rotation": [0.0, -12.0, 14.0], "scale": [1.7, 0.30, 0.88], "child": { "kind": "sphere", "radius": 0.17, "segments": 14, "rings": 10, "material": "pidgey_brown" } },
            { "kind": "transform", "translation": [0.42, 0.44, -0.06], "rotation": [0.0, -14.0, 12.0], "scale": [1.2, 0.22, 0.68], "child": { "kind": "sphere", "radius": 0.14, "segments": 12, "rings": 8, "material": "pidgey_cream" } },
            { "kind": "transform", "translation": [0.085, 0.10, 0.02], "child": { "kind": "cylinder", "radius": 0.026, "height": 0.20, "segments": 8, "material": "pidgey_beak" } },
            { "kind": "transform", "translation": [0.085, 0.018, 0.06], "child": { "kind": "box", "size": [0.075, 0.036, 0.13], "material": "pidgey_beak" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 0.30, -0.34], "rotation": [-74.0, 0.0, 0.0], "scale": [1.2, 1.0, 0.32], "child": { "kind": "cone", "radius": 0.13, "height": 0.34, "segments": 10, "material": "pidgey_brown" } }
    ]
  }
}"#;

/// Violet mouse (`rattata`): violet quadruped mouse, buck teeth, large ears, curled tail, skeleton.
pub const RATTATA_JSON: &str = r#"{
  "name": "rattata",
  "version": 1,
  "materials": [
    { "name": "rat_violet", "baseColor": [0.54, 0.26, 0.74, 1.0], "metallic": 0.02, "roughness": 0.56 },
    { "name": "rat_cream", "baseColor": [0.95, 0.90, 0.78, 1.0], "metallic": 0.02, "roughness": 0.64 },
    { "name": "rat_tooth", "baseColor": [0.98, 0.98, 0.99, 1.0], "metallic": 0.05, "roughness": 0.25 },
    { "name": "rat_eye", "baseColor": [0.72, 0.10, 0.14, 1.0], "metallic": 0.15, "roughness": 0.14 }
  ],
  "surface": { "smoothingAngle": 46.0, "uvScale": 1.6 },
  "skeleton": [
    { "name": "root", "head": [0.0, 0.26, 0.0], "tail": [0.0, 0.28, 0.22] },
    { "name": "head", "parent": 0, "head": [0.0, 0.32, 0.22], "tail": [0.0, 0.44, 0.50] },
    { "name": "leg_fl", "parent": 0, "head": [0.12, 0.18, 0.18], "tail": [0.12, 0.0, 0.18] },
    { "name": "leg_fr", "parent": 0, "head": [-0.12, 0.18, 0.18], "tail": [-0.12, 0.0, 0.18] },
    { "name": "leg_bl", "parent": 0, "head": [0.13, 0.18, -0.18], "tail": [0.13, 0.0, -0.18] },
    { "name": "leg_br", "parent": 0, "head": [-0.13, 0.18, -0.18], "tail": [-0.13, 0.0, -0.18] },
    { "name": "tail", "parent": 0, "head": [0.0, 0.26, -0.28], "tail": [0.0, 0.56, -0.58] }
  ],
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.28, 0.0], "scale": [0.88, 0.82, 1.38], "child": { "kind": "sphere", "radius": 0.22, "segments": 18, "rings": 14, "material": "rat_violet" } },
      { "kind": "transform", "translation": [0.0, 0.22, 0.04], "scale": [0.74, 0.58, 1.15], "child": { "kind": "sphere", "radius": 0.19, "segments": 16, "rings": 10, "material": "rat_cream" } },
      { "kind": "transform", "translation": [0.0, 0.40, 0.32], "scale": [0.92, 0.88, 1.04], "child": { "kind": "sphere", "radius": 0.17, "segments": 18, "rings": 12, "material": "rat_violet" } },
      { "kind": "transform", "translation": [0.0, 0.35, 0.46], "scale": [0.76, 0.56, 0.82], "child": { "kind": "sphere", "radius": 0.10, "segments": 12, "rings": 8, "material": "rat_cream" } },
      { "kind": "transform", "translation": [0.0, 0.28, 0.52], "child": { "kind": "box", "size": [0.068, 0.095, 0.028], "material": "rat_tooth" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [0.13, 0.55, 0.26], "rotation": [0.0, 0.0, -24.0], "scale": [0.9, 1.15, 0.35], "child": { "kind": "sphere", "radius": 0.11, "segments": 12, "rings": 8, "material": "rat_violet" } },
            { "kind": "transform", "translation": [0.08, 0.43, 0.44], "child": { "kind": "sphere", "radius": 0.032, "segments": 10, "rings": 8, "material": "rat_eye" } },
            { "kind": "transform", "translation": [0.12, 0.09, 0.18], "child": { "kind": "cylinder", "radius": 0.048, "height": 0.18, "segments": 10, "material": "rat_cream" } },
            { "kind": "transform", "translation": [0.13, 0.09, -0.18], "child": { "kind": "cylinder", "radius": 0.056, "height": 0.18, "segments": 10, "material": "rat_cream" } }
          ]
        }
      },
      { "kind": "transform", "translation": [0.0, 0.34, -0.36], "rotation": [-48.0, 0.0, 0.0], "child": { "kind": "cylinder", "radius": 0.036, "height": 0.30, "segments": 10, "material": "rat_violet" } },
      { "kind": "transform", "translation": [0.0, 0.52, -0.50], "rotation": [0.0, 90.0, 0.0], "child": { "kind": "torus", "radius": 0.12, "tube": 0.034, "segments": 20, "tubeSegments": 10, "material": "rat_violet" } }
    ]
  }
}"#;

/// Pallet Town cottage (`pallet_house`): white masonry walls with `bricks` texture, red tiled roof, wood door, glowing warm windows.
pub const PALLET_HOUSE_JSON: &str = r#"{
  "name": "pallet_house",
  "version": 1,
  "materials": [
    { "name": "house_wall", "baseColor": [0.94, 0.93, 0.89, 1.0], "metallic": 0.0, "roughness": 0.78, "pattern": "bricks" },
    { "name": "house_roof_red", "baseColor": [0.80, 0.16, 0.14, 1.0], "metallic": 0.05, "roughness": 0.56, "pattern": "bricks" },
    { "name": "house_wood", "baseColor": [0.56, 0.34, 0.18, 1.0], "metallic": 0.02, "roughness": 0.72, "pattern": "wood" },
    { "name": "house_trim", "baseColor": [0.96, 0.96, 0.97, 1.0], "metallic": 0.04, "roughness": 0.45 },
    { "name": "house_window_glow", "baseColor": [0.98, 0.88, 0.56, 1.0], "metallic": 0.05, "roughness": 0.18, "emissive": [1.0, 0.82, 0.42], "emissiveStrength": 2.2 }
  ],
  "surface": { "smoothingAngle": 30.0, "uvScale": 0.6 },
  "root": {
    "kind": "group",
    "children": [
      { "kind": "transform", "translation": [0.0, 0.12, 0.0], "child": { "kind": "box", "size": [6.4, 0.24, 5.2], "material": "house_trim" } },
      { "kind": "transform", "translation": [0.0, 1.92, 0.0], "child": { "kind": "box", "size": [6.0, 3.36, 4.8], "material": "house_wall" } },
      { "kind": "transform", "translation": [0.0, 4.22, 1.38], "rotation": [32.0, 0.0, 0.0], "child": { "kind": "box", "size": [6.6, 0.24, 3.45], "material": "house_roof_red" } },
      { "kind": "transform", "translation": [0.0, 4.22, -1.38], "rotation": [-32.0, 0.0, 0.0], "child": { "kind": "box", "size": [6.6, 0.24, 3.45], "material": "house_roof_red" } },
      { "kind": "transform", "translation": [0.0, 5.14, 0.0], "child": { "kind": "box", "size": [6.65, 0.28, 0.34], "material": "house_roof_red" } },
      { "kind": "transform", "translation": [2.0, 4.95, -0.8], "child": { "kind": "box", "size": [0.75, 1.7, 0.75], "material": "house_wall" } },
      { "kind": "transform", "translation": [2.0, 5.84, -0.8], "child": { "kind": "box", "size": [0.90, 0.14, 0.90], "material": "house_trim" } },
      { "kind": "transform", "translation": [0.0, 1.16, 2.44], "child": { "kind": "box", "size": [1.18, 2.04, 0.12], "material": "house_wood" } },
      { "kind": "transform", "translation": [0.0, 0.08, 2.74], "child": { "kind": "box", "size": [1.56, 0.16, 0.56], "material": "house_trim" } },
      {
        "kind": "mirror", "axis": "x",
        "child": {
          "kind": "group",
          "children": [
            { "kind": "transform", "translation": [1.75, 1.85, 2.42], "child": { "kind": "box", "size": [1.24, 1.14, 0.10], "material": "house_trim" } },
            { "kind": "transform", "translation": [1.75, 1.85, 2.46], "child": { "kind": "box", "size": [1.04, 0.94, 0.06], "material": "house_window_glow" } },
            { "kind": "transform", "translation": [3.02, 1.85, 0.0], "child": { "kind": "box", "size": [0.10, 1.14, 1.24], "material": "house_trim" } },
            { "kind": "transform", "translation": [3.06, 1.85, 0.0], "child": { "kind": "box", "size": [0.06, 0.94, 1.04], "material": "house_window_glow" } }
          ]
        }
      },
      {
        "kind": "array", "count": 5, "offset": [1.2, 0.0, 0.0],
        "child": {
          "kind": "transform", "translation": [-2.4, 3.62, 2.46],
          "child": { "kind": "sphere", "radius": 0.14, "segments": 12, "rings": 8, "material": "house_trim" }
        }
      }
    ]
  }
}"#;

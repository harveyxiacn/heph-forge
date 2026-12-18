//! 151-style creature genome prototyper.
//!
//! [`generate_creature_recipe`] deterministically synthesizes a complete,
//! multi-material, rigged [`ForgeRecipe`] (including hierarchical
//! [`BoneDef`] skeletons, optional procedural [`TexturePattern`]s, and
//! optional HDR `KHR_materials_emissive_strength` accents) from a compact
//! [`CreatureGenome`].

use crate::math::Axis;
use crate::recipe::{ForgeRecipe, MaterialDef, Node, Scale, SurfaceOptions};
use crate::rig::BoneDef;
use crate::texture::TexturePattern;
use serde::{Deserialize, Serialize};

/// Canonical body-plan archetype for procedural creature synthesis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyPlan {
    /// Upright two-legged creature (e.g. starter lizards, electric rodents).
    Biped,
    /// Four-legged mammal or beast.
    Quadruped,
    /// Winged bird creature.
    Avian,
    /// Multi-segment serpentine / dragon-eel body.
    Serpentine,
    /// Stocky quadruped carrying a dorsal bulb, bud or armored dome.
    Bulb,
    /// Streamlined finned aquatic creature.
    Aquatic,
    /// Levitating orb / spirit / psychic creature.
    Floating,
    /// Segmented six-legged arthropod with antennae and optional wings.
    Insect,
    /// Stylized humanoid / trainer figure.
    Humanoid,
}

impl BodyPlan {
    /// All supported creature body plans in canonical order.
    pub const ALL: [Self; 9] = [
        Self::Biped,
        Self::Quadruped,
        Self::Avian,
        Self::Serpentine,
        Self::Bulb,
        Self::Aquatic,
        Self::Floating,
        Self::Insect,
        Self::Humanoid,
    ];
}

/// Compact declarative genome describing a procedural creature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatureGenome {
    /// Logical asset name.
    pub name: String,
    /// Body-plan archetype controlling silhouette and skeleton topology.
    pub body_plan: BodyPlan,
    /// Overall scale multiplier (clamped to `0.25..=4.0`, default `1.0`).
    #[serde(default = "default_scale")]
    pub scale: f32,
    /// Primary body RGBA color in `[0, 1]`.
    #[serde(default = "default_primary")]
    pub primary_color: [f32; 4],
    /// Secondary belly/trim RGBA color in `[0, 1]`.
    #[serde(default = "default_secondary")]
    pub secondary_color: [f32; 4],
    /// Accent/fin/crest/eye-highlight RGBA color in `[0, 1]`.
    #[serde(default = "default_accent")]
    pub accent_color: [f32; 4],
    /// Optional emissive RGB color in `[0, 1]` applied to accent/glow parts.
    #[serde(default)]
    pub emissive_color: Option<[f32; 3]>,
    /// Optional HDR emissive strength (`0.0..=20.0`).
    #[serde(default)]
    pub emissive_strength: Option<f32>,
    /// Optional procedural 64x64 texture pattern applied to the primary material.
    #[serde(default)]
    pub pattern: Option<TexturePattern>,
    /// Whether to attach a tail (when supported by the body plan).
    #[serde(default = "default_true")]
    pub has_tail: bool,
    /// Whether to attach wings (when supported by the body plan).
    #[serde(default)]
    pub has_wings: bool,
    /// Whether to attach head horns / crest.
    #[serde(default)]
    pub has_horns: bool,
    /// Ear/crest length multiplier (`0.4..=2.0`, default `1.0`).
    #[serde(default = "default_scale")]
    pub ear_scale: f32,
    /// Tail length multiplier (`0.4..=2.0`, default `1.0`).
    #[serde(default = "default_scale")]
    pub tail_scale: f32,
}

fn default_scale() -> f32 {
    1.0
}
fn default_true() -> bool {
    true
}
fn default_primary() -> [f32; 4] {
    [0.85, 0.35, 0.18, 1.0]
}
fn default_secondary() -> [f32; 4] {
    [0.95, 0.88, 0.68, 1.0]
}
fn default_accent() -> [f32; 4] {
    [0.18, 0.58, 0.82, 1.0]
}

impl Default for CreatureGenome {
    fn default() -> Self {
        Self {
            name: "creature".to_string(),
            body_plan: BodyPlan::Biped,
            scale: 1.0,
            primary_color: default_primary(),
            secondary_color: default_secondary(),
            accent_color: default_accent(),
            emissive_color: None,
            emissive_strength: None,
            pattern: None,
            has_tail: true,
            has_wings: false,
            has_horns: false,
            ear_scale: 1.0,
            tail_scale: 1.0,
        }
    }
}

fn trs(translation: [f32; 3], rotation: [f32; 3], scale: [f32; 3], child: Node) -> Node {
    Node::Transform {
        translation,
        rotation,
        scale: Scale::NonUniform(scale),
        child: Box::new(child),
    }
}

fn sphere(radius: f32, segs: u32, rings: u32, mat: &str) -> Node {
    Node::Sphere {
        radius,
        segments: segs,
        rings,
        material: Some(mat.to_string()),
    }
}

fn cyl(radius: f32, height: f32, segs: u32, mat: &str) -> Node {
    Node::Cylinder {
        radius,
        height,
        segments: segs,
        material: Some(mat.to_string()),
    }
}

fn cone(radius: f32, height: f32, segs: u32, mat: &str) -> Node {
    Node::Cone {
        radius,
        height,
        segments: segs,
        material: Some(mat.to_string()),
    }
}

fn box_node(size: [f32; 3], mat: &str) -> Node {
    Node::Box {
        size,
        material: Some(mat.to_string()),
    }
}

fn mirror_x(child: Node) -> Node {
    Node::Mirror {
        axis: Axis::X,
        child: Box::new(child),
    }
}

fn bone(name: &str, parent: Option<usize>, head: [f32; 3], tail: [f32; 3], s: f32) -> BoneDef {
    BoneDef {
        name: name.to_string(),
        parent,
        head: [head[0] * s, head[1] * s, head[2] * s],
        tail: [tail[0] * s, tail[1] * s, tail[2] * s],
    }
}

fn clamp_color4(c: [f32; 4]) -> [f32; 4] {
    [
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
        c[3].clamp(0.05, 1.0),
    ]
}

fn clamp_color3(c: [f32; 3]) -> [f32; 3] {
    [
        c[0].clamp(0.0, 1.0),
        c[1].clamp(0.0, 1.0),
        c[2].clamp(0.0, 1.0),
    ]
}

/// Deterministically generates a rigged, multi-material [`ForgeRecipe`] from a
/// [`CreatureGenome`].
pub fn generate_creature_recipe(genome: &CreatureGenome) -> ForgeRecipe {
    let name = if genome.name.trim().is_empty() {
        "creature".to_string()
    } else {
        genome.name.clone()
    };
    let s = if genome.scale.is_finite() {
        genome.scale.clamp(0.25, 4.0)
    } else {
        1.0
    };
    let ear_s = if genome.ear_scale.is_finite() {
        genome.ear_scale.clamp(0.4, 2.0)
    } else {
        1.0
    };
    let tail_s = if genome.tail_scale.is_finite() {
        genome.tail_scale.clamp(0.4, 2.0)
    } else {
        1.0
    };

    let emissive = genome.emissive_color.map(clamp_color3).unwrap_or([0.0; 3]);
    let emissive_strength = genome
        .emissive_strength
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 20.0));

    let materials = vec![
        MaterialDef {
            name: "body".to_string(),
            base_color: clamp_color4(genome.primary_color),
            metallic: 0.05,
            roughness: 0.62,
            emissive: [0.0; 3],
            emissive_strength: None,
            pattern: genome.pattern,
        },
        MaterialDef {
            name: "belly".to_string(),
            base_color: clamp_color4(genome.secondary_color),
            metallic: 0.02,
            roughness: 0.70,
            emissive: [0.0; 3],
            emissive_strength: None,
            pattern: None,
        },
        MaterialDef {
            name: "accent".to_string(),
            base_color: clamp_color4(genome.accent_color),
            metallic: 0.12,
            roughness: 0.42,
            emissive,
            emissive_strength,
            pattern: None,
        },
        MaterialDef {
            name: "eye".to_string(),
            base_color: [0.04, 0.04, 0.05, 1.0],
            metallic: 0.15,
            roughness: 0.12,
            emissive: [0.0; 3],
            emissive_strength: None,
            pattern: None,
        },
    ];

    let (children, skeleton) = match genome.body_plan {
        BodyPlan::Biped => build_biped(genome, s, ear_s, tail_s),
        BodyPlan::Quadruped => build_quadruped(genome, s, ear_s, tail_s),
        BodyPlan::Avian => build_avian(genome, s, ear_s, tail_s),
        BodyPlan::Serpentine => build_serpentine(genome, s, tail_s),
        BodyPlan::Bulb => build_bulb(genome, s, ear_s),
        BodyPlan::Aquatic => build_aquatic(genome, s, tail_s),
        BodyPlan::Floating => build_floating(genome, s),
        BodyPlan::Insect => build_insect(genome, s),
        BodyPlan::Humanoid => build_humanoid(genome, s),
    };

    let root = if (s - 1.0).abs() > 1e-5 {
        Node::Transform {
            translation: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: Scale::Uniform(s),
            child: Box::new(Node::Group { children }),
        }
    } else {
        Node::Group { children }
    };

    ForgeRecipe {
        name,
        version: 1,
        materials,
        surface: SurfaceOptions {
            smoothing_angle: 45.0,
            uv_scale: 1.5,
        },
        skeleton,
        root,
    }
}

fn build_biped(g: &CreatureGenome, s: f32, ear_s: f32, tail_s: f32) -> (Vec<Node>, Vec<BoneDef>) {
    let mut children = vec![
        // Torso & belly
        trs(
            [0.0, 0.48, 0.0],
            [0.0; 3],
            [0.92, 1.12, 0.85],
            sphere(0.28, 16, 12, "body"),
        ),
        trs(
            [0.0, 0.46, 0.10],
            [0.0; 3],
            [0.72, 0.92, 0.65],
            sphere(0.24, 14, 10, "belly"),
        ),
        // Head & snout
        trs(
            [0.0, 0.86, 0.06],
            [0.0; 3],
            [0.95, 0.90, 0.98],
            sphere(0.22, 16, 12, "body"),
        ),
        trs(
            [0.0, 0.81, 0.22],
            [0.0; 3],
            [0.80, 0.55, 0.75],
            sphere(0.11, 12, 8, "body"),
        ),
        // Eyes
        mirror_x(trs(
            [0.09, 0.90, 0.23],
            [0.0; 3],
            [1.0, 1.15, 0.7],
            sphere(0.036, 10, 8, "eye"),
        )),
        // Ears
        mirror_x(trs(
            [0.13, 1.05 + 0.05 * ear_s, 0.02],
            [0.0, 0.0, -22.0],
            [0.8, ear_s, 0.8],
            cone(0.06, 0.22, 10, "body"),
        )),
        // Arms
        mirror_x(trs(
            [0.28, 0.54, 0.06],
            [18.0, 0.0, -35.0],
            [1.0; 3],
            cyl(0.055, 0.26, 10, "body"),
        )),
        // Legs & feet grounded at y = 0
        mirror_x(trs(
            [0.13, 0.18, 0.02],
            [0.0; 3],
            [1.0, 1.0, 1.1],
            cyl(0.075, 0.26, 10, "body"),
        )),
        mirror_x(trs(
            [0.13, 0.05, 0.07],
            [0.0; 3],
            [1.1, 0.55, 1.5],
            sphere(0.09, 10, 8, "belly"),
        )),
        // Chest / cheek accent gem
        mirror_x(trs(
            [0.14, 0.82, 0.20],
            [0.0; 3],
            [1.0; 3],
            sphere(0.042, 10, 8, "accent"),
        )),
    ];

    let mut skel = vec![
        bone("root", None, [0.0, 0.30, 0.0], [0.0, 0.55, 0.0], s),
        bone("spine", Some(0), [0.0, 0.55, 0.0], [0.0, 0.76, 0.04], s),
        bone("head", Some(1), [0.0, 0.76, 0.04], [0.0, 1.06, 0.08], s),
        bone("arm_l", Some(1), [0.22, 0.62, 0.04], [0.36, 0.44, 0.12], s),
        bone(
            "arm_r",
            Some(1),
            [-0.22, 0.62, 0.04],
            [-0.36, 0.44, 0.12],
            s,
        ),
        bone("leg_l", Some(0), [0.13, 0.30, 0.02], [0.13, 0.04, 0.05], s),
        bone(
            "leg_r",
            Some(0),
            [-0.13, 0.30, 0.02],
            [-0.13, 0.04, 0.05],
            s,
        ),
    ];

    if g.has_horns {
        children.push(mirror_x(trs(
            [0.08, 1.04, 0.10],
            [15.0, 0.0, -15.0],
            [1.0; 3],
            cone(0.038, 0.16, 10, "accent"),
        )));
    }
    if g.has_tail {
        children.push(trs(
            [0.0, 0.30, -0.26 * tail_s],
            [-55.0, 0.0, 0.0],
            [1.0, tail_s, 1.0],
            cone(0.095, 0.44, 12, "body"),
        ));
        children.push(trs(
            [0.0, 0.42, -0.44 * tail_s],
            [0.0; 3],
            [1.0; 3],
            sphere(0.07, 10, 8, "accent"),
        ));
        skel.push(bone(
            "tail",
            Some(0),
            [0.0, 0.28, -0.15],
            [0.0, 0.42, -0.46 * tail_s],
            s,
        ));
    }
    if g.has_wings {
        children.push(mirror_x(trs(
            [0.36, 0.64, -0.14],
            [10.0, -25.0, 18.0],
            [1.0; 3],
            box_node([0.46, 0.28, 0.04], "accent"),
        )));
        skel.push(bone(
            "wing_l",
            Some(1),
            [0.16, 0.62, -0.10],
            [0.56, 0.72, -0.22],
            s,
        ));
        skel.push(bone(
            "wing_r",
            Some(1),
            [-0.16, 0.62, -0.10],
            [-0.56, 0.72, -0.22],
            s,
        ));
    }
    (children, skel)
}

fn build_quadruped(
    g: &CreatureGenome,
    s: f32,
    ear_s: f32,
    tail_s: f32,
) -> (Vec<Node>, Vec<BoneDef>) {
    let mut children = vec![
        // Horizontal torso & belly
        trs(
            [0.0, 0.42, 0.0],
            [0.0; 3],
            [0.85, 0.78, 1.45],
            sphere(0.26, 16, 12, "body"),
        ),
        trs(
            [0.0, 0.36, 0.02],
            [0.0; 3],
            [0.68, 0.56, 1.20],
            sphere(0.22, 14, 10, "belly"),
        ),
        // Head & muzzle
        trs(
            [0.0, 0.64, 0.38],
            [0.0; 3],
            [0.92, 0.88, 1.05],
            sphere(0.19, 16, 12, "body"),
        ),
        trs(
            [0.0, 0.59, 0.55],
            [0.0; 3],
            [0.75, 0.58, 0.90],
            sphere(0.10, 12, 8, "belly"),
        ),
        // Eyes
        mirror_x(trs(
            [0.08, 0.68, 0.52],
            [0.0; 3],
            [1.0; 3],
            sphere(0.032, 10, 8, "eye"),
        )),
        // Ears
        mirror_x(trs(
            [0.12, 0.82 + 0.04 * ear_s, 0.34],
            [-10.0, 0.0, -18.0],
            [0.8, ear_s, 0.8],
            cone(0.055, 0.20, 10, "body"),
        )),
        // 4 legs grounded at y = 0
        mirror_x(trs(
            [0.14, 0.16, 0.22],
            [0.0; 3],
            [1.0; 3],
            cyl(0.06, 0.32, 10, "body"),
        )),
        mirror_x(trs(
            [0.14, 0.16, -0.22],
            [0.0; 3],
            [1.0; 3],
            cyl(0.065, 0.32, 10, "body"),
        )),
        // Forehead / collar accent
        trs(
            [0.0, 0.72, 0.53],
            [0.0; 3],
            [1.0; 3],
            sphere(0.04, 10, 8, "accent"),
        ),
    ];

    let mut skel = vec![
        bone("root", None, [0.0, 0.42, 0.0], [0.0, 0.42, 0.25], s),
        bone("spine", Some(0), [0.0, 0.42, 0.25], [0.0, 0.58, 0.34], s),
        bone("head", Some(1), [0.0, 0.58, 0.34], [0.0, 0.72, 0.58], s),
        bone("leg_fl", Some(0), [0.14, 0.32, 0.22], [0.14, 0.0, 0.22], s),
        bone(
            "leg_fr",
            Some(0),
            [-0.14, 0.32, 0.22],
            [-0.14, 0.0, 0.22],
            s,
        ),
        bone(
            "leg_bl",
            Some(0),
            [0.14, 0.32, -0.22],
            [0.14, 0.0, -0.22],
            s,
        ),
        bone(
            "leg_br",
            Some(0),
            [-0.14, 0.32, -0.22],
            [-0.14, 0.0, -0.22],
            s,
        ),
    ];

    if g.has_tail {
        children.push(trs(
            [0.0, 0.52, -0.42 * tail_s],
            [-40.0, 0.0, 0.0],
            [1.0, tail_s, 1.0],
            cone(0.075, 0.38, 12, "accent"),
        ));
        skel.push(bone(
            "tail",
            Some(0),
            [0.0, 0.44, -0.32],
            [0.0, 0.64, -0.58 * tail_s],
            s,
        ));
    }
    if g.has_horns {
        children.push(mirror_x(trs(
            [0.07, 0.84, 0.44],
            [20.0, 0.0, -10.0],
            [1.0; 3],
            cone(0.032, 0.16, 10, "accent"),
        )));
    }
    (children, skel)
}

fn build_avian(_g: &CreatureGenome, s: f32, ear_s: f32, tail_s: f32) -> (Vec<Node>, Vec<BoneDef>) {
    let children = vec![
        // Plump bird torso & chest
        trs(
            [0.0, 0.40, 0.0],
            [20.0, 0.0, 0.0],
            [0.85, 0.90, 1.15],
            sphere(0.24, 16, 12, "body"),
        ),
        trs(
            [0.0, 0.38, 0.11],
            [15.0, 0.0, 0.0],
            [0.68, 0.72, 0.85],
            sphere(0.20, 14, 10, "belly"),
        ),
        // Head & crest
        trs(
            [0.0, 0.68, 0.16],
            [0.0; 3],
            [0.92, 0.90, 0.96],
            sphere(0.16, 14, 10, "body"),
        ),
        trs(
            [0.0, 0.82 + 0.04 * ear_s, 0.12],
            [-35.0, 0.0, 0.0],
            [0.7, ear_s, 1.0],
            cone(0.07, 0.18, 10, "accent"),
        ),
        // Beak
        trs(
            [0.0, 0.65, 0.34],
            [90.0, 0.0, 0.0],
            [1.0; 3],
            cone(0.055, 0.15, 10, "accent"),
        ),
        // Eyes
        mirror_x(trs(
            [0.08, 0.71, 0.27],
            [0.0; 3],
            [1.0; 3],
            sphere(0.028, 10, 8, "eye"),
        )),
        // Wings
        mirror_x(trs(
            [0.34, 0.46, -0.02],
            [0.0, -10.0, 12.0],
            [1.6, 0.32, 0.85],
            sphere(0.18, 12, 10, "body"),
        )),
        // Tail feathers
        trs(
            [0.0, 0.34, -0.34 * tail_s],
            [-70.0, 0.0, 0.0],
            [1.1, tail_s, 0.35],
            cone(0.12, 0.34, 10, "accent"),
        ),
        // Legs & feet grounded at y = 0
        mirror_x(trs(
            [0.09, 0.11, 0.02],
            [0.0; 3],
            [1.0; 3],
            cyl(0.028, 0.22, 8, "belly"),
        )),
        mirror_x(trs(
            [0.09, 0.02, 0.06],
            [0.0; 3],
            [1.0; 3],
            box_node([0.08, 0.04, 0.14], "belly"),
        )),
    ];
    let skel = vec![
        bone("root", None, [0.0, 0.36, 0.0], [0.0, 0.52, 0.08], s),
        bone("spine", Some(0), [0.0, 0.52, 0.08], [0.0, 0.64, 0.14], s),
        bone("head", Some(1), [0.0, 0.64, 0.14], [0.0, 0.80, 0.24], s),
        bone("wing_l", Some(1), [0.16, 0.46, 0.0], [0.58, 0.52, -0.04], s),
        bone(
            "wing_r",
            Some(1),
            [-0.16, 0.46, 0.0],
            [-0.58, 0.52, -0.04],
            s,
        ),
        bone("leg_l", Some(0), [0.09, 0.22, 0.02], [0.09, 0.0, 0.05], s),
        bone("leg_r", Some(0), [-0.09, 0.22, 0.02], [-0.09, 0.0, 0.05], s),
        bone(
            "tail",
            Some(0),
            [0.0, 0.34, -0.20],
            [0.0, 0.30, -0.50 * tail_s],
            s,
        ),
    ];
    (children, skel)
}

fn build_serpentine(_g: &CreatureGenome, s: f32, tail_s: f32) -> (Vec<Node>, Vec<BoneDef>) {
    let children = vec![
        // Grounded coil segments
        trs(
            [0.0, 0.14, -0.35],
            [0.0; 3],
            [1.0, 0.85, 1.1],
            sphere(0.16, 14, 10, "body"),
        ),
        trs(
            [0.14, 0.16, -0.12],
            [0.0; 3],
            [1.0, 0.90, 1.1],
            sphere(0.17, 14, 10, "body"),
        ),
        trs(
            [0.0, 0.26, 0.10],
            [0.0; 3],
            [1.0, 1.0, 1.0],
            sphere(0.18, 14, 10, "body"),
        ),
        trs(
            [0.0, 0.50, 0.20],
            [0.0; 3],
            [0.92, 1.15, 0.92],
            sphere(0.17, 14, 10, "body"),
        ),
        // Belly stripe
        trs(
            [0.0, 0.50, 0.29],
            [0.0; 3],
            [0.65, 0.95, 0.55],
            sphere(0.14, 12, 8, "belly"),
        ),
        // Head
        trs(
            [0.0, 0.76, 0.28],
            [0.0; 3],
            [0.95, 0.82, 1.25],
            sphere(0.18, 16, 12, "body"),
        ),
        // Eyes
        mirror_x(trs(
            [0.09, 0.80, 0.40],
            [0.0; 3],
            [1.0; 3],
            sphere(0.032, 10, 8, "eye"),
        )),
        // Dorsal crest fins
        trs(
            [0.0, 0.90, 0.22],
            [-25.0, 0.0, 0.0],
            [0.4, 1.0, 1.0],
            cone(0.08, 0.20, 10, "accent"),
        ),
        // Tapered tail
        trs(
            [-0.14, 0.12, -0.58 * tail_s],
            [-80.0, 20.0, 0.0],
            [1.0, tail_s, 1.0],
            cone(0.10, 0.42, 10, "accent"),
        ),
    ];
    let skel = vec![
        bone("root", None, [0.0, 0.14, -0.35], [0.14, 0.16, -0.12], s),
        bone("seg_1", Some(0), [0.14, 0.16, -0.12], [0.0, 0.26, 0.10], s),
        bone("seg_2", Some(1), [0.0, 0.26, 0.10], [0.0, 0.50, 0.20], s),
        bone("head", Some(2), [0.0, 0.50, 0.20], [0.0, 0.82, 0.42], s),
        bone(
            "tail",
            Some(0),
            [0.0, 0.14, -0.35],
            [-0.18, 0.10, -0.78 * tail_s],
            s,
        ),
    ];
    (children, skel)
}

fn build_bulb(_g: &CreatureGenome, s: f32, ear_s: f32) -> (Vec<Node>, Vec<BoneDef>) {
    let children = vec![
        // Squat quadruped body
        trs(
            [0.0, 0.30, 0.0],
            [0.0; 3],
            [1.15, 0.85, 1.30],
            sphere(0.28, 16, 12, "body"),
        ),
        // Layered dorsal bulb / bud
        trs(
            [0.0, 0.58, -0.06],
            [0.0; 3],
            [1.15, 0.95, 1.15],
            sphere(0.24, 16, 12, "accent"),
        ),
        trs(
            [0.0, 0.78, -0.08],
            [0.0; 3],
            [1.0; 3],
            cone(0.20, 0.28, 14, "accent"),
        ),
        // Broad head
        trs(
            [0.0, 0.40, 0.34],
            [0.0; 3],
            [1.12, 0.85, 0.95],
            sphere(0.20, 16, 12, "body"),
        ),
        trs(
            [0.0, 0.33, 0.44],
            [0.0; 3],
            [0.88, 0.45, 0.65],
            sphere(0.14, 12, 8, "belly"),
        ),
        // Eyes
        mirror_x(trs(
            [0.10, 0.44, 0.49],
            [0.0; 3],
            [1.0; 3],
            sphere(0.036, 10, 8, "eye"),
        )),
        // Short ears
        mirror_x(trs(
            [0.14, 0.56 + 0.02 * ear_s, 0.30],
            [0.0, 0.0, -25.0],
            [0.8, ear_s, 0.8],
            cone(0.05, 0.12, 10, "body"),
        )),
        // 4 sturdy legs grounded at y = 0
        mirror_x(trs(
            [0.19, 0.12, 0.18],
            [0.0; 3],
            [1.0; 3],
            cyl(0.08, 0.24, 10, "body"),
        )),
        mirror_x(trs(
            [0.19, 0.12, -0.18],
            [0.0; 3],
            [1.0; 3],
            cyl(0.085, 0.24, 10, "body"),
        )),
    ];
    let skel = vec![
        bone("root", None, [0.0, 0.30, 0.0], [0.0, 0.34, 0.22], s),
        bone("bulb", Some(0), [0.0, 0.48, -0.06], [0.0, 0.88, -0.08], s),
        bone("head", Some(0), [0.0, 0.36, 0.24], [0.0, 0.44, 0.50], s),
        bone("leg_fl", Some(0), [0.19, 0.24, 0.18], [0.19, 0.0, 0.18], s),
        bone(
            "leg_fr",
            Some(0),
            [-0.19, 0.24, 0.18],
            [-0.19, 0.0, 0.18],
            s,
        ),
        bone(
            "leg_bl",
            Some(0),
            [0.19, 0.24, -0.18],
            [0.19, 0.0, -0.18],
            s,
        ),
        bone(
            "leg_br",
            Some(0),
            [-0.19, 0.24, -0.18],
            [-0.19, 0.0, -0.18],
            s,
        ),
    ];
    (children, skel)
}

fn build_aquatic(_g: &CreatureGenome, s: f32, tail_s: f32) -> (Vec<Node>, Vec<BoneDef>) {
    let children = vec![
        // Streamlined fuselage body resting on lower fin/belly at y >= 0
        trs(
            [0.0, 0.36, 0.04],
            [0.0; 3],
            [0.82, 0.90, 1.65],
            sphere(0.26, 16, 12, "body"),
        ),
        trs(
            [0.0, 0.26, 0.08],
            [0.0; 3],
            [0.68, 0.55, 1.35],
            sphere(0.22, 14, 10, "belly"),
        ),
        // Dorsal fin
        trs(
            [0.0, 0.64, -0.02],
            [-25.0, 0.0, 0.0],
            [0.22, 1.0, 1.2],
            cone(0.14, 0.28, 10, "accent"),
        ),
        // Pectoral side fins
        mirror_x(trs(
            [0.28, 0.30, 0.10],
            [0.0, -20.0, -30.0],
            [1.3, 0.25, 0.8],
            sphere(0.14, 12, 8, "accent"),
        )),
        // Tail fin
        trs(
            [0.0, 0.36, -0.46 * tail_s],
            [-90.0, 0.0, 0.0],
            [0.30, tail_s, 1.4],
            cone(0.16, 0.32, 10, "accent"),
        ),
        // Eyes
        mirror_x(trs(
            [0.13, 0.42, 0.34],
            [0.0; 3],
            [1.0; 3],
            sphere(0.036, 10, 8, "eye"),
        )),
        // Ventral stabilizer touching y = 0
        trs(
            [0.0, 0.07, 0.0],
            [0.0; 3],
            [1.0; 3],
            box_node([0.12, 0.14, 0.24], "belly"),
        ),
    ];
    let skel = vec![
        bone("root", None, [0.0, 0.36, 0.0], [0.0, 0.36, 0.24], s),
        bone("head", Some(0), [0.0, 0.36, 0.24], [0.0, 0.38, 0.48], s),
        bone("fin_l", Some(0), [0.18, 0.30, 0.10], [0.42, 0.24, 0.04], s),
        bone(
            "fin_r",
            Some(0),
            [-0.18, 0.30, 0.10],
            [-0.42, 0.24, 0.04],
            s,
        ),
        bone(
            "tail",
            Some(0),
            [0.0, 0.36, -0.20],
            [0.0, 0.36, -0.62 * tail_s],
            s,
        ),
    ];
    (children, skel)
}

fn build_floating(_g: &CreatureGenome, s: f32) -> (Vec<Node>, Vec<BoneDef>) {
    let children = vec![
        // Main levitating core
        trs(
            [0.0, 0.56, 0.0],
            [0.0; 3],
            [1.0; 3],
            sphere(0.30, 18, 14, "body"),
        ),
        // Inner equatorial ring
        trs(
            [0.0, 0.56, 0.0],
            [0.0; 3],
            [1.0; 3],
            Node::Torus {
                radius: 0.40,
                tube: 0.04,
                segments: 20,
                tube_segments: 10,
                material: Some("accent".to_string()),
            },
        ),
        // Flanking floating hands/magnets
        mirror_x(trs(
            [0.46, 0.56, 0.08],
            [0.0; 3],
            [0.8, 1.1, 0.8],
            sphere(0.10, 12, 8, "belly"),
        )),
        // Eyes
        mirror_x(trs(
            [0.10, 0.60, 0.27],
            [0.0; 3],
            [1.0; 3],
            sphere(0.042, 10, 8, "eye"),
        )),
        // Lower wisp / tether touching near y = 0
        trs(
            [0.0, 0.14, 0.0],
            [180.0, 0.0, 0.0],
            [1.0; 3],
            cone(0.14, 0.28, 12, "belly"),
        ),
    ];
    let skel = vec![
        bone("root", None, [0.0, 0.28, 0.0], [0.0, 0.56, 0.0], s),
        bone("core", Some(0), [0.0, 0.56, 0.0], [0.0, 0.86, 0.0], s),
        bone(
            "appendage_l",
            Some(1),
            [0.28, 0.56, 0.04],
            [0.54, 0.56, 0.10],
            s,
        ),
        bone(
            "appendage_r",
            Some(1),
            [-0.28, 0.56, 0.04],
            [-0.54, 0.56, 0.10],
            s,
        ),
    ];
    (children, skel)
}

fn build_insect(g: &CreatureGenome, s: f32) -> (Vec<Node>, Vec<BoneDef>) {
    let mut children = vec![
        // Thorax & abdomen
        trs(
            [0.0, 0.34, 0.06],
            [0.0; 3],
            [0.90, 0.85, 1.05],
            sphere(0.18, 14, 10, "body"),
        ),
        trs(
            [0.0, 0.32, -0.26],
            [-10.0, 0.0, 0.0],
            [1.05, 0.95, 1.40],
            sphere(0.20, 16, 12, "belly"),
        ),
        // Head & compound eyes
        trs(
            [0.0, 0.42, 0.32],
            [0.0; 3],
            [0.95, 0.90, 0.90],
            sphere(0.15, 14, 10, "body"),
        ),
        mirror_x(trs(
            [0.09, 0.45, 0.40],
            [0.0; 3],
            [1.0, 1.2, 0.9],
            sphere(0.052, 10, 8, "eye"),
        )),
        // Antennae
        mirror_x(trs(
            [0.06, 0.58, 0.38],
            [30.0, 0.0, -20.0],
            [1.0; 3],
            cyl(0.018, 0.22, 8, "accent"),
        )),
        // Six legs grounded at y = 0
        mirror_x(trs(
            [0.20, 0.14, 0.16],
            [0.0, 0.0, 22.0],
            [1.0; 3],
            cyl(0.028, 0.30, 8, "body"),
        )),
        mirror_x(trs(
            [0.22, 0.14, 0.0],
            [0.0, 0.0, 25.0],
            [1.0; 3],
            cyl(0.028, 0.30, 8, "body"),
        )),
        mirror_x(trs(
            [0.20, 0.14, -0.16],
            [0.0, 0.0, 22.0],
            [1.0; 3],
            cyl(0.028, 0.30, 8, "body"),
        )),
    ];
    let mut skel = vec![
        bone("root", None, [0.0, 0.34, 0.06], [0.0, 0.36, 0.20], s),
        bone(
            "abdomen",
            Some(0),
            [0.0, 0.34, -0.06],
            [0.0, 0.30, -0.50],
            s,
        ),
        bone("head", Some(0), [0.0, 0.38, 0.22], [0.0, 0.48, 0.46], s),
        bone("leg_l", Some(0), [0.14, 0.26, 0.0], [0.26, 0.0, 0.0], s),
        bone("leg_r", Some(0), [-0.14, 0.26, 0.0], [-0.26, 0.0, 0.0], s),
    ];
    if g.has_wings {
        children.push(mirror_x(trs(
            [0.24, 0.52, -0.06],
            [15.0, -18.0, 32.0],
            [1.4, 0.15, 0.9],
            sphere(0.18, 12, 8, "accent"),
        )));
        skel.push(bone(
            "wing_l",
            Some(0),
            [0.10, 0.46, 0.0],
            [0.44, 0.62, -0.14],
            s,
        ));
        skel.push(bone(
            "wing_r",
            Some(0),
            [-0.10, 0.46, 0.0],
            [-0.44, 0.62, -0.14],
            s,
        ));
    }
    (children, skel)
}

fn build_humanoid(_g: &CreatureGenome, s: f32) -> (Vec<Node>, Vec<BoneDef>) {
    let children = vec![
        // Legs & shoes grounded at y = 0
        mirror_x(trs(
            [0.11, 0.26, 0.0],
            [0.0; 3],
            [1.0; 3],
            cyl(0.07, 0.42, 10, "belly"),
        )),
        mirror_x(trs(
            [0.11, 0.045, 0.04],
            [0.0; 3],
            [1.0; 3],
            box_node([0.13, 0.09, 0.22], "accent"),
        )),
        // Torso / jacket
        trs(
            [0.0, 0.68, 0.0],
            [0.0; 3],
            [1.0; 3],
            box_node([0.36, 0.44, 0.22], "body"),
        ),
        trs(
            [0.0, 0.68, 0.09],
            [0.0; 3],
            [1.0; 3],
            box_node([0.16, 0.38, 0.08], "belly"),
        ),
        // Arms
        mirror_x(trs(
            [0.24, 0.66, 0.0],
            [0.0, 0.0, -10.0],
            [1.0; 3],
            cyl(0.055, 0.38, 10, "body"),
        )),
        // Head & cap/hair
        trs(
            [0.0, 1.06, 0.0],
            [0.0; 3],
            [0.95, 1.0, 0.95],
            sphere(0.16, 16, 12, "belly"),
        ),
        trs(
            [0.0, 1.13, -0.01],
            [0.0; 3],
            [1.05, 0.65, 1.08],
            sphere(0.16, 14, 10, "accent"),
        ),
        // Eyes
        mirror_x(trs(
            [0.06, 1.07, 0.14],
            [0.0; 3],
            [1.0; 3],
            sphere(0.024, 10, 8, "eye"),
        )),
    ];
    let skel = vec![
        bone("root", None, [0.0, 0.46, 0.0], [0.0, 0.56, 0.0], s),
        bone("spine", Some(0), [0.0, 0.56, 0.0], [0.0, 0.90, 0.0], s),
        bone("head", Some(1), [0.0, 0.90, 0.0], [0.0, 1.24, 0.0], s),
        bone("arm_l", Some(1), [0.20, 0.84, 0.0], [0.28, 0.48, 0.0], s),
        bone("arm_r", Some(1), [-0.20, 0.84, 0.0], [-0.28, 0.48, 0.0], s),
        bone("leg_l", Some(0), [0.11, 0.46, 0.0], [0.11, 0.04, 0.04], s),
        bone("leg_r", Some(0), [-0.11, 0.46, 0.0], [-0.11, 0.04, 0.04], s),
    ];
    (children, skel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::build_asset;

    #[test]
    fn all_nine_body_plans_generate_valid_rigged_glbs() {
        for plan in BodyPlan::ALL {
            let genome = CreatureGenome {
                name: format!("test_{plan:?}").to_lowercase(),
                body_plan: plan,
                has_tail: true,
                has_wings: matches!(plan, BodyPlan::Biped | BodyPlan::Avian | BodyPlan::Insect),
                has_horns: matches!(plan, BodyPlan::Biped | BodyPlan::Quadruped),
                emissive_color: Some([1.0, 0.5, 0.1]),
                emissive_strength: Some(3.0),
                pattern: Some(TexturePattern::Spots),
                ..CreatureGenome::default()
            };
            let recipe = generate_creature_recipe(&genome);
            recipe.validate().expect("generated recipe must validate");
            assert!(!recipe.skeleton.is_empty(), "{plan:?} missing skeleton");
            let asset = build_asset(&recipe).expect("generated recipe must build");
            let info = asset.inspect_glb().expect("generated GLB must validate");
            assert_eq!(info.json["skins"].as_array().unwrap().len(), 1);
            assert!(!info.json["textures"].as_array().unwrap().is_empty());
            assert!(
                info.json["extensionsUsed"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v == "KHR_materials_emissive_strength")
            );
        }
    }
}

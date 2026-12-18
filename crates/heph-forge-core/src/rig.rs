//! Skeleton hierarchy definitions and automatic distance-based skinning.
//!
//! Computes deterministic per-vertex `JOINTS_0` (`u16x4`) and normalized
//! `WEIGHTS_0` (`f32x4`) attributes plus glTF 2.0 column-major
//! `inverseBindMatrices` (`mat4`) from a declarative [`BoneDef`] hierarchy.

use crate::error::{ForgeError, Result};
use crate::math::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Maximum number of bones supported in a single recipe skeleton.
pub const MAX_SKELETON_BONES: usize = 256;

/// One bone in a hierarchical rig skeleton.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoneDef {
    /// Unique joint name exported to glTF `nodes`.
    pub name: String,
    /// Optional index of the parent bone in `ForgeRecipe::skeleton`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    /// World-space bind-pose origin (joint pivot) of this bone.
    pub head: [f32; 3],
    /// World-space bind-pose tip of this bone segment.
    pub tail: [f32; 3],
}

/// Automatic 4-influence skinning data for one submesh.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinWeights {
    /// Per-vertex indices into the skeleton bone list (`JOINTS_0`).
    pub joints: Vec<[u16; 4]>,
    /// Per-vertex normalized weights summing to `1.0` (`WEIGHTS_0`).
    pub weights: Vec<[f32; 4]>,
}

/// Validates a recipe skeleton for unique names, finite coordinates and
/// acyclic parent links.
pub fn validate_skeleton(skeleton: &[BoneDef]) -> Result<()> {
    if skeleton.len() > MAX_SKELETON_BONES {
        return Err(ForgeError::InvalidRecipe(format!(
            "skeleton exceeds the maximum of {MAX_SKELETON_BONES} bones"
        )));
    }
    let mut seen = BTreeSet::new();
    for (i, bone) in skeleton.iter().enumerate() {
        if bone.name.trim().is_empty() {
            return Err(ForgeError::InvalidRecipe(format!(
                "skeleton bone[{i}] has an empty name"
            )));
        }
        if !seen.insert(bone.name.as_str()) {
            return Err(ForgeError::InvalidRecipe(format!(
                "duplicate skeleton bone name `{}`",
                bone.name
            )));
        }
        if !bone.head.iter().all(|c| c.is_finite()) || !bone.tail.iter().all(|c| c.is_finite()) {
            return Err(ForgeError::InvalidRecipe(format!(
                "skeleton bone `{}` head/tail coordinates must be finite",
                bone.name
            )));
        }
        if let Some(parent) = bone.parent {
            if parent >= skeleton.len() {
                return Err(ForgeError::InvalidRecipe(format!(
                    "skeleton bone `{}` parent {parent} is out of range ({} bones)",
                    bone.name,
                    skeleton.len()
                )));
            }
            if parent == i {
                return Err(ForgeError::InvalidRecipe(format!(
                    "skeleton bone `{}` cannot be its own parent",
                    bone.name
                )));
            }
        }
    }

    // Cycle check for every bone.
    for start in 0..skeleton.len() {
        let mut cursor = skeleton[start].parent;
        let mut steps = 0usize;
        while let Some(p) = cursor {
            if p == start || steps > skeleton.len() {
                return Err(ForgeError::InvalidRecipe(format!(
                    "skeleton contains a cycle involving bone `{}`",
                    skeleton[start].name
                )));
            }
            cursor = skeleton[p].parent;
            steps += 1;
        }
    }
    Ok(())
}

/// Squared Euclidean distance from point `p` to line segment `[a, b]`.
fn point_to_segment_dist_sq(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let len_sq = ab.dot(ab);
    if len_sq <= 1.0e-12 {
        let d = p - a;
        return d.dot(d);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let closest = a + ab * t;
    let d = p - closest;
    d.dot(d)
}

/// Automatically computes normalized up-to-4-bone skin weights for each vertex
/// based on inverse distance to each bone segment `(head, tail)`.
pub fn compute_skin_weights(positions: &[[f32; 3]], skeleton: &[BoneDef]) -> SkinWeights {
    debug_assert!(!skeleton.is_empty());
    let mut joints = Vec::with_capacity(positions.len());
    let mut weights = Vec::with_capacity(positions.len());

    let segments: Vec<(Vec3, Vec3)> = skeleton
        .iter()
        .map(|b| (Vec3::from_array(b.head), Vec3::from_array(b.tail)))
        .collect();

    let mut scores: Vec<(usize, f32)> = Vec::with_capacity(skeleton.len());

    for &pos in positions {
        let p = Vec3::from_array(pos);
        scores.clear();
        for (bi, &(head, tail)) in segments.iter().enumerate() {
            let d2 = point_to_segment_dist_sq(p, head, tail);
            // Inverse quartic distance gives smooth joint transitions with crisp limb isolation.
            let w = 1.0 / (d2 * d2 + 1.0e-6);
            scores.push((bi, w));
        }
        // Sort descending by weight, breaking ties deterministically by bone index.
        scores.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut j = [0u16; 4];
        let mut w = [0.0f32; 4];
        let count = scores.len().min(4);
        let mut sum = 0.0f32;
        for k in 0..count {
            j[k] = scores[k].0 as u16;
            w[k] = scores[k].1;
            sum += scores[k].1;
        }
        if sum > 0.0 && sum.is_finite() {
            let inv = 1.0 / sum;
            for item in &mut w[..count] {
                *item *= inv;
            }
        } else {
            j[0] = 0;
            w[0] = 1.0;
        }
        joints.push(j);
        weights.push(w);
    }

    SkinWeights { joints, weights }
}

fn clean_zero(v: f32) -> f32 {
    if v == 0.0 { 0.0 } else { v }
}

/// Computes local translation of bone `index` relative to its parent (or world
/// origin for root bones).
pub fn bone_local_translation(skeleton: &[BoneDef], index: usize) -> [f32; 3] {
    let head = skeleton[index].head;
    match skeleton[index].parent {
        Some(p) => {
            let ph = skeleton[p].head;
            [
                clean_zero(head[0] - ph[0]),
                clean_zero(head[1] - ph[1]),
                clean_zero(head[2] - ph[2]),
            ]
        }
        None => [
            clean_zero(head[0]),
            clean_zero(head[1]),
            clean_zero(head[2]),
        ],
    }
}

/// Computes glTF 2.0 column-major `inverseBindMatrices` (`MAT4`) for each bone.
///
/// Because each joint node's bind pose is pure translation to `bone.head`, its
/// inverse bind matrix is `T(-bone.head)` in column-major layout.
pub fn compute_inverse_bind_matrices(skeleton: &[BoneDef]) -> Vec<[f32; 16]> {
    skeleton
        .iter()
        .map(|b| {
            [
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
                clean_zero(-b.head[0]),
                clean_zero(-b.head[1]),
                clean_zero(-b.head[2]),
                1.0,
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_skeleton() -> Vec<BoneDef> {
        vec![
            BoneDef {
                name: "root".to_string(),
                parent: None,
                head: [0.0, 0.0, 0.0],
                tail: [0.0, 0.5, 0.0],
            },
            BoneDef {
                name: "spine".to_string(),
                parent: Some(0),
                head: [0.0, 0.5, 0.0],
                tail: [0.0, 1.0, 0.0],
            },
            BoneDef {
                name: "head".to_string(),
                parent: Some(1),
                head: [0.0, 1.0, 0.0],
                tail: [0.0, 1.4, 0.0],
            },
        ]
    }

    #[test]
    fn skin_weights_are_normalized_and_favor_nearest_bone() {
        let skel = sample_skeleton();
        validate_skeleton(&skel).unwrap();
        let pts = [[0.0, 0.1, 0.0], [0.0, 0.75, 0.0], [0.0, 1.3, 0.0]];
        let sw = compute_skin_weights(&pts, &skel);
        assert_eq!(sw.joints.len(), 3);
        assert_eq!(sw.joints[0][0], 0);
        assert_eq!(sw.joints[1][0], 1);
        assert_eq!(sw.joints[2][0], 2);
        for w in &sw.weights {
            let sum: f32 = w.iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "weight sum {sum} != 1");
            assert!(w[0] > 0.9, "nearest bone should dominate: {w:?}");
        }
    }

    #[test]
    fn inverse_bind_matrices_invert_joint_world_translation() {
        let skel = sample_skeleton();
        let ibms = compute_inverse_bind_matrices(&skel);
        assert_eq!(ibms.len(), 3);
        assert_eq!(ibms[1][12..15], [0.0, -0.5, 0.0]);
        assert_eq!(ibms[2][12..15], [0.0, -1.0, 0.0]);
        assert_eq!(bone_local_translation(&skel, 0), [0.0, 0.0, 0.0]);
        assert_eq!(bone_local_translation(&skel, 1), [0.0, 0.5, 0.0]);
        assert_eq!(bone_local_translation(&skel, 2), [0.0, 0.5, 0.0]);
    }

    #[test]
    fn validate_skeleton_rejects_cycles_and_duplicates() {
        let cyclic = vec![
            BoneDef {
                name: "a".to_string(),
                parent: Some(1),
                head: [0.0; 3],
                tail: [0.0, 1.0, 0.0],
            },
            BoneDef {
                name: "b".to_string(),
                parent: Some(0),
                head: [0.0, 1.0, 0.0],
                tail: [0.0, 2.0, 0.0],
            },
        ];
        assert!(validate_skeleton(&cyclic).is_err());

        let dup = vec![
            BoneDef {
                name: "same".to_string(),
                parent: None,
                head: [0.0; 3],
                tail: [0.0, 1.0, 0.0],
            },
            BoneDef {
                name: "same".to_string(),
                parent: Some(0),
                head: [0.0, 1.0, 0.0],
                tail: [0.0, 2.0, 0.0],
            },
        ];
        assert!(validate_skeleton(&dup).is_err());
    }
}

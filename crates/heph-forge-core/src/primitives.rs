//! Procedural primitive generators. Every primitive produces closed, outward
//! oriented (counter-clockwise) indexed triangles in local space.

use crate::math::Vec3;
use std::f32::consts::{PI, TAU};

/// Raw indexed geometry returned by primitive builders.
pub(crate) struct Geometry {
    pub positions: Vec<Vec3>,
    pub indices: Vec<u32>,
}

impl Geometry {
    fn new() -> Self {
        Self {
            positions: Vec::new(),
            indices: Vec::new(),
        }
    }

    #[inline]
    fn push_vertex(&mut self, p: Vec3) -> u32 {
        let idx = self.positions.len() as u32;
        self.positions.push(p);
        idx
    }

    #[inline]
    fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }
}

/// Axis-aligned box centred at the origin with full extents `size`.
pub(crate) fn box_geometry(size: [f32; 3]) -> Geometry {
    let hx = size[0] * 0.5;
    let hy = size[1] * 0.5;
    let hz = size[2] * 0.5;
    let mut g = Geometry::new();
    // Each face has its own 4 vertices in counter-clockwise order seen from outside.
    let faces: [([Vec3; 4], [u32; 6]); 6] = [
        // +X
        (
            [
                Vec3::new(hx, -hy, hz),
                Vec3::new(hx, -hy, -hz),
                Vec3::new(hx, hy, -hz),
                Vec3::new(hx, hy, hz),
            ],
            [0, 1, 2, 0, 2, 3],
        ),
        // -X
        (
            [
                Vec3::new(-hx, -hy, -hz),
                Vec3::new(-hx, -hy, hz),
                Vec3::new(-hx, hy, hz),
                Vec3::new(-hx, hy, -hz),
            ],
            [0, 1, 2, 0, 2, 3],
        ),
        // +Y
        (
            [
                Vec3::new(-hx, hy, hz),
                Vec3::new(hx, hy, hz),
                Vec3::new(hx, hy, -hz),
                Vec3::new(-hx, hy, -hz),
            ],
            [0, 1, 2, 0, 2, 3],
        ),
        // -Y
        (
            [
                Vec3::new(-hx, -hy, -hz),
                Vec3::new(hx, -hy, -hz),
                Vec3::new(hx, -hy, hz),
                Vec3::new(-hx, -hy, hz),
            ],
            [0, 1, 2, 0, 2, 3],
        ),
        // +Z
        (
            [
                Vec3::new(-hx, -hy, hz),
                Vec3::new(hx, -hy, hz),
                Vec3::new(hx, hy, hz),
                Vec3::new(-hx, hy, hz),
            ],
            [0, 1, 2, 0, 2, 3],
        ),
        // -Z
        (
            [
                Vec3::new(hx, -hy, -hz),
                Vec3::new(-hx, -hy, -hz),
                Vec3::new(-hx, hy, -hz),
                Vec3::new(hx, hy, -hz),
            ],
            [0, 1, 2, 0, 2, 3],
        ),
    ];
    for (verts, local_indices) in faces {
        let base = g.positions.len() as u32;
        for v in verts {
            g.push_vertex(v);
        }
        for &i in &local_indices {
            g.indices.push(base + i);
        }
    }
    g
}

/// UV sphere: `segments` around the Y axis, `rings` from pole to pole.
pub(crate) fn sphere_geometry(radius: f32, segments: u32, rings: u32) -> Geometry {
    let segments = segments as usize;
    let rings = rings as usize;
    let mut g = Geometry::new();
    g.push_vertex(Vec3::new(0.0, radius, 0.0));
    let top = 0u32;
    for i in 1..rings {
        let theta = PI * (i as f32) / (rings as f32);
        let (sin_t, cos_t) = theta.sin_cos();
        let ring_r = radius * sin_t;
        let y = radius * cos_t;
        for j in 0..segments {
            let phi = TAU * (j as f32) / (segments as f32);
            let (sin_p, cos_p) = phi.sin_cos();
            g.push_vertex(Vec3::new(ring_r * cos_p, y, ring_r * sin_p));
        }
    }
    let bottom = g.push_vertex(Vec3::new(0.0, -radius, 0.0));

    let ring_index = |ring: usize, seg: usize| -> u32 {
        // `ring` is 1-based (1..=rings-1).
        1 + ((ring - 1) * segments + (seg % segments)) as u32
    };

    // Top fan.
    for j in 0..segments {
        g.push_tri(top, ring_index(1, j + 1), ring_index(1, j));
    }
    // Middle quads.
    for i in 1..rings.saturating_sub(1) {
        for j in 0..segments {
            let a = ring_index(i, j);
            let b = ring_index(i, j + 1);
            let c = ring_index(i + 1, j);
            let d = ring_index(i + 1, j + 1);
            g.push_tri(a, b, c);
            g.push_tri(b, d, c);
        }
    }
    // Bottom fan.
    for j in 0..segments {
        g.push_tri(
            ring_index(rings - 1, j),
            ring_index(rings - 1, j + 1),
            bottom,
        );
    }
    g
}

/// Capped cylinder aligned with Y, centred at the origin.
pub(crate) fn cylinder_geometry(radius: f32, height: f32, segments: u32) -> Geometry {
    let segments = segments as usize;
    let hh = height * 0.5;
    let mut g = Geometry::new();
    for j in 0..segments {
        let phi = TAU * (j as f32) / (segments as f32);
        let (sin_p, cos_p) = phi.sin_cos();
        g.push_vertex(Vec3::new(radius * cos_p, -hh, radius * sin_p));
    }
    for j in 0..segments {
        let phi = TAU * (j as f32) / (segments as f32);
        let (sin_p, cos_p) = phi.sin_cos();
        g.push_vertex(Vec3::new(radius * cos_p, hh, radius * sin_p));
    }
    let bottom_center = g.push_vertex(Vec3::new(0.0, -hh, 0.0));
    let top_center = g.push_vertex(Vec3::new(0.0, hh, 0.0));
    let n = segments as u32;
    for j in 0..segments {
        let j1 = (j + 1) % segments;
        let (b0, b1) = (j as u32, j1 as u32);
        let (t0, t1) = (n + j as u32, n + j1 as u32);
        // Side wall, outward.
        g.push_tri(b0, t0, t1);
        g.push_tri(b0, t1, b1);
        // Caps.
        g.push_tri(bottom_center, b0, b1);
        g.push_tri(top_center, t1, t0);
    }
    g
}

/// Cone aligned with Y: circular base at `-height / 2`, apex at `+height / 2`.
pub(crate) fn cone_geometry(radius: f32, height: f32, segments: u32) -> Geometry {
    let segments = segments as usize;
    let hh = height * 0.5;
    let mut g = Geometry::new();
    for j in 0..segments {
        let phi = TAU * (j as f32) / (segments as f32);
        let (sin_p, cos_p) = phi.sin_cos();
        g.push_vertex(Vec3::new(radius * cos_p, -hh, radius * sin_p));
    }
    let apex = g.push_vertex(Vec3::new(0.0, hh, 0.0));
    let base_center = g.push_vertex(Vec3::new(0.0, -hh, 0.0));
    for j in 0..segments {
        let b0 = j as u32;
        let b1 = ((j + 1) % segments) as u32;
        g.push_tri(b0, apex, b1);
        g.push_tri(base_center, b0, b1);
    }
    g
}

/// Torus in the XZ plane around the Y axis.
pub(crate) fn torus_geometry(
    radius: f32,
    tube: f32,
    segments: u32,
    tube_segments: u32,
) -> Geometry {
    let segments = segments as usize;
    let tube_segments = tube_segments as usize;
    let mut g = Geometry::new();
    for j in 0..segments {
        let u = TAU * (j as f32) / (segments as f32);
        let (sin_u, cos_u) = u.sin_cos();
        for i in 0..tube_segments {
            let v = TAU * (i as f32) / (tube_segments as f32);
            let (sin_v, cos_v) = v.sin_cos();
            let ring = radius + tube * cos_v;
            g.push_vertex(Vec3::new(ring * cos_u, tube * sin_v, ring * sin_u));
        }
    }
    let m = tube_segments;
    for j in 0..segments {
        let j1 = (j + 1) % segments;
        for i in 0..m {
            let i1 = (i + 1) % m;
            let a = (j * m + i) as u32;
            let b = (j * m + i1) as u32;
            let c = (j1 * m + i) as u32;
            let d = (j1 * m + i1) as u32;
            g.push_tri(a, b, c);
            g.push_tri(b, d, c);
        }
    }
    g
}

/// Extruded round-top arch block: base at `y = 0`, centred on X and Z.
pub(crate) fn arch_geometry(width: f32, height: f32, depth: f32, segments: u32) -> Geometry {
    let segments = segments as usize;
    let r = width * 0.5;
    let spring = height - r;
    let hz = depth * 0.5;

    // 2D profile in counter-clockwise order seen from +Z:
    // bottom edge left->right, up the right wall, over the semicircular crown
    // from angle 0 to pi, then closing down the left wall (or bottom chord).
    let mut profile: Vec<(f32, f32)> = Vec::with_capacity(segments + 4);
    if spring > 1.0e-6 {
        profile.push((-r, 0.0));
        profile.push((r, 0.0));
        for k in 0..=segments {
            let angle = PI * (k as f32) / (segments as f32);
            let (sin_a, cos_a) = angle.sin_cos();
            profile.push((r * cos_a, spring + r * sin_a));
        }
    } else {
        // Semicircle only: arc points from the right corner over the top to
        // the left corner; the closing chord is the flat base.
        for k in 0..=segments {
            let angle = PI * (k as f32) / (segments as f32);
            let (sin_a, cos_a) = angle.sin_cos();
            profile.push((r * cos_a, spring + r * sin_a));
        }
    }
    let m = profile.len();
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    for &(x, y) in &profile {
        cx += x;
        cy += y;
    }
    cx /= m as f32;
    cy /= m as f32;

    let mut g = Geometry::new();
    // Vertices: front profile [0..m), back profile [m..2m), front center, back center.
    for &(x, y) in &profile {
        g.push_vertex(Vec3::new(x, y, hz));
    }
    for &(x, y) in &profile {
        g.push_vertex(Vec3::new(x, y, -hz));
    }
    let front_center = g.push_vertex(Vec3::new(cx, cy, hz));
    let back_center = g.push_vertex(Vec3::new(cx, cy, -hz));

    for i in 0..m {
        let i1 = (i + 1) % m;
        let fi = i as u32;
        let fi1 = i1 as u32;
        let bi = (m + i) as u32;
        let bi1 = (m + i1) as u32;
        // Front cap (+Z) and back cap (-Z).
        g.push_tri(front_center, fi, fi1);
        g.push_tri(back_center, bi1, bi);
        // Side wall: outward for a counter-clockwise profile.
        g.push_tri(fi, bi, bi1);
        g.push_tri(fi, bi1, fi1);
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_volume(g: &Geometry) -> f32 {
        let mut v = 0.0f64;
        for tri in g.indices.as_chunks::<3>().0 {
            let a = g.positions[tri[0] as usize];
            let b = g.positions[tri[1] as usize];
            let c = g.positions[tri[2] as usize];
            v += f64::from(a.dot(b.cross(c))) / 6.0;
        }
        v as f32
    }

    fn bounds(g: &Geometry) -> (Vec3, Vec3) {
        let mut mn = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut mx = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for &p in &g.positions {
            mn = mn.min(p);
            mx = mx.max(p);
        }
        (mn, mx)
    }

    fn assert_closed(g: &Geometry) {
        use std::collections::BTreeMap;
        // Weld by exact position bits first: primitives such as boxes keep
        // separate vertices per face even though their positions coincide.
        let canon = |v: f32| {
            if v == 0.0 {
                0.0f32.to_bits()
            } else {
                v.to_bits()
            }
        };
        let key = |idx: u32| {
            let p = g.positions[idx as usize];
            (canon(p.x), canon(p.y), canon(p.z))
        };
        type PosKey = (u32, u32, u32);
        type EdgeKey = (PosKey, PosKey);
        let mut edges: BTreeMap<EdgeKey, i32> = BTreeMap::new();
        for tri in g.indices.as_chunks::<3>().0 {
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                assert_ne!(a, b, "degenerate edge");
                let (ka, kb) = (key(a), key(b));
                assert_ne!(ka, kb, "zero-length geometric edge");
                *edges.entry((ka, kb)).or_default() += 1;
            }
        }
        for ((ka, kb), count) in &edges {
            assert_eq!(*count, 1, "directed edge used {count} times");
            assert_eq!(edges.get(&(*kb, *ka)), Some(&1), "geometric edge is open");
        }
    }

    #[test]
    fn box_geometry_is_unit_cube() {
        let g = box_geometry([2.0, 4.0, 6.0]);
        assert_eq!(g.positions.len(), 24);
        assert_eq!(g.indices.len(), 36);
        assert_closed(&g);
        assert!((signed_volume(&g) - 48.0).abs() < 1e-4);
        let (mn, mx) = bounds(&g);
        assert_eq!(mn, Vec3::new(-1.0, -2.0, -3.0));
        assert_eq!(mx, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn sphere_geometry_is_closed_and_outward() {
        let g = sphere_geometry(1.0, 24, 16);
        assert_closed(&g);
        let v = signed_volume(&g);
        let expected = 4.0 / 3.0 * PI;
        assert!(
            v > 0.0 && v < expected,
            "volume {v} should approach {expected} from below"
        );
        assert!(v > expected * 0.95);
        let (mn, mx) = bounds(&g);
        assert!((mx.x - 1.0).abs() < 1e-5 && (mn.y + 1.0).abs() < 1e-5);
    }

    #[test]
    fn sphere_with_two_rings_has_poles_only() {
        let g = sphere_geometry(1.0, 6, 2);
        assert_closed(&g);
        assert_eq!(g.positions.len(), 8);
        assert!(signed_volume(&g) > 0.0);
    }

    #[test]
    fn cylinder_cone_torus_are_closed_and_outward() {
        let cyl = cylinder_geometry(0.5, 2.0, 24);
        assert_closed(&cyl);
        let v = signed_volume(&cyl);
        let expected = PI * 0.25 * 2.0;
        assert!(
            v > 0.0 && (v - expected).abs() / expected < 0.03,
            "cyl volume {v}"
        );
        let (mn, mx) = bounds(&cyl);
        assert!((mn.y + 1.0).abs() < 1e-6 && (mx.y - 1.0).abs() < 1e-6);

        let cone = cone_geometry(0.5, 2.0, 24);
        assert_closed(&cone);
        let v = signed_volume(&cone);
        let expected = PI * 0.25 * 2.0 / 3.0;
        assert!(
            v > 0.0 && (v - expected).abs() / expected < 0.03,
            "cone volume {v}"
        );

        let torus = torus_geometry(1.0, 0.25, 32, 16);
        assert_closed(&torus);
        let v = signed_volume(&torus);
        let expected = 2.0 * PI * PI * 1.0 * 0.25 * 0.25;
        assert!(
            v > 0.0 && (v - expected).abs() / expected < 0.05,
            "torus volume {v}"
        );
        let (mn, mx) = bounds(&torus);
        assert!((mx.x - 1.25).abs() < 1e-4 && (mn.y + 0.25).abs() < 1e-4);
    }

    #[test]
    fn arch_geometry_is_closed_and_has_flat_base() {
        let g = arch_geometry(2.0, 3.0, 0.5, 16);
        assert_closed(&g);
        assert!(signed_volume(&g) > 0.0);
        let (mn, mx) = bounds(&g);
        assert!((mn.x + 1.0).abs() < 1e-5);
        assert!((mx.x - 1.0).abs() < 1e-5);
        assert!(mn.y.abs() < 1e-6, "base must sit on y=0, got {}", mn.y);
        assert!((mx.y - 3.0).abs() < 1e-5);
        assert!((mx.z - 0.25).abs() < 1e-6 && (mn.z + 0.25).abs() < 1e-6);
        // Area of profile = rectangle (2 * 2) + semicircle (pi * 1^2 / 2).
        let expected = (4.0 + PI * 0.5) * 0.5;
        let v = signed_volume(&g);
        assert!(
            (v - expected).abs() / expected < 0.02,
            "arch volume {v} vs {expected}"
        );
    }

    #[test]
    fn arch_with_zero_spring_has_no_duplicate_profile_points() {
        let g = arch_geometry(2.0, 1.0, 0.4, 12);
        assert_closed(&g);
        assert!(signed_volume(&g) > 0.0);
        for (i, a) in g.positions.iter().enumerate() {
            for (j, b) in g.positions.iter().enumerate() {
                if i < j {
                    assert!((*a - *b).length() > 1e-6, "duplicate vertices {i} and {j}");
                }
            }
        }
    }
}

//! Automatic collision proxy generation: an exact AABB plus a deterministic
//! 3D convex hull and a decimated set of collision vertices.

use crate::error::{ForgeError, Result};
use crate::math::Vec3;
use crate::mesh::Mesh;
use serde::{Deserialize, Serialize};

/// Default maximum number of vertices in [`Colliders::simplified_vertices`].
pub const DEFAULT_MAX_SIMPLIFIED_VERTICES: usize = 32;

/// Axis-aligned bounding box collider in world space.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AabbCollider {
    /// Minimum corner `[x, y, z]`.
    pub min: [f32; 3],
    /// Maximum corner `[x, y, z]`.
    pub max: [f32; 3],
}

impl AabbCollider {
    /// Builds an AABB from two corners, ordering them per axis.
    pub fn new(a: [f32; 3], b: [f32; 3]) -> Self {
        Self {
            min: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            max: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        }
    }

    /// Box centre.
    pub fn center(&self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }

    /// Half extents `[hx, hy, hz]`.
    pub fn half_extents(&self) -> [f32; 3] {
        [
            (self.max[0] - self.min[0]) * 0.5,
            (self.max[1] - self.min[1]) * 0.5,
            (self.max[2] - self.min[2]) * 0.5,
        ]
    }

    /// Full size `[sx, sy, sz]`.
    pub fn size(&self) -> [f32; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }

    /// True when `p` lies inside or within `tolerance` of the box.
    pub fn contains_point(&self, p: [f32; 3], tolerance: f32) -> bool {
        (0..3).all(|i| p[i] >= self.min[i] - tolerance && p[i] <= self.max[i] + tolerance)
    }
}

/// A deterministic triangle convex hull. Faces are wound counter-clockwise
/// when viewed from outside. Degenerate (flat or linear) point sets produce
/// a two-sided flat hull or a vertex-only hull.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConvexHull {
    /// Hull vertices `[x, y, z]`, sorted lexicographically.
    pub vertices: Vec<[f32; 3]>,
    /// Outward-oriented hull triangles indexing `vertices`.
    pub triangles: Vec<[u32; 3]>,
}

impl ConvexHull {
    /// Number of hull vertices.
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Number of hull triangles.
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Conservative point-in-hull test (within `tolerance` of every face plane).
    pub fn contains_point(&self, p: [f32; 3], tolerance: f32) -> bool {
        if self.vertices.is_empty() {
            return false;
        }
        if self.triangles.is_empty() {
            let q = Vec3::from_array(p);
            let t = tolerance.max(0.0);
            return self.vertices.iter().any(|v| {
                let v = Vec3::from_array(*v);
                (v - q).abs().max_component() <= t
            });
        }
        let q = Vec3::from_array(p);
        for tri in &self.triangles {
            let a = Vec3::from_array(self.vertices[tri[0] as usize]);
            let b = Vec3::from_array(self.vertices[tri[1] as usize]);
            let c = Vec3::from_array(self.vertices[tri[2] as usize]);
            let n = (b - a).cross(c - a);
            let Some(unit) = n.try_normalize() else {
                continue;
            };
            if unit.dot(q - a) > tolerance {
                return false;
            }
        }
        true
    }
}

/// All automatically generated collision proxies for an asset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Colliders {
    /// Exact world-space AABB of the LOD0 mesh.
    pub aabb: AabbCollider,
    /// Convex hull of all unique LOD0 vertices.
    pub convex_hull: ConvexHull,
    /// Deterministic decimated subset of hull vertices for lightweight
    /// collision queries (at most 32 points by default).
    pub simplified_vertices: Vec<[f32; 3]>,
}

impl Colliders {
    /// Looks up the material-independent AABB.
    pub fn aabb_bounds(&self) -> ([f32; 3], [f32; 3]) {
        (self.aabb.min, self.aabb.max)
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm2(a: [f64; 3]) -> f64 {
    dot(a, a)
}

/// Signed volume of the tetrahedron `(a, b, c, p)`, positive when `p` lies on
/// the outward (normal) side of the counter-clockwise triangle `(a, b, c)`.
fn orient(a: [f64; 3], b: [f64; 3], c: [f64; 3], p: [f64; 3]) -> f64 {
    dot(cross(sub(b, a), sub(c, a)), sub(p, a))
}

#[derive(Clone, Copy, Debug)]
struct Face {
    a: usize,
    b: usize,
    c: usize,
}

impl Face {
    fn edges(self) -> [(usize, usize); 3] {
        [(self.a, self.b), (self.b, self.c), (self.c, self.a)]
    }
}

/// Projects coplanar points to 2D, builds their convex hull with Andrew's
/// monotone chain and returns a two-sided flat triangulation.
fn planar_hull(points: &[[f64; 3]], drop_axis: usize) -> ConvexHull {
    if points.len() == 1 {
        return ConvexHull {
            vertices: vec![[
                points[0][0] as f32,
                points[0][1] as f32,
                points[0][2] as f32,
            ]],
            triangles: Vec::new(),
        };
    }
    let (u_axis, v_axis) = match drop_axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let uv = |p: [f64; 3]| (p[u_axis], p[v_axis]);
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&i, &j| {
        let (ui, vi) = uv(points[i]);
        let (uj, vj) = uv(points[j]);
        ui.total_cmp(&uj)
            .then_with(|| vi.total_cmp(&vj))
            .then_with(|| i.cmp(&j))
    });
    let cross2 = |o: usize, a: usize, b: usize| -> f64 {
        let (ox, oy) = uv(points[o]);
        let (ax, ay) = uv(points[a]);
        let (bx, by) = uv(points[b]);
        (ax - ox) * (by - oy) - (ay - oy) * (bx - ox)
    };
    let mut lower: Vec<usize> = Vec::new();
    for &idx in &order {
        while lower.len() >= 2 && cross2(lower[lower.len() - 2], lower[lower.len() - 1], idx) <= 0.0
        {
            lower.pop();
        }
        lower.push(idx);
    }
    let mut upper: Vec<usize> = Vec::new();
    for &idx in order.iter().rev() {
        while upper.len() >= 2 && cross2(upper[upper.len() - 2], upper[upper.len() - 1], idx) <= 0.0
        {
            upper.pop();
        }
        upper.push(idx);
    }
    let mut hull = lower;
    hull.pop();
    let mut upper_tail = upper;
    upper_tail.pop();
    hull.extend(upper_tail);
    hull.dedup();

    let vertices: Vec<[f32; 3]> = hull
        .iter()
        .map(|&i| {
            [
                points[i][0] as f32,
                points[i][1] as f32,
                points[i][2] as f32,
            ]
        })
        .collect();
    let mut triangles = Vec::new();
    if hull.len() >= 3 {
        for i in 1..hull.len() - 1 {
            let (a, b, c) = (0u32, i as u32, (i + 1) as u32);
            triangles.push([a, b, c]);
            triangles.push([a, c, b]);
        }
    }
    ConvexHull {
        vertices,
        triangles,
    }
}

/// Deterministic pseudo-random vector in `[-1, 1]^3` derived from a point index.
/// Used to evaluate hull predicates in general position (symbolic-style
/// jitter) while all reported geometry stays on the original coordinates.
fn jitter3(index: usize) -> [f64; 3] {
    let mut state = (index as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0xD1B5_4A32_D192_ED03);
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        ((z >> 11) as f64) * (1.0 / 9_007_199_254_740_992.0) * 2.0 - 1.0
    };
    [next(), next(), next()]
}

/// Triangulates the polygonal hole bounded by `cycle` (ordered link vertices of
/// a removed hull vertex) using ear clipping in the projection plane of the
/// star. Triangles keep the boundary edges in the same direction as `cycle`,
/// which preserves opposite edge pairing with the surrounding faces.
fn triangulate_link(
    cycle: &[usize],
    points: &[[f64; 3]],
    star_normal: [f64; 3],
    scale: f64,
) -> Vec<Face> {
    let m = cycle.len();
    let fallback = || {
        (1..m.saturating_sub(1))
            .map(|i| Face {
                a: cycle[0],
                b: cycle[i],
                c: cycle[i + 1],
            })
            .collect::<Vec<_>>()
    };
    if m < 3 {
        return Vec::new();
    }
    if m == 3 {
        return vec![Face {
            a: cycle[0],
            b: cycle[1],
            c: cycle[2],
        }];
    }
    let nlen = norm2(star_normal).sqrt();
    if !nlen.is_finite() || nlen <= 1.0e-30 {
        return fallback();
    }
    let n = [
        star_normal[0] / nlen,
        star_normal[1] / nlen,
        star_normal[2] / nlen,
    ];
    let axis = if n[0].abs() >= n[1].abs() && n[0].abs() >= n[2].abs() {
        0
    } else if n[1].abs() >= n[2].abs() {
        1
    } else {
        2
    };
    let (ua, va) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let p2 = |idx: usize| -> (f64, f64) { (points[idx][ua], points[idx][va]) };
    let cross2 = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| -> f64 {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    // Polygon orientation in the chosen projection.
    let mut area2 = 0.0f64;
    for i in 0..m {
        let a = p2(cycle[i]);
        let b = p2(cycle[(i + 1) % m]);
        area2 += a.0 * b.1 - b.0 * a.1;
    }
    if area2.abs() <= 1.0e-30 {
        return fallback();
    }
    let sign = if area2 > 0.0 { 1.0 } else { -1.0 };
    let eps_area = scale * scale * 1.0e-14;

    let mut poly: Vec<usize> = (0..m).collect();
    let mut tris: Vec<Face> = Vec::with_capacity(m - 2);
    let mut guard = 0usize;
    while poly.len() > 3 {
        guard += 1;
        if guard > m * m + 4 {
            return fallback();
        }
        let k = poly.len();
        let mut clipped = false;
        for i in 0..k {
            let prev = poly[(i + k - 1) % k];
            let curr = poly[i];
            let next = poly[(i + 1) % k];
            let a = p2(cycle[prev]);
            let b = p2(cycle[curr]);
            let c = p2(cycle[next]);
            let cr = cross2(a, b, c) * sign;
            if cr <= eps_area {
                continue;
            }
            // Reject ears that contain another polygon vertex.
            let mut contains = false;
            for &j in &poly {
                if j == prev || j == curr || j == next {
                    continue;
                }
                let p = p2(cycle[j]);
                let d1 = cross2(a, b, p) * sign;
                let d2 = cross2(b, c, p) * sign;
                let d3 = cross2(c, a, p) * sign;
                if d1 >= -eps_area && d2 >= -eps_area && d3 >= -eps_area {
                    contains = true;
                    break;
                }
            }
            if contains {
                continue;
            }
            tris.push(Face {
                a: cycle[prev],
                b: cycle[curr],
                c: cycle[next],
            });
            poly.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            // Degenerate (collinear) remainder: finish with a fan.
            tris.extend(fallback_remaining(&poly, cycle));
            return tris;
        }
    }
    if poly.len() == 3 {
        tris.push(Face {
            a: cycle[poly[0]],
            b: cycle[poly[1]],
            c: cycle[poly[2]],
        });
    }
    tris
}

fn fallback_remaining(poly: &[usize], cycle: &[usize]) -> Vec<Face> {
    let mut tris = Vec::new();
    for i in 1..poly.len().saturating_sub(1) {
        tris.push(Face {
            a: cycle[poly[0]],
            b: cycle[poly[i]],
            c: cycle[poly[i + 1]],
        });
    }
    tris
}

/// Removes vertices of the triangulated hull that lie inside the convex hull
/// of their ring of neighbours (redundant coplanar points on flat facets and
/// along straight facet edges). Each removal deletes the incident star and
/// fan-fills the reversed link cycle, which keeps the closed oriented manifold
/// intact and preserves edge pairing with the surrounding faces.
fn remove_redundant_vertices(mut faces: Vec<Face>, points: &[[f64; 3]], scale: f64) -> Vec<Face> {
    let tol = (scale * 2.0e-6) as f32;
    // A few passes are sufficient: removing one redundant vertex can expose
    // another only in very dense coplanar clusters.
    for _ in 0..64 {
        let mut referenced = vec![false; points.len()];
        for f in &faces {
            referenced[f.a] = true;
            referenced[f.b] = true;
            referenced[f.c] = true;
        }
        let mut changed = false;
        for v in 0..points.len() {
            if !referenced[v] {
                continue;
            }
            let incident: Vec<usize> = faces
                .iter()
                .enumerate()
                .filter(|(_, f)| f.a == v || f.b == v || f.c == v)
                .map(|(i, _)| i)
                .collect();
            if incident.len() < 3 {
                continue;
            }
            // Collect the link cycle: for every star face, the edge opposite
            // `v`, keeping the face's winding.
            let mut next: std::collections::BTreeMap<usize, usize> =
                std::collections::BTreeMap::new();
            let mut ok = true;
            for &fi in &incident {
                let f = faces[fi];
                let (a, b) = if f.a == v {
                    (f.b, f.c)
                } else if f.b == v {
                    (f.c, f.a)
                } else {
                    (f.a, f.b)
                };
                if a == v || b == v || a == b || next.insert(a, b).is_some() {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            let mut prev: std::collections::BTreeMap<usize, usize> =
                std::collections::BTreeMap::new();
            for (&a, &b) in &next {
                if prev.insert(b, a).is_some() {
                    ok = false;
                    break;
                }
            }
            if !ok || next.len() != incident.len() || prev.len() != next.len() {
                continue;
            }
            let Some(&start) = next.keys().next() else {
                continue;
            };
            let mut cycle: Vec<usize> = Vec::with_capacity(next.len());
            let mut cur = start;
            loop {
                cycle.push(cur);
                let Some(&nxt) = next.get(&cur) else {
                    ok = false;
                    break;
                };
                cur = nxt;
                if cur == start {
                    break;
                }
                if cycle.len() > next.len() {
                    ok = false;
                    break;
                }
            }
            if !ok || cycle.len() != next.len() || cycle.len() < 3 {
                continue;
            }
            // The vertex is redundant when it lies inside the convex hull of
            // its link neighbours (within numerical tolerance).
            let mut npts: Vec<[f64; 3]> = cycle.iter().map(|&i| points[i]).collect();
            npts.sort_by(|a, b| {
                a[0].total_cmp(&b[0])
                    .then_with(|| a[1].total_cmp(&b[1]))
                    .then_with(|| a[2].total_cmp(&b[2]))
            });
            npts.dedup();
            if npts.len() < 3 {
                continue;
            }
            let local = convex_hull_impl(&npts, false);
            let pv = points[v];
            let q = [pv[0] as f32, pv[1] as f32, pv[2] as f32];
            if !local.contains_point(q, tol) {
                continue;
            }
            // Only vertices whose entire link ring lies in one plane are
            // removed: the replacement triangles then lie in that same facet
            // plane, so the geometric hull surface is unchanged. Vertices on
            // creases between different planes are kept.
            let mut star_normal = [0.0f64; 3];
            for &fi in &incident {
                let f = faces[fi];
                let n = cross(sub(points[f.b], points[f.a]), sub(points[f.c], points[f.a]));
                for k in 0..3 {
                    star_normal[k] += n[k];
                }
            }
            let nlen = norm2(star_normal).sqrt();
            if !nlen.is_finite() || nlen <= 1.0e-30 {
                continue;
            }
            let unit = [
                star_normal[0] / nlen,
                star_normal[1] / nlen,
                star_normal[2] / nlen,
            ];
            let plane_tol = scale * 1.0e-5;
            if !cycle
                .iter()
                .all(|&idx| dot(sub(points[idx], pv), unit).abs() <= plane_tol)
            {
                continue;
            }
            let fill = triangulate_link(&cycle, points, star_normal, scale);
            if fill.is_empty() {
                continue;
            }
            // Replace the star of `v` with the retriangulated link cycle; the
            // fill keeps the boundary edges in the same direction, so the new
            // faces stay oppositely oriented to their outside neighbours.
            let mut is_incident = vec![false; faces.len()];
            for &fi in &incident {
                is_incident[fi] = true;
            }
            let mut keep: Vec<Face> = faces
                .into_iter()
                .enumerate()
                .filter(|(fi, _)| !is_incident[*fi])
                .map(|(_, f)| f)
                .collect();
            keep.extend(fill);
            faces = keep;
            changed = true;
        }
        if !changed {
            break;
        }
    }
    faces
}

/// Core convex hull construction. When `cleanup` is true, redundant coplanar
/// vertices are removed from the jittered hull; local containment checks call
/// this with `cleanup = false` to avoid recursion.
fn convex_hull_impl(points: &[[f64; 3]], cleanup: bool) -> ConvexHull {
    let n = points.len();
    if n == 0 {
        return ConvexHull {
            vertices: Vec::new(),
            triangles: Vec::new(),
        };
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in points {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    let extent = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let scale = extent[0].max(extent[1]).max(extent[2]).max(1.0e-30);
    let eps_len = scale * 1.0e-9;
    let eps_len2 = eps_len * eps_len;

    if n < 4 {
        // Flat fallback handles 1-3 points too.
        let drop_axis = if extent[0] <= extent[1] && extent[0] <= extent[2] {
            0
        } else if extent[1] <= extent[2] {
            1
        } else {
            2
        };
        return planar_hull(points, drop_axis);
    }

    // 1. Initial simplex: farthest pair, farthest from line, farthest from plane.
    let i0 = 0usize;
    let mut i1 = 1usize;
    let mut best = -1.0f64;
    for (i, &p) in points.iter().enumerate() {
        let d2 = norm2(sub(p, points[i0]));
        if d2 > best {
            best = d2;
            i1 = i;
        }
    }
    if best <= eps_len2 {
        return planar_hull(points, 0);
    }
    let line = sub(points[i1], points[i0]);
    let line_len2 = norm2(line);
    let mut i2 = usize::MAX;
    let mut best = 0.0f64;
    for (i, &p) in points.iter().enumerate() {
        let c = cross(line, sub(p, points[i0]));
        let d2 = norm2(c) / line_len2;
        if d2 > best {
            best = d2;
            i2 = i;
        }
    }
    if i2 == usize::MAX || best <= eps_len2 {
        // All points are collinear: pick the two extremes along the line.
        let dir = {
            let len = line_len2.sqrt();
            [line[0] / len, line[1] / len, line[2] / len]
        };
        let mut lo = 0usize;
        let mut hi = 0usize;
        let mut lo_t = f64::INFINITY;
        let mut hi_t = f64::NEG_INFINITY;
        for (i, &p) in points.iter().enumerate() {
            let t = dot(sub(p, points[0]), dir);
            if t < lo_t {
                lo_t = t;
                lo = i;
            }
            if t > hi_t {
                hi_t = t;
                hi = i;
            }
        }
        return ConvexHull {
            vertices: if lo == hi {
                vec![points[lo].map(|v| v as f32)]
            } else {
                vec![points[lo].map(|v| v as f32), points[hi].map(|v| v as f32)]
            },
            triangles: Vec::new(),
        };
    }
    let mut i3 = usize::MAX;
    let mut best = 0.0f64;
    for (i, &p) in points.iter().enumerate() {
        let vol = orient(points[i0], points[i1], points[i2], p).abs();
        if vol > best {
            best = vol;
            i3 = i;
        }
    }
    let base_area = norm2(cross(
        sub(points[i1], points[i0]),
        sub(points[i2], points[i0]),
    ))
    .sqrt();
    if i3 == usize::MAX || best / base_area <= eps_len {
        let drop_axis = if extent[0] <= extent[1] && extent[0] <= extent[2] {
            0
        } else if extent[1] <= extent[2] {
            1
        } else {
            2
        };
        return planar_hull(points, drop_axis);
    }

    // Exact coplanarity is common in modeling meshes (flat caps, boxes, grid
    // faces) and makes the visible region of a point degenerate. All
    // incremental predicates therefore run on deterministically jittered
    // coordinates in general position; vertices are reported on the original
    // points and redundant coplanar vertices are dropped afterwards.
    let jitter_scale = scale * 1.0e-7;
    let work: Vec<[f64; 3]> = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let j = jitter3(i);
            [
                p[0] + j[0] * jitter_scale,
                p[1] + j[1] * jitter_scale,
                p[2] + j[2] * jitter_scale,
            ]
        })
        .collect();

    // 2. Initial tetrahedron with outward faces (interior point on negative side).
    let interior = [
        (work[i0][0] + work[i1][0] + work[i2][0] + work[i3][0]) * 0.25,
        (work[i0][1] + work[i1][1] + work[i2][1] + work[i3][1]) * 0.25,
        (work[i0][2] + work[i1][2] + work[i2][2] + work[i3][2]) * 0.25,
    ];
    let mut faces: Vec<Face> = Vec::new();
    for (a, b, c) in [(i0, i1, i2), (i0, i3, i1), (i0, i2, i3), (i1, i3, i2)] {
        let (mut x, mut y) = (a, b);
        if orient(work[x], work[y], work[c], interior) > 0.0 {
            std::mem::swap(&mut x, &mut y);
        }
        faces.push(Face { a: x, b: y, c });
    }

    // 3. Incremental insertion of every remaining point. Visibility uses the
    // exact sign (the jittered points are in general position, so there is no
    // tolerance band that could split the visible patch).
    for (pi, &p) in work.iter().enumerate() {
        if pi == i0 || pi == i1 || pi == i2 || pi == i3 {
            continue;
        }
        let mut visible = vec![false; faces.len()];
        let mut any_visible = false;
        for (fi, f) in faces.iter().enumerate() {
            if orient(work[f.a], work[f.b], work[f.c], p) > 0.0 {
                visible[fi] = true;
                any_visible = true;
            }
        }
        if !any_visible {
            continue;
        }
        // Boundary of the visible patch: directed edges of visible faces whose
        // opposite edge is not also part of a visible face cancel out.
        let mut horizon: std::collections::BTreeMap<(usize, usize), ()> =
            std::collections::BTreeMap::new();
        for (fi, f) in faces.iter().enumerate() {
            if !visible[fi] {
                continue;
            }
            for (u, v) in f.edges() {
                if horizon.remove(&(v, u)).is_none() {
                    horizon.insert((u, v), ());
                }
            }
        }
        // New faces inherit the boundary orientation of the visible patch, so
        // shared horizon edges remain oppositely directed in neighbouring
        // triangles and the hull stays a closed oriented manifold.
        let mut kept: Vec<Face> = faces
            .into_iter()
            .zip(visible.iter())
            .filter(|(_, is_visible)| !**is_visible)
            .map(|(f, _)| f)
            .collect();
        kept.extend(horizon.keys().map(|&(u, v)| Face { a: u, b: v, c: pi }));
        faces = kept;
    }

    // 3b. Drop redundant coplanar vertices (interior of flat facets, points
    // along straight edges) so flat features stay low-poly.
    let faces = if cleanup {
        remove_redundant_vertices(faces, points, scale)
    } else {
        faces
    };

    // 4. Compact used vertices (sorted ascending => lexicographic order).
    let mut used = vec![false; n];
    for f in &faces {
        used[f.a] = true;
        used[f.b] = true;
        used[f.c] = true;
    }
    let mut remap = vec![u32::MAX; n];
    let mut vertices = Vec::new();
    for (i, &u) in used.iter().enumerate() {
        if u {
            remap[i] = vertices.len() as u32;
            vertices.push([
                points[i][0] as f32,
                points[i][1] as f32,
                points[i][2] as f32,
            ]);
        }
    }
    let mut triangles = Vec::with_capacity(faces.len());
    for f in &faces {
        triangles.push([remap[f.a], remap[f.b], remap[f.c]]);
    }
    triangles.sort_unstable();
    triangles.dedup();

    ConvexHull {
        vertices,
        triangles,
    }
}

/// Computes the deterministic convex hull of sorted, deduplicated f64 points.
fn convex_hull_f64(points: &[[f64; 3]]) -> ConvexHull {
    convex_hull_impl(points, true)
}

/// Farthest-point sampling of hull vertices, returning at most `max_vertices`.
fn decimate_vertices(vertices: &[[f32; 3]], max_vertices: usize) -> Vec<[f32; 3]> {
    if max_vertices == 0 || vertices.is_empty() {
        return Vec::new();
    }
    if vertices.len() <= max_vertices {
        return vertices.to_vec();
    }
    let n = vertices.len();
    let mut selected: Vec<usize> = Vec::with_capacity(max_vertices);
    // Seed with the lexicographically smallest vertex (vertices are sorted).
    selected.push(0);
    let mut min_dist2 = vec![f32::INFINITY; n];
    for (i, &v) in vertices.iter().enumerate() {
        let d = Vec3::from_array(v) - Vec3::from_array(vertices[0]);
        min_dist2[i] = d.length_squared();
    }
    min_dist2[0] = -1.0;
    while selected.len() < max_vertices {
        let mut best_idx = usize::MAX;
        let mut best_d = -1.0f32;
        for (i, &d) in min_dist2.iter().enumerate() {
            if d > best_d {
                best_d = d;
                best_idx = i;
            }
        }
        if best_idx == usize::MAX || best_d <= 0.0 {
            break;
        }
        selected.push(best_idx);
        let picked = Vec3::from_array(vertices[best_idx]);
        min_dist2[best_idx] = -1.0;
        for (i, &v) in vertices.iter().enumerate() {
            if min_dist2[i] < 0.0 {
                continue;
            }
            let d2 = (Vec3::from_array(v) - picked).length_squared();
            if d2 < min_dist2[i] {
                min_dist2[i] = d2;
            }
        }
    }
    selected.sort_unstable();
    selected.into_iter().map(|i| vertices[i]).collect()
}

/// Generates colliders for a finalized mesh.
///
/// The AABB is exact, the convex hull encloses every unique LOD0 vertex, and
/// `simplified_vertices` is a deterministic decimated subset of hull vertices
/// capped at `max_simplified_vertices`.
pub fn generate_colliders(mesh: &Mesh, max_simplified_vertices: usize) -> Result<Colliders> {
    let bounds = mesh
        .bounds()
        .ok_or_else(|| ForgeError::Mesh("cannot build colliders for an empty mesh".to_string()))?;
    let aabb = AabbCollider {
        min: bounds.min.to_array(),
        max: bounds.max.to_array(),
    };

    // Unique positions converted exactly to f64, sorted lexicographically.
    let mut points: Vec<[f64; 3]> = Vec::new();
    for sm in &mesh.submeshes {
        for p in &sm.positions {
            let mut arr = [0.0f64; 3];
            for k in 0..3 {
                let v = if p[k] == 0.0 { 0.0 } else { p[k] };
                arr[k] = f64::from(v);
            }
            points.push(arr);
        }
    }
    points.sort_by(|a, b| {
        a[0].total_cmp(&b[0])
            .then_with(|| a[1].total_cmp(&b[1]))
            .then_with(|| a[2].total_cmp(&b[2]))
    });
    points.dedup();
    if points.is_empty() {
        return Err(ForgeError::Mesh(
            "cannot build colliders for a mesh without vertices".to_string(),
        ));
    }

    let convex_hull = convex_hull_f64(&points);
    if convex_hull.vertices.is_empty() {
        return Err(ForgeError::Mesh(
            "convex hull generation produced no vertices".to_string(),
        ));
    }
    let simplified_vertices = decimate_vertices(&convex_hull.vertices, max_simplified_vertices);

    Ok(Colliders {
        aabb,
        convex_hull,
        simplified_vertices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hull_of(points: &[[f32; 3]]) -> ConvexHull {
        let mut pts: Vec<[f64; 3]> = points
            .iter()
            .map(|p| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])])
            .collect();
        pts.sort_by(|a, b| {
            a[0].total_cmp(&b[0])
                .then_with(|| a[1].total_cmp(&b[1]))
                .then_with(|| a[2].total_cmp(&b[2]))
        });
        pts.dedup();
        convex_hull_f64(&pts)
    }

    fn signed_volume(h: &ConvexHull) -> f64 {
        let mut v = 0.0f64;
        for t in &h.triangles {
            let a = h.vertices[t[0] as usize].map(f64::from);
            let b = h.vertices[t[1] as usize].map(f64::from);
            let c = h.vertices[t[2] as usize].map(f64::from);
            v += dot(a, cross(b, c)) / 6.0;
        }
        v
    }

    fn assert_hull_valid(h: &ConvexHull) {
        for t in &h.triangles {
            assert!(t.iter().all(|&i| (i as usize) < h.vertices.len()));
            assert!(t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
        }
        for v in &h.vertices {
            assert!(h.contains_point(*v, 1e-4), "hull vertex {v:?} not in hull");
        }
    }

    #[test]
    fn cube_hull_has_eight_vertices_and_twelve_triangles() {
        let mut pts = Vec::new();
        for x in [-1.0f32, 1.0] {
            for y in [-1.0f32, 1.0] {
                for z in [-1.0f32, 1.0] {
                    pts.push([x, y, z]);
                }
            }
        }
        // Add interior and face-interior points that must not become vertices.
        pts.push([0.0, 0.0, 0.0]);
        pts.push([1.0, 0.0, 0.0]);
        pts.push([0.2, 1.0, -0.3]);
        let h = hull_of(&pts);
        assert_eq!(h.vertices.len(), 8);
        assert_eq!(h.triangles.len(), 12);
        assert!((signed_volume(&h) - 8.0).abs() < 1e-4);
        assert_hull_valid(&h);
        for p in &pts {
            assert!(h.contains_point(*p, 1e-4), "point {p:?} outside hull");
        }
    }

    #[test]
    fn random_cloud_hull_contains_all_points_and_is_deterministic() {
        // Deterministic LCG point cloud.
        let mut state = 0x1234_5678u32;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0
        };
        let mut pts = Vec::new();
        for _ in 0..400 {
            pts.push([next(), next(), next()]);
        }
        let a = hull_of(&pts);
        let b = hull_of(&pts);
        assert_eq!(a.vertices, b.vertices);
        assert_eq!(a.triangles, b.triangles);
        assert!(a.vertices.len() >= 8);
        assert!(signed_volume(&a) > 0.0);
        assert_hull_valid(&a);
        for p in &pts {
            assert!(a.contains_point(*p, 1e-4), "point {p:?} outside hull");
        }
        // Hull is closed: every directed edge has an opposite twin.
        let mut edges = std::collections::BTreeSet::new();
        for t in &a.triangles {
            for k in 0..3 {
                let e = (t[k], t[(k + 1) % 3]);
                assert!(edges.insert(e), "duplicate directed edge {e:?}");
            }
        }
        for &(u, v) in &edges {
            assert!(edges.contains(&(v, u)), "open edge {u}-{v}");
        }
    }

    #[test]
    fn coplanar_and_collinear_point_sets_fall_back_gracefully() {
        let square = [
            [0.0f32, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.5, 0.5, 0.0],
        ];
        let h = hull_of(&square);
        assert_eq!(h.vertices.len(), 4);
        assert_eq!(h.triangles.len(), 4);
        for p in &square {
            assert!(h.contains_point(*p, 1e-5));
        }
        let line = [
            [0.0f32, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [0.5, 0.0, 0.0],
        ];
        let h = hull_of(&line);
        assert_eq!(h.vertices.len(), 2);
        assert!(h.triangles.is_empty());
        let single = hull_of(&[[1.0, 2.0, 3.0]]);
        assert_eq!(single.vertices.len(), 1);
        assert!(hull_of(&[]).vertices.is_empty());
    }

    #[test]
    fn decimation_caps_vertices_and_keeps_a_subset() {
        let verts: Vec<[f32; 3]> = (0..100)
            .map(|i| {
                let a = i as f32 * 0.1;
                [a.cos(), (a * 1.7).sin(), (a * 0.3).cos()]
            })
            .collect();
        let picked = decimate_vertices(&verts, 16);
        assert_eq!(picked.len(), 16);
        for p in &picked {
            assert!(verts.contains(p));
        }
        // Determinism and passthrough.
        assert_eq!(picked, decimate_vertices(&verts, 16));
        assert_eq!(decimate_vertices(&verts[..5], 16), verts[..5].to_vec());
        assert!(decimate_vertices(&verts, 0).is_empty());
    }
}

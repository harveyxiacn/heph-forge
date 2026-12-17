//! Signed-distance-field expressions, deterministic grid sampling and
//! Marching Cubes isosurface extraction.

use crate::error::{ForgeError, Result};
use crate::math::{Aabb, Mat4, Vec3};
use crate::mesh::RawMesh;
use crate::recipe::{Node, SdfSampling};
use std::collections::HashMap;

/// Default number of voxels along the longest axis when `resolution` is omitted.
pub const DEFAULT_SDF_RESOLUTION: u32 = 40;
/// Safety cap on the number of SDF grid samples (keeps worst-case memory bounded).
pub const MAX_SDF_SAMPLES: usize = 8_000_000;
/// Maximum samples along a single grid axis.
const MAX_GRID_AXIS: usize = 1024;

/// A primitive signed distance function in local space.
#[derive(Clone, Debug)]
pub(crate) enum PrimitiveSdf {
    Box {
        half: Vec3,
    },
    Sphere {
        radius: f32,
    },
    Cylinder {
        radius: f32,
        half_height: f32,
    },
    Cone {
        radius: f32,
        half_height: f32,
    },
    Torus {
        major: f32,
        minor: f32,
    },
    Arch {
        radius: f32,
        spring: f32,
        height: f32,
        half_depth: f32,
    },
}

impl PrimitiveSdf {
    fn eval(&self, p: Vec3) -> f32 {
        match *self {
            Self::Box { half } => {
                let q = p.abs() - half;
                q.max(Vec3::ZERO).length() + q.x.max(q.y).max(q.z).min(0.0)
            }
            Self::Sphere { radius } => p.length() - radius,
            Self::Cylinder {
                radius,
                half_height,
            } => {
                let radial = (p.x * p.x + p.z * p.z).sqrt() - radius;
                let axial = p.y.abs() - half_height;
                let ox = radial.max(0.0);
                let oy = axial.max(0.0);
                (ox * ox + oy * oy).sqrt() + radial.max(axial).min(0.0)
            }
            Self::Cone {
                radius,
                half_height,
            } => {
                // Exact capped-cone SDF (base radius `radius` at y = -half_height,
                // apex at y = +half_height).
                let qx = (p.x * p.x + p.z * p.z).sqrt();
                let qy = p.y;
                let (k1x, k1y) = (0.0f32, half_height);
                let (k2x, k2y) = (-radius, 2.0 * half_height);
                let cax = qx - qx.min(if qy < 0.0 { radius } else { 0.0 });
                let cay = qy.abs() - half_height;
                let denom = k2x * k2x + k2y * k2y;
                let t = (((k1x - qx) * k2x + (k1y - qy) * k2y) / denom).clamp(0.0, 1.0);
                let cbx = qx - k1x + k2x * t;
                let cby = qy - k1y + k2y * t;
                let sign = if cbx < 0.0 && cay < 0.0 { -1.0 } else { 1.0 };
                let d_ca = cax * cax + cay * cay;
                let d_cb = cbx * cbx + cby * cby;
                sign * d_ca.min(d_cb).sqrt()
            }
            Self::Torus { major, minor } => {
                let ring = (p.x * p.x + p.z * p.z).sqrt() - major;
                (ring * ring + p.y * p.y).sqrt() - minor
            }
            Self::Arch {
                radius,
                spring,
                height,
                half_depth,
            } => {
                // 2D profile: rectangle [-r, r] x [0, height] intersected with
                // (half-plane y <= spring) union disk(centre (0, spring), r).
                let qx = p.x.abs() - radius;
                let qy = (p.y - height * 0.5).abs() - height * 0.5;
                let d_rect =
                    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0);
                let dy = p.y - spring;
                let d_half = dy;
                let d_disk = (p.x * p.x + dy * dy).sqrt() - radius;
                let d_dome = d_half.min(d_disk);
                let d2 = d_rect.max(d_dome);
                // Extrude the 2D profile along Z.
                let dz = p.z.abs() - half_depth;
                let ox = d2.max(0.0);
                let oz = dz.max(0.0);
                (ox * ox + oz * oz).sqrt() + d2.max(dz).min(0.0)
            }
        }
    }
}

/// A compiled implicit-surface expression tree.
#[derive(Clone, Debug)]
pub(crate) enum SdfExpr {
    Primitive(PrimitiveSdf),
    Transform {
        inverse: Mat4,
        scale: f32,
        child: Box<SdfExpr>,
    },
    Array {
        copies: Vec<(Mat4, f32)>,
        child: Box<SdfExpr>,
    },
    Union(Vec<SdfExpr>),
    Subtract {
        base: Box<SdfExpr>,
        cutters: Vec<SdfExpr>,
    },
    Intersect(Vec<SdfExpr>),
    SmoothUnion {
        children: Vec<SdfExpr>,
        smoothing: f32,
    },
}

#[inline]
fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b * (1.0 - h) + a * h - k * h * (1.0 - h)
}

impl SdfExpr {
    /// Evaluates the signed distance at world-space point `p`.
    /// Negative values are inside the solid.
    pub fn eval(&self, p: Vec3) -> f32 {
        match self {
            Self::Primitive(prim) => prim.eval(p),
            Self::Transform {
                inverse,
                scale,
                child,
            } => child.eval(inverse.transform_point(p)) * *scale,
            Self::Array { copies, child } => {
                let mut best = f32::INFINITY;
                for (inverse, scale) in copies {
                    let d = child.eval(inverse.transform_point(p)) * *scale;
                    if d < best {
                        best = d;
                    }
                }
                best
            }
            Self::Union(children) => {
                let mut best = f32::INFINITY;
                for c in children {
                    let d = c.eval(p);
                    if d < best {
                        best = d;
                    }
                }
                best
            }
            Self::Subtract { base, cutters } => {
                let mut d = base.eval(p);
                for cutter in cutters {
                    d = d.max(-cutter.eval(p));
                }
                d
            }
            Self::Intersect(children) => {
                let mut best = f32::NEG_INFINITY;
                for c in children {
                    let d = c.eval(p);
                    if d > best {
                        best = d;
                    }
                }
                best
            }
            Self::SmoothUnion {
                children,
                smoothing,
            } => {
                let mut iter = children.iter();
                let mut acc = match iter.next() {
                    Some(first) => first.eval(p),
                    None => return f32::INFINITY,
                };
                for c in iter {
                    acc = smooth_min(acc, c.eval(p), *smoothing);
                }
                acc
            }
        }
    }
}

fn primitive_bounds(prim: &PrimitiveSdf) -> Aabb {
    match *prim {
        PrimitiveSdf::Box { half } => Aabb::from_center_half(Vec3::ZERO, half),
        PrimitiveSdf::Sphere { radius } => Aabb::from_center_half(Vec3::ZERO, Vec3::splat(radius)),
        PrimitiveSdf::Cylinder {
            radius,
            half_height,
        }
        | PrimitiveSdf::Cone {
            radius,
            half_height,
        } => Aabb::from_center_half(Vec3::ZERO, Vec3::new(radius, half_height, radius)),
        PrimitiveSdf::Torus { major, minor } => {
            Aabb::from_center_half(Vec3::ZERO, Vec3::new(major + minor, minor, major + minor))
        }
        PrimitiveSdf::Arch {
            radius,
            height,
            half_depth,
            ..
        } => Aabb {
            min: Vec3::new(-radius, 0.0, -half_depth),
            max: Vec3::new(radius, height, half_depth),
        },
    }
}

fn primitive_expr(prim: PrimitiveSdf) -> (SdfExpr, Aabb) {
    let bounds = primitive_bounds(&prim);
    (SdfExpr::Primitive(prim), bounds)
}

fn union_bounds(bounds: &[Aabb]) -> Option<Aabb> {
    let mut iter = bounds.iter();
    let mut acc = *iter.next()?;
    for b in iter {
        acc = acc.union(b);
    }
    Some(acc)
}

/// Compiles any modeling node into an SDF expression plus conservative
/// world-space bounds. Materials and tessellation parameters are ignored.
pub(crate) fn compile_sdf(node: &Node) -> Result<(SdfExpr, Aabb)> {
    match node {
        Node::Box { size, .. } => Ok(primitive_expr(PrimitiveSdf::Box {
            half: Vec3::new(size[0] * 0.5, size[1] * 0.5, size[2] * 0.5),
        })),
        Node::Sphere { radius, .. } => Ok(primitive_expr(PrimitiveSdf::Sphere { radius: *radius })),
        Node::Cylinder { radius, height, .. } => Ok(primitive_expr(PrimitiveSdf::Cylinder {
            radius: *radius,
            half_height: *height * 0.5,
        })),
        Node::Cone { radius, height, .. } => Ok(primitive_expr(PrimitiveSdf::Cone {
            radius: *radius,
            half_height: *height * 0.5,
        })),
        Node::Torus { radius, tube, .. } => Ok(primitive_expr(PrimitiveSdf::Torus {
            major: *radius,
            minor: *tube,
        })),
        Node::Arch {
            width,
            height,
            depth,
            ..
        } => {
            let radius = width * 0.5;
            Ok(primitive_expr(PrimitiveSdf::Arch {
                radius,
                spring: height - radius,
                height: *height,
                half_depth: depth * 0.5,
            }))
        }
        Node::Transform {
            translation,
            rotation,
            scale,
            child,
        } => {
            let s = scale.to_array();
            let m = Mat4::from_trs(
                Vec3::from_array(*translation),
                Vec3::from_array(*rotation),
                Vec3::from_array(s),
            );
            let inverse = m
                .inverse_affine()
                .ok_or_else(|| ForgeError::Sdf("singular transform in SDF tree".to_string()))?;
            let factor = s[0].abs().min(s[1].abs()).min(s[2].abs());
            let (child_expr, child_bounds) = compile_sdf(child)?;
            Ok((
                SdfExpr::Transform {
                    inverse,
                    scale: factor,
                    child: Box::new(child_expr),
                },
                child_bounds.transformed(&m),
            ))
        }
        Node::Array {
            count,
            offset,
            rotation_step,
            child,
        } => {
            let (child_expr, child_bounds) = compile_sdf(child)?;
            let offset = Vec3::from_array(*offset);
            let rot = Vec3::from_array(*rotation_step);
            let mut copies = Vec::with_capacity(*count as usize);
            let mut bounds: Option<Aabb> = None;
            for i in 0..*count {
                let fi = i as f32;
                let m = Mat4::from_translation(offset * fi).mul(&Mat4::from_euler_deg(rot * fi));
                let inverse = m.inverse_affine().ok_or_else(|| {
                    ForgeError::Sdf("singular array transform in SDF tree".to_string())
                })?;
                copies.push((inverse, 1.0));
                let b = child_bounds.transformed(&m);
                bounds = Some(match bounds {
                    None => b,
                    Some(acc) => acc.union(&b),
                });
            }
            let bounds = bounds.ok_or_else(|| ForgeError::Sdf("empty array".to_string()))?;
            Ok((
                SdfExpr::Array {
                    copies,
                    child: Box::new(child_expr),
                },
                bounds,
            ))
        }
        Node::Mirror { axis, child } => {
            let (child_expr, child_bounds) = compile_sdf(child)?;
            let m = Mat4::mirror(*axis);
            Ok((
                SdfExpr::Transform {
                    inverse: m,
                    scale: 1.0,
                    child: Box::new(child_expr),
                },
                child_bounds.transformed(&m),
            ))
        }
        Node::Group { children } => {
            let mut exprs = Vec::with_capacity(children.len());
            let mut bounds = Vec::with_capacity(children.len());
            for c in children {
                let (e, b) = compile_sdf(c)?;
                exprs.push(e);
                bounds.push(b);
            }
            let b = union_bounds(&bounds)
                .ok_or_else(|| ForgeError::Sdf("empty group in SDF tree".to_string()))?;
            Ok((SdfExpr::Union(exprs), b))
        }
        Node::SdfUnion { children, .. } => {
            let mut exprs = Vec::with_capacity(children.len());
            let mut bounds = Vec::with_capacity(children.len());
            for c in children {
                let (e, b) = compile_sdf(c)?;
                exprs.push(e);
                bounds.push(b);
            }
            let b = union_bounds(&bounds)
                .ok_or_else(|| ForgeError::Sdf("sdfUnion requires children".to_string()))?;
            Ok((SdfExpr::Union(exprs), b))
        }
        Node::SdfSubtract { children, .. } => {
            let mut compiled = Vec::with_capacity(children.len());
            for c in children {
                compiled.push(compile_sdf(c)?);
            }
            let mut iter = compiled.into_iter();
            let (base, base_bounds) = iter
                .next()
                .ok_or_else(|| ForgeError::Sdf("sdfSubtract requires a base child".to_string()))?;
            let mut cutters = Vec::new();
            for (e, _) in iter {
                cutters.push(e);
            }
            Ok((
                SdfExpr::Subtract {
                    base: Box::new(base),
                    cutters,
                },
                base_bounds,
            ))
        }
        Node::SdfIntersect { children, .. } => {
            let mut exprs = Vec::with_capacity(children.len());
            let mut bounds: Option<Aabb> = None;
            for c in children {
                let (e, b) = compile_sdf(c)?;
                exprs.push(e);
                bounds = Some(match bounds {
                    None => b,
                    Some(acc) => acc.intersection(&b).ok_or_else(|| {
                        ForgeError::Sdf(
                            "sdfIntersect children have disjoint bounds; result is empty"
                                .to_string(),
                        )
                    })?,
                });
            }
            let b = bounds
                .ok_or_else(|| ForgeError::Sdf("sdfIntersect requires children".to_string()))?;
            Ok((SdfExpr::Intersect(exprs), b))
        }
        Node::SdfSmoothUnion {
            children,
            smoothing,
            ..
        } => {
            let mut exprs = Vec::with_capacity(children.len());
            let mut bounds = Vec::with_capacity(children.len());
            for c in children {
                let (e, b) = compile_sdf(c)?;
                exprs.push(e);
                bounds.push(b);
            }
            let b = union_bounds(&bounds)
                .ok_or_else(|| ForgeError::Sdf("sdfSmoothUnion requires children".to_string()))?;
            // Each smooth-min step can bulge outward by at most k/4; expand
            // generously so the sampled grid always encloses the surface.
            let bulge = *smoothing * 0.5 * children.len() as f32;
            Ok((
                SdfExpr::SmoothUnion {
                    children: exprs,
                    smoothing: *smoothing,
                },
                b.expand(bulge),
            ))
        }
    }
}

/// A regular scalar grid of sampled SDF values.
#[derive(Debug)]
pub(crate) struct SdfGrid {
    pub origin: Vec3,
    pub step: f32,
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    /// Values in `x + nx * (y + ny * z)` order.
    pub values: Vec<f32>,
}

impl SdfGrid {
    #[inline]
    fn value(&self, x: usize, y: usize, z: usize) -> f32 {
        self.values[x + self.nx * (y + self.ny * z)]
    }

    #[inline]
    fn node_index(&self, x: usize, y: usize, z: usize) -> u32 {
        (x + self.nx * (y + self.ny * z)) as u32
    }

    #[inline]
    fn node_position(&self, x: usize, y: usize, z: usize) -> Vec3 {
        self.origin
            + Vec3::new(
                x as f32 * self.step,
                y as f32 * self.step,
                z as f32 * self.step,
            )
    }
}

/// Computes grid bounds and step size, samples the SDF and validates that the
/// surface is fully enclosed by the grid.
pub(crate) fn sample_sdf(
    expr: &SdfExpr,
    auto_bounds: Aabb,
    sampling: SdfSampling,
) -> Result<SdfGrid> {
    let base = match sampling.bounds {
        Some(b) => Aabb::new(Vec3::from_array(b.min), Vec3::from_array(b.max)),
        None => auto_bounds,
    };
    if !base.is_valid() {
        return Err(ForgeError::Sdf("invalid SDF bounds".to_string()));
    }
    let extent = base.extent();
    let longest = extent.max_component();
    if !(longest.is_finite() && longest > 0.0) {
        return Err(ForgeError::Sdf("SDF bounds have zero volume".to_string()));
    }

    let step = match sampling.voxel_size {
        Some(v) => v,
        None => {
            let res = sampling.resolution.unwrap_or(DEFAULT_SDF_RESOLUTION).max(1) as f32;
            longest / res
        }
    };
    if !(step.is_finite() && step > 0.0) {
        return Err(ForgeError::Sdf("invalid SDF voxel size".to_string()));
    }
    // Two voxels of margin on every side keep the surface away from the boundary.
    let margin = 2.0 * step;
    let origin = base.min - Vec3::splat(margin);
    let padded_max = base.max + Vec3::splat(margin);
    let span = padded_max - origin;

    let dims_f = [
        (f64::from(span.x) / f64::from(step)).ceil(),
        (f64::from(span.y) / f64::from(step)).ceil(),
        (f64::from(span.z) / f64::from(step)).ceil(),
    ];
    let mut dims = [0usize; 3];
    for (d, df) in dims.iter_mut().zip(dims_f) {
        if !df.is_finite() || df < 0.0 || df + 1.0 > MAX_GRID_AXIS as f64 {
            return Err(ForgeError::Sdf(format!(
                "SDF grid resolution is too large (axis cells {df} > {})",
                MAX_GRID_AXIS - 1
            )));
        }
        *d = df as usize + 1;
    }
    let [nx, ny, nz] = dims;
    let total = nx
        .checked_mul(ny)
        .and_then(|v| v.checked_mul(nz))
        .ok_or_else(|| ForgeError::Sdf("SDF grid size overflow".to_string()))?;
    if total > MAX_SDF_SAMPLES {
        return Err(ForgeError::Sdf(format!(
            "SDF grid has {total} samples, exceeding the limit of {MAX_SDF_SAMPLES}; increase voxelSize or lower resolution"
        )));
    }

    let mut values = Vec::with_capacity(total);
    let mut boundary_min = f32::INFINITY;
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let p = origin + Vec3::new(i as f32 * step, j as f32 * step, k as f32 * step);
                let d = expr.eval(p);
                if !d.is_finite() {
                    return Err(ForgeError::Sdf(
                        "SDF evaluation produced a non-finite value".to_string(),
                    ));
                }
                let on_boundary =
                    i == 0 || j == 0 || k == 0 || i == nx - 1 || j == ny - 1 || k == nz - 1;
                if on_boundary && d < boundary_min {
                    boundary_min = d;
                }
                values.push(d);
            }
        }
    }
    if boundary_min < -1.0e-4 {
        return Err(ForgeError::Sdf(
            "implicit surface is clipped by the sampling bounds; expand `bounds` or the primitive extents"
                .to_string(),
        ));
    }

    Ok(SdfGrid {
        origin,
        step,
        nx,
        ny,
        nz,
        values,
    })
}

/// Cube corner offsets (x, y, z) in units of one voxel.
const CORNERS: [(usize, usize, usize); 8] = [
    (0, 0, 0),
    (1, 0, 0),
    (1, 1, 0),
    (0, 1, 0),
    (0, 0, 1),
    (1, 0, 1),
    (1, 1, 1),
    (0, 1, 1),
];

/// The 12 cube edges as pairs of cube corner indices.
const CUBE_EDGES: [(usize, usize); 12] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 0),
    (4, 5),
    (5, 6),
    (6, 7),
    (7, 4),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

/// The 6 cube faces, each with its 4 corners in counter-clockwise order when
/// viewed from outside the cube (outward normal via the right-hand rule).
const CUBE_FACES: [[usize; 4]; 6] = [
    [0, 3, 2, 1], // z = 0, normal -Z
    [4, 5, 6, 7], // z = 1, normal +Z
    [0, 1, 5, 4], // y = 0, normal -Y
    [3, 7, 6, 2], // y = 1, normal +Y
    [0, 4, 7, 3], // x = 0, normal -X
    [1, 2, 6, 5], // x = 1, normal +X
];

/// Lookup table `EDGE_LUT[a][b]` -> cube edge index for adjacent corners.
const fn make_edge_lut() -> [[u8; 8]; 8] {
    let mut table = [[u8::MAX; 8]; 8];
    let mut e = 0;
    while e < 12 {
        let (a, b) = CUBE_EDGES[e];
        table[a][b] = e as u8;
        table[b][a] = e as u8;
        e += 1;
    }
    table
}
const EDGE_LUT: [[u8; 8]; 8] = make_edge_lut();

/// Extracts the zero isosurface from `grid` as an indexed triangle mesh.
///
/// This is a Marching Cubes polygonizer: every cube with mixed signs is
/// intersected with the surface on each of its six faces (linear interpolation
/// along cut edges), ambiguous 2-vs-2 faces are resolved consistently through
/// the face-average sign, and the resulting segments are linked into closed
/// loops inside the cube and triangulated as fans. Because the face decisions
/// only depend on shared face samples, adjacent cubes agree and the output is
/// a watertight, deterministic, outward-oriented triangle mesh.
pub(crate) fn marching_cubes(grid: &SdfGrid) -> Result<RawMesh> {
    if grid.nx < 2 || grid.ny < 2 || grid.nz < 2 {
        return Err(ForgeError::Sdf("SDF grid is too small".to_string()));
    }
    let mut positions: Vec<Vec3> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    // Shared vertex per cut grid edge, keyed by the two endpoint node indices.
    let mut edge_vertices: HashMap<(u32, u32), u32> = HashMap::new();

    for k in 0..grid.nz - 1 {
        for j in 0..grid.ny - 1 {
            for i in 0..grid.nx - 1 {
                let mut values = [0.0f32; 8];
                let mut inside = [false; 8];
                let mut inside_count = 0usize;
                for (c, &(dx, dy, dz)) in CORNERS.iter().enumerate() {
                    let v = grid.value(i + dx, j + dy, k + dz);
                    values[c] = v;
                    inside[c] = v < 0.0;
                    if inside[c] {
                        inside_count += 1;
                    }
                }
                if inside_count == 0 || inside_count == 8 {
                    continue;
                }

                // Collect directed surface segments (cube edge ids) per face.
                let mut next: [u8; 12] = [u8::MAX; 12];
                let mut has_segment = false;
                for face in &CUBE_FACES {
                    let fe = [
                        EDGE_LUT[face[0]][face[1]],
                        EDGE_LUT[face[1]][face[2]],
                        EDGE_LUT[face[2]][face[3]],
                        EDGE_LUT[face[3]][face[0]],
                    ];
                    let mut flags = [false; 4];
                    let mut in_count = 0usize;
                    for (m, &c) in face.iter().enumerate() {
                        flags[m] = inside[c];
                        if flags[m] {
                            in_count += 1;
                        }
                    }
                    let mut add_segment = |from: u8, to: u8| -> Result<()> {
                        if from == u8::MAX || to == u8::MAX || from == to {
                            return Err(ForgeError::Sdf(
                                "internal marching cubes face error".to_string(),
                            ));
                        }
                        if next[from as usize] != u8::MAX {
                            return Err(ForgeError::Sdf(
                                "internal marching cubes topology error (duplicate outgoing edge)"
                                    .to_string(),
                            ));
                        }
                        next[from as usize] = to;
                        has_segment = true;
                        Ok(())
                    };
                    match in_count {
                        0 | 4 => {}
                        1 | 3 => {
                            // Locate the unique minority corner.
                            let minority_inside = in_count == 1;
                            let mut k0 = 0usize;
                            for (m, &flag) in flags.iter().enumerate() {
                                if flag == minority_inside {
                                    k0 = m;
                                    break;
                                }
                            }
                            let e_k = fe[k0];
                            let e_prev = fe[(k0 + 3) % 4];
                            if minority_inside {
                                // Boundary of the inside corner, inside on the left.
                                add_segment(e_k, e_prev)?;
                            } else {
                                // Single outside corner: reversed orientation.
                                add_segment(e_prev, e_k)?;
                            }
                        }
                        2 => {
                            let adjacent = (0..4).find(|&m| flags[m] && flags[(m + 1) % 4]);
                            match adjacent {
                                Some(k0) => {
                                    let from = fe[(k0 + 1) % 4];
                                    let to = fe[(k0 + 3) % 4];
                                    add_segment(from, to)?;
                                }
                                None => {
                                    // Ambiguous diagonal case: resolve with the
                                    // average of the four face samples. The rule
                                    // depends only on shared face data, so both
                                    // neighbouring cubes make the same choice.
                                    let sum: f32 = face.iter().map(|&c| values[c]).sum();
                                    let center_inside = sum < 0.0;
                                    for m in 0..4 {
                                        if flags[m] != center_inside {
                                            // `flags[m]` is the isolated minority corner.
                                            if flags[m] {
                                                add_segment(fe[m], fe[(m + 3) % 4])?;
                                            } else {
                                                add_segment(fe[(m + 3) % 4], fe[m])?;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        _ => unreachable!(),
                    }
                }
                if !has_segment {
                    continue;
                }

                // Trace closed loops through the segment graph.
                let mut visited = [false; 12];
                for start in 0..12u8 {
                    if next[start as usize] == u8::MAX || visited[start as usize] {
                        continue;
                    }
                    let mut loop_edges: [u8; 12] = [0; 12];
                    let mut loop_len = 0usize;
                    let mut cur = start;
                    loop {
                        if visited[cur as usize] {
                            if cur == start {
                                break;
                            }
                            return Err(ForgeError::Sdf(
                                "internal marching cubes topology error (open loop)".to_string(),
                            ));
                        }
                        visited[cur as usize] = true;
                        if loop_len >= 12 {
                            return Err(ForgeError::Sdf(
                                "internal marching cubes topology error (loop overflow)"
                                    .to_string(),
                            ));
                        }
                        loop_edges[loop_len] = cur;
                        loop_len += 1;
                        let nxt = next[cur as usize];
                        if nxt == u8::MAX {
                            return Err(ForgeError::Sdf(
                                "internal marching cubes topology error (dangling edge)"
                                    .to_string(),
                            ));
                        }
                        cur = nxt;
                    }

                    // Materialize one vertex per cube edge (deduplicated across cells).
                    let mut loop_vertices = [0u32; 12];
                    for (slot, &edge) in loop_edges[..loop_len].iter().enumerate() {
                        let (ca, cb) = CUBE_EDGES[edge as usize];
                        let (ax, ay, az) = CORNERS[ca];
                        let (bx, by, bz) = CORNERS[cb];
                        let ga = grid.node_index(i + ax, j + ay, k + az);
                        let gb = grid.node_index(i + bx, j + by, k + bz);
                        let key = if ga < gb { (ga, gb) } else { (gb, ga) };
                        let vid = match edge_vertices.get(&key) {
                            Some(&v) => v,
                            None => {
                                let va = values[ca];
                                let vb = values[cb];
                                let denom = va - vb;
                                let t = if denom.abs() > 1.0e-30 {
                                    (va / denom).clamp(0.0, 1.0)
                                } else {
                                    0.5
                                };
                                let pa = grid.node_position(i + ax, j + ay, k + az);
                                let pb = grid.node_position(i + bx, j + by, k + bz);
                                let v = positions.len() as u32;
                                positions.push(pa.lerp(pb, t));
                                edge_vertices.insert(key, v);
                                v
                            }
                        };
                        loop_vertices[slot] = vid;
                    }

                    // Fan-triangulate the loop (already outward oriented).
                    for t in 1..loop_len.saturating_sub(1) {
                        let a = loop_vertices[0];
                        let b = loop_vertices[t];
                        let c = loop_vertices[t + 1];
                        if a != b && b != c && a != c {
                            // Loop orientation runs with the inside on the left;
                            // reversing each fan triangle makes normals face outward.
                            indices.extend_from_slice(&[a, c, b]);
                        }
                    }
                }
            }
        }
    }

    if indices.is_empty() {
        return Err(ForgeError::Sdf(
            "SDF produced no surface triangles; check bounds and primitive overlap".to_string(),
        ));
    }

    Ok(RawMesh::single(0, positions, indices))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Axis;
    use crate::recipe::SdfBounds;
    use std::collections::BTreeMap;

    fn sphere_node(radius: f32) -> Node {
        Node::Sphere {
            radius,
            segments: 24,
            rings: 16,
            material: None,
        }
    }

    fn sample(node: &Node, resolution: Option<u32>, voxel_size: Option<f32>) -> Result<RawMesh> {
        let (expr, bounds) = compile_sdf(node)?;
        let grid = sample_sdf(
            &expr,
            bounds,
            SdfSampling {
                voxel_size,
                resolution,
                bounds: None,
                smoothing: 0.0,
            },
        )?;
        marching_cubes(&grid)
    }

    fn welded_edges(raw: &RawMesh) -> BTreeMap<(u32, u32), usize> {
        let mut edges = BTreeMap::new();
        for sub in &raw.submeshes {
            for tri in sub.indices.as_chunks::<3>().0 {
                for e in 0..3 {
                    let a = tri[e];
                    let b = tri[(e + 1) % 3];
                    if a == b {
                        continue;
                    }
                    let key = if a < b { (a, b) } else { (b, a) };
                    *edges.entry(key).or_default() += 1;
                }
            }
        }
        edges
    }

    fn signed_volume(raw: &RawMesh) -> f64 {
        let mut v = 0.0f64;
        for sub in &raw.submeshes {
            for tri in sub.indices.as_chunks::<3>().0 {
                let a = sub.positions[tri[0] as usize].to_array().map(f64::from);
                let b = sub.positions[tri[1] as usize].to_array().map(f64::from);
                let c = sub.positions[tri[2] as usize].to_array().map(f64::from);
                let cross = [
                    b[1] * c[2] - b[2] * c[1],
                    b[2] * c[0] - b[0] * c[2],
                    b[0] * c[1] - b[1] * c[0],
                ];
                v += (a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2]) / 6.0;
            }
        }
        v
    }

    #[test]
    fn primitive_sdf_signs_and_distances() {
        let s = PrimitiveSdf::Sphere { radius: 1.0 };
        assert!((s.eval(Vec3::ZERO) + 1.0).abs() < 1e-6);
        assert!((s.eval(Vec3::new(2.0, 0.0, 0.0)) - 1.0).abs() < 1e-6);

        let b = PrimitiveSdf::Box {
            half: Vec3::splat(0.5),
        };
        assert!((b.eval(Vec3::ZERO) + 0.5).abs() < 1e-6);
        assert!((b.eval(Vec3::new(1.0, 0.0, 0.0)) - 0.5).abs() < 1e-6);
        let diag = b.eval(Vec3::new(1.0, 1.0, 0.5));
        assert!((diag - 2.0f32.sqrt() * 0.5).abs() < 1e-6);

        let c = PrimitiveSdf::Cone {
            radius: 1.0,
            half_height: 1.0,
        };
        assert!((c.eval(Vec3::ZERO) + 5.0f32.sqrt().recip()).abs() < 1e-5);
        assert!(c.eval(Vec3::new(1.0, -1.0, 0.0)).abs() < 1e-5);
        assert!(c.eval(Vec3::new(0.0, 1.0, 0.0)).abs() < 1e-5);
        assert!(c.eval(Vec3::new(0.0, -0.5, 0.0)) < 0.0);
        assert!(c.eval(Vec3::new(0.0, -1.0, 0.0)).abs() < 1e-5);
        assert!(c.eval(Vec3::new(0.8, 0.8, 0.0)) > 0.0);

        let a = PrimitiveSdf::Arch {
            radius: 1.0,
            spring: 1.0,
            height: 2.0,
            half_depth: 0.25,
        };
        // Centre of the dome (the old failure case) must be solidly inside.
        assert!(a.eval(Vec3::new(0.0, 1.0, 0.0)) < -0.2);
        // Top of the dome is on the surface.
        assert!(a.eval(Vec3::new(0.0, 2.0, 0.0)).abs() < 1e-4);
        // Outside the side wall.
        assert!(a.eval(Vec3::new(1.5, 0.5, 0.0)) > 0.4);
        // Front face of the extrusion.
        assert!(a.eval(Vec3::new(0.0, 0.5, 0.5)) > 0.2);
    }

    #[test]
    fn marching_cubes_sphere_is_closed_outward_and_accurate() {
        let raw = sample(&sphere_node(1.0), Some(32), None).unwrap();
        let edges = welded_edges(&raw);
        assert!(!edges.is_empty());
        for (edge, &count) in &edges {
            assert_eq!(count, 2, "edge {edge:?} is shared by {count} triangles");
        }
        let volume = signed_volume(&raw);
        let expected = 4.0 / 3.0 * std::f64::consts::PI;
        assert!(
            volume > 0.0,
            "outward orientation expected, got volume {volume}"
        );
        assert!(
            (volume - expected).abs() / expected < 0.06,
            "volume {volume} vs {expected}"
        );
        for p in &raw.submeshes[0].positions {
            let r = p.length();
            assert!((r - 1.0).abs() < 0.06, "vertex radius {r}");
        }
    }

    #[test]
    fn marching_cubes_box_is_closed_and_cubic() {
        let node = Node::Box {
            size: [1.0, 2.0, 0.5],
            material: None,
        };
        let raw = sample(&node, Some(24), None).unwrap();
        for &count in welded_edges(&raw).values() {
            assert_eq!(count, 2);
        }
        let volume = signed_volume(&raw);
        assert!(
            volume > 0.0 && (volume - 1.0).abs() < 0.08,
            "volume {volume}"
        );
        let bounds = raw.bounds().unwrap();
        assert!((bounds.max.x - 0.5).abs() < 0.06);
        assert!((bounds.max.y - 1.0).abs() < 0.06);
        assert!((bounds.max.z - 0.25).abs() < 0.06);
    }

    #[test]
    fn explicit_voxel_size_controls_density() {
        let coarse = sample(&sphere_node(1.0), None, Some(0.25)).unwrap();
        let fine = sample(&sphere_node(1.0), Some(24), None).unwrap();
        assert!(fine.triangle_count() > coarse.triangle_count());
        assert!(fine.triangle_count() > 500);
    }

    #[test]
    fn boolean_operations_match_expected_volume() {
        let base = || Node::Box {
            size: [1.0, 1.0, 1.0],
            material: None,
        };
        let hole = || Node::Sphere {
            radius: 0.75,
            segments: 8,
            rings: 6,
            material: None,
        };
        let union = Node::SdfUnion {
            children: vec![base(), hole()],
            resolution: Some(28),
            voxel_size: None,
            bounds: None,
            material: None,
        };
        let subtract = Node::SdfSubtract {
            children: vec![base(), hole()],
            resolution: Some(28),
            voxel_size: None,
            bounds: None,
            material: None,
        };
        let intersect = Node::SdfIntersect {
            children: vec![base(), hole()],
            resolution: Some(28),
            voxel_size: None,
            bounds: None,
            material: None,
        };
        let v_union = signed_volume(&sample(&union, None, None).unwrap());
        let v_sub = signed_volume(&sample(&subtract, None, None).unwrap());
        let v_int = signed_volume(&sample(&intersect, None, None).unwrap());
        let sphere_vol = 4.0 / 3.0 * std::f64::consts::PI * 0.75f64.powi(3);
        let cube_vol = 1.0;
        // Union = cube + sphere - intersection, subtraction = cube - intersection.
        let inter = cube_vol - v_sub;
        assert!(
            inter > 0.94 && inter < 0.9999,
            "intersection estimate {inter}"
        );
        assert!((v_int - inter).abs() < 0.12, "intersect {v_int} vs {inter}");
        assert!(
            (v_union - (cube_vol + sphere_vol - inter)).abs() < 0.12,
            "union {v_union} vs {}",
            cube_vol + sphere_vol - inter
        );
        assert!(v_sub > 0.0 && v_sub < cube_vol, "subtract volume {v_sub}");
    }

    #[test]
    fn smooth_union_adds_material_at_the_junction() {
        let a = || Node::Sphere {
            radius: 0.5,
            segments: 8,
            rings: 6,
            material: None,
        };
        let b = || Node::Transform {
            translation: [0.8, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: crate::recipe::Scale::Uniform(1.0),
            child: Box::new(a()),
        };
        let hard = Node::SdfUnion {
            children: vec![a(), b()],
            resolution: Some(30),
            voxel_size: None,
            bounds: None,
            material: None,
        };
        let smooth = Node::SdfSmoothUnion {
            children: vec![a(), b()],
            smoothing: 0.25,
            resolution: Some(30),
            voxel_size: None,
            bounds: None,
            material: None,
        };
        let v_hard = signed_volume(&sample(&hard, None, None).unwrap());
        let v_smooth = signed_volume(&sample(&smooth, None, None).unwrap());
        assert!(
            v_smooth > v_hard + 0.01,
            "smooth volume {v_smooth} should exceed hard union {v_hard}"
        );
    }

    #[test]
    fn transforms_mirror_and_array_work_inside_sdf_trees() {
        let node = Node::SdfUnion {
            children: vec![
                Node::Transform {
                    translation: [0.6, 0.0, 0.0],
                    rotation: [0.0, 0.0, 0.0],
                    scale: crate::recipe::Scale::Uniform(1.0),
                    child: Box::new(sphere_node(0.3)),
                },
                Node::Mirror {
                    axis: Axis::X,
                    child: Box::new(Node::Transform {
                        translation: [0.6, 0.0, 0.0],
                        rotation: [0.0, 0.0, 0.0],
                        scale: crate::recipe::Scale::Uniform(1.0),
                        child: Box::new(sphere_node(0.3)),
                    }),
                },
            ],
            resolution: Some(28),
            voxel_size: None,
            bounds: None,
            material: None,
        };
        let raw = sample(&node, None, None).unwrap();
        let b = raw.bounds().unwrap();
        assert!(b.min.x < -0.85 && b.max.x > 0.85, "bounds {:?}", b);
        let vol = signed_volume(&raw);
        let one = 4.0 / 3.0 * std::f64::consts::PI * 0.3f64.powi(3);
        assert!(
            vol > one * 1.6 && vol < one * 2.3,
            "two-sphere volume {vol}"
        );
    }

    #[test]
    fn user_bounds_that_clip_the_surface_are_rejected() {
        let (expr, auto) = compile_sdf(&sphere_node(1.0)).unwrap();
        let clipped = SdfSampling {
            voxel_size: None,
            resolution: Some(16),
            bounds: Some(SdfBounds {
                min: [-0.5, -1.5, -1.5],
                max: [1.5, 1.5, 1.5],
            }),
            smoothing: 0.0,
        };
        let err = sample_sdf(&expr, auto, clipped).unwrap_err();
        assert!(matches!(err, ForgeError::Sdf(msg) if msg.contains("clipped")));
    }

    #[test]
    fn grid_size_limit_is_enforced() {
        let (expr, auto) = compile_sdf(&sphere_node(1.0)).unwrap();
        let too_fine = SdfSampling {
            voxel_size: Some(1.0e-4),
            resolution: None,
            bounds: None,
            smoothing: 0.0,
        };
        assert!(sample_sdf(&expr, auto, too_fine).is_err());
    }

    #[test]
    fn extreme_transforms_and_empty_intersection_are_safe() {
        let empty = Node::SdfIntersect {
            children: vec![
                Node::Transform {
                    translation: [-5.0, 0.0, 0.0],
                    rotation: [0.0, 0.0, 0.0],
                    scale: crate::recipe::Scale::Uniform(1.0),
                    child: Box::new(sphere_node(0.5)),
                },
                Node::Transform {
                    translation: [5.0, 0.0, 0.0],
                    rotation: [0.0, 0.0, 0.0],
                    scale: crate::recipe::Scale::Uniform(1.0),
                    child: Box::new(sphere_node(0.5)),
                },
            ],
            resolution: Some(16),
            voxel_size: None,
            bounds: None,
            material: None,
        };
        assert!(compile_sdf(&empty).is_err());
    }

    #[test]
    fn non_uniform_scale_in_sdf_is_respected() {
        let node = Node::Transform {
            translation: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: crate::recipe::Scale::NonUniform([2.0, 1.0, 1.0]),
            child: Box::new(sphere_node(0.5)),
        };
        let raw = sample(&node, Some(32), None).unwrap();
        let b = raw.bounds().unwrap();
        assert!((b.max.x - 1.0).abs() < 0.08, "max x {}", b.max.x);
        assert!((b.max.y - 0.5).abs() < 0.08, "max y {}", b.max.y);
        let vol = signed_volume(&raw);
        let expected = 4.0 / 3.0 * std::f64::consts::PI * 0.5f64.powi(3) * 2.0;
        assert!(
            (vol - expected).abs() / expected < 0.1,
            "stretched volume {vol}"
        );
    }
}

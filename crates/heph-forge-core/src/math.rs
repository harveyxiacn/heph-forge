//! Small deterministic vector / affine-matrix helpers.
//!
//! Matrices are stored column-major (`m[column][row]`) to match glTF's
//! convention. All public geometry is right-handed, Y-up.

use std::ops::{Add, Div, Mul, Neg, Sub};

/// A 3-component `f32` vector.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const ONE: Self = Self::new(1.0, 1.0, 1.0);
    pub const X: Self = Self::new(1.0, 0.0, 0.0);
    pub const Y: Self = Self::new(0.0, 1.0, 0.0);
    pub const Z: Self = Self::new(0.0, 0.0, 1.0);

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub const fn from_array(a: [f32; 3]) -> Self {
        Self::new(a[0], a[1], a[2])
    }

    #[inline]
    pub const fn splat(v: f32) -> Self {
        Self::new(v, v, v)
    }

    #[inline]
    pub const fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline]
    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    #[inline]
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// Returns the unit vector, or `None` for zero / non-finite vectors.
    #[inline]
    pub fn try_normalize(self) -> Option<Self> {
        let len = self.length();
        if len > 1e-20 && len.is_finite() {
            Some(self / len)
        } else {
            None
        }
    }

    /// Returns the unit vector, or `fallback` for zero / non-finite vectors.
    #[inline]
    pub fn normalize_or(self, fallback: Self) -> Self {
        self.try_normalize().unwrap_or(fallback)
    }

    #[inline]
    pub fn min(self, o: Self) -> Self {
        Self::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }

    #[inline]
    pub fn max(self, o: Self) -> Self {
        Self::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }

    #[inline]
    pub fn min_component(self) -> f32 {
        self.x.min(self.y).min(self.z)
    }

    #[inline]
    pub fn max_component(self) -> f32 {
        self.x.max(self.y).max(self.z)
    }

    #[inline]
    pub fn max_abs_component(self) -> f32 {
        self.x.abs().max(self.y.abs()).max(self.z.abs())
    }

    #[inline]
    pub fn lerp(self, o: Self, t: f32) -> Self {
        self + (o - self) * t
    }

    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs())
    }

    #[inline]
    pub fn distance(self, o: Self) -> f32 {
        (self - o).length()
    }
}

impl Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Div<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn div(self, s: f32) -> Self {
        Self::new(self.x / s, self.y / s, self.z / s)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// 3x3 matrix stored column-major (`m[column][row]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub m: [[f32; 3]; 3],
}

impl Mat3 {
    pub const IDENTITY: Self = Self {
        m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    #[inline]
    pub fn transform(self, v: Vec3) -> Vec3 {
        let c0 = Vec3::from_array(self.m[0]);
        let c1 = Vec3::from_array(self.m[1]);
        let c2 = Vec3::from_array(self.m[2]);
        c0 * v.x + c1 * v.y + c2 * v.z
    }
}

/// 4x4 affine matrix stored column-major (`m[column][row]`).
///
/// Only affine transforms (last row `[0, 0, 0, 1]`) are produced by this crate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub m: [[f32; 4]; 4],
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Self = Self {
        m: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    pub fn from_translation(t: Vec3) -> Self {
        let mut r = Self::IDENTITY;
        r.m[3][0] = t.x;
        r.m[3][1] = t.y;
        r.m[3][2] = t.z;
        r
    }

    pub fn from_scale(s: Vec3) -> Self {
        let mut r = Self::IDENTITY;
        r.m[0][0] = s.x;
        r.m[1][1] = s.y;
        r.m[2][2] = s.z;
        r
    }

    pub fn from_rotation_x(deg: f32) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        let mut r = Self::IDENTITY;
        r.m[1][1] = c;
        r.m[1][2] = s;
        r.m[2][1] = -s;
        r.m[2][2] = c;
        r
    }

    pub fn from_rotation_y(deg: f32) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        let mut r = Self::IDENTITY;
        r.m[0][0] = c;
        r.m[0][2] = -s;
        r.m[2][0] = s;
        r.m[2][2] = c;
        r
    }

    pub fn from_rotation_z(deg: f32) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        let mut r = Self::IDENTITY;
        r.m[0][0] = c;
        r.m[0][1] = s;
        r.m[1][0] = -s;
        r.m[1][1] = c;
        r
    }

    /// Euler XYZ rotation in degrees: X is applied first, then Y, then Z
    /// (`R = Rz * Ry * Rx` for column vectors).
    pub fn from_euler_deg(deg: Vec3) -> Self {
        Self::from_rotation_z(deg.z)
            .mul(&Self::from_rotation_y(deg.y))
            .mul(&Self::from_rotation_x(deg.x))
    }

    /// Compose translation * rotation(Euler XYZ degrees) * scale.
    pub fn from_trs(translation: Vec3, rotation_deg: Vec3, scale: Vec3) -> Self {
        Self::from_translation(translation)
            .mul(&Self::from_euler_deg(rotation_deg))
            .mul(&Self::from_scale(scale))
    }

    /// Matrix product `self * rhs` (apply `rhs` first, then `self`).
    pub fn mul(&self, rhs: &Self) -> Self {
        let mut out = [[0.0f32; 4]; 4];
        for (c, out_col) in out.iter_mut().enumerate() {
            for (r, cell) in out_col.iter_mut().enumerate() {
                *cell = self.m[0][r] * rhs.m[c][0]
                    + self.m[1][r] * rhs.m[c][1]
                    + self.m[2][r] * rhs.m[c][2]
                    + self.m[3][r] * rhs.m[c][3];
            }
        }
        Self { m: out }
    }

    #[inline]
    pub fn transform_point(&self, p: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0][0] * p.x + self.m[1][0] * p.y + self.m[2][0] * p.z + self.m[3][0],
            self.m[0][1] * p.x + self.m[1][1] * p.y + self.m[2][1] * p.z + self.m[3][1],
            self.m[0][2] * p.x + self.m[1][2] * p.y + self.m[2][2] * p.z + self.m[3][2],
        )
    }

    #[inline]
    pub fn transform_vector(&self, v: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0][0] * v.x + self.m[1][0] * v.y + self.m[2][0] * v.z,
            self.m[0][1] * v.x + self.m[1][1] * v.y + self.m[2][1] * v.z,
            self.m[0][2] * v.x + self.m[1][2] * v.y + self.m[2][2] * v.z,
        )
    }

    /// Column vectors of the upper-left linear 3x3 block.
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) {
        (
            Vec3::new(self.m[0][0], self.m[0][1], self.m[0][2]),
            Vec3::new(self.m[1][0], self.m[1][1], self.m[1][2]),
            Vec3::new(self.m[2][0], self.m[2][1], self.m[2][2]),
        )
    }

    /// Determinant of the linear 3x3 block.
    pub fn determinant(&self) -> f32 {
        let (a, b, c) = self.basis();
        a.dot(b.cross(c))
    }

    /// Inverse of an affine transform; `None` when singular.
    pub fn inverse_affine(&self) -> Option<Self> {
        let (c0, c1, c2) = self.basis();
        // Standard row-major 3x3 linear block in f64 for stability.
        let a = [
            [f64::from(c0.x), f64::from(c1.x), f64::from(c2.x)],
            [f64::from(c0.y), f64::from(c1.y), f64::from(c2.y)],
            [f64::from(c0.z), f64::from(c1.z), f64::from(c2.z)],
        ];
        let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
            - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
        if det.abs() < 1e-12 || !det.is_finite() {
            return None;
        }
        let inv_det = 1.0 / det;
        // `inv[row][col]` is the inverse of the linear block.
        let inv = [
            [
                (a[1][1] * a[2][2] - a[1][2] * a[2][1]) * inv_det,
                (a[0][2] * a[2][1] - a[0][1] * a[2][2]) * inv_det,
                (a[0][1] * a[1][2] - a[0][2] * a[1][1]) * inv_det,
            ],
            [
                (a[1][2] * a[2][0] - a[1][0] * a[2][2]) * inv_det,
                (a[0][0] * a[2][2] - a[0][2] * a[2][0]) * inv_det,
                (a[0][2] * a[1][0] - a[0][0] * a[1][2]) * inv_det,
            ],
            [
                (a[1][0] * a[2][1] - a[1][1] * a[2][0]) * inv_det,
                (a[0][1] * a[2][0] - a[0][0] * a[2][1]) * inv_det,
                (a[0][0] * a[1][1] - a[0][1] * a[1][0]) * inv_det,
            ],
        ];
        let t = self.translation();
        let it = [
            -(inv[0][0] * f64::from(t.x) + inv[0][1] * f64::from(t.y) + inv[0][2] * f64::from(t.z)),
            -(inv[1][0] * f64::from(t.x) + inv[1][1] * f64::from(t.y) + inv[1][2] * f64::from(t.z)),
            -(inv[2][0] * f64::from(t.x) + inv[2][1] * f64::from(t.y) + inv[2][2] * f64::from(t.z)),
        ];
        // Convert back to column-major storage: column j holds inv[*][j].
        Some(Self {
            m: [
                [inv[0][0] as f32, inv[1][0] as f32, inv[2][0] as f32, 0.0],
                [inv[0][1] as f32, inv[1][1] as f32, inv[2][1] as f32, 0.0],
                [inv[0][2] as f32, inv[1][2] as f32, inv[2][2] as f32, 0.0],
                [it[0] as f32, it[1] as f32, it[2] as f32, 1.0],
            ],
        })
    }

    /// Inverse-transpose of the linear 3x3 block, used to transform normals
    /// after reversing winding for negative-determinant transforms.
    pub fn normal_matrix(&self) -> Option<Mat3> {
        let inv = self.inverse_affine()?;
        // Inverse-transpose columns are the rows of the inverse: column j of
        // `(A^-1)^T` is row j of `A^-1`, i.e. `[inv.m[0][j], inv.m[1][j], inv.m[2][j]]`.
        Some(Mat3 {
            m: [
                [inv.m[0][0], inv.m[1][0], inv.m[2][0]],
                [inv.m[0][1], inv.m[1][1], inv.m[2][1]],
                [inv.m[0][2], inv.m[1][2], inv.m[2][2]],
            ],
        })
    }

    /// The translation column.
    pub fn translation(&self) -> Vec3 {
        Vec3::new(self.m[3][0], self.m[3][1], self.m[3][2])
    }

    /// Mirror across the plane through the origin perpendicular to `axis`.
    pub fn mirror(axis: Axis) -> Self {
        match axis {
            Axis::X => Self::from_scale(Vec3::new(-1.0, 1.0, 1.0)),
            Axis::Y => Self::from_scale(Vec3::new(1.0, -1.0, 1.0)),
            Axis::Z => Self::from_scale(Vec3::new(1.0, 1.0, -1.0)),
        }
    }
}

/// Coordinate axis used by mirroring nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    X,
    Y,
    Z,
}

/// Axis-aligned bounding box in world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Self { min, max }
    }

    pub fn from_center_half(center: Vec3, half: Vec3) -> Self {
        Self {
            min: center - half,
            max: center + half,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.min.x <= self.max.x
            && self.min.y <= self.max.y
            && self.min.z <= self.max.z
    }

    pub fn union(&self, other: &Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Intersection with an invalid/empty result signalled by `None`.
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let min = self.min.max(other.min);
        let max = self.max.min(other.max);
        if min.x <= max.x && min.y <= max.y && min.z <= max.z {
            Some(Self { min, max })
        } else {
            None
        }
    }

    pub fn expand(&self, amount: f32) -> Self {
        let a = Vec3::new(amount, amount, amount);
        Self {
            min: self.min - a,
            max: self.max + a,
        }
    }

    pub fn corners(&self) -> [Vec3; 8] {
        [
            Vec3::new(self.min.x, self.min.y, self.min.z),
            Vec3::new(self.max.x, self.min.y, self.min.z),
            Vec3::new(self.min.x, self.max.y, self.min.z),
            Vec3::new(self.max.x, self.max.y, self.min.z),
            Vec3::new(self.min.x, self.min.y, self.max.z),
            Vec3::new(self.max.x, self.min.y, self.max.z),
            Vec3::new(self.min.x, self.max.y, self.max.z),
            Vec3::new(self.max.x, self.max.y, self.max.z),
        ]
    }

    /// Axis-aligned bounds of this box after applying `m` (conservative for rotations).
    pub fn transformed(&self, m: &Mat4) -> Self {
        let mut out: Option<Self> = None;
        for c in self.corners() {
            let p = m.transform_point(c);
            out = Some(match out {
                None => Self { min: p, max: p },
                Some(b) => b.union(&Self { min: p, max: p }),
            });
        }
        out.unwrap_or(Self {
            min: Vec3::ZERO,
            max: Vec3::ZERO,
        })
    }

    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    pub fn extent(&self) -> Vec3 {
        self.max - self.min
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-5, "{a} != {b}");
    }

    fn approx_v(a: Vec3, b: Vec3) {
        approx(a.x, b.x);
        approx(a.y, b.y);
        approx(a.z, b.z);
    }

    #[test]
    fn rotations_follow_right_hand_rule() {
        approx_v(
            Mat4::from_rotation_z(90.0).transform_vector(Vec3::X),
            Vec3::Y,
        );
        approx_v(
            Mat4::from_rotation_x(90.0).transform_vector(Vec3::Y),
            Vec3::Z,
        );
        approx_v(
            Mat4::from_rotation_y(90.0).transform_vector(Vec3::Z),
            Vec3::X,
        );
        approx_v(
            Mat4::from_rotation_y(FRAC_PI_2.to_degrees()).transform_vector(Vec3::X),
            -Vec3::Z,
        );
    }

    #[test]
    fn euler_xyz_applies_x_then_y_then_z() {
        let m = Mat4::from_euler_deg(Vec3::new(90.0, 90.0, 0.0));
        // X rotation maps Y -> Z, then Y rotation maps Z -> X.
        approx_v(m.transform_vector(Vec3::Y), Vec3::X);
    }

    #[test]
    fn trs_composition_works() {
        let m = Mat4::from_trs(
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(0.0, 90.0, 0.0),
            Vec3::splat(2.0),
        );
        approx_v(
            m.transform_point(Vec3::new(1.0, 0.0, 0.0)),
            Vec3::new(1.0, 2.0, 1.0),
        );
        let inv = m.inverse_affine().expect("invertible");
        approx_v(
            inv.transform_point(Vec3::new(1.0, 2.0, 1.0)),
            Vec3::new(1.0, 0.0, 0.0),
        );
    }

    #[test]
    fn normal_matrix_handles_rotation_and_mirror() {
        let m = Mat4::from_rotation_z(90.0);
        let n = m.normal_matrix().expect("invertible");
        approx_v(n.transform(Vec3::X), Vec3::Y);

        let mirror = Mat4::mirror(Axis::X);
        let n = mirror.normal_matrix().expect("invertible");
        approx_v(n.transform(Vec3::X), -Vec3::X);
        approx_v(n.transform(Vec3::Y), Vec3::Y);
        assert!(mirror.determinant() < 0.0);
    }

    #[test]
    fn non_uniform_normal_matrix_is_inverse_transpose() {
        let m = Mat4::from_scale(Vec3::new(2.0, 1.0, 1.0));
        let n = m.normal_matrix().expect("invertible");
        // A 45 degree slope gets steeper when stretched along X.
        let v = n
            .transform(Vec3::new(1.0, 1.0, 0.0))
            .try_normalize()
            .unwrap();
        approx(v.x, 1.0 / 5.0f32.sqrt());
        approx(v.y, 2.0 / 5.0f32.sqrt());
    }

    #[test]
    fn aabb_intersection_and_transform() {
        let a = Aabb::new(Vec3::ZERO, Vec3::splat(2.0));
        let b = Aabb::new(Vec3::splat(1.0), Vec3::splat(3.0));
        let i = a.intersection(&b).unwrap();
        approx_v(i.min, Vec3::ONE);
        approx_v(i.max, Vec3::splat(2.0));
        assert!(
            a.intersection(&Aabb::new(Vec3::splat(5.0), Vec3::splat(6.0)))
                .is_none()
        );
        let r = Aabb::new(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, 1.0))
            .transformed(&Mat4::from_rotation_z(45.0));
        approx(r.max.x, 2.0f32.sqrt());
    }
}

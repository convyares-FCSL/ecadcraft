// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

use serde::{Deserialize, Serialize};

use super::Vec2;

/// A 2D affine transform `[a c e; b d f; 0 0 1]` (column vectors, like SVG/PDF).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mat3 {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Default for Mat3 {
    fn default() -> Self {
        Mat3::IDENTITY
    }
}

impl Mat3 {
    pub const IDENTITY: Mat3 = Mat3 { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    pub fn translate(v: Vec2) -> Mat3 {
        Mat3 { e: v.x, f: v.y, ..Mat3::IDENTITY }
    }
    pub fn scale(sx: f64, sy: f64) -> Mat3 {
        Mat3 { a: sx, d: sy, ..Mat3::IDENTITY }
    }
    pub fn rotate(angle: f64) -> Mat3 {
        let (s, c) = angle.sin_cos();
        Mat3 { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }
    /// Scale about `base`.
    pub fn scale_about(base: Vec2, s: f64) -> Mat3 {
        Mat3::translate(base).then_before(Mat3::scale(s, s)).then_before(Mat3::translate(-base))
    }
    pub fn rotate_about(base: Vec2, angle: f64) -> Mat3 {
        Mat3::translate(base).then_before(Mat3::rotate(angle)).then_before(Mat3::translate(-base))
    }
    /// Reflection across the line through `p1`, `p2`.
    pub fn mirror(p1: Vec2, p2: Vec2) -> Mat3 {
        let d = (p2 - p1).normalized();
        if d == Vec2::ZERO {
            return Mat3::IDENTITY;
        }
        let (c2, s2) = (d.x * d.x - d.y * d.y, 2.0 * d.x * d.y);
        let r = Mat3 { a: c2, b: s2, c: s2, d: -c2, e: 0.0, f: 0.0 };
        Mat3::translate(p1).then_before(r).then_before(Mat3::translate(-p1))
    }
    /// `self * o`: apply `o` first, then `self`.
    pub fn then_before(self, o: Mat3) -> Mat3 {
        Mat3 {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            e: self.a * o.e + self.c * o.f + self.e,
            f: self.b * o.e + self.d * o.f + self.f,
        }
    }
    /// Apply `self` first, then `o`.
    pub fn then(self, o: Mat3) -> Mat3 {
        o.then_before(self)
    }
    pub fn apply(&self, p: Vec2) -> Vec2 {
        Vec2::new(self.a * p.x + self.c * p.y + self.e, self.b * p.x + self.d * p.y + self.f)
    }
    pub fn apply_vec(&self, v: Vec2) -> Vec2 {
        Vec2::new(self.a * v.x + self.c * v.y, self.b * v.x + self.d * v.y)
    }
    pub fn det(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }
    pub fn inverse(&self) -> Option<Mat3> {
        let det = self.det();
        if det.abs() < 1e-300 || !det.is_finite() {
            return None;
        }
        let id = 1.0 / det;
        let a = self.d * id;
        let b = -self.b * id;
        let c = -self.c * id;
        let d = self.a * id;
        let e = -(a * self.e + c * self.f);
        let f = -(b * self.e + d * self.f);
        Some(Mat3 { a, b, c, d, e, f })
    }
    /// Uniform scale factor (geometric mean of the axis scales).
    pub fn scale_factor(&self) -> f64 {
        self.det().abs().sqrt()
    }
    /// Rotation angle of the transformed X axis.
    pub fn rotation(&self) -> f64 {
        super::norm_angle(self.b.atan2(self.a))
    }
    pub fn is_mirroring(&self) -> bool {
        self.det() < 0.0
    }
    /// The rotation-and-uniform-scale factor of the linear part (mirroring allowed), or `None`
    /// when it distorts shapes (non-uniform scale or shear).
    pub fn similarity_scale(&self) -> Option<f64> {
        let (u, v) = (Vec2::new(self.a, self.b), Vec2::new(self.c, self.d));
        let (lu, lv) = (u.len(), v.len());
        let tol = 1e-9 * lu.max(lv);
        ((lu - lv).abs() <= tol && u.dot(v).abs() <= tol * lu.max(lv) && lu > 0.0).then_some(lu)
    }
}

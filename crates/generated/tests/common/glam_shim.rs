//! A stand-in for the three glam 0.33 types that the copy of the original grading.rs uses
//! (crates/original/koukan-art/src/grading.rs), so that the copy compiles verbatim without glam,
//! which this repository does not depend on. Written by hand. Only what the copy calls, with the
//! arithmetic of glam 0.33 (src/f32/mat3.rs and src/f32/vec3.rs, read by hand in 0.33.0 and
//! 0.33.12): `Mat3 * Vec3` is `x_axis * v.x`, then `+ y_axis * v.y`, then `+ z_axis * v.z`, per
//! component and without fused multiply-add; `Mat3 * Mat3` is that per column of the right
//! operand; `from_diagonal` puts `0.0` off the diagonal; `Vec3 / Vec3` divides per component.

#![allow(dead_code)]

use std::ops::{Add, Div, Mul};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        Self { x: self.x + r.x, y: self.y + r.y, z: self.z + r.z }
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, r: f32) -> Self {
        Self { x: self.x * r, y: self.y * r, z: self.z * r }
    }
}

impl Div for Vec3 {
    type Output = Self;
    fn div(self, r: Self) -> Self {
        Self { x: self.x / r.x, y: self.y / r.y, z: self.z / r.z }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vec4 {
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }
}

/// A 3×3 matrix stored as its columns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3 {
    pub x_axis: Vec3,
    pub y_axis: Vec3,
    pub z_axis: Vec3,
}

impl Mat3 {
    pub const fn from_cols_array(m: &[f32; 9]) -> Self {
        Self {
            x_axis: Vec3::new(m[0], m[1], m[2]),
            y_axis: Vec3::new(m[3], m[4], m[5]),
            z_axis: Vec3::new(m[6], m[7], m[8]),
        }
    }

    pub const fn from_diagonal(d: Vec3) -> Self {
        Self::from_cols_array(&[d.x, 0.0, 0.0, 0.0, d.y, 0.0, 0.0, 0.0, d.z])
    }

    /// Entry `(i, j)`: row `i`, column `j`.
    pub fn at(&self, i: usize, j: usize) -> f32 {
        let c = [self.x_axis, self.y_axis, self.z_axis][j];
        [c.x, c.y, c.z][i]
    }
}

impl Mul<Vec3> for Mat3 {
    type Output = Vec3;
    fn mul(self, v: Vec3) -> Vec3 {
        let mut res = self.x_axis.mul(v.x);
        res = res.add(self.y_axis.mul(v.y));
        res = res.add(self.z_axis.mul(v.z));
        res
    }
}

impl Mul for Mat3 {
    type Output = Self;
    fn mul(self, r: Self) -> Self {
        Self { x_axis: self.mul(r.x_axis), y_axis: self.mul(r.y_axis), z_axis: self.mul(r.z_axis) }
    }
}

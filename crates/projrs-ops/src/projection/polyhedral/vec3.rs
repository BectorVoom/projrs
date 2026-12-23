// Upstream: PROJ/src/vec3.h

//! Vectors in space.

use projrs_core::float_math::{atan2, hypot};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Vec3 {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) z: f64,
}

pub(super) const fn vec3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

impl Vec3 {
    pub(super) fn dot(self, b: Self) -> f64 {
        self.x * b.x + self.y * b.y + self.z * b.z
    }

    pub(super) fn cross(self, b: Self) -> Self {
        vec3(
            self.y * b.z - self.z * b.y,
            self.z * b.x - self.x * b.z,
            self.x * b.y - self.y * b.x,
        )
    }

    /// The length, as libstdc++ computes `std::hypot` of three numbers.
    pub(super) fn length(self) -> f64 {
        let (x, y, z) = (self.x.abs(), self.y.abs(), self.z.abs());
        let largest = if x < y {
            if y < z { z } else { y }
        } else if x < z {
            z
        } else {
            x
        };
        if largest == 0.0 {
            return 0.0;
        }
        largest
            * ((x / largest) * (x / largest)
                + (y / largest) * (y / largest)
                + (z / largest) * (z / largest))
                .sqrt()
    }

    pub(super) fn normalized(self) -> Self {
        let length = self.length();
        if length == 0.0 {
            return self;
        }
        vec3(self.x / length, self.y / length, self.z / length)
    }

    pub(super) fn subtract(self, b: Self) -> Self {
        vec3(self.x - b.x, self.y - b.y, self.z - b.z)
    }

    pub(super) fn add(self, b: Self) -> Self {
        vec3(self.x + b.x, self.y + b.y, self.z + b.z)
    }

    pub(super) fn scale(self, s: f64) -> Self {
        vec3(self.x * s, self.y * s, self.z * s)
    }

    pub(super) fn lerp(self, b: Self, t: f64) -> Self {
        vec3(
            self.x + t * (b.x - self.x),
            self.y + t * (b.y - self.y),
            self.z + t * (b.z - self.z),
        )
    }

    pub(super) fn angle(self, b: Self) -> f64 {
        let first = self.scale(b.length());
        let second = b.scale(self.length());
        2.0 * atan2(first.subtract(second).length(), first.add(second).length())
    }

    /// `std::hypot` of two numbers, as used with vector lengths.
    pub(super) fn difference(self, b: Self) -> f64 {
        let difference = self.subtract(b).length();
        let sum = self.add(b).length();
        difference / hypot(difference, sum)
    }
}

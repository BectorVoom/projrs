// Upstream: PROJ/src/projections/polyhedral/snyder.h

//! The equal-area map between a spherical triangle and a plane triangle, derived
//! from A5 (Apache-2.0) and DGGAL (BSD 3-Clause), see the upstream file.

use projrs_core::float_math::{acos, asin, atan2, sin};

use super::sphere::{quadruple_product, slerp, triangle_area};
use super::vec3::{Vec3, vec3};

/// A point of the plane net.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Face2d {
    pub(super) x: f64,
    pub(super) y: f64,
}

/// A triangle of the sphere with its triangle of the plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Triangle {
    pub(super) sphere: [Vec3; 3],
    pub(super) plane: [Face2d; 3],
}

/// Barycentric coordinates of a point in the plane triangle.
pub(super) fn face_to_barycentric(p: Face2d, [a, b, c]: [Face2d; 3]) -> [f64; 3] {
    let d31 = [a.x - c.x, a.y - c.y];
    let d23 = [c.x - b.x, c.y - b.y];
    let d3p = [p.x - c.x, p.y - c.y];

    let [d31x, d31y] = d31;
    let [d23x, d23y] = d23;
    let [d3px, d3py] = d3p;
    let det = d23x * d31y - d23y * d31x;
    let b0 = (d23x * d3py - d23y * d3px) / det;
    let b1 = (d31x * d3py - d31y * d3px) / det;
    let b2 = 1.0 - (b0 + b1);
    [b0, b1, b2]
}

fn barycentric_to_face([u, v, w]: [f64; 3], [a, b, c]: [Face2d; 3]) -> Face2d {
    Face2d {
        x: u * a.x + v * b.x + w * c.x,
        y: u * a.y + v * b.y + w * c.y,
    }
}

impl Triangle {
    pub(super) fn forward(&self, v: Vec3) -> Face2d {
        let [a, b, c] = self.sphere;

        let z = v.subtract(a).normalized();
        let mut p = quadruple_product(a, z, b, c).normalized();

        // The product may give the antipodal intersection.
        if p.dot(b) + p.dot(c) < 0.0 {
            p = vec3(-p.x, -p.y, -p.z);
        }

        let h = a.difference(v) / a.difference(p);
        let area_abc = triangle_area(a, b, c);
        let scaled_area = h / area_abc;
        let area_apc = triangle_area(a, p, c);
        let area_abp = triangle_area(a, b, p);

        let bary = [1.0 - h, scaled_area * area_apc, scaled_area * area_abp];
        barycentric_to_face(bary, self.plane)
    }

    pub(super) fn inverse(&self, point: Face2d) -> Vec3 {
        const THRESHOLD: f64 = 1.0 - 1e-14;
        let [a, b, c] = self.sphere;
        let [u, v, w] = face_to_barycentric(point, self.plane);

        if u > THRESHOLD {
            return a;
        }
        if v > THRESHOLD {
            return b;
        }
        if w > THRESHOLD {
            return c;
        }

        let c1 = b.cross(c);
        let area_abc = triangle_area(a, b, c);
        let h = 1.0 - u;
        let r = w / h;
        let alpha = r * area_abc;
        let s = sin(alpha);
        let half_c = sin(alpha / 2.0);
        let cc = 2.0 * half_c * half_c; // 1 - cos(alpha)

        let c01 = a.dot(b);
        let c12 = b.dot(c);
        let c20 = c.dot(a);
        let s12 = c1.length();

        let tp = a.dot(c1);
        let f = s * tp + cc * (c01 * c12 - c20);
        let g = cc * s12 * (1.0 + c01);
        let q = (2.0 / acos(c12)) * atan2(g, f);
        let pp = slerp(b, c, q);
        let k = a.difference(pp);
        let t = asin(h * k) / asin(k);
        slerp(a, pp, t)
    }
}

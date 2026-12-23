// Upstream: PROJ/src/projections/airocean.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{acos, atan, atan2, cos, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::airocean_faces::{
    AIROCEAN_FACES, FACES, ICO_CENTERS, ICO_FACES, ICO_NORMALS, ICO_TO_PLANE, PLANE_TO_ICO,
};
use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::Setup;

type Point = [f64; 3];
type Matrix = [[f64; 4]; 4];

/// Turns the vertical map to the horizontal one, and back.
const HORIZONTAL: Matrix = [
    [0.0, -1.0, 0.0, 5.783_042_233_310_47],
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];
const HORIZONTAL_INVERSE: Matrix = [
    [0.0, 1.0, 0.0, 0.0],
    [-1.0, -0.0, -0.0, 5.783_042_233_310_47],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

fn multiply(left: &Matrix, right: &Matrix) -> Matrix {
    let columns: [[f64; 4]; 4] = std::array::from_fn(|j| right.map(|row| pick(&row, j)));
    left.map(|[m0, m1, m2, m3]| {
        columns.map(|[c0, c1, c2, c3]| (m0 * c0) + (m1 * c1) + (m2 * c2) + (m3 * c3))
    })
}

fn pick(row: &[f64; 4], index: usize) -> f64 {
    row.get(index).copied().unwrap_or(f64::NAN)
}

fn apply(m: &Matrix, [x, y, z]: Point) -> Point {
    let [r0, r1, r2, _] = m.map(|[a, b, c, d]| a * x + b * y + c * z + d);
    [r0, r1, r2]
}

/// One face with its transforms.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Face {
    sphere: [Point; 3],
    center: Point,
    normal: Point,
    plane: [Point; 3],
    to_plane: Matrix,
    to_sphere: Matrix,
}

/// Determinant of three column vectors.
fn det(u: Point, v: Point, w: Point) -> f64 {
    let [ux, uy, uz] = u;
    let [vx, vy, vz] = v;
    let [wx, wy, wz] = w;
    ux * (vy * wz - vz * wy) - vx * (uy * wz - uz * wy) + wx * (uy * vz - uz * vy)
}

fn is_in_face(p: Point, [p1, p2, p3]: [Point; 3]) -> bool {
    det(p, p2, p3) <= 0.0 && det(p1, p, p3) <= 0.0 && det(p1, p2, p) <= 0.0
}

/// Airocean projection (`airocean`), Fuller's map on an icosahedron.
#[derive(Clone, Debug, PartialEq)]
pub struct Airocean {
    faces: Vec<Face>,
    /// `None` on a sphere.
    ellipsoid: Option<Ellipsoid>,
}

impl Airocean {
    /// Creates the projection, with the map vertical or horizontal.
    #[must_use]
    pub fn new(ellipsoid: &Ellipsoid, horizontal: bool) -> Self {
        let tables = ICO_FACES
            .iter()
            .zip(&ICO_CENTERS)
            .zip(&ICO_NORMALS)
            .zip(&AIROCEAN_FACES)
            .zip(&ICO_TO_PLANE)
            .zip(&PLANE_TO_ICO);
        let mut faces = Vec::with_capacity(FACES);
        for (((((sphere, center), normal), plane), to_plane), to_sphere) in tables {
            let mut face = Face {
                sphere: *sphere,
                center: *center,
                normal: *normal,
                plane: *plane,
                to_plane: *to_plane,
                to_sphere: *to_sphere,
            };
            if horizontal {
                face.to_plane = multiply(&HORIZONTAL, to_plane);
                face.to_sphere = multiply(to_sphere, &HORIZONTAL_INVERSE);
                face.plane = plane.map(|corner| apply(&HORIZONTAL, corner));
            }
            faces.push(face);
        }
        Self {
            faces,
            ellipsoid: (!ellipsoid.is_sphere()).then_some(*ellipsoid),
        }
    }
}

/// `1 - f`, from the axes, as upstream calculates it.
fn axis_ratio(ellipsoid: &Ellipsoid) -> f64 {
    1.0 - (ellipsoid.semi_major() - ellipsoid.semi_minor()) / ellipsoid.semi_major()
}

impl Projection for Airocean {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        // The geocentric latitude moves the ellipsoid to the sphere.
        let lat = match &self.ellipsoid {
            Some(ellipsoid) => {
                let ratio = axis_ratio(ellipsoid);
                atan(ratio * ratio * tan(latitude))
            }
            None => latitude,
        };
        let sinlat = sin(lat);
        let coslat = cos(lat);
        let sinlon = sin(longitude);
        let coslon = cos(longitude);
        let point = [coslat * coslon, coslat * sinlon, sinlat];
        let face = self
            .faces
            .iter()
            .find(|face| is_in_face(point, face.sphere))
            .ok_or(TransformError::OutsideDomain)?;

        // Onto the plane of the face, along the ray from the center.
        let [px, py, pz] = point;
        let [cx, cy, cz] = face.center;
        let [nx, ny, nz] = face.normal;
        let a = 1.0 - (cx * nx + cy * ny + cz * nz) / (px * nx + py * ny + pz * nz);
        let on_face = [px - a * px, py - a * py, pz - a * pz];

        let [x, y, _] = apply(&face.to_plane, on_face);
        Ok((x, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let face = self
            .faces
            .iter()
            .find(|face| is_in_face([x, y, 1.0], face.plane))
            .ok_or(TransformError::OutsideDomain)?;
        // The third column is not used.
        let [sx, sy, sz, _] = face.to_sphere.map(|[a, b, _, d]| a * x + b * y + d);
        let norm = ((sx * sx) + (sy * sy) + (sz * sz)).sqrt();
        let q = sx / norm;
        let r = sy / norm;
        let s = sz / norm;
        let mut phi = acos(-s) - FRAC_PI_2;
        let lam = atan2(r, q);
        if let Some(ellipsoid) = &self.ellipsoid {
            let is_south = phi < 0.0;
            let tanphi = tan(phi);
            let one_minus_f = axis_ratio(ellipsoid);
            let a_squared = ellipsoid.semi_major() * ellipsoid.semi_major();
            let xa = ellipsoid.semi_minor() / (tanphi * tanphi + one_minus_f * one_minus_f).sqrt();
            phi = atan((a_squared - xa * xa).sqrt() / (one_minus_f * xa));
            if is_south {
                phi = -phi;
            }
        }
        Ok((lam, phi))
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let horizontal = match parameters.text("orient") {
        None | Some("vertical") => false,
        Some("horizontal") => true,
        Some(text) => return Err(invalid_text("orient", text)),
    };
    Ok(relative_setup(Airocean::new(&frame.ellipsoid, horizontal)))
}

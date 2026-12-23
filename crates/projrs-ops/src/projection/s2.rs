// Upstream: PROJ/src/projections/s2.cpp
use std::f64::consts::{FRAC_1_PI, FRAC_PI_2, FRAC_PI_4};

use projrs_core::float_math::{acos, atan, atan2, cos, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::Projection;
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::{Setup, Units};

/// `2^-53`, which makes the tangent transform give 1 at 1.
const TANGENT_CORRECTION: f64 = 1.0 / 9_007_199_254_740_992.0;

/// The conversion between the coordinates of a cube face and of a cell
/// (`+UVtoST`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum S2Transform {
    /// `linear`
    Linear,
    /// `quadratic`
    #[default]
    Quadratic,
    /// `tangent`
    Tangent,
    /// `none`
    NoTransform,
}

impl S2Transform {
    fn st_to_uv(self, s: f64) -> f64 {
        match self {
            Self::Linear => 2.0 * s - 1.0,
            Self::Quadratic => {
                if s >= 0.5 {
                    (1.0 / 3.0) * (4.0 * s * s - 1.0)
                } else {
                    (1.0 / 3.0) * (1.0 - 4.0 * (1.0 - s) * (1.0 - s))
                }
            }
            Self::Tangent => {
                let s = tan(FRAC_PI_2 * s - FRAC_PI_4);
                s + TANGENT_CORRECTION * s
            }
            Self::NoTransform => s,
        }
    }

    fn uv_to_st(self, u: f64) -> f64 {
        match self {
            Self::Linear => 0.5 * (u + 1.0),
            Self::Quadratic => {
                if u >= 0.0 {
                    0.5 * (1.0 + 3.0 * u).sqrt()
                } else {
                    1.0 - 0.5 * (1.0 - 3.0 * u).sqrt()
                }
            }
            Self::Tangent => (2.0 * FRAC_1_PI) * (atan(u) + FRAC_PI_4),
            Self::NoTransform => u,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Face {
    Front,
    Right,
    Top,
    Back,
    Left,
    Bottom,
}

/// S2 projection (`s2`) onto one face of a cube. The plane coordinates are
/// those of the face, not lengths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct S2 {
    face: Face,
    transform: S2Transform,
    /// `None` on a sphere.
    ellipsoid: Option<Ellipsoid>,
}

impl S2 {
    /// Creates the projection. The center of the projection, in radians, selects
    /// the face.
    #[must_use]
    pub fn new(
        ellipsoid: &Ellipsoid,
        central_meridian: f64,
        origin_latitude: f64,
        transform: S2Transform,
    ) -> Self {
        let (lam0, phi0) = (central_meridian, origin_latitude);
        let face = if phi0 >= FRAC_PI_2 - FRAC_PI_4 / 2.0 {
            Face::Top
        } else if phi0 <= -(FRAC_PI_2 - FRAC_PI_4 / 2.0) {
            Face::Bottom
        } else if lam0.abs() <= FRAC_PI_4 {
            Face::Front
        } else if lam0.abs() <= FRAC_PI_2 + FRAC_PI_4 {
            if lam0 > 0.0 { Face::Right } else { Face::Left }
        } else {
            Face::Back
        };
        Self {
            face,
            transform,
            ellipsoid: (!ellipsoid.is_sphere()).then_some(*ellipsoid),
        }
    }
}

/// `1 - f`, from the axes, as upstream calculates it.
fn axis_ratio(ellipsoid: &Ellipsoid) -> f64 {
    1.0 - (ellipsoid.semi_major() - ellipsoid.semi_minor()) / ellipsoid.semi_major()
}

impl Projection for S2 {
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
        let x = coslat * coslon;
        let y = coslat * sinlon;
        let z = sinlat;
        let (u, v) = match self.face {
            Face::Front => (y / x, z / x),
            Face::Right => (-x / y, z / y),
            Face::Top => (-x / z, -y / z),
            Face::Back => (z / x, y / x),
            Face::Left => (z / y, -x / y),
            Face::Bottom => (-y / z, -x / z),
        };
        Ok((self.transform.uv_to_st(u), self.transform.uv_to_st(v)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let u = self.transform.st_to_uv(x);
        let v = self.transform.st_to_uv(y);
        let major = 1.0 / (1.0 + u * u + v * v).sqrt();
        let minor_1 = u * major;
        let minor_2 = v * major;
        let (q, r, s) = match self.face {
            Face::Front => (major, minor_1, minor_2),
            Face::Right => (-minor_1, major, minor_2),
            Face::Top => (-minor_1, -minor_2, major),
            Face::Back => (-major, -minor_2, -minor_1),
            Face::Left => (minor_2, -major, -minor_1),
            Face::Bottom => (minor_2, minor_1, -major),
        };
        let mut phi = acos(-s) - FRAC_PI_2;
        let lam = atan2(r, q);
        if let Some(ellipsoid) = &self.ellipsoid {
            let a_squared = ellipsoid.semi_major() * ellipsoid.semi_major();
            let one_minus_f = axis_ratio(ellipsoid);
            let is_south = phi < 0.0;
            let tanphi = tan(phi);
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
    let transform = match parameters.text("UVtoST") {
        None | Some("quadratic") => S2Transform::Quadratic,
        Some("linear") => S2Transform::Linear,
        Some("tangent") => S2Transform::Tangent,
        Some("none") => S2Transform::NoTransform,
        Some(text) => return Err(invalid_text("UVtoST", text)),
    };
    let projection = S2::new(
        &frame.ellipsoid,
        frame.central_meridian,
        frame.origin_latitude,
        transform,
    );
    // The central meridian only selects the face: upstream sets
    // `from_greenwich` so that it does not shift the longitude.
    frame.prime_meridian = -frame.central_meridian;
    Ok(Setup::new(
        super::PlaneKernel(projection),
        Units::Radians,
        Units::Projected,
    ))
}

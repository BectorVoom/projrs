// Upstream: PROJ/src/projections/qsc.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use projrs_core::float_math::{acos, atan, atan2, cos, sin, tan};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Below this angular distance from the center of a face, `theta` is 0.
const CENTER_TOLERANCE: f64 = 1.0e-10;
/// `3π/2`.
const THREE_HALF_PI: f64 = 4.712_388_980_384_69;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Face {
    Front,
    Right,
    Back,
    Left,
    Top,
    Bottom,
}

/// One of the four quarters of a face, counted counterclockwise.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Area {
    A0,
    A1,
    A2,
    A3,
}

/// Quadrilateralized spherical cube projection (`qsc`) onto one face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadrilateralizedSphericalCube {
    face: Face,
    /// `None` on a sphere.
    shift: Option<Shift>,
}

/// Numbers of the shift between the ellipsoid and the sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shift {
    a: f64,
    b: f64,
    one_minus_f: f64,
    one_minus_f_squared: f64,
}

/// `theta` and the area on an equatorial face.
fn equatorial_theta(phi: f64, y: f64, x: f64) -> (f64, Area) {
    if phi < CENTER_TOLERANCE {
        return (0.0, Area::A0);
    }
    let theta = atan2(y, x);
    if theta.abs() <= FRAC_PI_4 {
        (theta, Area::A0)
    } else if theta > FRAC_PI_4 && theta <= FRAC_PI_2 + FRAC_PI_4 {
        (theta - FRAC_PI_2, Area::A1)
    } else if theta > FRAC_PI_2 + FRAC_PI_4 || theta <= -(FRAC_PI_2 + FRAC_PI_4) {
        let theta = if theta >= 0.0 { theta - PI } else { theta + PI };
        (theta, Area::A2)
    } else {
        (theta + FRAC_PI_2, Area::A3)
    }
}

fn shift_longitude(longitude: f64, offset: f64) -> f64 {
    let mut shifted = longitude + offset;
    if shifted < -PI {
        shifted += TAU;
    } else if shifted > PI {
        shifted -= TAU;
    }
    shifted
}

impl QuadrilateralizedSphericalCube {
    /// Creates the projection. The center of the projection, in radians, selects
    /// the face.
    #[must_use]
    pub fn new(ellipsoid: &Ellipsoid, central_meridian: f64, origin_latitude: f64) -> Self {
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
        let shift = (!ellipsoid.is_sphere()).then(|| {
            let a = ellipsoid.semi_major();
            let b = a * (1.0 - ellipsoid.eccentricity_squared()).sqrt();
            let one_minus_f = 1.0 - (a - b) / a;
            Shift {
                a,
                b,
                one_minus_f,
                one_minus_f_squared: one_minus_f * one_minus_f,
            }
        });
        Self { face, shift }
    }

    /// The angles `theta` and `phi` of the face, and the area.
    fn face_angles(&self, longitude: f64, lat: f64) -> (f64, f64, Area) {
        let mut longitude = longitude;
        match self.face {
            Face::Top => {
                let phi = FRAC_PI_2 - lat;
                let (theta, area) = if (FRAC_PI_4..=FRAC_PI_2 + FRAC_PI_4).contains(&longitude) {
                    (longitude - FRAC_PI_2, Area::A0)
                } else if longitude > FRAC_PI_2 + FRAC_PI_4 || longitude <= -(FRAC_PI_2 + FRAC_PI_4)
                {
                    let theta = if longitude > 0.0 {
                        longitude - PI
                    } else {
                        longitude + PI
                    };
                    (theta, Area::A1)
                } else if longitude > -(FRAC_PI_2 + FRAC_PI_4) && longitude <= -FRAC_PI_4 {
                    (longitude + FRAC_PI_2, Area::A2)
                } else {
                    (longitude, Area::A3)
                };
                (theta, phi, area)
            }
            Face::Bottom => {
                let phi = FRAC_PI_2 + lat;
                let (theta, area) = if (FRAC_PI_4..=FRAC_PI_2 + FRAC_PI_4).contains(&longitude) {
                    (-longitude + FRAC_PI_2, Area::A0)
                } else if (-FRAC_PI_4..FRAC_PI_4).contains(&longitude) {
                    (-longitude, Area::A1)
                } else if (-(FRAC_PI_2 + FRAC_PI_4)..-FRAC_PI_4).contains(&longitude) {
                    (-longitude - FRAC_PI_2, Area::A2)
                } else {
                    let theta = if longitude > 0.0 {
                        -longitude + PI
                    } else {
                        -longitude - PI
                    };
                    (theta, Area::A3)
                };
                (theta, phi, area)
            }
            Face::Front | Face::Right | Face::Back | Face::Left => {
                if self.face == Face::Right {
                    longitude = shift_longitude(longitude, FRAC_PI_2);
                } else if self.face == Face::Back {
                    longitude = shift_longitude(longitude, PI);
                } else if self.face == Face::Left {
                    longitude = shift_longitude(longitude, -FRAC_PI_2);
                }
                let sinlat = sin(lat);
                let coslat = cos(lat);
                let sinlon = sin(longitude);
                let coslon = cos(longitude);
                let q = coslat * coslon;
                let r = coslat * sinlon;
                let s = sinlat;
                let (phi, x) = match self.face {
                    Face::Front => (acos(q), r),
                    Face::Right => (acos(r), -q),
                    Face::Back => (acos(-q), -r),
                    _ => (acos(-r), q),
                };
                let (theta, area) = equatorial_theta(phi, s, x);
                (theta, phi, area)
            }
        }
    }
}

impl Projection for QuadrilateralizedSphericalCube {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let lat = match &self.shift {
            Some(shift) => atan(shift.one_minus_f_squared * tan(latitude)),
            None => latitude,
        };
        let (theta, phi, area) = self.face_angles(longitude, lat);
        // Equations 3-21 and 3-38 of O'Neill and Laubscher.
        let mut mu = atan((12.0 / PI) * (theta + acos(sin(theta) * cos(FRAC_PI_4)) - FRAC_PI_2));
        let t =
            ((1.0 - cos(phi)) / (cos(mu) * cos(mu)) / (1.0 - cos(atan(1.0 / cos(theta))))).sqrt();
        match area {
            Area::A0 => {}
            Area::A1 => mu += FRAC_PI_2,
            Area::A2 => mu += PI,
            Area::A3 => mu += THREE_HALF_PI,
        }
        Ok((t * cos(mu), t * sin(mu)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let nu = atan((x * x + y * y).sqrt());
        let mut mu = atan2(y, x);
        let area = if x >= 0.0 && x >= y.abs() {
            Area::A0
        } else if y >= 0.0 && y >= x.abs() {
            mu -= FRAC_PI_2;
            Area::A1
        } else if x < 0.0 && -x >= y.abs() {
            mu = if mu < 0.0 { mu + PI } else { mu - PI };
            Area::A2
        } else {
            mu += FRAC_PI_2;
            Area::A3
        };
        let t = (PI / 12.0) * tan(mu);
        let tantheta = sin(t) / (cos(t) - (1.0 / 2.0_f64.sqrt()));
        let theta = atan(tantheta);
        let cosmu = cos(mu);
        let tannu = tan(nu);
        let mut cosphi = 1.0 - cosmu * cosmu * tannu * tannu * (1.0 - cos(atan(1.0 / cos(theta))));
        cosphi = cosphi.clamp(-1.0, 1.0);

        let (lam, mut phi) = match self.face {
            Face::Top => {
                let lam = match area {
                    Area::A0 => theta + FRAC_PI_2,
                    Area::A1 => {
                        if theta < 0.0 {
                            theta + PI
                        } else {
                            theta - PI
                        }
                    }
                    Area::A2 => theta - FRAC_PI_2,
                    Area::A3 => theta,
                };
                (lam, FRAC_PI_2 - acos(cosphi))
            }
            Face::Bottom => {
                let lam = match area {
                    Area::A0 => -theta + FRAC_PI_2,
                    Area::A1 => -theta,
                    Area::A2 => -theta - FRAC_PI_2,
                    Area::A3 => {
                        if theta < 0.0 {
                            -theta - PI
                        } else {
                            -theta + PI
                        }
                    }
                };
                (lam, acos(cosphi) - FRAC_PI_2)
            }
            Face::Front | Face::Right | Face::Back | Face::Left => {
                // Through cartesian coordinates on the unit sphere.
                let mut q = cosphi;
                let mut t = q * q;
                let mut s = if t >= 1.0 {
                    0.0
                } else {
                    (1.0 - t).sqrt() * sin(theta)
                };
                t += s * s;
                let mut r = if t >= 1.0 { 0.0 } else { (1.0 - t).sqrt() };
                // Rotate into the area.
                match area {
                    Area::A0 => {}
                    Area::A1 => (r, s) = (-s, r),
                    Area::A2 => (r, s) = (-r, -s),
                    Area::A3 => (r, s) = (s, -r),
                }
                // Rotate into the face.
                match self.face {
                    Face::Right => (q, r) = (-r, q),
                    Face::Back => (q, r) = (-q, -r),
                    Face::Left => (q, r) = (r, -q),
                    _ => {}
                }
                let phi = acos(-s) - FRAC_PI_2;
                let mut lam = atan2(r, q);
                match self.face {
                    Face::Right => lam = shift_longitude(lam, -FRAC_PI_2),
                    Face::Back => lam = shift_longitude(lam, -PI),
                    Face::Left => lam = shift_longitude(lam, FRAC_PI_2),
                    _ => {}
                }
                (lam, phi)
            }
        };
        if let Some(shift) = &self.shift {
            let is_south = phi < 0.0;
            let tanphi = tan(phi);
            let xa = shift.b / (tanphi * tanphi + shift.one_minus_f_squared).sqrt();
            phi = atan((shift.a * shift.a - xa * xa).sqrt() / (shift.one_minus_f * xa));
            if is_south {
                phi = -phi;
            }
        }
        Ok((lam, phi))
    }
}

pub(super) fn create(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    Ok(relative_setup(QuadrilateralizedSphericalCube::new(
        &frame.ellipsoid,
        frame.central_meridian,
        frame.origin_latitude,
    )))
}

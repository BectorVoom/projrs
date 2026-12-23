// Upstream: PROJ/src/projections/aea.cpp
use std::f64::consts::FRAC_PI_2;

use projrs_core::device_program::ProjectionKind;
use projrs_core::float_math::{asin, atan2, cos, hypot, ln, sin};
use projrs_core::latitude::{AuthalicCoefficients, parallel_radius};
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Tolerance that decides the cone.
const CONE_TOLERANCE: f64 = 1e-10;
/// Tolerance of the authalic inverse check.
const INVERSE_TOLERANCE: f64 = 1e-7;

/// Albers Equal Area projection (`aea`), and Lambert Equal Area Conic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlbersEqualArea {
    cone: f64,
    constant: f64,
    unit: f64,
    origin_radius: f64,
    kind: AlbersKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum AlbersKind {
    Spherical {
        doubled_cone: f64,
    },
    Ellipsoidal {
        authalic: AuthalicCoefficients,
        quotient_at_pole: f64,
        ec: f64,
    },
}

impl AlbersEqualArea {
    /// Creates the projection. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    pub fn new(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        first_parallel: f64,
        second_parallel: f64,
    ) -> Result<Self, OperationError> {
        Self::setup(ellipsoid, origin_latitude, first_parallel, second_parallel)
    }

    /// Creates the Lambert Equal Area Conic projection (`leac`).
    ///
    /// The first parallel is the pole: the north pole, or the south pole
    /// with `south`. Angles are in radians.
    ///
    /// # Errors
    /// Returns an error if a parameter is out of range.
    pub fn from_pole(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        south: bool,
        parallel: f64,
    ) -> Result<Self, OperationError> {
        // `leac` passes `lat_1` as the second parallel, so its errors name
        // `lat_2`, as upstream does.
        let pole = if south { -FRAC_PI_2 } else { FRAC_PI_2 };
        Self::setup(ellipsoid, origin_latitude, pole, parallel)
    }

    /// Shared setup.
    fn setup(
        ellipsoid: &Ellipsoid,
        origin_latitude: f64,
        first_parallel: f64,
        second_parallel: f64,
    ) -> Result<Self, OperationError> {
        if first_parallel.abs() > FRAC_PI_2 {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first_parallel,
                requirement: "must not exceed 90°",
            });
        }
        if second_parallel.abs() > FRAC_PI_2 {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_2",
                value: second_parallel,
                requirement: "must not exceed 90°",
            });
        }
        if (first_parallel + second_parallel).abs() < CONE_TOLERANCE {
            return Err(OperationError::InvalidParameter {
                parameter: "lat_1",
                value: first_parallel,
                requirement: "must not be opposite to lat_2",
            });
        }
        let es = ellipsoid.eccentricity_squared();
        let secant = (first_parallel - second_parallel).abs() >= CONE_TOLERANCE;
        if es > 0.0 {
            let authalic = AuthalicCoefficients::new(ellipsoid);
            let e = ellipsoid.eccentricity();
            let one_es = ellipsoid.one_minus_eccentricity_squared();
            let quotient_at_pole = AuthalicCoefficients::quotient(1.0, e, one_es);
            let sin1 = sin(first_parallel);
            let cos1 = cos(first_parallel);
            let m1 = parallel_radius(sin1, cos1, es);
            let ml1 = AuthalicCoefficients::quotient(sin1, e, one_es);
            let mut cone = sin1;
            if secant {
                let sin2 = sin(second_parallel);
                let m2 = parallel_radius(sin2, cos(second_parallel), es);
                let ml2 = AuthalicCoefficients::quotient(sin2, e, one_es);
                if ml2 == ml1 {
                    return Err(OperationError::InvalidParameter {
                        parameter: "lat_1",
                        value: first_parallel,
                        requirement: "must differ from lat_2",
                    });
                }
                cone = (m1 * m1 - m2 * m2) / (ml2 - ml1);
                if cone == 0.0 {
                    return Err(OperationError::InvalidParameter {
                        parameter: "es",
                        value: es,
                        requirement: "must not be one",
                    });
                }
            }
            let ec = 1.0 - 0.5 * one_es * ln((1.0 - e) / (1.0 + e)) / e;
            let constant = m1 * m1 + cone * ml1;
            let unit = 1.0 / cone;
            let origin_radius = unit
                * (constant
                    - cone * AuthalicCoefficients::quotient(sin(origin_latitude), e, one_es))
                .sqrt();
            Ok(Self {
                cone,
                constant,
                unit,
                origin_radius,
                kind: AlbersKind::Ellipsoidal {
                    authalic,
                    quotient_at_pole,
                    ec,
                },
            })
        } else {
            let mut cone = sin(first_parallel);
            if secant {
                cone = 0.5 * (cone + sin(second_parallel));
            }
            let doubled = cone + cone;
            let cos1 = cos(first_parallel);
            let constant = cos1 * cos1 + doubled * sin(first_parallel);
            let unit = 1.0 / cone;
            let origin_radius = unit * (constant - doubled * sin(origin_latitude)).sqrt();
            Ok(Self {
                cone,
                constant,
                unit,
                origin_radius,
                kind: AlbersKind::Spherical {
                    doubled_cone: doubled,
                },
            })
        }
    }
}

impl Projection for AlbersEqualArea {
    fn device_form(&self) -> Option<(ProjectionKind, Vec<f64>)> {
        let mut parameters = vec![self.cone, self.constant, self.unit, self.origin_radius];
        let kind = match &self.kind {
            AlbersKind::Spherical { doubled_cone } => {
                parameters.push(*doubled_cone);
                ProjectionKind::AlbersSphere
            }
            AlbersKind::Ellipsoidal { authalic, ec, .. } => {
                let (has_series, numbers) = authalic.parts();
                parameters.push(*ec);
                parameters.extend(numbers);
                ProjectionKind::Albers { has_series }
            }
        };
        Some((kind, parameters))
    }

    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let rho = self.constant
            - match self.kind {
                AlbersKind::Ellipsoidal { authalic, .. } => {
                    let sin = sin(latitude);
                    self.cone
                        * AuthalicCoefficients::quotient(
                            sin,
                            authalic.eccentricity(),
                            authalic.one_minus_eccentricity_squared(),
                        )
                }
                AlbersKind::Spherical { doubled_cone } => doubled_cone * sin(latitude),
            };
        if rho < 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let rho = self.unit * rho.sqrt();
        let angle = longitude * self.cone;
        Ok((rho * sin(angle), self.origin_radius - rho * cos(angle)))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let y = self.origin_radius - y;
        let mut rho = hypot(x, y);
        if rho != 0.0 {
            let (mut x, mut y) = (x, y);
            if self.cone < 0.0 {
                rho = -rho;
                x = -x;
                y = -y;
            }
            let phi = rho / self.unit;
            let latitude = match self.kind {
                AlbersKind::Ellipsoidal {
                    authalic,
                    quotient_at_pole,
                    ec,
                } => {
                    let qs = (self.constant - phi * phi) / self.cone;
                    if (ec - qs.abs()).abs() > INVERSE_TOLERANCE {
                        if qs.abs() > 2.0 {
                            return Err(TransformError::OutsideDomain);
                        }
                        let beta = asin(qs / quotient_at_pole);
                        let latitude = authalic.inverse(beta);
                        if latitude == f64::INFINITY {
                            return Err(TransformError::OutsideDomain);
                        }
                        latitude
                    } else if qs < 0.0 {
                        -FRAC_PI_2
                    } else {
                        FRAC_PI_2
                    }
                }
                AlbersKind::Spherical { doubled_cone } => {
                    let qs = (self.constant - phi * phi) / doubled_cone;
                    if qs.abs() <= 1.0 {
                        asin(qs)
                    } else if qs < 0.0 {
                        -FRAC_PI_2
                    } else {
                        FRAC_PI_2
                    }
                }
            };
            Ok((atan2(x, y) / self.cone, latitude))
        } else {
            Ok((
                0.0,
                if self.cone > 0.0 {
                    FRAC_PI_2
                } else {
                    -FRAC_PI_2
                },
            ))
        }
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let first = parameters.angle("lat_1")?.unwrap_or(0.0);
    let second = parameters.angle("lat_2")?.unwrap_or(0.0);
    Ok(relative_setup(AlbersEqualArea::new(
        &frame.ellipsoid,
        frame.origin_latitude,
        first,
        second,
    )?))
}

pub(super) fn create_leac(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    let parallel = parameters.angle("lat_1")?.unwrap_or(0.0);
    Ok(relative_setup(AlbersEqualArea::from_pole(
        &frame.ellipsoid,
        frame.origin_latitude,
        parameters.flag("south")?,
        parallel,
    )?))
}

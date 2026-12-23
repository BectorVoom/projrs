// Upstream: PROJ/src/projections/healpix.cpp
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use projrs_core::float_math::{asin, cos, pow, sin};
use projrs_core::latitude::AuthalicCoefficients;
use projrs_core::{Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::Setup;

/// Fuzz for rounding errors.
const EPS: f64 = 1e-15;

/// A rotation matrix of the plane.
type Rotation = [[f64; 2]; 2];

const IDENTITY: Rotation = [[1.0, 0.0], [0.0, 1.0]];
/// Counterclockwise by 90°, 180°, and 270°.
const ROTATE_1: Rotation = [[0.0, -1.0], [1.0, 0.0]];
const ROTATE_2: Rotation = [[-1.0, 0.0], [0.0, -1.0]];
const ROTATE_3: Rotation = [[0.0, 1.0], [-1.0, 0.0]];

/// The rotation by `quarters` times 90°, from -3 to 3.
fn rotation(quarters: i32) -> Rotation {
    match quarters {
        1 | -3 => ROTATE_1,
        2 | -2 => ROTATE_2,
        3 | -1 => ROTATE_3,
        _ => IDENTITY,
    }
}

fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn rotate((x, y): (f64, f64), angle: f64) -> (f64, f64) {
    (
        x * cos(angle) - y * sin(angle),
        y * cos(angle) + x * sin(angle),
    )
}

/// Whether a point is inside a polygon or on a vertex.
fn is_in_polygon(vertices: &[(f64, f64)], x: f64, y: f64) -> bool {
    if vertices.iter().any(|&(vx, vy)| x == vx && y == vy) {
        return true;
    }
    let mut counter = 0;
    for pair in vertices.windows(2) {
        let &[(x1, y1), (x2, y2)] = pair else {
            continue;
        };
        // Comparisons as in upstream's macros, also for NaN.
        let low = if y1 < y2 { y1 } else { y2 };
        let high = if y1 > y2 { y1 } else { y2 };
        let right = if x1 > x2 { x1 } else { x2 };
        if y > low && y <= high && x <= right && y1 != y2 {
            let intersection = (y - y1) * (x2 - x1) / (y2 - y1) + x1;
            if x1 == x2 || x <= intersection {
                counter += 1;
            }
        }
    }
    counter % 2 != 0
}

/// Whether a point is in the image of the HEALPix projection.
fn is_in_healpix_image(x: f64, y: f64) -> bool {
    let vertices = [
        (-PI - EPS, FRAC_PI_4),
        (-3.0 * FRAC_PI_4, FRAC_PI_2 + EPS),
        (-FRAC_PI_2, FRAC_PI_4 + EPS),
        (-FRAC_PI_4, FRAC_PI_2 + EPS),
        (0.0, FRAC_PI_4 + EPS),
        (FRAC_PI_4, FRAC_PI_2 + EPS),
        (FRAC_PI_2, FRAC_PI_4 + EPS),
        (3.0 * FRAC_PI_4, FRAC_PI_2 + EPS),
        (PI + EPS, FRAC_PI_4),
        (PI + EPS, -FRAC_PI_4),
        (3.0 * FRAC_PI_4, -FRAC_PI_2 - EPS),
        (FRAC_PI_2, -FRAC_PI_4 - EPS),
        (FRAC_PI_4, -FRAC_PI_2 - EPS),
        (0.0, -FRAC_PI_4 - EPS),
        (-FRAC_PI_4, -FRAC_PI_2 - EPS),
        (-FRAC_PI_2, -FRAC_PI_4 - EPS),
        (-3.0 * FRAC_PI_4, -FRAC_PI_2 - EPS),
        (-PI - EPS, -FRAC_PI_4),
        (-PI - EPS, FRAC_PI_4),
    ];
    is_in_polygon(&vertices, x, y)
}

/// Whether a point is in the image of the rHEALPix projection.
fn is_in_rhealpix_image(x: f64, y: f64, north_square: i32, south_square: i32) -> bool {
    let north = f64::from(north_square);
    let south = f64::from(south_square);
    let vertices = [
        (-PI - EPS, FRAC_PI_4 + EPS),
        (-PI + north * FRAC_PI_2 - EPS, FRAC_PI_4 + EPS),
        (-PI + north * FRAC_PI_2 - EPS, 3.0 * FRAC_PI_4 + EPS),
        (-PI + (north + 1.0) * FRAC_PI_2 + EPS, 3.0 * FRAC_PI_4 + EPS),
        (-PI + (north + 1.0) * FRAC_PI_2 + EPS, FRAC_PI_4 + EPS),
        (PI + EPS, FRAC_PI_4 + EPS),
        (PI + EPS, -FRAC_PI_4 - EPS),
        (-PI + (south + 1.0) * FRAC_PI_2 + EPS, -FRAC_PI_4 - EPS),
        (
            -PI + (south + 1.0) * FRAC_PI_2 + EPS,
            -3.0 * FRAC_PI_4 - EPS,
        ),
        (-PI + south * FRAC_PI_2 - EPS, -3.0 * FRAC_PI_4 - EPS),
        (-PI + south * FRAC_PI_2 - EPS, -FRAC_PI_4 - EPS),
        (-PI - EPS, -FRAC_PI_4 - EPS),
    ];
    is_in_polygon(&vertices, x, y)
}

/// The HEALPix projection on the unit sphere.
fn healpix_sphere(lam: f64, phi: f64) -> (f64, f64) {
    let phi0 = asin(2.0 / 3.0);
    if phi.abs() <= phi0 {
        // Equatorial region.
        (lam, 3.0 * PI / 8.0 * sin(phi))
    } else {
        let sigma = (3.0 * (1.0 - sin(phi).abs())).sqrt();
        let mut cap = (2.0 * lam / PI + 2.0).floor();
        if cap >= 4.0 {
            cap = 3.0;
        }
        let center = -3.0 * FRAC_PI_4 + FRAC_PI_2 * cap;
        (
            center + (lam - center) * sigma,
            sign(phi) * FRAC_PI_4 * (2.0 - sigma),
        )
    }
}

fn healpix_sphere_inverse(x: f64, y: f64) -> (f64, f64) {
    if y.abs() <= FRAC_PI_4 {
        (x, asin(8.0 * y / (3.0 * PI)))
    } else if y.abs() < FRAC_PI_2 {
        let mut cap = (2.0 * x / PI + 2.0).floor();
        if cap >= 4.0 {
            cap = 3.0;
        }
        let center = -3.0 * FRAC_PI_4 + FRAC_PI_2 * cap;
        let tau = 2.0 - 4.0 * y.abs() / PI;
        (
            center + (x - center) / tau,
            sign(y) * asin(1.0 - pow(tau, 2.0) / 3.0),
        )
    } else {
        (-PI, sign(y) * FRAC_PI_2)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Region {
    North,
    South,
    Equatorial,
}

/// The polar cap that a point lies in, and its pole point.
struct Cap {
    number: i32,
    x: f64,
    y: f64,
    region: Region,
}

/// The cap of a point of the HEALPix image, or with `is_inverse` of the
/// rHEALPix image.
fn cap_of(x: f64, y: f64, north_square: i32, south_square: i32, is_inverse: bool) -> Cap {
    let region = if y > FRAC_PI_4 {
        Region::North
    } else if y < -FRAC_PI_4 {
        Region::South
    } else {
        return Cap {
            number: 0,
            x,
            y,
            region: Region::Equatorial,
        };
    };
    let pole_y = if region == Region::North {
        FRAC_PI_2
    } else {
        -FRAC_PI_2
    };
    if !is_inverse {
        let (number, pole_x) = if x < -FRAC_PI_2 {
            (0, -3.0 * FRAC_PI_4)
        } else if (-FRAC_PI_2..0.0).contains(&x) {
            (1, -FRAC_PI_4)
        } else if (0.0..FRAC_PI_2).contains(&x) {
            (2, FRAC_PI_4)
        } else {
            (3, 3.0 * FRAC_PI_4)
        };
        return Cap {
            number,
            x: pole_x,
            y: pole_y,
            region,
        };
    }
    // The cap that the point moves to when the polar square is taken apart.
    let square = if region == Region::North {
        north_square
    } else {
        south_square
    };
    let pole_x = -3.0 * FRAC_PI_4 + f64::from(square) * FRAC_PI_2;
    let x = x - f64::from(square) * FRAC_PI_2;
    let number = if region == Region::North {
        if y >= -x - FRAC_PI_4 - EPS && y < x + 5.0 * FRAC_PI_4 - EPS {
            (square + 1) % 4
        } else if y > -x - FRAC_PI_4 + EPS && y >= x + 5.0 * FRAC_PI_4 - EPS {
            (square + 2) % 4
        } else if y <= -x - FRAC_PI_4 + EPS && y > x + 5.0 * FRAC_PI_4 + EPS {
            (square + 3) % 4
        } else {
            square
        }
    } else if y <= x + FRAC_PI_4 + EPS && y > -x - 5.0 * FRAC_PI_4 + EPS {
        (square + 1) % 4
    } else if y < x + FRAC_PI_4 - EPS && y <= -x - 5.0 * FRAC_PI_4 + EPS {
        (square + 2) % 4
    } else if y >= x + FRAC_PI_4 - EPS && y < -x - 5.0 * FRAC_PI_4 - EPS {
        (square + 3) % 4
    } else {
        square
    };
    Cap {
        number,
        x: pole_x,
        y: pole_y,
        region,
    }
}

/// Combines the polar caps into two polar squares, or with `is_inverse` takes
/// them apart.
fn combine_caps(
    (x, y): (f64, f64),
    north_square: i32,
    south_square: i32,
    is_inverse: bool,
) -> (f64, f64) {
    let cap = cap_of(x, y, north_square, south_square, is_inverse);
    if cap.region == Region::Equatorial {
        return (cap.x, cap.y);
    }
    let is_north = cap.region == Region::North;
    let pole = if is_north { north_square } else { south_square };
    let quarters = if is_north != is_inverse {
        cap.number - pole
    } else {
        -(cap.number - pole)
    };
    let matrix = rotation(quarters);
    let difference = [x - cap.x, y - cap.y];
    let [rotated_x, rotated_y] = matrix.map(|row| {
        let mut sum = 0.0;
        for (a, b) in row.iter().zip(&difference) {
            sum += a * b;
        }
        sum
    });
    let target = if is_inverse { cap.number } else { pole };
    let a_x = -3.0 * FRAC_PI_4 + f64::from(target) * FRAC_PI_2;
    let a_y = f64::from(if is_north { 1 } else { -1 }) * FRAC_PI_2;
    (rotated_x + a_x, rotated_y + a_y)
}

/// HEALPix projection (`healpix`). On an ellipsoid, the semi-major axis of the
/// frame must be the authalic radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Healpix {
    rotation: f64,
    authalic: Option<AuthalicCoefficients>,
}

/// rHEALPix projection (`rhealpix`), with the same note on the radius as
/// [`Healpix`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RHealpix {
    north_square: i32,
    south_square: i32,
    authalic: Option<AuthalicCoefficients>,
}

fn authalic_for(ellipsoid: &Ellipsoid) -> Option<AuthalicCoefficients> {
    (ellipsoid.eccentricity_squared() != 0.0).then(|| AuthalicCoefficients::new(ellipsoid))
}

fn to_authalic(authalic: Option<&AuthalicCoefficients>, phi: f64) -> f64 {
    authalic.map_or(phi, |authalic| authalic.latitude(phi, sin(phi), cos(phi)))
}

fn from_authalic(authalic: Option<&AuthalicCoefficients>, beta: f64) -> f64 {
    authalic.map_or(beta, |authalic| authalic.inverse(beta))
}

impl Healpix {
    /// Creates the projection, with the plane rotated by `rotation` radians.
    #[must_use]
    pub fn new(ellipsoid: &Ellipsoid, rotation: f64) -> Self {
        Self {
            rotation,
            authalic: authalic_for(ellipsoid),
        }
    }
}

impl Projection for Healpix {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi = to_authalic(self.authalic.as_ref(), latitude);
        Ok(rotate(healpix_sphere(longitude, phi), -self.rotation))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (x, y) = rotate((x, y), self.rotation);
        if !is_in_healpix_image(x, y) {
            return Err(TransformError::OutsideDomain);
        }
        let (lam, phi) = healpix_sphere_inverse(x, y);
        Ok((lam, from_authalic(self.authalic.as_ref(), phi)))
    }
}

fn check_square(parameter: &'static str, square: i32) -> Result<i32, OperationError> {
    if (0..=3).contains(&square) {
        Ok(square)
    } else {
        Err(OperationError::InvalidParameter {
            parameter,
            value: f64::from(square),
            requirement: "must be between 0 and 3",
        })
    }
}

impl RHealpix {
    /// Creates the projection with the positions of the polar squares.
    ///
    /// # Errors
    /// Returns an error if a position is not 0, 1, 2, or 3.
    pub fn new(
        ellipsoid: &Ellipsoid,
        north_square: i32,
        south_square: i32,
    ) -> Result<Self, OperationError> {
        Ok(Self {
            north_square: check_square("north_square", north_square)?,
            south_square: check_square("south_square", south_square)?,
            authalic: authalic_for(ellipsoid),
        })
    }
}

impl Projection for RHealpix {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let phi = to_authalic(self.authalic.as_ref(), latitude);
        let xy = healpix_sphere(longitude, phi);
        Ok(combine_caps(
            xy,
            self.north_square,
            self.south_square,
            false,
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        if !is_in_rhealpix_image(x, y, self.north_square, self.south_square) {
            return Err(TransformError::OutsideDomain);
        }
        let (x, y) = combine_caps((x, y), self.north_square, self.south_square, true);
        let (lam, phi) = healpix_sphere_inverse(x, y);
        Ok((lam, from_authalic(self.authalic.as_ref(), phi)))
    }
}

/// Makes the semi-major axis of the frame the radius of the authalic sphere,
/// and keeps the eccentricity.
fn use_authalic_radius(frame: &mut Frame) -> Result<(), OperationError> {
    let ellipsoid = frame.ellipsoid;
    if ellipsoid.eccentricity_squared() != 0.0 {
        let qp = AuthalicCoefficients::quotient(
            1.0,
            ellipsoid.eccentricity(),
            ellipsoid.one_minus_eccentricity_squared(),
        );
        frame.ellipsoid = Ellipsoid::from_eccentricity_squared(
            ellipsoid.semi_major() * (0.5 * qp).sqrt(),
            ellipsoid.eccentricity_squared(),
        )?;
    }
    Ok(())
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let angle = parameters.number("rot_xy").unwrap_or(0.0);
    let projection = Healpix::new(&frame.ellipsoid, angle * PI / 180.0);
    use_authalic_radius(frame)?;
    Ok(relative_setup(projection))
}

pub(super) fn create_rhealpix(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    let north_square = parameters.integer("north_square")?.unwrap_or(0);
    let south_square = parameters.integer("south_square")?.unwrap_or(0);
    let projection = RHealpix::new(&frame.ellipsoid, north_square, south_square)?;
    use_authalic_radius(frame)?;
    Ok(relative_setup(projection))
}

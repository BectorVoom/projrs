// Upstream: PROJ/src/transformations/affine.cpp

//! Affine transformations and offsets of geographic coordinates.

use projrs_core::{Coord, DEG_TO_RAD, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};

const ARCSEC_TO_RAD: f64 = DEG_TO_RAD / 3600.0;

const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A matrix for `x`, `y`, and `z`, a factor for the time, and offsets for all
/// four (`affine`, `geogoffset`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    offset: [f64; 3],
    time_offset: f64,
    matrix: [[f64; 3]; 3],
    time_scale: f64,
    /// The inverse matrix and time factor, if there are any.
    reverse: Option<([[f64; 3]; 3], f64)>,
}

impl Affine {
    /// Creates `output = offset + matrix * input`, and
    /// `t = time_offset + time_scale * t`. The rows of `matrix` give the output
    /// `x`, `y`, and `z`.
    ///
    /// There is no inverse if the determinant or the time factor is 0.
    #[must_use]
    pub fn new(offset: [f64; 3], time_offset: f64, matrix: [[f64; 3]; 3], time_scale: f64) -> Self {
        Self {
            offset,
            time_offset,
            matrix,
            time_scale,
            reverse: invert(matrix)
                .map(|inverse| (inverse, 1.0 / time_scale))
                .filter(|_| time_scale != 0.0),
        }
    }

    /// Creates the offsets of `geogoffset`: longitude and latitude in radians,
    /// and height in metres.
    #[must_use]
    pub const fn geographic_offset(longitude: f64, latitude: f64, height: f64) -> Self {
        Self {
            offset: [longitude, latitude, height],
            time_offset: 0.0,
            matrix: IDENTITY,
            time_scale: 1.0,
            reverse: Some((IDENTITY, 1.0)),
        }
    }
}

fn invert(matrix: [[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let [[a, b, c], [d, e, f], [g, h, i]] = matrix;
    let ca = e * i - f * h;
    let cb = -(d * i - f * g);
    let cc = d * h - e * g;
    let cd = -(b * i - c * h);
    let ce = a * i - c * g;
    let cf = -(a * h - b * g);
    let cg = b * f - c * e;
    let ch = -(a * f - c * d);
    let ci = a * e - b * d;
    let determinant = a * ca + b * cb + c * cc;
    (determinant != 0.0).then(|| {
        [
            [ca / determinant, cd / determinant, cg / determinant],
            [cb / determinant, ce / determinant, ch / determinant],
            [cc / determinant, cf / determinant, ci / determinant],
        ]
    })
}

impl Kernel for Affine {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let Coord { x, y, z, t } = coord;
        let [[s11, s12, s13], [s21, s22, s23], [s31, s32, s33]] = self.matrix;
        let [xoff, yoff, zoff] = self.offset;
        Ok(Coord {
            x: xoff + s11 * x + s12 * y + s13 * z,
            y: yoff + s21 * x + s22 * y + s23 * z,
            z: zoff + s31 * x + s32 * y + s33 * z,
            t: self.time_offset + self.time_scale * t,
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let (matrix, time_scale) = self.reverse.ok_or(TransformError::NoInverse)?;
        let [[s11, s12, s13], [s21, s22, s23], [s31, s32, s33]] = matrix;
        let [xoff, yoff, zoff] = self.offset;
        let x = coord.x - xoff;
        let y = coord.y - yoff;
        let z = coord.z - zoff;
        Ok(Coord {
            x: s11 * x + s12 * y + s13 * z,
            y: s21 * x + s22 * y + s23 * z,
            z: s31 * x + s32 * y + s33 * z,
            t: time_scale * (coord.t - self.time_offset),
        })
    }

    fn has_inverse(&self) -> bool {
        self.reverse.is_some()
    }
}

pub(super) fn create(parameters: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    let number = |key, default| parameters.number(key).unwrap_or(default);
    let kernel = Affine::new(
        [
            number("xoff", 0.0),
            number("yoff", 0.0),
            number("zoff", 0.0),
        ],
        number("toff", 0.0),
        [
            [number("s11", 1.0), number("s12", 0.0), number("s13", 0.0)],
            [number("s21", 0.0), number("s22", 1.0), number("s23", 0.0)],
            [number("s31", 0.0), number("s32", 0.0), number("s33", 1.0)],
        ],
        number("tscale", 1.0),
    );
    Ok(Setup::new(kernel, Units::Any, Units::Any))
}

pub(super) fn create_geographic_offset(
    parameters: &Parameters,
    _: &mut Frame,
) -> Result<Setup, OperationError> {
    let number = |key| parameters.number(key).unwrap_or(0.0);
    let kernel = Affine::geographic_offset(
        number("dlon") * ARCSEC_TO_RAD,
        number("dlat") * ARCSEC_TO_RAD,
        number("dh"),
    );
    Ok(Setup::new(kernel, Units::Radians, Units::Radians))
}

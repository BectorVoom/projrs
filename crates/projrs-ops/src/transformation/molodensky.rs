// Upstream: PROJ/src/transformations/molodensky.cpp

//! Datum shifts of geographic coordinates by Molodensky's formulas.

use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{cos, pow, sin};
use projrs_core::{Coord, Ellipsoid, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::Parameters;
use crate::step::{Kernel, Setup, Units};

/// Which formulas to use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MolodenskyForm {
    /// The full formulas.
    Standard,
    /// The shorter, less accurate formulas (`abridged`).
    Abridged,
}

/// A Molodensky transformation (`molodensky`).
///
/// The inverse subtracts the changes calculated at the given point, so it is
/// only close to the true inverse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Molodensky {
    ellipsoid: Ellipsoid,
    translation: [f64; 3],
    semi_major_change: f64,
    flattening_change: f64,
    form: MolodenskyForm,
}

impl Molodensky {
    /// Creates a transformation from `ellipsoid`. `translation` shifts the
    /// center in metres; the changes give the semi-major axis and flattening of
    /// the new ellipsoid.
    #[must_use]
    pub const fn new(
        ellipsoid: &Ellipsoid,
        translation: [f64; 3],
        semi_major_change: f64,
        flattening_change: f64,
        form: MolodenskyForm,
    ) -> Self {
        Self {
            ellipsoid: *ellipsoid,
            translation,
            semi_major_change,
            flattening_change,
            form,
        }
    }

    /// Radius of curvature in the prime vertical.
    fn normal_radius(&self, latitude: f64) -> f64 {
        let (a, es) = (
            self.ellipsoid.semi_major(),
            self.ellipsoid.eccentricity_squared(),
        );
        let s = sin(latitude);
        if es == 0.0 {
            return a;
        }
        a / (1.0 - es * s * s).sqrt()
    }

    /// Radius of curvature of the meridian.
    fn meridian_radius(&self, latitude: f64) -> f64 {
        let (a, es) = (
            self.ellipsoid.semi_major(),
            self.ellipsoid.eccentricity_squared(),
        );
        let s = sin(latitude);
        if es == 0.0 {
            a
        } else if latitude == 0.0 {
            a * (1.0 - es)
        } else if latitude.abs() == FRAC_PI_2 {
            a / (1.0 - es).sqrt()
        } else {
            (a * (1.0 - es)) / pow(1.0 - es * s * s, 1.5)
        }
    }

    /// Changes of longitude, latitude, and height at a point.
    fn changes(&self, coord: Coord) -> Result<[f64; 3], TransformError> {
        match self.form {
            MolodenskyForm::Standard => self.standard_changes(coord),
            MolodenskyForm::Abridged => self.abridged_changes(coord),
        }
    }

    fn standard_changes(&self, coord: Coord) -> Result<[f64; 3], TransformError> {
        let slam = sin(coord.x);
        let clam = cos(coord.x);
        let sphi = sin(coord.y);
        let cphi = cos(coord.y);

        let f = self.ellipsoid.flattening();
        let a = self.ellipsoid.semi_major();
        let es = self.ellipsoid.eccentricity_squared();
        let [dx, dy, dz] = self.translation;
        let (da, df) = (self.semi_major_change, self.flattening_change);

        let rho = self.meridian_radius(coord.y);
        let nu = self.normal_radius(coord.y);

        let mut dphi = (-dx * sphi * clam) - (dy * sphi * slam)
            + (dz * cphi)
            + ((nu * es * sphi * cphi * da) / a)
            + (sphi * cphi * (rho / (1.0 - f) + nu * (1.0 - f)) * df);
        let dphi_denom = rho + coord.z;
        if dphi_denom == 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        dphi /= dphi_denom;

        let dlam_denom = (nu + coord.z) * cphi;
        if dlam_denom == 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        let dlam = (-dx * slam + dy * clam) / dlam_denom;

        let dh = dx * cphi * clam + dy * cphi * slam + dz * sphi - (a / nu) * da
            + nu * (1.0 - f) * sphi * sphi * df;
        Ok([dlam, dphi, dh])
    }

    fn abridged_changes(&self, coord: Coord) -> Result<[f64; 3], TransformError> {
        let slam = sin(coord.x);
        let clam = cos(coord.x);
        let sphi = sin(coord.y);
        let cphi = cos(coord.y);

        let [dx, dy, dz] = self.translation;
        let (da, df) = (self.semi_major_change, self.flattening_change);
        let adffda = self.ellipsoid.semi_major() * df + self.ellipsoid.flattening() * da;

        let mut dphi =
            -dx * sphi * clam - dy * sphi * slam + dz * cphi + adffda * sin(2.0 * coord.y);
        dphi /= self.meridian_radius(coord.y);

        let mut dlam = -dx * slam + dy * clam;
        let dlam_denom = self.normal_radius(coord.y) * cphi;
        if dlam_denom == 0.0 {
            return Err(TransformError::OutsideDomain);
        }
        dlam /= dlam_denom;

        let dh = dx * cphi * clam + dy * cphi * slam + dz * sphi - da + adffda * sphi * sphi;
        Ok([dlam, dphi, dh])
    }
}

impl Kernel for Molodensky {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let [dlam, dphi, dh] = self.changes(coord)?;
        Ok(Coord {
            x: coord.x + dlam,
            y: coord.y + dphi,
            z: coord.z + dh,
            t: coord.t,
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let [dlam, dphi, dh] = self.changes(coord)?;
        Ok(Coord {
            x: coord.x - dlam,
            y: coord.y - dphi,
            z: coord.z - dh,
            t: coord.t,
        })
    }
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let required = |key| {
        parameters
            .number(key)
            .ok_or(OperationError::MissingParameter { parameter: key })
    };
    let translation = [required("dx")?, required("dy")?, required("dz")?];
    let semi_major_change = required("da")?;
    let flattening_change = required("df")?;
    let form = if parameters.has("abridged") {
        MolodenskyForm::Abridged
    } else {
        MolodenskyForm::Standard
    };
    let kernel = Molodensky::new(
        &frame.ellipsoid,
        translation,
        semi_major_change,
        flattening_change,
        form,
    );
    Ok(Setup::new(kernel, Units::Radians, Units::Radians))
}

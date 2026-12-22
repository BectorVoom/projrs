// Upstream: PROJ/src/iso19111/coordinates.cpp

//! A CRS with the epoch of its coordinates.

use crate::CoreError;
use crate::crs::{Crs, CrsSource};

/// A CRS with the epoch of its coordinates.
///
/// A dynamic CRS needs an epoch, and a static one takes none. `WGS 84` counts
/// as static without an epoch and as dynamic with one, as upstream does.
/// There is no PROJ string form: upstream has none either.
#[derive(Clone, Debug, PartialEq)]
pub struct CoordinateMetadata {
    crs: Crs,
    epoch: Option<f64>,
}

impl CoordinateMetadata {
    /// Holds a static CRS.
    ///
    /// # Errors
    /// Returns [`CoreError::MissingEpoch`] if the CRS is dynamic.
    pub fn create(crs: Crs) -> Result<Self, CoreError> {
        if crs.is_dynamic(false) {
            return Err(CoreError::MissingEpoch);
        }
        Ok(Self { crs, epoch: None })
    }

    /// Holds a CRS with an epoch in decimal years.
    ///
    /// Upstream also accepts an epoch on a static CRS when the database has
    /// point motion operations for it (coordinates.cpp CoordinateMetadata::create
    /// with dbContext). Callers that have that fact can use
    /// [`Self::create_with_epoch_allowing_point_motion`].
    ///
    /// # Errors
    /// Returns [`CoreError::UnexpectedEpoch`] if the CRS is static.
    pub fn create_with_epoch(crs: Crs, epoch: f64) -> Result<Self, CoreError> {
        Self::create_with_epoch_allowing_point_motion(crs, epoch, false)
    }

    /// Holds a CRS with an epoch in decimal years.
    ///
    /// A static CRS is accepted only when `has_point_motion` is true, as in
    /// upstream's CoordinateMetadata::create with a database context.
    ///
    /// # Errors
    /// Returns [`CoreError::UnexpectedEpoch`] if the CRS is static and no
    /// point motion operation applies.
    pub fn create_with_epoch_allowing_point_motion(
        crs: Crs,
        epoch: f64,
        has_point_motion: bool,
    ) -> Result<Self, CoreError> {
        if !crs.is_dynamic(true) && !has_point_motion {
            return Err(CoreError::UnexpectedEpoch);
        }
        Ok(Self {
            crs,
            epoch: Some(rounded_epoch(epoch)),
        })
    }

    /// The CRS.
    #[must_use]
    pub const fn crs(&self) -> &Crs {
        &self.crs
    }

    /// The epoch in decimal years, if there is one.
    #[must_use]
    pub const fn epoch(&self) -> Option<f64> {
        self.epoch
    }

    /// The epoch in decimal years, or NaN if there is none.
    #[must_use]
    pub fn epoch_decimal_year(&self) -> f64 {
        self.epoch.unwrap_or(f64::NAN)
    }

    /// Returns the metadata with its CRS promoted to 3D.
    ///
    /// A CRS that has a height, or that cannot have one, stays the same. If
    /// `source` has the 3D form of a geographic CRS, it is used. Without
    /// `new_name`, the name stays the same.
    ///
    /// # Errors
    /// Returns an error if the axes of the new CRS do not fit together.
    pub fn promote_to_3d(
        &self,
        new_name: Option<&str>,
        source: Option<&dyn CrsSource>,
    ) -> Result<Self, CoreError> {
        let crs = self.crs.promote_to_3d(new_name, source)?;
        Ok(match self.epoch {
            Some(epoch) => Self {
                crs,
                epoch: Some(epoch),
            },
            None => Self { crs, epoch: None },
        })
    }
}

/// Rounds an epoch to the nearest thousandth when it is close to one.
///
/// Years go through seconds and back, which can leave noise such as
/// `2023.5000000000005`. Upstream does the same in `internal.cpp`.
#[must_use]
pub(crate) fn rounded_epoch(year: f64) -> f64 {
    if (1000.0 * year - (1000.0 * year).round()).abs() <= 0.001 {
        (1000.0 * year).round() / 1000.0
    } else {
        year
    }
}

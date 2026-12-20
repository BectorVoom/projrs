// Upstream: PROJ/src/ell_set.cpp
use crate::CoreError;
use crate::float_math::{asin, pow, tan};

/// An oblate ellipsoid of revolution, or a sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipsoid {
    semi_major: f64,
    eccentricity: f64,
    eccentricity_squared: f64,
    third_flattening: f64,
}

impl Ellipsoid {
    /// Creates a sphere.
    ///
    /// # Errors
    /// Returns an error if the radius is not positive and finite.
    pub fn sphere(radius: f64) -> Result<Self, CoreError> {
        Self::from_eccentricity_squared(radius, 0.0)
    }

    /// Creates an ellipsoid from its semi-major axis and inverse flattening.
    ///
    /// # Errors
    /// Returns an error if the parameters do not describe an ellipsoid.
    pub fn from_inverse_flattening(
        semi_major: f64,
        inverse_flattening: f64,
    ) -> Result<Self, CoreError> {
        let flattening = 1.0 / inverse_flattening;
        Self::from_eccentricity_squared(semi_major, 2.0 * flattening - flattening * flattening)
    }

    /// Creates an ellipsoid from its semi-major and semi-minor axes.
    ///
    /// # Errors
    /// Returns an error if the parameters do not describe an ellipsoid.
    pub fn from_axes(semi_major: f64, semi_minor: f64) -> Result<Self, CoreError> {
        let flattening = (semi_major - semi_minor) / semi_major;
        Self::from_eccentricity_squared(semi_major, 2.0 * flattening - flattening * flattening)
    }

    /// Creates an ellipsoid from its semi-major axis and squared eccentricity.
    ///
    /// # Errors
    /// Returns an error if the parameters do not describe an ellipsoid.
    pub fn from_eccentricity_squared(
        semi_major: f64,
        eccentricity_squared: f64,
    ) -> Result<Self, CoreError> {
        if !(semi_major.is_finite() && semi_major > 0.0) {
            return Err(CoreError::InvalidSemiMajorAxis { semi_major });
        }
        if !(0.0..1.0).contains(&eccentricity_squared) {
            return Err(CoreError::InvalidEccentricity {
                eccentricity_squared,
            });
        }
        let eccentricity = eccentricity_squared.sqrt();
        // Same route as upstream, so that the rounding matches.
        let angular_eccentricity = asin(eccentricity);
        Ok(Self {
            semi_major,
            eccentricity,
            eccentricity_squared,
            third_flattening: pow(tan(angular_eccentricity / 2.0), 2.0),
        })
    }

    /// Semi-major axis in metres.
    #[must_use]
    pub const fn semi_major(&self) -> f64 {
        self.semi_major
    }

    /// First eccentricity.
    #[must_use]
    pub const fn eccentricity(&self) -> f64 {
        self.eccentricity
    }

    /// Square of the first eccentricity.
    #[must_use]
    pub const fn eccentricity_squared(&self) -> f64 {
        self.eccentricity_squared
    }

    /// Third flattening, `(a - b) / (a + b)`.
    #[must_use]
    pub const fn third_flattening(&self) -> f64 {
        self.third_flattening
    }

    /// Returns true if the ellipsoid is a sphere.
    #[must_use]
    pub fn is_sphere(&self) -> bool {
        self.eccentricity_squared == 0.0
    }
}

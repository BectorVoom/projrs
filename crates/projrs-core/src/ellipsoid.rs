// Upstream: PROJ/src/ell_set.cpp
use crate::CoreError;
use crate::float_math::{asin, cos, pow, tan};

/// An oblate ellipsoid of revolution, or a sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipsoid {
    semi_major: f64,
    semi_minor: f64,
    flattening: f64,
    eccentricity: f64,
    eccentricity_squared: f64,
    second_eccentricity_squared: f64,
    third_flattening: f64,
}

/// The numbers that define an ellipsoid.
///
/// The numbers other than the first two can be 0, and are then calculated.
/// Upstream keeps a given number instead of calculating it again, which can
/// change the last digit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EllipsoidParts {
    /// Semi-major axis in metres.
    pub semi_major: f64,
    /// Square of the first eccentricity.
    pub eccentricity_squared: f64,
    /// First eccentricity, or 0.
    pub eccentricity: f64,
    /// Flattening, or 0.
    pub flattening: f64,
    /// Semi-minor axis in metres, or 0.
    pub semi_minor: f64,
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
        Self::from_parts(EllipsoidParts {
            semi_major,
            eccentricity_squared: 2.0 * flattening - flattening * flattening,
            flattening,
            ..EllipsoidParts::default()
        })
    }

    /// Creates an ellipsoid from its semi-major and semi-minor axes.
    ///
    /// # Errors
    /// Returns an error if the parameters do not describe an ellipsoid.
    pub fn from_axes(semi_major: f64, semi_minor: f64) -> Result<Self, CoreError> {
        let flattening = (semi_major - semi_minor) / semi_major;
        Self::from_parts(EllipsoidParts {
            semi_major,
            eccentricity_squared: 2.0 * flattening - flattening * flattening,
            flattening,
            semi_minor,
            ..EllipsoidParts::default()
        })
    }

    /// Creates an ellipsoid from its semi-major axis and squared eccentricity.
    ///
    /// # Errors
    /// Returns an error if the parameters do not describe an ellipsoid.
    pub fn from_eccentricity_squared(
        semi_major: f64,
        eccentricity_squared: f64,
    ) -> Result<Self, CoreError> {
        Self::from_parts(EllipsoidParts {
            semi_major,
            eccentricity_squared,
            ..EllipsoidParts::default()
        })
    }

    /// Creates an ellipsoid from its defining numbers
    /// (`pj_calc_ellipsoid_params`).
    ///
    /// # Errors
    /// Returns an error if the parameters do not describe an ellipsoid.
    pub fn from_parts(parts: EllipsoidParts) -> Result<Self, CoreError> {
        let EllipsoidParts {
            semi_major,
            eccentricity_squared,
            ..
        } = parts;
        if !(semi_major.is_finite() && semi_major > 0.0) {
            return Err(CoreError::InvalidSemiMajorAxis { semi_major });
        }
        if !(0.0..1.0).contains(&eccentricity_squared) {
            return Err(CoreError::InvalidEccentricity {
                eccentricity_squared,
            });
        }
        let given_or = |given: f64, calculated: f64| if given == 0.0 { calculated } else { given };
        let eccentricity = given_or(parts.eccentricity, eccentricity_squared.sqrt());
        // Same route as upstream, so that the rounding matches.
        let angular_eccentricity = asin(eccentricity);
        let second_eccentricity = tan(angular_eccentricity);
        let flattening = given_or(parts.flattening, 1.0 - cos(angular_eccentricity));
        if !(0.0..1.0).contains(&flattening) {
            return Err(CoreError::InvalidEccentricity {
                eccentricity_squared,
            });
        }
        Ok(Self {
            semi_major,
            semi_minor: given_or(parts.semi_minor, (1.0 - flattening) * semi_major),
            flattening,
            eccentricity,
            eccentricity_squared,
            second_eccentricity_squared: second_eccentricity * second_eccentricity,
            third_flattening: pow(tan(angular_eccentricity / 2.0), 2.0),
        })
    }

    /// Semi-major axis in metres.
    #[must_use]
    pub const fn semi_major(&self) -> f64 {
        self.semi_major
    }

    /// Semi-minor axis in metres.
    #[must_use]
    pub const fn semi_minor(&self) -> f64 {
        self.semi_minor
    }

    /// Flattening, `(a - b) / a`.
    #[must_use]
    pub const fn flattening(&self) -> f64 {
        self.flattening
    }

    /// Square of the second eccentricity (`e2s`).
    #[must_use]
    pub const fn second_eccentricity_squared(&self) -> f64 {
        self.second_eccentricity_squared
    }

    /// `1 - es`, where `es` is the squared eccentricity (`one_es`).
    #[must_use]
    pub fn one_minus_eccentricity_squared(&self) -> f64 {
        1.0 - self.eccentricity_squared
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

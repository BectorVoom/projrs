// Upstream: PROJ/src/iso19111/datum.cpp

use super::ellipsoid_table::ELLIPSOIDS;
use crate::object::{Criterion, ObjectProperties};
use crate::unit::{Measure, UnitOfMeasure};
use crate::{CoreError, Ellipsoid};

/// The celestial body of most ellipsoids.
pub const EARTH: &str = "Earth";
/// The celestial body of an ellipsoid that is clearly not that of Earth.
pub const NON_EARTH_BODY: &str = "Non-Earth body";

/// Two radii that differ by less than this belong to the same body.
const MAX_RELATIVE_DIFFERENCE_OF_BODY: f64 = 0.007;

/// The second parameter of an ellipsoid in [`ELLIPSOIDS`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProjShape {
    /// The inverse flattening.
    InverseFlattening(f64),
    /// The semi-minor axis in metres.
    SemiMinorAxis(f64),
}

/// Ellipsoids and celestial bodies, usually from a database.
pub trait CelestialBodySource: Send + Sync {
    /// The ellipsoid whose name is closest to `name`.
    fn ellipsoid_by_name(&self, name: &str) -> Option<EllipsoidDefinition>;

    /// The body whose radius differs from `radius`, in metres, by less than the
    /// given part.
    fn body_by_radius(&self, radius: f64, max_relative_difference: f64) -> Option<String>;
}

#[derive(Clone, Debug, PartialEq)]
enum SecondParameter {
    /// The ellipsoid is a sphere.
    None,
    InverseFlattening(f64),
    SemiMinorAxis(Measure),
}

/// An ellipsoid with the parameters that its source gives.
///
/// [`Ellipsoid`] has the values that calculations need.
#[derive(Clone, Debug, PartialEq)]
pub struct EllipsoidDefinition {
    properties: ObjectProperties,
    semi_major_axis: Measure,
    second: SecondParameter,
    celestial_body: String,
}

impl EllipsoidDefinition {
    /// Creates a sphere.
    #[must_use]
    pub fn sphere(
        properties: ObjectProperties,
        radius: Measure,
        celestial_body: impl Into<String>,
    ) -> Self {
        Self {
            properties,
            semi_major_axis: radius,
            second: SecondParameter::None,
            celestial_body: celestial_body.into(),
        }
    }

    /// Creates an ellipsoid from its inverse flattening. 0 gives a sphere.
    #[must_use]
    pub fn flattened(
        properties: ObjectProperties,
        semi_major_axis: Measure,
        inverse_flattening: f64,
        celestial_body: impl Into<String>,
    ) -> Self {
        let second = if inverse_flattening == 0.0 {
            SecondParameter::None
        } else {
            SecondParameter::InverseFlattening(inverse_flattening)
        };
        Self {
            properties,
            semi_major_axis,
            second,
            celestial_body: celestial_body.into(),
        }
    }

    /// Creates an ellipsoid from its two axes.
    #[must_use]
    pub fn two_axis(
        properties: ObjectProperties,
        semi_major_axis: Measure,
        semi_minor_axis: Measure,
        celestial_body: impl Into<String>,
    ) -> Self {
        Self {
            properties,
            semi_major_axis,
            second: SecondParameter::SemiMinorAxis(semi_minor_axis),
            celestial_body: celestial_body.into(),
        }
    }

    /// The Clarke 1866 ellipsoid.
    #[must_use]
    pub fn clarke_1866() -> Self {
        Self::two_axis(
            ObjectProperties::epsg("Clarke 1866", 7008),
            metres(6_378_206.4),
            metres(6_356_583.8),
            EARTH,
        )
    }

    /// The WGS 84 ellipsoid.
    #[must_use]
    pub fn wgs84() -> Self {
        Self::flattened(
            ObjectProperties::epsg("WGS 84", 7030),
            metres(6_378_137.0),
            298.257_223_563,
            EARTH,
        )
    }

    /// The GRS 1980 ellipsoid.
    #[must_use]
    pub fn grs1980() -> Self {
        Self::flattened(
            ObjectProperties::epsg("GRS 1980", 7019),
            metres(6_378_137.0),
            298.257_222_101,
            EARTH,
        )
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// The semi-major axis, or the radius of a sphere.
    #[must_use]
    pub const fn semi_major_axis(&self) -> &Measure {
        &self.semi_major_axis
    }

    /// The inverse flattening, if it was given.
    #[must_use]
    pub const fn inverse_flattening(&self) -> Option<f64> {
        match self.second {
            SecondParameter::InverseFlattening(value) => Some(value),
            _ => None,
        }
    }

    /// The semi-minor axis, if it was given.
    #[must_use]
    pub const fn semi_minor_axis(&self) -> Option<&Measure> {
        match &self.second {
            SecondParameter::SemiMinorAxis(value) => Some(value),
            _ => None,
        }
    }

    /// The celestial body, such as `Earth`.
    #[must_use]
    pub fn celestial_body(&self) -> &str {
        &self.celestial_body
    }

    /// Returns whether both axes are the same.
    #[must_use]
    pub fn is_sphere(&self) -> bool {
        match &self.second {
            SecondParameter::None => true,
            SecondParameter::InverseFlattening(value) => *value == 0.0,
            SecondParameter::SemiMinorAxis(value) => *value == self.semi_major_axis,
        }
    }

    /// The inverse flattening, calculated if necessary. 0 for a sphere.
    #[must_use]
    pub fn computed_inverse_flattening(&self) -> f64 {
        match &self.second {
            SecondParameter::None => 0.0,
            SecondParameter::InverseFlattening(value) => *value,
            SecondParameter::SemiMinorAxis(value) => {
                let a = self.semi_major_axis.si_value();
                let b = value.si_value();
                if a == b { 0.0 } else { a / (a - b) }
            }
        }
    }

    /// The semi-minor axis, calculated if necessary.
    #[must_use]
    pub fn computed_semi_minor_axis(&self) -> Measure {
        match &self.second {
            SecondParameter::None => self.semi_major_axis.clone(),
            SecondParameter::InverseFlattening(value) => Measure::new(
                (1.0 - 1.0 / value) * self.semi_major_axis.value(),
                self.semi_major_axis.unit().clone(),
            ),
            SecondParameter::SemiMinorAxis(value) => value.clone(),
        }
    }

    /// The square of the first eccentricity.
    #[must_use]
    pub fn squared_eccentricity(&self) -> f64 {
        let inverse = self.computed_inverse_flattening();
        let flattening = if inverse == 0.0 { 0.0 } else { 1.0 / inverse };
        flattening * (2.0 - flattening)
    }

    /// The ellipsoid for calculations.
    ///
    /// # Errors
    /// Returns an error if the parameters do not describe an ellipsoid.
    pub fn shape(&self) -> Result<Ellipsoid, CoreError> {
        let semi_major = self.semi_major_axis.si_value();
        match &self.second {
            SecondParameter::None => Ellipsoid::sphere(semi_major),
            SecondParameter::InverseFlattening(value) => {
                Ellipsoid::from_inverse_flattening(semi_major, *value)
            }
            SecondParameter::SemiMinorAxis(value) => {
                Ellipsoid::from_axes(semi_major, value.si_value())
            }
        }
    }

    /// The name that PROJ strings use for this ellipsoid, and its longer name.
    #[must_use]
    pub fn proj_name(&self) -> Option<(&'static str, &'static str)> {
        let is_close = |value: f64, reference: f64| (value - reference).abs() < 1e-10 * reference;
        let a = self.semi_major_axis.si_value();
        let b = self.computed_semi_minor_axis().si_value();
        let inverse_flattening = self.computed_inverse_flattening();
        ELLIPSOIDS
            .iter()
            .find(|(_, semi_major, shape, _)| {
                is_close(a, *semi_major)
                    && match shape {
                        ProjShape::InverseFlattening(value) => is_close(inverse_flattening, *value),
                        ProjShape::SemiMinorAxis(value) => is_close(b, *value),
                    }
            })
            .map(|(id, _, _, name)| {
                let is_grs1980 = name.starts_with("GRS 1980");
                (*id, if is_grs1980 { "GRS 1980" } else { name })
            })
    }

    /// Gives a nameless ellipsoid the name of the known one with the same shape.
    #[must_use]
    pub fn identify(&self) -> Self {
        let mut result = self.clone();
        if matches!(self.properties.name(), "" | "unknown")
            && let Some((_, name)) = self.proj_name()
        {
            result.properties = result.properties.with_name(name);
        }
        result
    }

    /// Compares two ellipsoids. Only [`Criterion::Strict`] compares the names.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        let is_strict = criterion == Criterion::Strict;
        if is_strict
            && !self
                .properties
                .is_equivalent_to(&other.properties, criterion)
        {
            return false;
        }
        // Sources give different parameters for this ellipsoid.
        let modified_clarke = "Clarke 1880 mod.";
        if !is_strict
            && (self.properties.name() == modified_clarke
                || other.properties.name() == modified_clarke)
        {
            let a = self.semi_major_axis.si_value();
            let inverse = self.computed_inverse_flattening();
            return (a - other.semi_major_axis.si_value()).abs() < 1e-8 * a
                && (inverse - other.computed_inverse_flattening()).abs() < 1e-5 * inverse;
        }
        if !criterion.are_equivalent(&self.semi_major_axis, &other.semi_major_axis) {
            return false;
        }
        let is_second_equivalent = match (&self.second, &other.second) {
            (SecondParameter::SemiMinorAxis(a), SecondParameter::SemiMinorAxis(b)) => {
                criterion.are_equivalent(a, b)
            }
            (SecondParameter::InverseFlattening(a), SecondParameter::InverseFlattening(b)) => {
                let scale = |value: f64| Measure::new(value, UnitOfMeasure::SCALE_UNITY);
                criterion.are_equivalent(&scale(*a), &scale(*b))
            }
            (SecondParameter::None, SecondParameter::None) => true,
            _ => !is_strict,
        };
        is_second_equivalent
            && (is_strict
                || criterion.are_equivalent(
                    &self.computed_semi_minor_axis(),
                    &other.computed_semi_minor_axis(),
                ))
    }
}

fn metres(value: f64) -> Measure {
    Measure::new(value, UnitOfMeasure::METRE)
}

/// Finds the celestial body of an ellipsoid from its semi-major axis in metres.
///
/// `name` is the name of the ellipsoid, or empty.
#[must_use]
pub fn guess_celestial_body(
    semi_major_axis: f64,
    name: &str,
    bodies: Option<&dyn CelestialBodySource>,
) -> String {
    const EARTH_MEAN_RADIUS: f64 = 6_375_000.0;
    const LIMIT: f64 = MAX_RELATIVE_DIFFERENCE_OF_BODY;
    if (semi_major_axis - EARTH_MEAN_RADIUS).abs() < LIMIT * EARTH_MEAN_RADIUS {
        return EARTH.to_owned();
    }
    let find = |bodies: &dyn CelestialBodySource| {
        if !name.is_empty()
            && let Some(ellipsoid) = bodies.ellipsoid_by_name(name)
            && (semi_major_axis - ellipsoid.semi_major_axis.si_value()).abs()
                < LIMIT * semi_major_axis
        {
            return Some(ellipsoid.celestial_body);
        }
        bodies.body_by_radius(semi_major_axis, LIMIT)
    };
    bodies
        .and_then(find)
        .unwrap_or_else(|| NON_EARTH_BODY.to_owned())
}

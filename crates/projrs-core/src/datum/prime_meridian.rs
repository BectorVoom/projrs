// Upstream: PROJ/src/iso19111/datum.cpp
// Upstream: PROJ/src/datums.cpp

use crate::object::{Criterion, ObjectProperties};
use crate::sexagesimal::parse_angle;
use crate::unit::{Measure, UnitOfMeasure};

/// The prime meridians that PROJ strings can name, with their longitudes.
pub const PRIME_MERIDIANS: [(&str, &str); 14] = [
    ("greenwich", "0dE"),
    ("lisbon", "9d07'54.862\"W"),
    ("paris", "2d20'14.025\"E"),
    ("bogota", "74d04'51.3\"W"),
    ("madrid", "3d41'16.58\"W"),
    ("rome", "12d27'8.4\"E"),
    ("bern", "7d26'22.5\"E"),
    ("jakarta", "106d48'27.79\"E"),
    ("ferro", "17d40'W"),
    ("brussels", "4d22'4.71\"E"),
    ("stockholm", "18d3'29.8\"E"),
    ("athens", "23d42'58.815\"E"),
    ("oslo", "10d43'22.5\"E"),
    ("copenhagen", "12d34'40.35\"E"),
];

/// The meridian from which longitudes are counted.
#[derive(Clone, Debug, PartialEq)]
pub struct PrimeMeridian {
    properties: ObjectProperties,
    longitude: Measure,
}

impl PrimeMeridian {
    /// Creates a prime meridian from its longitude, counted from Greenwich.
    #[must_use]
    pub fn new(properties: ObjectProperties, longitude: Measure) -> Self {
        Self {
            properties,
            longitude,
        }
    }

    /// The meridian of Greenwich.
    #[must_use]
    pub fn greenwich() -> Self {
        Self::new(
            ObjectProperties::epsg("Greenwich", 8901),
            Measure::new(0.0, UnitOfMeasure::DEGREE),
        )
    }

    /// The reference meridian of a body other than Earth.
    #[must_use]
    pub fn reference_meridian() -> Self {
        Self::new(
            ObjectProperties::new("Reference meridian"),
            Measure::new(0.0, UnitOfMeasure::DEGREE),
        )
    }

    /// The meridian of Paris.
    #[must_use]
    pub fn paris() -> Self {
        Self::new(
            ObjectProperties::epsg("Paris", 8903),
            Measure::new(2.596_921_3, UnitOfMeasure::GRAD),
        )
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// The longitude, counted from Greenwich.
    #[must_use]
    pub const fn longitude(&self) -> &Measure {
        &self.longitude
    }

    /// The name that PROJ strings use for this longitude, such as `paris`.
    #[must_use]
    pub fn proj_name(&self) -> Option<&'static str> {
        let longitude = self.longitude.si_value();
        PRIME_MERIDIANS
            .iter()
            .find(|(_, definition)| {
                parse_angle(definition)
                    .is_some_and(|(reference, _)| (longitude - reference).abs() < 1e-10)
            })
            .map(|(name, _)| *name)
    }

    /// Compares two prime meridians.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.properties
            .is_equivalent_to(&other.properties, criterion)
            && criterion.are_equivalent_within(&self.longitude, &other.longitude, 1e-8)
    }
}

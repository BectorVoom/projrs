// Upstream: PROJ/src/iso19111/datum.cpp

//! Ellipsoids, prime meridians, datums, and datum ensembles.

mod alias;
mod ellipsoid;
mod ellipsoid_table;
mod ensemble;
mod prime_meridian;
mod proj_datum;

pub use ellipsoid::{
    CelestialBodySource, EARTH, EllipsoidDefinition, NON_EARTH_BODY, ProjShape,
    guess_celestial_body,
};
pub use ellipsoid_table::ELLIPSOIDS;
pub use ensemble::{DatumEnsemble, EnsembleProblem};
pub use prime_meridian::{PRIME_MERIDIANS, PrimeMeridian};
pub use proj_datum::{PROJ_DATUMS, ProjDatum};

use crate::metadata::is_equivalent_name;
use crate::object::{AliasSource, Criterion, DateTime, ObjectDomain, ObjectProperties};
use crate::unit::Measure;

/// Properties that all datums have.
#[derive(Clone, Debug, PartialEq)]
struct CommonProperties {
    object: ObjectProperties,
    domains: Vec<ObjectDomain>,
    anchor: Option<String>,
    anchor_epoch: Option<Measure>,
    publication_date: Option<DateTime>,
}

impl CommonProperties {
    fn new(object: ObjectProperties) -> Self {
        Self {
            object,
            domains: Vec::new(),
            anchor: None,
            anchor_epoch: None,
            publication_date: None,
        }
    }

    fn is_equivalent_or(
        &self,
        other: &Self,
        criterion: Criterion,
        is_alias: impl FnOnce() -> bool,
    ) -> bool {
        self.object
            .is_equivalent_or(&other.object, criterion, is_alias)
            && (criterion != Criterion::Strict
                || self.anchor == other.anchor && self.publication_date == other.publication_date)
    }
}

/// How a datum changes with time.
#[derive(Clone, Debug, PartialEq)]
struct Motion {
    frame_reference_epoch: Measure,
    deformation_model_name: Option<String>,
}

/// Compares the motion of two datums. If one is static, only a strict
/// comparison sees a difference.
fn is_motion_equivalent(
    motion: Option<&Motion>,
    other: Option<&Motion>,
    criterion: Criterion,
) -> bool {
    match (motion, other) {
        (Some(a), Some(b)) => {
            let name = |motion: &Motion| motion.deformation_model_name.clone().unwrap_or_default();
            criterion.are_equivalent(&a.frame_reference_epoch, &b.frame_reference_epoch)
                && is_equivalent_name(&name(a), &name(b))
        }
        (None, None) => true,
        _ => criterion != Criterion::Strict,
    }
}

macro_rules! common_methods {
    () => {
        /// The name and identifiers.
        #[must_use]
        pub const fn properties(&self) -> &ObjectProperties {
            &self.common.object
        }

        /// What the datum is used for, and where.
        #[must_use]
        pub fn domains(&self) -> &[ObjectDomain] {
            &self.common.domains
        }

        /// How the datum is tied to the Earth, as a text.
        #[must_use]
        pub fn anchor(&self) -> Option<&str> {
            self.common.anchor.as_deref()
        }

        /// The moment for which the anchor is valid.
        #[must_use]
        pub const fn anchor_epoch(&self) -> Option<&Measure> {
            self.common.anchor_epoch.as_ref()
        }

        /// When the datum was published.
        #[must_use]
        pub const fn publication_date(&self) -> Option<&DateTime> {
            self.common.publication_date.as_ref()
        }

        /// Adds a use of the datum.
        #[must_use]
        pub fn with_domain(mut self, domain: ObjectDomain) -> Self {
            self.common.domains.push(domain);
            self
        }

        /// Sets how the datum is tied to the Earth.
        #[must_use]
        pub fn with_anchor(mut self, anchor: impl Into<String>) -> Self {
            self.common.anchor = Some(anchor.into());
            self
        }

        /// Sets the moment for which the anchor is valid.
        #[must_use]
        pub fn with_anchor_epoch(mut self, epoch: Measure) -> Self {
            self.common.anchor_epoch = Some(epoch);
            self
        }

        /// Sets when the datum was published.
        #[must_use]
        pub fn with_publication_date(mut self, date: DateTime) -> Self {
            self.common.publication_date = Some(date);
            self
        }
    };
}

macro_rules! motion_methods {
    () => {
        /// Makes the datum dynamic: coordinates change with time, and the frame
        /// is defined at the given moment.
        #[must_use]
        pub fn with_frame_reference_epoch(
            mut self,
            epoch: Measure,
            deformation_model_name: Option<String>,
        ) -> Self {
            self.motion = Some(Motion {
                frame_reference_epoch: epoch,
                deformation_model_name,
            });
            self
        }

        /// Returns whether coordinates change with time.
        #[must_use]
        pub const fn is_dynamic(&self) -> bool {
            self.motion.is_some()
        }

        /// The moment at which a dynamic datum is defined.
        #[must_use]
        pub fn frame_reference_epoch(&self) -> Option<&Measure> {
            Some(&self.motion.as_ref()?.frame_reference_epoch)
        }

        /// The model that describes how coordinates change.
        #[must_use]
        pub fn deformation_model_name(&self) -> Option<&str> {
            self.motion.as_ref()?.deformation_model_name.as_deref()
        }
    };
}

/// A datum for geographic and geocentric coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct GeodeticDatum {
    common: CommonProperties,
    ellipsoid: EllipsoidDefinition,
    prime_meridian: PrimeMeridian,
    motion: Option<Motion>,
}

impl GeodeticDatum {
    /// Creates a geodetic datum.
    #[must_use]
    pub fn new(
        properties: ObjectProperties,
        ellipsoid: EllipsoidDefinition,
        prime_meridian: PrimeMeridian,
    ) -> Self {
        Self {
            common: CommonProperties::new(properties),
            ellipsoid,
            prime_meridian,
            motion: None,
        }
    }

    /// North American Datum 1927.
    #[must_use]
    pub fn epsg_6267() -> Self {
        Self::new(
            ObjectProperties::epsg("North American Datum 1927", 6267),
            EllipsoidDefinition::clarke_1866(),
            PrimeMeridian::greenwich(),
        )
    }

    /// North American Datum 1983.
    #[must_use]
    pub fn epsg_6269() -> Self {
        Self::new(
            ObjectProperties::epsg("North American Datum 1983", 6269),
            EllipsoidDefinition::grs1980(),
            PrimeMeridian::greenwich(),
        )
    }

    /// World Geodetic System 1984.
    #[must_use]
    pub fn epsg_6326() -> Self {
        Self::new(
            ObjectProperties::epsg("World Geodetic System 1984", 6326),
            EllipsoidDefinition::wgs84(),
            PrimeMeridian::greenwich(),
        )
    }

    common_methods!();
    motion_methods!();

    /// The ellipsoid.
    #[must_use]
    pub const fn ellipsoid(&self) -> &EllipsoidDefinition {
        &self.ellipsoid
    }

    /// The prime meridian.
    #[must_use]
    pub const fn prime_meridian(&self) -> &PrimeMeridian {
        &self.prime_meridian
    }

    /// Compares two datums. `aliases` helps to recognize different names of the
    /// same datum.
    #[must_use]
    pub fn is_equivalent_to(
        &self,
        other: &Self,
        criterion: Criterion,
        aliases: Option<&dyn AliasSource>,
    ) -> bool {
        self.common.is_equivalent_or(&other.common, criterion, || {
            alias::is_same_datum_name(self.properties(), other.properties(), aliases)
        }) && self
            .prime_meridian
            .is_equivalent_to(&other.prime_meridian, criterion)
            && self.ellipsoid.is_equivalent_to(&other.ellipsoid, criterion)
            && is_motion_equivalent(self.motion.as_ref(), other.motion.as_ref(), criterion)
    }
}

/// How the surface of a vertical datum was determined.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RealizationMethod {
    /// By levelling.
    Levelling,
    /// By a model of the geoid.
    Geoid,
    /// By observing tides.
    Tidal,
}

/// A datum for heights or depths.
#[derive(Clone, Debug, PartialEq)]
pub struct VerticalDatum {
    common: CommonProperties,
    realization_method: Option<RealizationMethod>,
    wkt1_type: String,
    motion: Option<Motion>,
}

impl VerticalDatum {
    /// Creates a vertical datum.
    #[must_use]
    pub fn new(properties: ObjectProperties) -> Self {
        Self {
            common: CommonProperties::new(properties),
            realization_method: None,
            wkt1_type: "2005".to_owned(),
            motion: None,
        }
    }

    common_methods!();
    motion_methods!();

    /// Sets how the surface was determined.
    #[must_use]
    pub fn with_realization_method(mut self, method: RealizationMethod) -> Self {
        self.realization_method = Some(method);
        self
    }

    /// Sets the number that WKT 1 uses for the kind of datum.
    #[must_use]
    pub fn with_wkt1_type(mut self, wkt1_type: impl Into<String>) -> Self {
        self.wkt1_type = wkt1_type.into();
        self
    }

    /// How the surface was determined.
    #[must_use]
    pub const fn realization_method(&self) -> Option<RealizationMethod> {
        self.realization_method
    }

    /// The number that WKT 1 uses for the kind of datum.
    #[must_use]
    pub fn wkt1_type(&self) -> &str {
        &self.wkt1_type
    }

    /// Compares two datums.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.common
            .is_equivalent_or(&other.common, criterion, || false)
            && self.realization_method == other.realization_method
            && is_motion_equivalent(self.motion.as_ref(), other.motion.as_ref(), criterion)
    }
}

/// A datum for time.
#[derive(Clone, Debug, PartialEq)]
pub struct TemporalDatum {
    common: CommonProperties,
    origin: DateTime,
    calendar: String,
}

impl TemporalDatum {
    /// The calendar that most temporal datums use.
    pub const PROLEPTIC_GREGORIAN: &str = "proleptic Gregorian";

    /// Creates a temporal datum from its origin and calendar.
    #[must_use]
    pub fn new(
        properties: ObjectProperties,
        origin: DateTime,
        calendar: impl Into<String>,
    ) -> Self {
        Self {
            common: CommonProperties::new(properties),
            origin,
            calendar: calendar.into(),
        }
    }

    common_methods!();

    /// The moment from which time is counted.
    #[must_use]
    pub const fn origin(&self) -> &DateTime {
        &self.origin
    }

    /// The calendar.
    #[must_use]
    pub fn calendar(&self) -> &str {
        &self.calendar
    }

    /// Compares two datums.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.common
            .is_equivalent_or(&other.common, criterion, || false)
            && self.origin == other.origin
            && self.calendar == other.calendar
    }
}

/// A datum for local coordinates, such as those of a building site.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineeringDatum {
    common: CommonProperties,
}

impl EngineeringDatum {
    /// The name of a datum that the source does not name.
    pub const UNKNOWN: &str = "Unknown engineering datum";

    /// Creates an engineering datum.
    #[must_use]
    pub fn new(properties: ObjectProperties) -> Self {
        Self {
            common: CommonProperties::new(properties),
        }
    }

    common_methods!();

    /// Compares two datums. Two unknown datums are equivalent.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        let is_unknown = |datum: &Self| matches!(datum.properties().name(), "" | Self::UNKNOWN);
        if criterion != Criterion::Strict && is_unknown(self) && is_unknown(other) {
            return true;
        }
        self.common
            .is_equivalent_or(&other.common, criterion, || false)
    }
}

/// A datum for a quantity that stands for a height, such as pressure.
#[derive(Clone, Debug, PartialEq)]
pub struct ParametricDatum {
    common: CommonProperties,
}

impl ParametricDatum {
    /// Creates a parametric datum.
    #[must_use]
    pub fn new(properties: ObjectProperties) -> Self {
        Self {
            common: CommonProperties::new(properties),
        }
    }

    common_methods!();

    /// Compares two datums.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.common
            .is_equivalent_or(&other.common, criterion, || false)
    }
}

/// A datum of any kind.
// CRSs share their datums, so the size of the largest kind does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum Datum {
    /// For geographic and geocentric coordinates.
    Geodetic(GeodeticDatum),
    /// For heights.
    Vertical(VerticalDatum),
    /// For local coordinates.
    Engineering(EngineeringDatum),
    /// For time.
    Temporal(TemporalDatum),
    /// For a quantity that stands for a height.
    Parametric(ParametricDatum),
}

impl Datum {
    /// The celestial body, for a geodetic or vertical datum. Another datum has
    /// none.
    #[must_use]
    pub fn celestial_body(&self) -> Option<&str> {
        match self {
            Self::Geodetic(datum) => Some(datum.ellipsoid().celestial_body()),
            // Upstream takes a vertical datum to be on the Earth.
            Self::Vertical(_) => Some("Earth"),
            _ => None,
        }
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        match self {
            Self::Geodetic(datum) => datum.properties(),
            Self::Vertical(datum) => datum.properties(),
            Self::Engineering(datum) => datum.properties(),
            Self::Temporal(datum) => datum.properties(),
            Self::Parametric(datum) => datum.properties(),
        }
    }

    /// Compares two datums. Datums of different kinds are never equivalent.
    #[must_use]
    pub fn is_equivalent_to(
        &self,
        other: &Self,
        criterion: Criterion,
        aliases: Option<&dyn AliasSource>,
    ) -> bool {
        match (self, other) {
            (Self::Geodetic(a), Self::Geodetic(b)) => a.is_equivalent_to(b, criterion, aliases),
            (Self::Vertical(a), Self::Vertical(b)) => a.is_equivalent_to(b, criterion),
            (Self::Engineering(a), Self::Engineering(b)) => a.is_equivalent_to(b, criterion),
            (Self::Temporal(a), Self::Temporal(b)) => a.is_equivalent_to(b, criterion),
            (Self::Parametric(a), Self::Parametric(b)) => a.is_equivalent_to(b, criterion),
            _ => false,
        }
    }
}

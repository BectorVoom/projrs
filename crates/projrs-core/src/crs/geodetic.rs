// Upstream: PROJ/src/iso19111/crs.cpp

use std::sync::Arc;

use super::{Common, CrsKind, DatumRef, Derivation, check_system};
use crate::CoreError;
use crate::conversion::Conversion;
use crate::coordinate_system::{AxisDirection, CoordinateSystem, CoordinateSystemKind};
use crate::datum::{Datum, EllipsoidDefinition, GeodeticDatum, PrimeMeridian};
use crate::metadata::Identifier;
use crate::object::{Criterion, ObjectDomain, ObjectProperties};
use crate::unit::{Measure, UnitOfMeasure};

/// A geographic, geocentric, or spherical CRS.
///
/// The coordinate system decides which of these it is. A CRS that is derived from
/// another one, such as one with rotated poles, has a [`Self::base`].
#[derive(Clone, Debug, PartialEq)]
pub struct GeodeticCrs {
    pub(super) common: Common,
    datum: DatumRef<GeodeticDatum>,
    /// The datum, or the first one of the ensemble.
    first_datum: Arc<GeodeticDatum>,
    coordinate_system: CoordinateSystem,
    derivation: Option<Derivation<GeodeticCrs>>,
}

impl GeodeticCrs {
    /// Creates a CRS from a datum or a datum ensemble.
    ///
    /// # Errors
    /// Returns an error if the ensemble contains no geodetic datums, or if the
    /// coordinate system is not ellipsoidal, spherical, or Cartesian.
    pub fn new(
        properties: ObjectProperties,
        datum: impl Into<DatumRef<GeodeticDatum>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        let datum = datum.into();
        let first_datum = match &datum {
            DatumRef::Datum(datum) => Arc::clone(datum),
            DatumRef::Ensemble(ensemble) => match ensemble.members().first() {
                Some(Datum::Geodetic(datum)) => Arc::new(datum.clone()),
                _ => {
                    return Err(CoreError::UnsuitableDatumEnsemble {
                        crs: CrsKind::Geodetic,
                    });
                }
            },
        };
        check(&coordinate_system)?;
        Ok(Self {
            common: Common::new(properties),
            datum,
            first_datum,
            coordinate_system,
            derivation: None,
        })
    }

    /// Creates a CRS that is derived from another one.
    ///
    /// # Errors
    /// Returns an error if the coordinate system is not ellipsoidal, spherical,
    /// or Cartesian.
    pub fn derived(
        properties: ObjectProperties,
        base: impl Into<Arc<Self>>,
        conversion: impl Into<Arc<Conversion>>,
        coordinate_system: CoordinateSystem,
    ) -> Result<Self, CoreError> {
        check(&coordinate_system)?;
        let base = base.into();
        Ok(Self {
            derivation: Some(Derivation::new(Arc::clone(&base), conversion)),
            ..base.with_parts(Common::new(properties), coordinate_system)
        })
    }

    /// For the constants below, whose parts always fit together.
    pub(super) fn known(
        properties: ObjectProperties,
        datum: GeodeticDatum,
        coordinate_system: CoordinateSystem,
    ) -> Self {
        let datum = Arc::new(datum);
        Self {
            common: Common::new(properties),
            first_datum: Arc::clone(&datum),
            datum: DatumRef::Datum(datum),
            coordinate_system,
            derivation: None,
        }
    }

    /// `NAD27`.
    #[must_use]
    pub fn epsg_4267() -> Self {
        Self::known(
            ObjectProperties::epsg("NAD27", 4267),
            GeodeticDatum::epsg_6267(),
            CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
        )
    }

    /// `NAD83`.
    #[must_use]
    pub fn epsg_4269() -> Self {
        Self::known(
            ObjectProperties::epsg("NAD83", 4269),
            GeodeticDatum::epsg_6269(),
            CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
        )
    }

    /// `WGS 84` with latitude and longitude.
    #[must_use]
    pub fn epsg_4326() -> Self {
        Self::known(
            ObjectProperties::epsg("WGS 84", 4326),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
        )
    }

    /// `WGS 84` with longitude and latitude.
    #[must_use]
    pub fn ogc_crs84() -> Self {
        Self::known(
            ObjectProperties::new("WGS 84 (CRS84)")
                .with_id(Identifier::new(Identifier::OGC, "CRS84")),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE),
        )
    }

    /// `WGS 84` with latitude, longitude, and height.
    #[must_use]
    pub fn epsg_4979() -> Self {
        Self::known(
            ObjectProperties::epsg("WGS 84", 4979),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::latitude_longitude_height(
                UnitOfMeasure::DEGREE,
                UnitOfMeasure::METRE,
            ),
        )
    }

    /// `WGS 84` with geocentric coordinates.
    #[must_use]
    pub fn epsg_4978() -> Self {
        Self::known(
            ObjectProperties::epsg("WGS 84", 4978),
            GeodeticDatum::epsg_6326(),
            CoordinateSystem::geocentric(UnitOfMeasure::METRE),
        )
    }

    /// `NTF (Paris)`, which uses grads and the meridian of Paris.
    #[must_use]
    pub fn epsg_4807() -> Self {
        let ellipsoid = EllipsoidDefinition::flattened(
            ObjectProperties::epsg("Clarke 1880 (IGN)", 7011),
            Measure::new(6_378_249.2, UnitOfMeasure::METRE),
            293.466_021_293_626_9,
            crate::datum::EARTH,
        );
        let datum = GeodeticDatum::new(
            ObjectProperties::epsg("Nouvelle Triangulation Francaise (Paris)", 6807),
            ellipsoid,
            PrimeMeridian::paris(),
        );
        Self::known(
            ObjectProperties::epsg("NTF (Paris)", 4807),
            datum,
            CoordinateSystem::latitude_longitude(UnitOfMeasure::GRAD),
        )
    }

    common_methods!();
    coordinate_system_method!();

    /// The datum or the datum ensemble.
    #[must_use]
    pub const fn datum(&self) -> &DatumRef<GeodeticDatum> {
        &self.datum
    }

    /// The datum, or a single datum that stands for the ensemble.
    #[must_use]
    pub fn single_datum(&self) -> Arc<GeodeticDatum> {
        if let DatumRef::Ensemble(ensemble) = &self.datum
            && let Datum::Geodetic(datum) = ensemble.as_datum()
        {
            return Arc::new(datum);
        }
        Arc::clone(&self.first_datum)
    }

    /// The ellipsoid.
    #[must_use]
    pub fn ellipsoid(&self) -> &EllipsoidDefinition {
        self.first_datum.ellipsoid()
    }

    /// The prime meridian.
    #[must_use]
    pub fn prime_meridian(&self) -> &PrimeMeridian {
        self.first_datum.prime_meridian()
    }

    /// The CRS that this one is derived from.
    #[must_use]
    pub fn base(&self) -> Option<&Arc<Self>> {
        self.derivation.as_ref().map(|derivation| &derivation.base)
    }

    /// The conversion from the base CRS.
    #[must_use]
    pub fn conversion(&self) -> Option<&Arc<Conversion>> {
        self.derivation
            .as_ref()
            .map(|derivation| &derivation.conversion)
    }

    /// Returns whether the coordinates are latitude and longitude, perhaps with a
    /// height.
    #[must_use]
    pub fn is_geographic(&self) -> bool {
        self.coordinate_system.kind() == CoordinateSystemKind::Ellipsoidal
    }

    /// Returns whether the coordinates are X, Y, and Z from the centre of the
    /// Earth.
    #[must_use]
    pub fn is_geocentric(&self) -> bool {
        self.coordinate_system.kind() == CoordinateSystemKind::Cartesian
            && matches!(
                self.coordinate_system.axes(),
                [x, y, z] if x.direction() == AxisDirection::GeocentricX
                    && y.direction() == AxisDirection::GeocentricY
                    && z.direction() == AxisDirection::GeocentricZ
            )
    }

    /// Returns whether the coordinates are a planetocentric latitude and
    /// longitude, in any order.
    #[must_use]
    pub fn is_spherical_planetocentric(&self) -> bool {
        const LATITUDE: &str = "planetocentric latitude";
        const LONGITUDE: &str = "planetocentric longitude";
        let [first, second] = self.coordinate_system.axes() else {
            return false;
        };
        let has_names = |a: &str, b: &str| {
            first.properties().name().eq_ignore_ascii_case(a)
                && second.properties().name().eq_ignore_ascii_case(b)
        };
        self.coordinate_system.kind() == CoordinateSystemKind::Spherical
            && (has_names(LATITUDE, LONGITUDE) || has_names(LONGITUDE, LATITUDE))
    }

    /// Returns whether `other` is the same geographic CRS with a height added.
    ///
    /// As upstream, this compares the datums without aliases: EPSG has
    /// `ETRS89` as an alias of all its national realizations.
    #[must_use]
    pub fn is_2d_part_of(&self, other: &Self) -> bool {
        let criterion = Criterion::Equivalent;
        let ([first, second], [other_first, other_second, _]) = (
            self.coordinate_system.axes(),
            other.coordinate_system.axes(),
        ) else {
            return false;
        };
        self.is_geographic()
            && other.is_geographic()
            && first.is_equivalent_to(other_first, criterion)
            && second.is_equivalent_to(other_second, criterion)
            && self
                .single_datum()
                .is_equivalent_to(&other.single_datum(), criterion, None)
    }

    /// Returns whether the definition did not give the axes.
    #[must_use]
    pub const fn has_implicit_axes(&self) -> bool {
        self.common.has_implicit_axes
    }

    /// Sets whether the definition did not give the axes.
    #[must_use]
    pub const fn with_implicit_axes(mut self, has_implicit_axes: bool) -> Self {
        self.common.has_implicit_axes = has_implicit_axes;
        self
    }

    /// Returns whether longitudes are not wrapped (`+over` in PROJ strings).
    #[must_use]
    pub const fn has_over(&self) -> bool {
        self.common.has_over
    }

    /// Sets whether longitudes are not wrapped.
    #[must_use]
    pub const fn with_over(mut self, has_over: bool) -> Self {
        self.common.has_over = has_over;
        self
    }

    /// A CRS with the same datum that is not derived. The caller makes sure that
    /// the coordinate system fits.
    pub(super) fn with_parts(&self, common: Common, coordinate_system: CoordinateSystem) -> Self {
        Self {
            common,
            datum: self.datum.clone(),
            first_datum: Arc::clone(&self.first_datum),
            coordinate_system,
            derivation: None,
        }
    }

    /// As [`Self::with_parts`], but derived from `base` with the same conversion.
    pub(super) fn with_base(
        &self,
        common: Common,
        base: Self,
        coordinate_system: CoordinateSystem,
    ) -> Self {
        Self {
            derivation: self.derivation.as_ref().map(|derivation| {
                Derivation::new(Arc::new(base.clone()), Arc::clone(&derivation.conversion))
            }),
            ..base.with_parts(common, coordinate_system)
        }
    }
}

fn check(system: &CoordinateSystem) -> Result<(), CoreError> {
    check_system(CrsKind::Geodetic, system, |kind| {
        matches!(
            kind,
            CoordinateSystemKind::Ellipsoidal
                | CoordinateSystemKind::Spherical
                | CoordinateSystemKind::Cartesian
        )
    })
}

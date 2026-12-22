// Upstream: PROJ/src/iso19111/factory.cpp lines 5480-5700

//! Geodetic, vertical, and engineering CRSs.

use std::sync::Arc;

use projrs_core::catalog::{CatalogError, CoordinateMetadata};
use projrs_core::coordinate_system::CoordinateSystemKind;
use projrs_core::crs::{BoundCrs, Crs, EngineeringCrs, GeodeticCrs, VerticalCrs};
use projrs_core::object::ObjectProperties;
use projrs_core::user_input::{UserInputError, UserInputReader, UserObject};

use crate::row::{RowSource, TableId};

use super::{Builder, ObjectCatalog, is_set, text};
use crate::values::row_text;

/// Any object that `createObject` can return.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectValue {
    /// An extent.
    Extent(projrs_core::metadata::Extent),
    /// A unit.
    Unit(projrs_core::unit::UnitOfMeasure),
    /// A prime meridian.
    PrimeMeridian(projrs_core::datum::PrimeMeridian),
    /// An ellipsoid.
    Ellipsoid(projrs_core::datum::EllipsoidDefinition),
    /// A geodetic datum.
    GeodeticDatum(Arc<projrs_core::datum::GeodeticDatum>),
    /// A vertical datum.
    VerticalDatum(Arc<projrs_core::datum::VerticalDatum>),
    /// An engineering datum.
    EngineeringDatum(Arc<projrs_core::datum::EngineeringDatum>),
    /// A datum ensemble.
    DatumEnsemble(Arc<projrs_core::datum::DatumEnsemble>),
    /// A coordinate system.
    CoordinateSystem(projrs_core::coordinate_system::CoordinateSystem),
    /// A conversion.
    Conversion(Arc<projrs_core::conversion::Conversion>),
    /// A transformation or concatenated operation.
    Operation(Box<projrs_core::conversion::CoordinateOperation>),
    /// A CRS.
    Crs(Crs),
    /// A CRS with its epoch.
    CoordinateMetadata(CoordinateMetadata),
}

impl<R: RowSource> Builder<'_, R> {
    /// A geodetic CRS in this authority.
    pub(super) fn geodetic_crs(&self, code: &str) -> Result<Arc<GeodeticCrs>, CatalogError> {
        const KIND: &str = "geodetic CRS";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.geodetic_crs,
            || {
                let row = self.need(TableId::GeodeticCrs, code, KIND)?;
                let remarks = text(row.value(3));
                let properties = self.properties(
                    code,
                    text(row.value(2)),
                    is_set(row.value(10)),
                    Some(remarks),
                );
                let definition = text(row.value(9));
                if !definition.is_empty() {
                    let parsed = self.definition(definition, code, KIND)?;
                    return self.geodetic_from_text(parsed, properties, code);
                }
                let system = self
                    .at(text(row.value(5)))
                    .coordinate_system(&row_text(row.value(6)))?;
                let datum = self
                    .at(text(row.value(7)))
                    .geodetic_pair(&row_text(row.value(8)))?;
                // Only these pairs of type and coordinate system work.
                let subtype = text(row.value(4));
                let wanted = match subtype {
                    "geographic 2D" | "geographic 3D" => Some(CoordinateSystemKind::Ellipsoidal),
                    "geocentric" => Some(CoordinateSystemKind::Cartesian),
                    "other" => Some(CoordinateSystemKind::Spherical),
                    _ => None,
                };
                if wanted != Some(system.kind()) {
                    let reason = format!(
                        "unsupported (type, CS type) for geodeticCRS: {subtype}, {}",
                        system.kind().name()
                    );
                    return Err(self.invalid(code, KIND, reason));
                }
                let crs = GeodeticCrs::new(properties, datum, system)
                    .map_err(|problem| self.invalid(code, KIND, problem))?;
                self.with_usages(crs, code).map(Arc::new)
            },
        )
    }

    /// Reads the text definition of a CRS, which is any text that a user could
    /// give.
    pub(super) fn definition(
        &self,
        definition: &str,
        code: &str,
        kind: &'static str,
    ) -> Result<Crs, CatalogError> {
        let Some(catalog) = self.catalog.inside_definition() else {
            return Err(self.invalid(code, kind, "too many recursive calls"));
        };
        self.read_definition(&catalog, &with_type_crs(definition), code, kind)
    }

    /// Reads a text definition as it is. `catalog` is for what the text names.
    pub(super) fn read_definition(
        &self,
        catalog: &ObjectCatalog<R>,
        definition: &str,
        code: &str,
        kind: &'static str,
    ) -> Result<Crs, CatalogError> {
        let reader = UserInputReader::new().with_catalog(catalog);
        match reader.read(definition) {
            Ok(UserObject::Crs(crs)) => Ok(crs),
            Ok(_) => Err(self.invalid(code, kind, "text_definition does not define a CRS")),
            Err(UserInputError::Catalog(failure @ CatalogError::Source(_))) => Err(failure),
            Err(error) => Err(self.invalid(code, kind, error)),
        }
    }

    fn with_usages(&self, mut crs: GeodeticCrs, code: &str) -> Result<GeodeticCrs, CatalogError> {
        for domain in self.usages("geodetic_crs", code)? {
            crs = crs.with_domain(domain);
        }
        Ok(crs)
    }

    /// Gives a CRS from a text definition the properties of its row.
    fn geodetic_from_text(
        &self,
        parsed: Crs,
        properties: ObjectProperties,
        code: &str,
    ) -> Result<Arc<GeodeticCrs>, CatalogError> {
        const KIND: &str = "geodetic CRS";
        let rename = |crs: &GeodeticCrs| {
            let system = crs.coordinate_system();
            // Upstream returns a CRS with any other system as it was read.
            if !matches!(
                system.kind(),
                CoordinateSystemKind::Ellipsoidal | CoordinateSystemKind::Cartesian
            ) {
                return Ok(crs.clone());
            }
            let crs = GeodeticCrs::new(properties, crs.datum().clone(), system.clone())
                .map_err(|problem| self.invalid(code, KIND, problem))?;
            self.with_usages(crs, code)
        };
        match parsed {
            Crs::Geodetic(crs) => return rename(&crs).map(Arc::new),
            Crs::Bound(bound) => {
                if let Crs::Geodetic(base) = bound.base().as_ref() {
                    let renamed = rebind(&bound, Crs::Geodetic(rename(base)?));
                    if let Crs::Geodetic(crs) = renamed {
                        return Ok(Arc::new(crs));
                    }
                }
            }
            _ => {}
        }
        Err(self.invalid(code, KIND, "text_definition does not define a GeodeticCRS"))
    }

    /// A vertical CRS in this authority.
    pub(super) fn vertical_crs(&self, code: &str) -> Result<Arc<VerticalCrs>, CatalogError> {
        const KIND: &str = "vertical CRS";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.vertical_crs,
            || {
                let row = self.need(TableId::VerticalCrs, code, KIND)?;
                let system = self
                    .at(text(row.value(4)))
                    .coordinate_system(&row_text(row.value(5)))?;
                let datum = self
                    .at(text(row.value(6)))
                    .vertical_pair(&row_text(row.value(7)))?;
                if system.kind() != CoordinateSystemKind::Vertical {
                    let reason = format!(
                        "unsupported CS type for verticalCRS: {}",
                        system.kind().name()
                    );
                    return Err(self.invalid(code, KIND, reason));
                }
                let properties =
                    self.properties(code, text(row.value(2)), is_set(row.value(8)), None);
                let mut crs = VerticalCrs::new(properties, datum, system)
                    .map_err(|problem| self.invalid(code, KIND, problem))?;
                for domain in self.usages("vertical_crs", code)? {
                    crs = crs.with_domain(domain);
                }
                Ok(Arc::new(crs))
            },
        )
    }

    /// An engineering CRS in this authority.
    pub(super) fn engineering_crs(&self, code: &str) -> Result<Arc<EngineeringCrs>, CatalogError> {
        const KIND: &str = "engineering CRS";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.engineering_crs,
            || {
                let row = self.need(TableId::EngineeringCrs, code, KIND)?;
                let system = self
                    .at(text(row.value(4)))
                    .coordinate_system(&row_text(row.value(5)))?;
                let datum = self
                    .at(text(row.value(6)))
                    .engineering_datum(&row_text(row.value(7)))?;
                let properties =
                    self.properties(code, text(row.value(2)), is_set(row.value(8)), None);
                let mut crs = EngineeringCrs::new(properties, datum, system);
                for domain in self.usages("engineering_crs", code)? {
                    crs = crs.with_domain(domain);
                }
                Ok(Arc::new(crs))
            },
        )
    }

    /// A CRS of any kind in this authority.
    pub(super) fn crs(&self, code: &str) -> Result<Crs, CatalogError> {
        self.crs_of_kind(code, true)
    }

    /// A CRS of any kind, or of any kind but compound.
    pub(super) fn crs_of_kind(
        &self,
        code: &str,
        allow_compound: bool,
    ) -> Result<Crs, CatalogError> {
        if self.authority == "OGC" {
            if let Some(crs) = ogc_time_crs(code) {
                return Ok(crs);
            }
            if code == "84" {
                return self.crs_of_kind("CRS84", false);
            }
        }
        if self.find(TableId::GeodeticCrs, code)?.is_some() {
            return Ok(Crs::Geodetic((*self.geodetic_crs(code)?).clone()));
        }
        if self.find(TableId::ProjectedCrs, code)?.is_some() {
            return Ok(Crs::Projected((*self.projected_crs(code)?).clone()));
        }
        if self.find(TableId::VerticalCrs, code)?.is_some() {
            return Ok(Crs::Vertical((*self.vertical_crs(code)?).clone()));
        }
        if self.find(TableId::DerivedProjectedCrs, code)?.is_some() {
            let crs = self.derived_projected_crs(code)?;
            return Ok(Crs::DerivedProjected((*crs).clone()));
        }
        if self.find(TableId::EngineeringCrs, code)?.is_some() {
            return Ok(Crs::Engineering((*self.engineering_crs(code)?).clone()));
        }
        if self.find(TableId::CompoundCrs, code)?.is_some() {
            if !allow_compound {
                return Err(self.invalid(code, "CRS", "unhandled CRS type: compound"));
            }
            return Ok(Crs::Compound((*self.compound_crs(code)?).clone()));
        }
        Err(self.missing(code, "CRS"))
    }

    /// A geodetic CRS whose row has a geographic type.
    pub(super) fn geographic_crs_by_code(
        &self,
        code: &str,
    ) -> Result<Arc<GeodeticCrs>, CatalogError> {
        const KIND: &str = "geographic CRS";
        let row = self.need(TableId::GeodeticCrs, code, KIND)?;
        if !is_geographic(text(row.value(4))) {
            return Err(self.missing(code, KIND));
        }
        let crs = self.geodetic_crs(code)?;
        if !crs.is_geographic() {
            return Err(self.missing(code, KIND));
        }
        Ok(crs)
    }

    /// The first geographic CRS with a name and a number of axes.
    pub(super) fn geographic_crs(&self, name: &str, axes: usize) -> Option<GeodeticCrs> {
        let search = self.catalog.search("");
        let rows = search.rows_named(TableId::GeodeticCrs, name).ok()?;
        rows.iter()
            .filter(|row| text(row.value(0)) == self.authority && is_geographic(text(row.value(4))))
            .filter_map(|row| self.geodetic_crs(&row_text(row.value(1))).ok())
            .find(|crs| crs.is_geographic() && crs.coordinate_system().axes().len() == axes)
            .map(|crs| (*crs).clone())
    }
}

fn is_geographic(subtype: &str) -> bool {
    matches!(subtype, "geographic 2D" | "geographic 3D")
}

/// The base CRS, remembering how it was bound.
pub(super) fn rebind(bound: &BoundCrs, base: Crs) -> Crs {
    BoundCrs::new(
        ObjectProperties::new(""),
        base,
        Arc::clone(bound.hub()),
        Arc::clone(bound.transformation()),
    )
    .base_with_bound_crs()
}

/// The three OGC time CRSs, which are not in the database.
fn ogc_time_crs(code: &str) -> Option<Crs> {
    use projrs_core::coordinate_system::{Axis, CoordinateSystem, CoordinateSystemKind};
    use projrs_core::crs::TemporalCrs;
    use projrs_core::datum::TemporalDatum;
    use projrs_core::metadata::Identifier;
    use projrs_core::object::{DateTime, ObjectProperties};
    use projrs_core::unit::UnitOfMeasure;

    let time_unit = |code: &str| {
        if code == "UnixTime" {
            UnitOfMeasure::SECOND
        } else {
            UnitOfMeasure::new("day", 0.0, projrs_core::unit::UnitKind::Time)
        }
    };
    let axis = Axis::new(
        ObjectProperties::new("Time"),
        "T",
        projrs_core::coordinate_system::AxisDirection::Future,
        time_unit(code),
    );
    let system = CoordinateSystem::new(
        CoordinateSystemKind::TemporalCount,
        ObjectProperties::default(),
        vec![axis],
    )
    .ok()?;
    let (name, origin) = match code {
        "AnsiDate" => ("Ansi Date", "1600-12-31T00:00:00Z"),
        "JulianDate" => ("Julian Date", "-4714-11-24T12:00:00Z"),
        "UnixTime" => ("Unix Time", "1970-01-01T00:00:00Z"),
        _ => return None,
    };
    let datum = TemporalDatum::new(
        ObjectProperties::new(match code {
            "AnsiDate" => "Epoch time for the ANSI date (1-Jan-1601, 00h00 UTC) as day 1.",
            "JulianDate" => "The beginning of the Julian period.",
            _ => "Unix epoch",
        }),
        DateTime::new(origin),
        TemporalDatum::PROLEPTIC_GREGORIAN,
    );
    TemporalCrs::new(
        ObjectProperties::new(name).with_id(Identifier::new("OGC", code)),
        datum,
        system,
    )
    .ok()
    .map(Crs::Temporal)
}

/// Adds `+type=crs` to a PROJ string that lacks it, as
/// `pj_add_type_crs_if_needed` in `PROJ/src/crs_to_crs.cpp` does.
fn with_type_crs(definition: &str) -> String {
    let starts = ["proj=", "+proj=", "+init=", "+title="];
    if starts.iter().any(|start| definition.starts_with(start)) && !definition.contains("type=crs")
    {
        format!("{definition} +type=crs")
    } else {
        definition.to_owned()
    }
}

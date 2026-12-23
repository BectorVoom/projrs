// Upstream: PROJ/src/iso19111/factory.cpp lines 6100-6360

//! Coordinate metadata, arbitrary objects, and versioned authority names.

use projrs_core::catalog::{
    AuthorityCode, CatalogError, CoordinateMetadata, NameCatalog, ObjectKind,
};
use projrs_core::crs::DatumRef;

use crate::row::{RowSource, TableId};
use crate::search::Search;
use crate::values::row_text;

use super::crs::ObjectValue;
use super::operation::Place;
use super::{Builder, opt_string, source, text};

impl<R: RowSource> Builder<'_, R> {
    /// A CRS with its epoch.
    pub(super) fn coordinate_metadata(
        &self,
        code: &str,
    ) -> Result<CoordinateMetadata, CatalogError> {
        const KIND: &str = "coordinate metadata";
        let row = self.need(TableId::CoordinateMetadata, code, KIND)?;
        // Upstream counts this step in its recursion limit for both kinds of
        // row, and reads the text as it is.
        let Some(catalog) = self.catalog.inside_definition() else {
            return Err(self.invalid(code, KIND, "too many recursive calls"));
        };
        let crs = match text(row.value(3)) {
            "" => self.read_definition(&catalog, text(row.value(5)), code, KIND)?,
            authority => catalog
                .builder(authority)
                .crs(&row_text(row.value(4)))
                .map_err(|error| match error {
                    CatalogError::NotFound { .. } => self.invalid(code, KIND, error),
                    other => other,
                })?,
        };
        let epoch = opt_string(row.value(6))
            .map(|epoch| {
                epoch
                    .parse::<f64>()
                    .map_err(|_| self.invalid(code, KIND, format!("bad epoch {epoch}")))
            })
            .transpose()?;
        match epoch {
            Some(epoch) => {
                let takes_epoch = self.catalog.takes_epoch(&crs)?;
                CoordinateMetadata::create_with_epoch_allowing_point_motion(crs, epoch, takes_epoch)
                    .map_err(|error| self.invalid(code, KIND, error))
            }
            None => {
                CoordinateMetadata::create(crs).map_err(|error| self.invalid(code, KIND, error))
            }
        }
    }

    /// An arbitrary object by code.
    pub(super) fn object(&self, code: &str) -> Result<ObjectValue, CatalogError> {
        const KIND: &str = "object";
        let mut found = Vec::new();
        for table in OBJECT_TABLES {
            if self.find(table, code)?.is_some() {
                found.push(table);
            }
        }
        let table = match found.as_slice() {
            [] => return Err(self.missing(code, KIND)),
            [table] => *table,
            _ => {
                let names: Vec<_> = found.into_iter().map(TableId::view_name).collect();
                let reason = format!("more than one object matches: {}", names.join(", "));
                return Err(self.invalid(code, KIND, reason));
            }
        };
        Ok(match table {
            TableId::Extent => ObjectValue::Extent(self.extent(code)?),
            TableId::UnitOfMeasure => ObjectValue::Unit(self.unit(code)?),
            TableId::PrimeMeridian => ObjectValue::PrimeMeridian(self.prime_meridian(code)?),
            TableId::Ellipsoid => ObjectValue::Ellipsoid(self.ellipsoid(code)?),
            TableId::GeodeticDatum => match self.geodetic_pair(code)? {
                DatumRef::Datum(datum) => ObjectValue::GeodeticDatum(datum),
                DatumRef::Ensemble(ensemble) => ObjectValue::DatumEnsemble(ensemble),
            },
            TableId::VerticalDatum => match self.vertical_pair(code)? {
                DatumRef::Datum(datum) => ObjectValue::VerticalDatum(datum),
                DatumRef::Ensemble(ensemble) => ObjectValue::DatumEnsemble(ensemble),
            },
            TableId::EngineeringDatum => {
                ObjectValue::EngineeringDatum(self.engineering_datum(code)?)
            }
            TableId::ConversionTable => ObjectValue::Conversion(self.conversion(code)?),
            TableId::HelmertTransformationTable
            | TableId::GridTransformation
            | TableId::OtherTransformation
            | TableId::ConcatenatedOperation => ObjectValue::Operation(Box::new(
                self.coordinate_operation(code, Place::Alone, false)?,
            )),
            TableId::GeodeticCrs
            | TableId::ProjectedCrs
            | TableId::VerticalCrs
            | TableId::CompoundCrs
            | TableId::EngineeringCrs
            | TableId::DerivedProjectedCrs => ObjectValue::Crs(self.crs(code)?),
            // Upstream cannot build bodies and axes by code either.
            _ => {
                let reason = format!("unimplemented factory for {}", table.view_name());
                return Err(self.invalid(code, KIND, reason));
            }
        })
    }

    /// The replacements of a deprecated object, in database order.
    pub(super) fn non_deprecated(
        &self,
        kind: ObjectKind,
        code: &str,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        let tables: &[TableId] = match kind {
            ObjectKind::Extent => &[TableId::Extent],
            ObjectKind::UnitOfMeasure => &[TableId::UnitOfMeasure],
            ObjectKind::PrimeMeridian => &[TableId::PrimeMeridian],
            ObjectKind::Ellipsoid => &[TableId::Ellipsoid],
            ObjectKind::GeodeticDatum => &[TableId::GeodeticDatum],
            ObjectKind::VerticalDatum => &[TableId::VerticalDatum],
            ObjectKind::EngineeringDatum => &[TableId::EngineeringDatum],
            ObjectKind::DatumEnsemble => &[TableId::GeodeticDatum, TableId::VerticalDatum],
            ObjectKind::CoordinateSystem => &[TableId::CoordinateSystem],
            ObjectKind::GeodeticCrs => &[TableId::GeodeticCrs],
            ObjectKind::VerticalCrs => &[TableId::VerticalCrs],
            ObjectKind::EngineeringCrs => &[TableId::EngineeringCrs],
            ObjectKind::Conversion => &[TableId::ConversionTable],
            ObjectKind::ProjectedCrs => &[TableId::ProjectedCrs],
            ObjectKind::DerivedProjectedCrs => &[TableId::DerivedProjectedCrs],
            ObjectKind::CompoundCrs => &[TableId::CompoundCrs],
            ObjectKind::CoordinateMetadata => &[TableId::CoordinateMetadata],
            ObjectKind::Crs => &[
                TableId::GeodeticCrs,
                TableId::ProjectedCrs,
                TableId::VerticalCrs,
                TableId::CompoundCrs,
                TableId::EngineeringCrs,
                TableId::DerivedProjectedCrs,
            ],
        };
        for &table in tables {
            let found = Search::new(self.rows, "")
                .non_deprecated(table, &self.id(code))
                .map_err(source)?;
            if !found.is_empty() {
                return Ok(found);
            }
        }
        Ok(Vec::new())
    }

    /// The `text_definition` column of a table.
    pub(super) fn text_definition(&self, table: &str, code: &str) -> Result<String, CatalogError> {
        let (table, column) = match table {
            "geodetic_crs" => (TableId::GeodeticCrs, 9),
            "projected_crs" => (TableId::ProjectedCrs, 10),
            "derived_projected_crs" => (TableId::DerivedProjectedCrs, 10),
            _ => {
                let reason = format!("no text definition in {table}");
                return Err(self.invalid(code, "object", reason));
            }
        };
        let row = self.find(table, code)?;
        Ok(row.map_or_else(String::new, |row| text(row.value(column)).to_owned()))
    }
}

/// The tables of the SQL view `object_view`.
const OBJECT_TABLES: [TableId; 20] = [
    TableId::UnitOfMeasure,
    TableId::CelestialBody,
    TableId::Ellipsoid,
    TableId::Extent,
    TableId::PrimeMeridian,
    TableId::GeodeticDatum,
    TableId::VerticalDatum,
    TableId::EngineeringDatum,
    TableId::Axis,
    TableId::GeodeticCrs,
    TableId::ProjectedCrs,
    TableId::VerticalCrs,
    TableId::CompoundCrs,
    TableId::EngineeringCrs,
    TableId::DerivedProjectedCrs,
    TableId::ConversionTable,
    TableId::GridTransformation,
    TableId::HelmertTransformationTable,
    TableId::OtherTransformation,
    TableId::ConcatenatedOperation,
];

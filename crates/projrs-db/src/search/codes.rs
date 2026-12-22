// Upstream: PROJ/src/iso19111/factory.cpp

//! Codes and descriptions of objects, and geoid models.

use std::collections::{BTreeSet, HashSet};

use projrs_core::catalog::AuthorityCode;

use crate::DatabaseError;
use crate::row::{IndexId, Row, RowSource, TableId, Value};
use crate::values::{code_value, is_set, row_text, text};

use super::{Search, id_at};

/// The kinds of objects that can be listed and searched.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ObjectType {
    PrimeMeridian,
    Ellipsoid,
    Datum,
    GeodeticDatum,
    DynamicGeodeticDatum,
    VerticalDatum,
    DynamicVerticalDatum,
    EngineeringDatum,
    DatumEnsemble,
    Crs,
    GeodeticCrs,
    GeocentricCrs,
    GeographicCrs,
    Geographic2dCrs,
    Geographic3dCrs,
    ProjectedCrs,
    VerticalCrs,
    CompoundCrs,
    EngineeringCrs,
    DerivedProjectedCrs,
    CoordinateOperation,
    Conversion,
    Transformation,
    ConcatenatedOperation,
}

/// The rows of a table that belong to an [`ObjectType`].
#[derive(Clone, Copy)]
pub(super) struct TablePart {
    pub(super) table: TableId,
    condition: Condition,
}

#[derive(Clone, Copy)]
enum Condition {
    Always,
    HasType(&'static str),
    HasValue(&'static str),
}

impl TablePart {
    const fn all(table: TableId) -> Self {
        Self {
            table,
            condition: Condition::Always,
        }
    }

    const fn crs_type(name: &'static str) -> Self {
        Self {
            table: TableId::GeodeticCrs,
            condition: Condition::HasType(name),
        }
    }

    const fn with(table: TableId, column: &'static str) -> Self {
        Self {
            table,
            condition: Condition::HasValue(column),
        }
    }

    pub(super) fn contains(self, row: &Row) -> bool {
        match self.condition {
            Condition::Always => true,
            Condition::HasType(name) => text(row.value(self.table.position("type"))) == name,
            Condition::HasValue(column) => *row.value(self.table.position(column)) != Value::Null,
        }
    }
}

impl ObjectType {
    /// The tables with the objects of this type.
    pub(super) fn parts(self) -> Vec<TablePart> {
        let all = |tables: &[TableId]| tables.iter().copied().map(TablePart::all).collect();
        let datums_with = |column| {
            vec![
                TablePart::with(TableId::GeodeticDatum, column),
                TablePart::with(TableId::VerticalDatum, column),
            ]
        };
        match self {
            Self::PrimeMeridian => all(&[TableId::PrimeMeridian]),
            Self::Ellipsoid => all(&[TableId::Ellipsoid]),
            Self::Datum => all(&[
                TableId::GeodeticDatum,
                TableId::VerticalDatum,
                TableId::EngineeringDatum,
            ]),
            Self::GeodeticDatum => all(&[TableId::GeodeticDatum]),
            Self::DynamicGeodeticDatum => vec![TablePart::with(
                TableId::GeodeticDatum,
                "frame_reference_epoch",
            )],
            Self::VerticalDatum => all(&[TableId::VerticalDatum]),
            Self::DynamicVerticalDatum => vec![TablePart::with(
                TableId::VerticalDatum,
                "frame_reference_epoch",
            )],
            Self::EngineeringDatum => all(&[TableId::EngineeringDatum]),
            Self::DatumEnsemble => datums_with("ensemble_accuracy"),
            Self::Crs => all(&[
                TableId::GeodeticCrs,
                TableId::ProjectedCrs,
                TableId::VerticalCrs,
                TableId::CompoundCrs,
                TableId::EngineeringCrs,
                TableId::DerivedProjectedCrs,
            ]),
            Self::GeodeticCrs => all(&[TableId::GeodeticCrs]),
            Self::GeocentricCrs => vec![TablePart::crs_type("geocentric")],
            Self::GeographicCrs => vec![
                TablePart::crs_type("geographic 2D"),
                TablePart::crs_type("geographic 3D"),
            ],
            Self::Geographic2dCrs => vec![TablePart::crs_type("geographic 2D")],
            Self::Geographic3dCrs => vec![TablePart::crs_type("geographic 3D")],
            Self::ProjectedCrs => all(&[TableId::ProjectedCrs]),
            Self::VerticalCrs => all(&[TableId::VerticalCrs]),
            Self::CompoundCrs => all(&[TableId::CompoundCrs]),
            Self::EngineeringCrs => all(&[TableId::EngineeringCrs]),
            Self::DerivedProjectedCrs => all(&[TableId::DerivedProjectedCrs]),
            Self::CoordinateOperation => all(&[
                TableId::ConversionTable,
                TableId::GridTransformation,
                TableId::HelmertTransformationTable,
                TableId::OtherTransformation,
                TableId::ConcatenatedOperation,
            ]),
            Self::Conversion => all(&[TableId::ConversionTable]),
            Self::Transformation => all(&[
                TableId::GridTransformation,
                TableId::HelmertTransformationTable,
                TableId::OtherTransformation,
            ]),
            Self::ConcatenatedOperation => all(&[TableId::ConcatenatedOperation]),
        }
    }
}

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// Lists the codes of an authority, in the order of their text.
    ///
    /// This needs one authority: an empty one has no codes.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn authority_codes(
        &self,
        kind: ObjectType,
        allow_deprecated: bool,
    ) -> Result<BTreeSet<String>, DatabaseError> {
        let mut codes = BTreeSet::new();
        for part in kind.parts() {
            let deprecated = part.table.position("deprecated");
            let rows = self.rows.scan(part.table)?;
            let wanted = rows.iter().filter(|row| {
                text(row.value(0)) == self.authority
                    && (allow_deprecated || !is_set(row.value(deprecated)))
                    && part.contains(row)
            });
            codes.extend(wanted.map(|row| row_text(row.value(1))));
        }
        Ok(codes)
    }

    /// Returns the name of the object with a code of this authority. A CRS
    /// comes before other objects with the same code.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn description(&self, code: &str) -> Result<Option<String>, DatabaseError> {
        // CRSs first, then the others in the order of their table name.
        const TABLES: [TableId; 20] = [
            TableId::CompoundCrs,
            TableId::DerivedProjectedCrs,
            TableId::EngineeringCrs,
            TableId::GeodeticCrs,
            TableId::ProjectedCrs,
            TableId::VerticalCrs,
            TableId::Axis,
            TableId::CelestialBody,
            TableId::ConcatenatedOperation,
            TableId::ConversionTable,
            TableId::Ellipsoid,
            TableId::EngineeringDatum,
            TableId::Extent,
            TableId::GeodeticDatum,
            TableId::GridTransformation,
            TableId::HelmertTransformationTable,
            TableId::OtherTransformation,
            TableId::PrimeMeridian,
            TableId::UnitOfMeasure,
            TableId::VerticalDatum,
        ];
        let id = AuthorityCode::new(self.authority, code);
        for table in TABLES {
            if let Some(row) = self.object_row(table, &id)? {
                return Ok(Some(text(row.value(table.position("name"))).to_owned()));
            }
        }
        Ok(None)
    }

    /// Lists the geoid models for a vertical CRS. These are the models for all
    /// vertical CRSs with the same datum.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn geoid_models(&self, code: &str) -> Result<BTreeSet<String>, DatabaseError> {
        let [datum, target, deprecated] = [
            TableId::VerticalCrs.position("datum_auth_name"),
            TableId::GridTransformation.position("target_crs_auth_name"),
            TableId::GridTransformation.position("deprecated"),
        ];
        let code = code_value(code);
        let mut targets = HashSet::new();
        // Upstream does not look at the authority of the CRS itself.
        for crs in self.rows.scan(TableId::VerticalCrs)? {
            if *crs.value(1) == code {
                let key = [crs.value(datum).clone(), crs.value(datum + 1).clone()];
                let same_datum = self.rows.rows_by(IndexId::VerticalCrsByDatum, &key)?;
                targets.extend(same_datum.iter().map(|row| id_at(row, 0)));
            }
        }
        targets.retain(|id| self.allows(id.authority()));
        let mut names = BTreeSet::new();
        if targets.is_empty() {
            return Ok(names);
        }
        for model in self.rows.scan(TableId::GeoidModel)? {
            let grid = self.object_row(TableId::GridTransformation, &id_at(&model, 1))?;
            if grid.is_some_and(|grid| {
                !is_set(grid.value(deprecated)) && targets.contains(&id_at(&grid, target))
            }) {
                names.insert(text(model.value(0)).to_owned());
            }
        }
        Ok(names)
    }
}

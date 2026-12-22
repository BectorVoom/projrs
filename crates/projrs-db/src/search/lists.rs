// Upstream: PROJ/src/iso19111/factory.cpp

//! Lists of authorities, units, bodies, and areas.

use std::collections::BTreeSet;

use projrs_core::catalog::AuthorityCode;
use projrs_core::float_math;
use projrs_core::unit::UnitOfMeasure;

use crate::DatabaseError;
use crate::row::{RowSource, TableId, Value};
use crate::values::{as_sqlite_text, is_set, number, opt_text, text};

use super::text::is_like;
use super::{Search, id_at};

/// A unit of the database.
#[derive(Clone, Debug, PartialEq)]
pub struct UnitInfo {
    /// The identifier.
    pub id: AuthorityCode,
    /// The name.
    pub name: String,
    /// One of `linear`, `angular`, and `scale`, with or without `_per_time`,
    /// or `time`.
    pub category: String,
    /// The factor to the SI unit, or 0 if it is unknown.
    pub factor: f64,
    /// The name in PROJ strings.
    pub short_name: Option<String>,
    /// Whether the unit should no longer be used.
    pub is_deprecated: bool,
}

/// A planet, moon, or other body of the database.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct BodyInfo {
    /// The authority.
    pub authority: String,
    /// The name.
    pub name: String,
}

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// Lists all authorities that have objects, whatever the authority of the
    /// search is.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn authorities(&self) -> Result<BTreeSet<String>, DatabaseError> {
        const TABLES: [TableId; 21] = [
            TableId::UnitOfMeasure,
            TableId::CelestialBody,
            TableId::Ellipsoid,
            TableId::Extent,
            TableId::Scope,
            TableId::Usage,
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
            TableId::GridTransformation,
            TableId::HelmertTransformationTable,
            TableId::OtherTransformation,
            TableId::ConcatenatedOperation,
        ];
        let mut names = BTreeSet::new();
        for table in TABLES {
            let rows = self.rows.scan(table)?;
            names.extend(rows.iter().filter_map(|row| opt_text(row.value(0))));
        }
        Ok(names)
    }

    /// Returns an entry of the table `metadata`, such as `EPSG.VERSION`.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn metadata(&self, key: &str) -> Result<Option<String>, DatabaseError> {
        let row = self.rows.row(TableId::Metadata, &[Value::text(key)])?;
        Ok(row.map(|row| text(row.value(1)).to_owned()))
    }

    /// Lists the units, ordered by authority and code.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn units(&self) -> Result<Vec<UnitInfo>, DatabaseError> {
        let rows = self.allowed_rows(TableId::UnitOfMeasure)?;
        let units = rows.iter().map(|row| {
            let name = text(row.value(2));
            UnitInfo {
                id: id_at(row, 0),
                name: name.to_owned(),
                category: unit_category(text(row.value(3)), name).to_owned(),
                factor: number(row.value(4)).map_or(0.0, as_sqlite_text),
                short_name: opt_text(row.value(5)),
                is_deprecated: is_set(row.value(6)),
            }
        });
        Ok(units.collect())
    }

    /// Lists the bodies, ordered by authority and name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn bodies(&self) -> Result<Vec<BodyInfo>, DatabaseError> {
        let rows = self.allowed_rows(TableId::CelestialBody)?;
        let mut bodies: Vec<_> = rows
            .iter()
            .map(|row| BodyInfo {
                authority: text(row.value(0)).to_owned(),
                name: text(row.value(2)).to_owned(),
            })
            .collect();
        bodies.sort();
        Ok(bodies)
    }

    /// Returns the name of the body with about this radius in meters.
    ///
    /// The result is an error if bodies with different names are within the
    /// relative `tolerance`, even if one of them matches exactly. Upstream
    /// wants to prefer that one, but compares the error `0.0` with `0` as text.
    ///
    /// # Errors
    /// Returns an error if no body or several bodies match.
    pub fn body_by_radius(&self, radius: f64, tolerance: f64) -> Result<String, DatabaseError> {
        let rows = self.rows.scan(TableId::CelestialBody)?;
        let names: BTreeSet<&str> = rows
            .iter()
            .filter(|row| {
                number(row.value(3))
                    .is_some_and(|found| (found - radius).abs() / found <= tolerance)
            })
            .map(|row| text(row.value(2)))
            .collect();
        let mut names = names.into_iter();
        match (names.next(), names.next()) {
            (Some(name), None) => Ok(name.to_owned()),
            (None, _) => Err(DatabaseError::NoMatch),
            (Some(_), Some(_)) => Err(DatabaseError::SeveralMatches),
        }
    }

    /// Lists the areas with a name, without deprecated ones.
    ///
    /// The name can contain the wildcards `%` and `_` of SQL. With
    /// `approximate`, it can also be only a part of the full name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn areas_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let pattern = if approximate {
            format!("%{name}%")
        } else {
            name.to_owned()
        };
        let deprecated = TableId::Extent.position("deprecated");
        let mut rows = self.allowed_rows(TableId::Extent)?;
        rows.retain(|row| !is_set(row.value(deprecated)) && is_like(text(row.value(2)), &pattern));
        Ok(rows.iter().map(|row| id_at(row, 0)).collect())
    }
}

/// A number that grows with the area between limits in degrees.
///
/// Operations with a larger area come first in a search.
#[must_use]
pub fn pseudo_area(south: f64, west: f64, north: f64, east: f64) -> f64 {
    let east = if east < west { east + 360.0 } else { east };
    let sine = |degrees: f64| float_math::sin(degrees * UnitOfMeasure::DEGREE.conversion_to_si());
    (east - west) * (sine(north) - sine(south))
}

fn unit_category<'a>(kind: &'a str, name: &str) -> &'a str {
    let is_per_time = match kind {
        "scale" => name.contains(" per year") || name.contains(" per second"),
        _ => name.contains(" per "),
    };
    match (kind, is_per_time) {
        ("length", false) => "linear",
        ("length", true) => "linear_per_time",
        ("angle", false) => "angular",
        ("angle", true) => "angular_per_time",
        ("scale", true) => "scale_per_time",
        _ => kind,
    }
}

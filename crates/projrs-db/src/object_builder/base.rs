// Upstream: PROJ/src/iso19111/factory.cpp lines 4703-4900

//! Extents, units, prime meridians, and ellipsoids.

use projrs_core::catalog::CatalogError;
use projrs_core::datum::{EllipsoidDefinition, PrimeMeridian};
use projrs_core::metadata::{Extent, GeographicBoundingBox, Identifier};
use projrs_core::object::{ObjectDomain, ObjectProperties};
use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};

use crate::row::{IndexId, Row, RowSource, TableId, Value};

use crate::values::{as_sqlite_text, row_text};

use super::{Builder, code_value, is_set, number, opt_string, opt_text, source, text};

/// The EPSG code of degrees.
const DEGREE_CODE: &str = "9122";
/// The EPSG code of angles written as `DDD.MMSS`.
const SEXAGESIMAL_CODE: &str = "9110";

impl<R: RowSource> Builder<'_, R> {
    /// The properties of an object: its name, id, deprecated flag, and remarks.
    pub(super) fn properties(
        &self,
        code: &str,
        name: &str,
        deprecated: bool,
        remarks: Option<&str>,
    ) -> ObjectProperties {
        let properties = ObjectProperties::new(name)
            .with_id(Identifier::new(self.authority, code))
            .with_deprecated(deprecated);
        match remarks {
            Some(remarks) if !remarks.is_empty() => properties.with_remarks(remarks),
            _ => properties,
        }
    }

    /// The usages of an object as domains with scope and extent.
    pub(super) fn usages(
        &self,
        table: &str,
        code: &str,
    ) -> Result<Vec<ObjectDomain>, CatalogError> {
        // EPSG has a very long area name for 4326 now. Upstream keeps the old
        // extent and scope.
        if table == "geodetic_crs" && self.authority == "EPSG" && code == "4326" {
            let parts = (
                self.find(TableId::Extent, "1262")?,
                self.find(TableId::Scope, "1183")?,
            );
            return Ok(match parts {
                (Some(extent), Some(scope)) => domain(&extent, &scope).into_iter().collect(),
                _ => Vec::new(),
            });
        }
        let key = [
            Value::text(table),
            Value::text(self.authority),
            code_value(code),
        ];
        let rows = self
            .rows
            .rows_by(IndexId::UsageByObject, &key)
            .map_err(source)?;
        let mut usages = Vec::new();
        for row in &rows {
            let (extent_authority, extent_code) = (text(row.value(5)), row_text(row.value(6)));
            let (scope_authority, scope_code) = (text(row.value(7)), row_text(row.value(8)));
            if (extent_authority, extent_code.as_str()) == ("PROJ", "EXTENT_UNKNOWN")
                || (scope_authority, scope_code.as_str()) == ("PROJ", "SCOPE_UNKNOWN")
            {
                continue;
            }
            // Upstream joins the tables, so a missing part leaves the usage out.
            let (Some(extent), Some(scope)) = (
                self.at(extent_authority)
                    .find(TableId::Extent, &extent_code)?,
                self.at(scope_authority).find(TableId::Scope, &scope_code)?,
            ) else {
                continue;
            };
            // Like `LIKE` in SQLite, this ignores the case of ASCII letters.
            let is_large_scale = text(scope.value(2))
                .to_ascii_lowercase()
                .contains("large scale");
            let order = (
                !is_large_scale,
                text(row.value(0)).to_owned(),
                row_text(row.value(1)),
            );
            usages.push((order, domain(&extent, &scope)));
        }
        usages.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(usages
            .into_iter()
            .filter_map(|(_, domain)| domain)
            .collect())
    }

    /// An extent in this authority.
    pub(super) fn extent(&self, code: &str) -> Result<Extent, CatalogError> {
        const KIND: &str = "extent";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.extent,
            || {
                let row = self.need(TableId::Extent, code, KIND)?;
                extent_of(&row).map_err(|reason| self.invalid(code, KIND, reason))
            },
        )
    }

    /// A unit of measure in this authority.
    pub(super) fn unit(&self, code: &str) -> Result<UnitOfMeasure, CatalogError> {
        const KIND: &str = "unit of measure";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.unit,
            || {
                let row = self.need(TableId::UnitOfMeasure, code, KIND)?;
                let name = match text(row.value(2)) {
                    "degree (supplier to define representation)" => "degree",
                    name => name,
                };
                // Codes 9107 and 9108 are other ways to write degrees, and upstream
                // does not read their factor.
                let factor = if code == "9107" || code == "9108" {
                    UnitOfMeasure::DEGREE.conversion_to_si()
                } else {
                    number(row.value(4))
                        .ok_or_else(|| self.invalid(code, KIND, "bad conversion factor"))?
                };
                // The database has too few digits for these two.
                let factor = snap_factor(factor, UnitOfMeasure::DEGREE.conversion_to_si());
                let factor = snap_factor(factor, UnitOfMeasure::ARC_SECOND.conversion_to_si());
                let kind = match text(row.value(3)) {
                    "length" => UnitKind::Linear,
                    "angle" => UnitKind::Angular,
                    "scale" => UnitKind::Scale,
                    "time" => UnitKind::Time,
                    _ => UnitKind::Unknown,
                };
                Ok(UnitOfMeasure::new(name.to_owned(), factor, kind)
                    .with_id(self.authority, code.to_owned()))
            },
        )
    }

    /// A prime meridian in this authority.
    pub(super) fn prime_meridian(&self, code: &str) -> Result<PrimeMeridian, CatalogError> {
        const KIND: &str = "prime meridian";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.meridian,
            || {
                let row = self.need(TableId::PrimeMeridian, code, KIND)?;
                let (value, unit) =
                    normalize_measure(&row_text(row.value(3)), &row_text(row.value(5)))
                        .ok_or_else(|| self.invalid(code, KIND, "bad longitude"))?;
                let unit = self.at(text(row.value(4))).unit(&unit)?;
                let properties =
                    self.properties(code, text(row.value(2)), is_set(row.value(6)), None);
                Ok(PrimeMeridian::new(properties, Measure::new(value, unit)))
            },
        )
    }

    /// An ellipsoid in this authority.
    pub(super) fn ellipsoid(&self, code: &str) -> Result<EllipsoidDefinition, CatalogError> {
        const KIND: &str = "ellipsoid";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.ellipsoid,
            || {
                let row = self.need(TableId::Ellipsoid, code, KIND)?;
                // Upstream joins the two tables, so without a body there is no
                // ellipsoid.
                let body = self
                    .at(text(row.value(4)))
                    .find(TableId::CelestialBody, &row_text(row.value(5)))?
                    .ok_or_else(|| self.missing(code, KIND))?;
                let body = text(body.value(2)).to_owned();
                let read = |column, what: &str| {
                    number(row.value(column))
                        .map(as_sqlite_text)
                        .ok_or_else(|| self.invalid(code, KIND, format!("bad {what}")))
                };
                let semi_major = read(6, "semi-major axis")?;
                let unit = self.at(text(row.value(7))).unit(&row_text(row.value(8)))?;
                let properties =
                    self.properties(code, text(row.value(2)), is_set(row.value(11)), None);
                let axis = Measure::new(semi_major, unit.clone());
                // Any given inverse flattening, even zero, counts.
                if opt_string(row.value(9)).is_some() {
                    let inverse = read(9, "inverse flattening")?;
                    return Ok(EllipsoidDefinition::flattened(
                        properties, axis, inverse, body,
                    ));
                }
                let semi_minor = read(10, "semi-minor axis")?;
                Ok(if semi_minor == semi_major {
                    EllipsoidDefinition::sphere(properties, axis, body)
                } else {
                    EllipsoidDefinition::two_axis(
                        properties,
                        axis,
                        Measure::new(semi_minor, unit),
                        body,
                    )
                })
            },
        )
    }
}

/// The extent of a row. Without a southern limit it has no box.
fn extent_of(row: &Row) -> Result<Extent, String> {
    let mut boxes = Vec::new();
    if opt_string(row.value(4)).is_some() {
        let read = |column| number(row.value(column)).ok_or_else(|| "bad limit".to_owned());
        let (south, north) = (read(4)?, read(5)?);
        let (west, east) = (read(6)?, read(7)?);
        boxes.push(
            GeographicBoundingBox::new(west, south, east, north)
                .map_err(|problem| problem.to_string())?,
        );
    }
    let description = opt_text(row.value(3));
    Ok(Extent::new(description, boxes, Vec::new(), Vec::new()))
}

/// The domain of a usage, or `None` if its extent is broken.
fn domain(extent: &Row, scope: &Row) -> Option<ObjectDomain> {
    let extent = extent_of(extent).ok()?;
    Some(ObjectDomain::new(opt_text(scope.value(2)), Some(extent)))
}

fn snap_factor(factor: f64, target: f64) -> f64 {
    if target != 0.0 && (factor - target).abs() <= 1e-10 * target.abs() {
        target
    } else {
        factor
    }
}

/// A `DDD.MMSS` value in decimal degrees, and the unit to use.
///
/// Returns `None` when the text is not a number, like upstream's
/// `normalizeMeasure`, which fails then.
pub(super) fn normalize_measure(value: &str, code: &str) -> Option<(f64, String)> {
    if code != SEXAGESIMAL_CODE {
        return value
            .parse::<f64>()
            .ok()
            .map(|parsed| (parsed, code.to_owned()));
    }
    let parsed: f64 = value.parse().ok()?;
    let shown = format!("{parsed:.12}");
    let dot = shown.find('.').unwrap_or(shown.len());
    let minutes: f64 = shown.get(dot + 1..dot + 3).unwrap_or("00").parse().ok()?;
    let seconds: f64 = shown.get(dot + 3..).unwrap_or("").parse().ok()?;
    let sign = if parsed < 0.0 { -1.0 } else { 1.0 };
    let degrees = parsed.abs().floor() + minutes / 60.0 + (seconds / 1e8) / 3600.0;
    Some((sign * degrees, DEGREE_CODE.to_owned()))
}

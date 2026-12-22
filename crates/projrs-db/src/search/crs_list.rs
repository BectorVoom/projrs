// Upstream: PROJ/src/iso19111/factory.cpp
// Upstream: PROJ/src/iso19111/c_api.cpp

//! The list of all CRSs with their area of use.

use std::collections::HashMap;

use projrs_core::catalog::AuthorityCode;
use projrs_core::metadata::GeographicBoundingBox;

use crate::DatabaseError;
use crate::row::{IndexId, Row, RowSource, TableId, Value};
use crate::values::{is_set, number, text};

use super::{ObjectType, Search, id_at};

/// One CRS with one area of use.
#[derive(Clone, Debug, PartialEq)]
pub struct CrsInfo {
    /// The identifier.
    pub id: AuthorityCode,
    /// The name.
    pub name: String,
    /// The most exact type, such as [`ObjectType::Geographic2dCrs`].
    pub kind: ObjectType,
    /// Whether the CRS should no longer be used.
    pub is_deprecated: bool,
    /// The western, southern, eastern, and northern limits in degrees.
    pub bounds: Option<[f64; 4]>,
    /// The description of the area.
    pub area: String,
    /// The name of the projection method.
    pub method: Option<String>,
    /// The name of the planet, moon, or other body.
    pub body: String,
}

/// The west, south, east, and north limit of an area, and its name.
type AreaOfUse = (Option<[f64; 4]>, String);

/// Which CRSs to list. The default lists all that are not deprecated.
#[derive(Clone, Copy, Debug, Default)]
pub struct CrsFilter<'a> {
    /// The types, or all if empty. Wider types include the exact ones.
    pub kinds: &'a [ObjectType],
    /// A condition for the area of use.
    pub area: Option<AreaFilter>,
    /// The name of the body.
    pub body: Option<&'a str>,
    /// Whether to list deprecated CRSs too.
    pub allow_deprecated: bool,
}

/// A condition for an area of use.
#[derive(Clone, Copy, Debug)]
pub struct AreaFilter {
    /// The western, southern, eastern, and northern limits in degrees.
    pub bounds: [f64; 4],
    /// How the area of use relates to these limits.
    pub relation: AreaRelation,
}

/// How an area of use relates to an [`AreaFilter`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AreaRelation {
    /// The area of use contains all of it.
    Contains,
    /// The area of use and the limits have a common part.
    Intersects,
}

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// Lists the CRSs, ordered by authority and code.
    ///
    /// A CRS with several areas of use is listed once for each. An authority
    /// such as `IAU` stands for all its versions.
    ///
    /// # Errors
    /// Returns an error if the limits of the filter are not valid, or if
    /// reading the rows fails.
    pub fn crs_list(&self, filter: &CrsFilter<'_>) -> Result<Vec<CrsInfo>, DatabaseError> {
        let area = filter.area.map(AreaTest::new).transpose()?;
        let versions = self.versioned_authorities(self.authority)?;
        let mut list = Vec::new();
        if versions.is_empty() {
            list = self.crs_of_authority()?;
        }
        for version in &versions {
            list.extend(Search::new(self.rows, version).crs_of_authority()?);
        }
        list.retain(|crs| {
            (filter.kinds.is_empty() || filter.kinds.iter().any(|kind| includes(*kind, crs.kind)))
                && (filter.allow_deprecated || !crs.is_deprecated)
                && filter.body.is_none_or(|body| body == crs.body)
                && area
                    .as_ref()
                    .is_none_or(|area| crs.bounds.is_some_and(|bounds| area.accepts(bounds)))
        });
        Ok(list)
    }

    fn crs_of_authority(&self) -> Result<Vec<CrsInfo>, DatabaseError> {
        let mut found = Vec::new();
        let mut bodies = HashMap::new();
        for part in ObjectType::Crs.parts() {
            let table = part.table;
            let [types, datum, base, conversion, deprecated] = [
                "type",
                "datum_auth_name",
                "geodetic_crs_auth_name",
                "conversion_auth_name",
                "deprecated",
            ]
            .map(|column| table.position(column));
            for row in self.allowed_rows(table)? {
                let mut method = None;
                // Upstream takes the body of the other types to be the Earth.
                let mut body = "Earth".to_owned();
                let kind = match table {
                    TableId::GeodeticCrs => {
                        body = self.body_of_datum(id_at(&row, datum), &mut bodies)?;
                        match text(row.value(types)) {
                            "geographic 2D" => ObjectType::Geographic2dCrs,
                            "geographic 3D" => ObjectType::Geographic3dCrs,
                            "geocentric" => ObjectType::GeocentricCrs,
                            _ => ObjectType::GeodeticCrs,
                        }
                    }
                    TableId::ProjectedCrs => {
                        let base = self.object_row(TableId::GeodeticCrs, &id_at(&row, base))?;
                        body = match base {
                            Some(base) => {
                                let datum = TableId::GeodeticCrs.position("datum_auth_name");
                                self.body_of_datum(id_at(&base, datum), &mut bodies)?
                            }
                            None => String::new(),
                        };
                        method = self.method_name(&id_at(&row, conversion))?;
                        ObjectType::ProjectedCrs
                    }
                    TableId::VerticalCrs => ObjectType::VerticalCrs,
                    TableId::CompoundCrs => ObjectType::CompoundCrs,
                    TableId::EngineeringCrs => ObjectType::EngineeringCrs,
                    _ => ObjectType::DerivedProjectedCrs,
                };
                for (bounds, area) in self.areas_of_use(table, &row)? {
                    let info = CrsInfo {
                        id: id_at(&row, 0),
                        name: text(row.value(2)).to_owned(),
                        kind,
                        is_deprecated: is_set(row.value(deprecated)),
                        bounds,
                        area,
                        method: method.clone(),
                        body: body.clone(),
                    };
                    found.push((row.clone(), info));
                }
            }
        }
        // Numbers come before text, so the order needs the stored codes.
        found.sort_by(|(a, _), (b, _)| {
            let authority = a.value(0).compare(b.value(0));
            authority.then_with(|| a.value(1).compare(b.value(1)))
        });
        Ok(found.into_iter().map(|(_, info)| info).collect())
    }

    /// The areas of use, or one empty area if there is none.
    fn areas_of_use(&self, table: TableId, crs: &Row) -> Result<Vec<AreaOfUse>, DatabaseError> {
        let key = [
            Value::text(table.name()),
            crs.value(0).clone(),
            crs.value(1).clone(),
        ];
        let usages = self.rows.rows_by(IndexId::UsageByObject, &key)?;
        let mut areas = Vec::with_capacity(usages.len().max(1));
        for usage in &usages {
            let extent = self.object_row(TableId::Extent, &id_at(usage, 5))?;
            areas.push(extent.map_or((None, String::new()), |extent| {
                let limits = ["west_lon", "south_lat", "east_lon", "north_lat"]
                    .map(|column| number(extent.value(TableId::Extent.position(column))));
                let bounds = limits[0].map(|_| limits.map(|limit| limit.unwrap_or(0.0)));
                (bounds, text(extent.value(3)).to_owned())
            }));
        }
        if areas.is_empty() {
            areas.push((None, String::new()));
        }
        Ok(areas)
    }

    /// The body of a datum. Many CRSs have the same datum, so `known` keeps it.
    fn body_of_datum(
        &self,
        datum: AuthorityCode,
        known: &mut HashMap<AuthorityCode, String>,
    ) -> Result<String, DatabaseError> {
        if let Some(body) = known.get(&datum) {
            return Ok(body.clone());
        }
        let mut next = Some(datum.clone());
        for (table, column) in [
            (TableId::GeodeticDatum, "ellipsoid_auth_name"),
            (TableId::Ellipsoid, "celestial_body_auth_name"),
        ] {
            next = match next {
                Some(id) => self
                    .object_row(table, &id)?
                    .map(|row| id_at(&row, table.position(column))),
                None => None,
            };
        }
        let body = match next {
            Some(id) => self.object_row(TableId::CelestialBody, &id)?,
            None => None,
        };
        let name = body.map_or_else(String::new, |body| text(body.value(2)).to_owned());
        known.insert(datum, name.clone());
        Ok(name)
    }

    fn method_name(&self, conversion: &AuthorityCode) -> Result<Option<String>, DatabaseError> {
        let table = TableId::ConversionTable;
        let Some(conversion) = self.object_row(table, conversion)? else {
            return Ok(None);
        };
        let method = id_at(&conversion, table.position("method_auth_name"));
        let method = self.object_row(TableId::ConversionMethod, &method)?;
        Ok(method.map(|method| text(method.value(2)).to_owned()))
    }
}

/// Whether objects of an exact type belong to another type.
fn includes(wider: ObjectType, exact: ObjectType) -> bool {
    use ObjectType::{GeocentricCrs, Geographic2dCrs, Geographic3dCrs};
    match wider {
        ObjectType::Crs => true,
        ObjectType::GeographicCrs => matches!(exact, Geographic2dCrs | Geographic3dCrs),
        ObjectType::GeodeticCrs => matches!(
            exact,
            ObjectType::GeodeticCrs | GeocentricCrs | Geographic2dCrs | Geographic3dCrs
        ),
        _ => wider == exact,
    }
}

/// An [`AreaFilter`] with valid limits.
struct AreaTest {
    filter: AreaFilter,
    limits: GeographicBoundingBox,
}

impl AreaTest {
    fn new(filter: AreaFilter) -> Result<Self, DatabaseError> {
        let [west, south, east, north] = filter.bounds;
        let limits = GeographicBoundingBox::new(west, south, east, north)
            .map_err(|source| DatabaseError::InvalidArea { source })?;
        Ok(Self { filter, limits })
    }

    fn accepts(&self, area: [f64; 4]) -> bool {
        let [west, south, east, north] = self.filter.bounds;
        let contains = self.filter.relation == AreaRelation::Contains;
        if area[0] <= area[2] && west <= east {
            // Areas that only touch count here, but not below.
            return if contains {
                west >= area[0] && east <= area[2] && south >= area[1] && north <= area[3]
            } else {
                area[2] >= west && area[0] <= east && area[3] >= south && area[1] <= north
            };
        }
        GeographicBoundingBox::new(area[0], area[1], area[2], area[3]).is_ok_and(|area| {
            if contains {
                area.contains(&self.limits)
            } else {
                self.limits.intersects(&area)
            }
        })
    }
}

// Upstream: PROJ/src/iso19111/factory.cpp lines 9943-10700

//! Candidate entries for identification, read from rows.
//!
//! Upstream runs SQL here. This code scans rows instead, so both catalogs
//! share it. The order is the order of the scan, as with upstream's queries
//! without `ORDER BY`, except where upstream sorts by authority and code.

use std::collections::HashSet;

use projrs_core::catalog::AuthorityCode;
use projrs_core::identification::NamedId;

use crate::DatabaseError;
use crate::row::{RowSource, TableId, Value};
use crate::values::{code_value, is_set, number, row_text, text};

use super::codes::ObjectType;
use super::{NameQuery, Search, id_at};

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// The geodetic CRSs on a datum, oldest authority and code first.
    ///
    /// Upstream: `createGeodeticCRSFromDatum(auth, code, type)`.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn geodetic_ids_from_datum(
        &self,
        datum: &AuthorityCode,
        crs_type: &str,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let mut out = Vec::new();
        for row in self.rows.scan(TableId::GeodeticCrs)? {
            if text(row.value(7)) == datum.authority()
                && row_text(row.value(8)) == datum.code()
                && !is_set(row.value(10))
                && (crs_type.is_empty() || text(row.value(4)) == crs_type)
                && self.allows(text(row.value(0)))
            {
                out.push(id_at(&row, 0));
            }
        }
        Ok(out)
    }

    /// The geodetic CRSs whose datum uses an ellipsoid.
    ///
    /// Upstream: `createGeodeticCRSFromEllipsoid(auth, code, type)`.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn geodetic_ids_from_ellipsoid(
        &self,
        ellipsoid: &AuthorityCode,
        crs_type: &str,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let mut out = Vec::new();
        for row in self.rows.scan(TableId::GeodeticCrs)? {
            if is_set(row.value(10))
                || !(crs_type.is_empty() || text(row.value(4)) == crs_type)
                || !self.allows(text(row.value(0)))
            {
                continue;
            }
            let key = [
                Value::text(text(row.value(7))),
                code_value(&row_text(row.value(8))),
            ];
            let datum = match self.rows.row(TableId::GeodeticDatum, &key)? {
                Some(datum) => datum,
                None => continue,
            };
            if !is_set(datum.value(13))
                && text(datum.value(4)) == ellipsoid.authority()
                && row_text(datum.value(5)) == ellipsoid.code()
            {
                out.push(id_at(&row, 0));
            }
        }
        Ok(out)
    }

    /// The vertical CRSs on a datum.
    ///
    /// Upstream: `createVerticalCRSFromDatum(auth, code)`.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn vertical_ids_from_datum(
        &self,
        datum: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let mut out = Vec::new();
        for row in self.rows.scan(TableId::VerticalCrs)? {
            if text(row.value(6)) == datum.authority()
                && row_text(row.value(7)) == datum.code()
                && !is_set(row.value(8))
                && self.allows(text(row.value(0)))
            {
                out.push(id_at(&row, 0));
            }
        }
        Ok(out)
    }

    /// The ellipsoids with nearly the same shape.
    ///
    /// Upstream: `createEllipsoidFromExisting(ellipsoid)`.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn ellipsoid_ids_like(
        &self,
        semi_major: f64,
        semi_minor: f64,
        inv_flattening: f64,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let mut out = Vec::new();
        for row in self.rows.scan(TableId::Ellipsoid)? {
            let major = number(row.value(6));
            let minor = number(row.value(10));
            let flat = number(row.value(9));
            let same_major =
                major.is_some_and(|major| (major - semi_major).abs() < 1e-10 * major.abs());
            let same_minor =
                minor.is_some_and(|minor| (minor - semi_minor).abs() < 1e-10 * minor.abs());
            let same_flat =
                flat.is_some_and(|flat| (flat - inv_flattening).abs() < 1e-10 * flat.abs());
            if same_major && (same_minor || same_flat) {
                out.push(id_at(&row, 0));
            }
        }
        Ok(out)
    }

    /// The geodetic CRSs with a name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn geodetic_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let query = NameQuery {
            types: &[ObjectType::GeodeticCrs],
            approximate,
            limit: None,
            use_aliases: true,
        };
        Ok(self
            .objects_by_name(name, &query)?
            .into_iter()
            .map(|found| found.id)
            .collect())
    }

    /// The geodetic datums with exactly a name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn geodetic_datum_ids_by_name(
        &self,
        name: &str,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let query = NameQuery {
            types: &[ObjectType::GeodeticDatum],
            approximate: false,
            limit: None,
            use_aliases: true,
        };
        Ok(self
            .objects_by_name(name, &query)?
            .into_iter()
            .map(|found| found.id)
            .collect())
    }

    /// The vertical CRSs with a name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn vertical_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let query = NameQuery {
            types: &[ObjectType::VerticalCrs],
            approximate,
            limit: None,
            use_aliases: true,
        };
        Ok(self
            .objects_by_name(name, &query)?
            .into_iter()
            .map(|found| found.id)
            .collect())
    }

    /// The projected CRSs with a name, with the name that matched.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn projected_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<NamedId>, DatabaseError> {
        let query = NameQuery {
            types: &[ObjectType::ProjectedCrs],
            approximate,
            limit: None,
            use_aliases: true,
        };
        Ok(self
            .objects_by_name(name, &query)?
            .into_iter()
            .map(|found| NamedId::new(found.id, found.matched_name))
            .collect())
    }

    /// The compound CRSs with a name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn compound_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let query = NameQuery {
            types: &[ObjectType::CompoundCrs],
            approximate,
            limit: None,
            use_aliases: true,
        };
        Ok(self
            .objects_by_name(name, &query)?
            .into_iter()
            .map(|found| found.id)
            .collect())
    }

    /// The compound CRSs with the same horizontal and vertical parts.
    ///
    /// Upstream: `createCompoundCRSFromExisting(crs)`.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn compound_ids_from_existing(
        &self,
        horizontal: &[AuthorityCode],
        vertical: &[AuthorityCode],
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let horizontal_set: HashSet<(String, String)> = horizontal
            .iter()
            .map(|id| (id.authority().to_owned(), id.code().to_owned()))
            .collect();
        let vertical_set: HashSet<(String, String)> = vertical
            .iter()
            .map(|id| (id.authority().to_owned(), id.code().to_owned()))
            .collect();
        let mut out = Vec::new();
        for row in self.rows.scan(TableId::CompoundCrs)? {
            if is_set(row.value(8)) || !self.allows(text(row.value(0))) {
                continue;
            }
            if !horizontal_set.is_empty()
                && !horizontal_set
                    .contains(&(text(row.value(4)).to_owned(), row_text(row.value(5))))
            {
                continue;
            }
            if !vertical_set.is_empty()
                && !vertical_set.contains(&(text(row.value(6)).to_owned(), row_text(row.value(7))))
            {
                continue;
            }
            out.push(id_at(&row, 0));
        }
        Ok(out)
    }
}

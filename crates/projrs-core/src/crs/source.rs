// Upstream: PROJ/src/iso19111/crs.cpp
// Upstream: PROJ/src/iso19111/factory.cpp

//! What changing and writing a CRS asks a database for.

use super::{Crs, CrsKind, GeodeticCrs, VerticalCrs};
use crate::datum::GeodeticDatum;
use crate::metadata::Identifier;
use crate::object::AliasSource;

/// The kind of an object that is looked up by name.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum NamedKind {
    /// A prime meridian.
    PrimeMeridian,
    /// An ellipsoid.
    Ellipsoid,
    /// A geodetic datum.
    GeodeticDatum,
    /// A vertical datum.
    VerticalDatum,
    /// A geodetic CRS. Aliases are only those of the geographic 2D ones.
    GeodeticCrs,
    /// A geographic 3D CRS, for aliases.
    Geographic3dCrs,
    /// A projected CRS.
    ProjectedCrs,
    /// A vertical CRS.
    VerticalCrs,
}

/// Finds CRSs, usually in a database.
///
/// The methods about names are for WKT 1. By default they find nothing, and
/// names are then made from the names of the objects.
pub trait CrsSource: AliasSource {
    /// The first geographic CRS of an authority that has a name and a number of
    /// axes.
    fn geographic_crs(&self, authority: &str, name: &str, axes: usize) -> Option<GeodeticCrs>;

    /// Splits a versioned authority, such as `IAU_2015`, into the authority and
    /// the version. The writers then write them apart.
    fn split_authority(&self, _versioned: &str) -> Option<(String, String)> {
        None
    }

    /// The CRSs that replace a deprecated one.
    fn replacements(&self, kind: CrsKind, id: &Identifier) -> Vec<Crs>;

    /// The name that `origin`, such as `ESRI`, has for the object with an
    /// official name.
    fn alias_of_name(&self, _kind: NamedKind, _name: &str, _origin: &str) -> Option<String> {
        None
    }

    /// The names that `origin` has for the object with an identifier.
    fn aliases(&self, _kind: NamedKind, _id: &Identifier, _origin: &str) -> Vec<String> {
        Vec::new()
    }

    /// The objects of an authority with exactly this name or, if `uses_aliases`,
    /// alias.
    fn ids_of_name(
        &self,
        _kind: NamedKind,
        _authority: &str,
        _name: &str,
        _uses_aliases: bool,
    ) -> Vec<Identifier> {
        Vec::new()
    }

    /// The geodetic CRSs of an authority with exactly this official name.
    fn geodetic_crs_of_name(&self, _authority: &str, _name: &str) -> Vec<GeodeticCrs> {
        Vec::new()
    }

    /// The geodetic datums of all authorities with a name. An `approximate`
    /// search also finds similar names.
    fn geodetic_datums_of_name(
        &self,
        _name: &str,
        _approximate: bool,
        _limit: Option<usize>,
    ) -> Vec<GeodeticDatum> {
        Vec::new()
    }

    /// The vertical CRSs that Esri made for the heights above the ellipsoid of
    /// a geodetic datum.
    fn esri_height_crs(&self, _datum: &Identifier) -> Vec<VerticalCrs> {
        Vec::new()
    }

    /// A projected CRS of ESRI and its definition in the database, if that is
    /// WKT.
    fn esri_projected_crs(&self, _code: &str) -> Option<(Crs, String)> {
        None
    }

    /// The EPSG entry that is surely the same as a CRS.
    fn epsg_match(&self, _crs: &Crs) -> Option<Crs> {
        None
    }
}

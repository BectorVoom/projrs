// Upstream: PROJ/src/iso19111/factory.cpp

//! SQL statements that add custom objects to a database.
//!
//! The session is an owned value. It keeps rows for objects written during
//! the session and shows them on top of another [`RowSource`]. No `SQLite` is
//! needed.

mod codes;
mod compound;
mod conversion;
mod crs;
mod datum;
mod format;
mod identify;
mod objects;
mod session;
mod units_cs;
mod vertical;

pub use codes::{find_free_code, suggests_code_for, table_name_for_kind};
pub use compound::get_insert_statements_for_compound_crs;
pub use crs::{
    get_insert_statements_for_crs, get_insert_statements_for_geodetic_crs,
    get_insert_statements_for_projected_crs,
};
pub use datum::{
    get_insert_statements_for_datum, get_insert_statements_for_datum_ensemble,
    get_insert_statements_for_geodetic_datum, get_insert_statements_for_vertical_datum,
};
pub use format::{SqlArg, format_number, format_statement, quote_q, quote_q_or_null};
pub use objects::{
    get_insert_statements_for, get_insert_statements_for_ellipsoid,
    get_insert_statements_for_prime_meridian, identify_or_insert_usages,
};
pub use session::{InsertRow, InsertSession};
pub use units_cs::{identify_or_insert_coordinate_system, identify_or_insert_unit};
pub use vertical::get_insert_statements_for_vertical_crs;

/// The object kinds that can be inserted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectKind {
    /// Prime meridian.
    PrimeMeridian,
    /// Ellipsoid.
    Ellipsoid,
    /// Unit of measure.
    Unit,
    /// Coordinate system.
    CoordinateSystem,
    /// Geodetic datum or datum ensemble.
    GeodeticDatum,
    /// Vertical datum or datum ensemble.
    VerticalDatum,
    /// Geodetic CRS.
    GeodeticCrs,
    /// Projected CRS.
    ProjectedCrs,
    /// Vertical CRS.
    VerticalCrs,
    /// Compound CRS.
    CompoundCrs,
    /// Conversion.
    Conversion,
}

/// Input object for insertion.
#[derive(Clone, Debug)]
pub enum InsertObject<'a> {
    /// Prime meridian.
    PrimeMeridian(&'a projrs_core::datum::PrimeMeridian),
    /// Ellipsoid.
    Ellipsoid(&'a projrs_core::datum::EllipsoidDefinition),
    /// Unit of measure.
    Unit(&'a projrs_core::unit::UnitOfMeasure),
    /// Coordinate system.
    CoordinateSystem(&'a projrs_core::coordinate_system::CoordinateSystem),
    /// Geodetic reference frame / datum.
    GeodeticDatum(&'a projrs_core::datum::GeodeticDatum),
    /// Vertical reference frame / datum.
    VerticalDatum(&'a projrs_core::datum::VerticalDatum),
    /// Datum ensemble.
    DatumEnsemble(&'a projrs_core::datum::DatumEnsemble),
    /// Geodetic CRS.
    GeodeticCrs(&'a projrs_core::crs::GeodeticCrs),
    /// Projected CRS.
    ProjectedCrs(&'a projrs_core::crs::ProjectedCrs),
    /// Vertical CRS.
    VerticalCrs(&'a projrs_core::crs::VerticalCrs),
    /// Compound CRS.
    CompoundCrs(&'a projrs_core::crs::CompoundCrs),
    /// Conversion.
    Conversion(&'a projrs_core::conversion::Conversion),
}

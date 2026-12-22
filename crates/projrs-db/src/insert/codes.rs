// Upstream: PROJ/src/iso19111/factory.cpp

//! Code suggestion and lookup helpers.

use crate::DatabaseError;
use crate::row::{RowSource, TableId, Value};
use crate::values::{code_value, row_text, text};

use super::ObjectKind;

pub(crate) fn object_table(kind: ObjectKind) -> TableId {
    match kind {
        ObjectKind::PrimeMeridian => TableId::PrimeMeridian,
        ObjectKind::Ellipsoid => TableId::Ellipsoid,
        ObjectKind::Unit => TableId::UnitOfMeasure,
        ObjectKind::CoordinateSystem => TableId::CoordinateSystem,
        ObjectKind::GeodeticDatum => TableId::GeodeticDatum,
        ObjectKind::VerticalDatum => TableId::VerticalDatum,
        ObjectKind::GeodeticCrs => TableId::GeodeticCrs,
        ObjectKind::ProjectedCrs => TableId::ProjectedCrs,
        ObjectKind::VerticalCrs => TableId::VerticalCrs,
        ObjectKind::CompoundCrs => TableId::CompoundCrs,
        ObjectKind::Conversion => TableId::ConversionTable,
    }
}

/// The database table name for an object kind.
#[must_use]
pub fn table_name_for_kind(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::PrimeMeridian => "prime_meridian",
        ObjectKind::Ellipsoid => "ellipsoid",
        ObjectKind::Unit => "unit_of_measure",
        ObjectKind::CoordinateSystem => "coordinate_system",
        ObjectKind::GeodeticDatum => "geodetic_datum",
        ObjectKind::VerticalDatum => "vertical_datum",
        ObjectKind::GeodeticCrs => "geodetic_crs",
        ObjectKind::ProjectedCrs => "projected_crs",
        ObjectKind::VerticalCrs => "vertical_crs",
        ObjectKind::CompoundCrs => "compound_crs",
        ObjectKind::Conversion => "conversion",
    }
}

pub(crate) fn has_row<R: RowSource + ?Sized>(
    source: &R,
    table: TableId,
    auth_name: &str,
    code: &str,
) -> Result<bool, DatabaseError> {
    Ok(source
        .row(table, &[Value::text(auth_name), code_value(code)])?
        .is_some())
}

/// Finds a free code in `table` for `auth_name`.
///
/// # Errors
/// Returns an error if reading fails or no free code is found.
pub fn find_free_code<R: RowSource + ?Sized>(
    source: &R,
    table: TableId,
    auth_name: &str,
    code_prototype: &str,
) -> Result<String, DatabaseError> {
    let code = code_prototype.to_owned();
    if source
        .row(table, &[Value::text(auth_name), code_value(&code)])?
        .is_none()
    {
        return Ok(code);
    }
    for counter in 2..10 {
        let code = format!("{code_prototype}_{counter}");
        if source
            .row(table, &[Value::text(auth_name), code_value(&code)])?
            .is_none()
        {
            return Ok(code);
        }
    }
    Err(DatabaseError::Invalid {
        reason: format!("Cannot insert {}: too many similar codes", table.name()),
    })
}

/// Suggests a code for an object to insert.
///
/// # Errors
/// Returns an error if reading fails.
pub fn suggests_code_for<R: RowSource + ?Sized>(
    source: &R,
    kind: ObjectKind,
    name: &str,
    auth_name: &str,
    numeric_code: bool,
) -> Result<String, DatabaseError> {
    let tables: &[TableId] = match kind {
        ObjectKind::PrimeMeridian => &[TableId::PrimeMeridian],
        ObjectKind::Ellipsoid => &[TableId::Ellipsoid],
        ObjectKind::Unit => &[TableId::UnitOfMeasure],
        ObjectKind::CoordinateSystem => &[TableId::CoordinateSystem],
        ObjectKind::GeodeticDatum => &[TableId::GeodeticDatum],
        ObjectKind::VerticalDatum => &[TableId::VerticalDatum],
        ObjectKind::GeodeticCrs
        | ObjectKind::ProjectedCrs
        | ObjectKind::VerticalCrs
        | ObjectKind::CompoundCrs => &[
            TableId::GeodeticCrs,
            TableId::ProjectedCrs,
            TableId::VerticalCrs,
            TableId::CompoundCrs,
            TableId::EngineeringCrs,
            TableId::DerivedProjectedCrs,
        ],
        ObjectKind::Conversion => &[TableId::ConversionTable],
    };
    if numeric_code {
        // `SELECT MAX(code) ... WHERE code >= '1' AND code <= '999999999'
        // AND upper(code) = lower(code)`. The column has INTEGER affinity, so
        // the bounds become numbers. Numeric codes are stored as numbers and
        // compare as numbers. SQL puts text after all numbers, so a text code
        // never passes `code <= 999999999`.
        let mut max_code: Option<Value> = None;
        for &table in tables {
            for row in source.scan(table)? {
                if text(row.value(0)) != auth_name {
                    continue;
                }
                let value = row.value(1).clone();
                let wanted = match &value {
                    Value::Integer(number) => (1..=999_999_999).contains(number),
                    Value::Real(number) => (1.0..=999_999_999.0).contains(number),
                    Value::Null | Value::Text(_) => false,
                };
                if wanted
                    && max_code
                        .as_ref()
                        .is_none_or(|max| value.compare(max).is_gt())
                {
                    max_code = Some(value);
                }
            }
        }
        return Ok(match max_code {
            Some(max) => (leading_integer(&row_text(&max)) + 1).to_string(),
            None => "1".to_owned(),
        });
    }

    let mut code = String::with_capacity(name.len());
    let mut insert_underscore = false;
    for ch in name.to_ascii_uppercase().chars() {
        if ch.is_ascii_digit() || ch.is_ascii_uppercase() {
            if insert_underscore && !code.ends_with('_') {
                code.push('_');
            }
            code.push(ch);
            insert_underscore = false;
        } else {
            insert_underscore = true;
        }
    }
    // CRS codes share one view upstream, so all four tables must be free.
    let tables: &[TableId] = match kind {
        ObjectKind::GeodeticCrs
        | ObjectKind::ProjectedCrs
        | ObjectKind::VerticalCrs
        | ObjectKind::CompoundCrs => &[
            TableId::GeodeticCrs,
            TableId::ProjectedCrs,
            TableId::VerticalCrs,
            TableId::CompoundCrs,
        ],
        _ => return find_free_code(source, object_table(kind), auth_name, &code),
    };
    let is_free = |code: &str| -> Result<bool, DatabaseError> {
        for table in tables {
            if has_row(source, *table, auth_name, code)? {
                return Ok(false);
            }
        }
        Ok(true)
    };
    if is_free(&code)? {
        return Ok(code);
    }
    for counter in 2..10 {
        let code = format!("{code}_{counter}");
        if is_free(&code)? {
            return Ok(code);
        }
    }
    Err(DatabaseError::Invalid {
        reason: "Cannot insert crs: too many similar codes".to_owned(),
    })
}

/// The number at the start of a text, as C `atoi` reads it: 0 if there is none.
fn leading_integer(text: &str) -> i64 {
    let text = text.trim_start();
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let end = digits.bytes().take_while(u8::is_ascii_digit).count();
    digits[..end]
        .parse::<i64>()
        .map_or(0, |number| sign * number)
}

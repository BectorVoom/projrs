// Upstream: PROJ/src/iso19111/factory.cpp
//
//! Unit and coordinate-system insertion helpers.

use projrs_core::object::Criterion;
use projrs_core::unit::{UnitKind, UnitOfMeasure};

use crate::DatabaseError;
use crate::object_builder::ObjectCatalog;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::{code_value, number, row_text, text};

use super::codes::find_free_code;
use super::format::{SqlArg, format_statement};
use super::session::InsertSession;

fn unit_database_type(unit: &UnitOfMeasure) -> Option<&'static str> {
    match unit.kind() {
        UnitKind::Linear => Some("length"),
        UnitKind::Angular => Some("angle"),
        UnitKind::Scale => Some("scale"),
        UnitKind::Time => Some("time"),
        UnitKind::Parametric | UnitKind::None | UnitKind::Unknown => None,
    }
}

fn cs_database_type(cs: &projrs_core::coordinate_system::CoordinateSystem) -> Option<&'static str> {
    match cs.kind() {
        // The WKT2 type names, as upstream: Cartesian is uppercase on purpose.
        projrs_core::coordinate_system::CoordinateSystemKind::Ellipsoidal => Some("ellipsoidal"),
        projrs_core::coordinate_system::CoordinateSystemKind::Cartesian => Some("Cartesian"),
        projrs_core::coordinate_system::CoordinateSystemKind::Vertical => Some("vertical"),
        _ => None,
    }
}

fn is_known_unit_fast(unit: &UnitOfMeasure) -> Option<(String, String)> {
    let conv_factor = unit.conversion_to_si();
    match unit.kind() {
        UnitKind::Linear => {
            if conv_factor == 1.0 {
                return Some(("EPSG".to_owned(), "9001".to_owned()));
            }
        }
        UnitKind::Angular => {
            let degree: f64 = 0.017_453_292_519_943_278;
            if (conv_factor - degree).abs() <= 1e-10 * degree {
                return Some(("EPSG".to_owned(), "9102".to_owned()));
            }
        }
        UnitKind::Scale if conv_factor == 1.0 => {
            return Some(("EPSG".to_owned(), "9201".to_owned()));
        }
        _ => {}
    }
    None
}

/// Finds an existing unit with the same conversion factor.
///
/// # Errors
/// Returns an error if reading the rows fails.
fn identify_unit<R: RowSource>(
    session: &InsertSession<'_, R>,
    unit: &UnitOfMeasure,
) -> Result<Option<(String, String)>, DatabaseError> {
    if let Some(found) = is_known_unit_fast(unit) {
        return Ok(Some(found));
    }
    let conv_factor = unit.conversion_to_si();
    let wanted_type = unit_database_type(unit);
    let catalog = ObjectCatalog::new(session);
    for row in session.scan(TableId::UnitOfMeasure)? {
        let row_factor = number(row.value(4)).unwrap_or(f64::NAN);
        if (row_factor - conv_factor).abs() > 1e-10 * conv_factor {
            continue;
        }
        if let Some(kind) = wanted_type
            && text(row.value(3)) != kind
        {
            continue;
        }
        let (auth, code) = (text(row.value(0)), row_text(row.value(1)));
        // A broken row counts as no match, as upstream's catch does.
        if catalog.unit_of_measure(auth, &code).is_ok() {
            return Ok(Some((auth.to_owned(), code)));
        }
    }
    Ok(None)
}

/// Finds an existing coordinate system.
///
/// The last equivalent one wins, except for the preferred EPSG systems,
/// which win at once, as upstream.
///
/// # Errors
/// Returns an error if reading the rows fails.
fn identify_coordinate_system<R: RowSource>(
    session: &InsertSession<'_, R>,
    cs: &projrs_core::coordinate_system::CoordinateSystem,
) -> Result<Option<(String, String)>, DatabaseError> {
    let axes = cs.axes();
    if axes.len() == 1
        && axes[0].unit().is_equivalent_to(&UnitOfMeasure::METRE)
        && matches!(
            axes[0].direction(),
            projrs_core::coordinate_system::AxisDirection::Up
        )
        && (axes[0].properties().name() == "Up"
            || axes[0].properties().name() == "Gravity-related height")
    {
        return Ok(Some(("EPSG".to_owned(), "6499".to_owned())));
    }
    let wanted_type = cs_database_type(cs);
    let catalog = ObjectCatalog::new(session);
    let mut found: Option<(String, String)> = None;
    for row in session.scan(TableId::CoordinateSystem)? {
        if number(row.value(3)).unwrap_or(f64::NAN) as i64 != axes.len() as i64 {
            continue;
        }
        if let Some(kind) = wanted_type
            && text(row.value(2)) != kind
        {
            continue;
        }
        let (auth, code) = (text(row.value(0)), row_text(row.value(1)));
        let built = match catalog.coordinate_system(auth, &code) {
            Ok(built) => built,
            Err(_) => continue,
        };
        if !built.is_equivalent_to(cs, Criterion::Equivalent) {
            continue;
        }
        let (auth, code) = (auth.to_owned(), code);
        if auth == "EPSG" && (code == "4400" || code == "6422" || code == "6423") {
            // Preferred coordinate systems for cartesian and geographic.
            return Ok(Some((auth, code)));
        }
        found = Some((auth, code));
    }
    Ok(found)
}

/// Identifies or inserts a unit.
///
/// Returns the authority, the code, and the new statements.
///
/// # Errors
/// Returns an error if reading fails or the unit cannot be inserted.
pub fn identify_or_insert_unit<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    unit: &UnitOfMeasure,
    owner_auth_name: &str,
) -> Result<(String, String, Vec<String>), DatabaseError> {
    let auth_name = unit.code_space().to_owned();
    let code = unit.code().to_owned();
    if !auth_name.is_empty() {
        return Ok((auth_name, code, Vec::new()));
    }
    if let Some((auth_name, code)) = identify_unit(session, unit)? {
        return Ok((auth_name, code, Vec::new()));
    }
    let kind = unit_database_type(unit).ok_or_else(|| DatabaseError::Invalid {
        reason: "Cannot insert this type of UnitOfMeasure".to_owned(),
    })?;
    let mut sql = Vec::new();
    let auth_name = owner_auth_name.to_owned();
    let code_prototype = unit.name().to_uppercase().replace(' ', "_");
    let code = find_free_code(session, TableId::UnitOfMeasure, &auth_name, &code_prototype)?;
    sql.push(format_statement(
        "INSERT INTO unit_of_measure VALUES('%q','%q','%q','%q',%f,NULL,0);",
        &[
            SqlArg::Text(&auth_name),
            SqlArg::Text(&code),
            SqlArg::Text(unit.name()),
            SqlArg::Text(kind),
            SqlArg::Float(unit.conversion_to_si()),
        ],
    )?);
    session.push_row(
        TableId::UnitOfMeasure,
        Row::from_iter([
            Value::text(&auth_name),
            code_value(&code),
            Value::text(unit.name()),
            Value::text(kind),
            Value::Real(unit.conversion_to_si()),
            Value::Null,
            Value::Integer(0),
        ]),
    );
    Ok((auth_name, code, sql))
}

/// Identifies or inserts a coordinate system.
///
/// Returns the authority, the code, and the new statements.
///
/// # Errors
/// Returns an error if reading fails or the system cannot be inserted.
pub fn identify_or_insert_coordinate_system<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    cs: &projrs_core::coordinate_system::CoordinateSystem,
    owner_kind: &str,
    owner_auth_name: &str,
    owner_code: &str,
) -> Result<(String, String, Vec<String>), DatabaseError> {
    if let Some((auth_name, code)) = identify_coordinate_system(session, cs)? {
        return Ok((auth_name, code, Vec::new()));
    }

    let cs_type = cs_database_type(cs).ok_or_else(|| DatabaseError::Invalid {
        reason: "Cannot insert this type of CoordinateSystem".to_owned(),
    })?;

    let mut sql = Vec::new();
    let auth_name = owner_auth_name.to_owned();
    let code_prototype = format!("CS_{owner_kind}_{owner_code}");
    let code = find_free_code(
        session,
        TableId::CoordinateSystem,
        &auth_name,
        &code_prototype,
    )?;
    let axis_list = cs.axes();
    sql.push(format_statement(
        "INSERT INTO coordinate_system VALUES('%q','%q','%q',%d);",
        &[
            SqlArg::Text(&auth_name),
            SqlArg::Text(&code),
            SqlArg::Text(cs_type),
            SqlArg::Int(axis_list.len() as i64),
        ],
    )?);
    session.push_row(
        TableId::CoordinateSystem,
        Row::from_iter([
            Value::text(&auth_name),
            code_value(&code),
            Value::text(cs_type),
            Value::Integer(axis_list.len() as i64),
        ]),
    );

    for (i, axis) in axis_list.iter().enumerate() {
        let (uom_auth_name, uom_code, mut unit_sql) =
            identify_or_insert_unit(session, axis.unit(), owner_auth_name)?;
        sql.append(&mut unit_sql);
        let axis_code = format!("{code}_AXIS_{}", i + 1);
        sql.push(format_statement(
            "INSERT INTO axis VALUES('%q','%q','%q','%q','%q','%q','%q',%d,'%q','%q');",
            &[
                SqlArg::Text(&auth_name),
                SqlArg::Text(&axis_code),
                SqlArg::Text(axis.properties().name()),
                SqlArg::Text(axis.abbreviation()),
                SqlArg::Text(axis.direction().name()),
                SqlArg::Text(&auth_name),
                SqlArg::Text(&code),
                SqlArg::Int((i + 1) as i64),
                SqlArg::Text(&uom_auth_name),
                SqlArg::Text(&uom_code),
            ],
        )?);
        session.push_row(
            TableId::Axis,
            Row::from_iter([
                Value::text(&auth_name),
                code_value(&axis_code),
                Value::text(axis.properties().name()),
                Value::text(axis.abbreviation()),
                Value::text(axis.direction().name()),
                Value::text(&auth_name),
                code_value(&code),
                Value::Integer((i + 1) as i64),
                Value::text(&uom_auth_name),
                code_value(&uom_code),
            ]),
        );
    }
    Ok((auth_name, code, sql))
}

// Upstream: PROJ/src/iso19111/io.cpp

//! Reads single members, names, identifiers, uses, and units.

use serde_json::{Map, Value};

use super::{Read, checked, error};
use crate::ParseErrorKind;
use crate::conversion::southern_utm_code;
use crate::metadata::{
    Citation, Extent, GeographicBoundingBox, Identifier, TemporalExtent, VerticalExtent,
};
use crate::number_format::format_number;
use crate::object::{ObjectDomain, ObjectProperties};
use crate::unit::{Measure, UnitKind, UnitOfMeasure};

pub(super) type Object = Map<String, Value>;

/// The value of a member, which must exist.
pub(super) fn member<'a>(json: &'a Object, key: &'static str) -> Read<&'a Value> {
    json.get(key)
        .ok_or_else(|| error(ParseErrorKind::MissingKey { key }))
}

fn converted<'a, T>(
    json: &'a Object,
    key: &'static str,
    convert: impl FnOnce(&'a Value) -> Option<T>,
) -> Read<T> {
    convert(member(json, key)?).ok_or_else(|| error(ParseErrorKind::WrongType { key }))
}

pub(super) fn text<'a>(json: &'a Object, key: &'static str) -> Read<&'a str> {
    converted(json, key, Value::as_str)
}

pub(super) fn number(json: &Object, key: &'static str) -> Read<f64> {
    converted(json, key, Value::as_f64)
}

pub(super) fn integer(json: &Object, key: &'static str) -> Read<i32> {
    converted(json, key, |value| whole_number(value.as_f64()?))
}

pub(super) fn object<'a>(json: &'a Object, key: &'static str) -> Read<&'a Object> {
    converted(json, key, Value::as_object)
}

/// An array that contains only objects.
pub(super) fn objects<'a>(json: &'a Object, key: &'static str) -> Read<Vec<&'a Object>> {
    converted(json, key, |value| {
        value.as_array()?.iter().map(Value::as_object).collect()
    })
}

/// Reads a member that may be missing.
pub(super) fn optional<'a, T>(
    json: &'a Object,
    key: &'static str,
    read: impl FnOnce(&'a Object, &'static str) -> Read<T>,
) -> Read<Option<T>> {
    if json.contains_key(key) {
        read(json, key).map(Some)
    } else {
        Ok(None)
    }
}

fn whole_number(value: f64) -> Option<i32> {
    let is_whole = value.fract() == 0.0;
    #[allow(clippy::cast_possible_truncation)] // The range is checked.
    (is_whole && value >= f64::from(i32::MIN) && value <= f64::from(i32::MAX))
        .then_some(value as i32)
}

/// The name, identifiers, remarks, and uses.
pub(super) struct Details {
    pub properties: ObjectProperties,
    pub domains: Vec<ObjectDomain>,
}

impl Details {
    /// Adds the uses to an object.
    pub fn add_domains<T>(
        domains: Vec<ObjectDomain>,
        object: T,
        add: fn(T, ObjectDomain) -> T,
    ) -> T {
        domains.into_iter().fold(object, add)
    }
}

pub(super) fn details(json: &Object) -> Read<Details> {
    member(json, "name")?;
    details_without_name(json)
}

/// As [`details`], but the name may be missing.
pub(super) fn details_without_name(json: &Object) -> Read<Details> {
    let name = optional(json, "name", text)?.unwrap_or_default();
    let mut properties = ObjectProperties::new(name);
    if json.contains_key("ids") {
        for id in objects(json, "ids")? {
            properties = properties.with_id(identifier(json, id)?);
        }
    } else if let Some(id) = optional(json, "id", object)? {
        properties = properties.with_id(identifier(json, id)?);
    }
    if let Some(remarks) = optional(json, "remarks", text)? {
        properties = properties.with_remarks(remarks);
    }
    let domains = if json.contains_key("usages") {
        let key = "usages";
        objects(json, key)?
            .into_iter()
            .map(|usage| domain(usage)?.ok_or_else(|| error(ParseErrorKind::EmptyUsage)))
            .collect::<Read<_>>()?
    } else {
        domain(json)?.into_iter().collect()
    };
    Ok(Details {
        properties,
        domains,
    })
}

/// Only the name, identifiers, and remarks.
pub(super) fn properties(json: &Object) -> Read<ObjectProperties> {
    details(json).map(|details| details.properties)
}

/// Reads a code, which may be a text or an integer.
pub(super) fn code(json: &Object) -> Read<String> {
    converted(json, "code", |value| match value {
        Value::String(text) => Some(text.clone()),
        _ => Some(value.as_i64()?.to_string()),
    })
}

fn identifier(parent: &Object, json: &Object) -> Read<Identifier> {
    let code_space = text(json, "authority")?;
    let version = optional(json, "version", |json, key| {
        converted(json, key, |value| match value {
            Value::String(text) => Some(text.clone()),
            _ => value.as_f64().map(format_number),
        })
    })?;
    let mut code = code(json)?;
    if parent.get("type").and_then(Value::as_str) == Some("Conversion")
        && code_space == Identifier::EPSG
        && let Some(southern) = parent
            .get("name")
            .and_then(Value::as_str)
            .and_then(southern_utm_code)
    {
        code = southern;
    }
    let mut id = Identifier::new(code_space, code);
    if let Some(version) = version.filter(|version| !version.is_empty()) {
        id = id.with_version(version);
    }
    if let Some(title) = optional(json, "authority_citation", text)? {
        id = id.with_authority(Citation::new(title));
    }
    if let Some(uri) = optional(json, "uri", text)? {
        id = id.with_uri(uri);
    }
    Ok(id)
}

fn domain(json: &Object) -> Read<Option<ObjectDomain>> {
    let scope = optional(json, "scope", text)?.map(str::to_owned);
    let area = optional(json, "area", text)?
        .filter(|area| !area.is_empty())
        .map(str::to_owned);
    let bounds = optional(json, "bbox", |json, key| {
        let json = object(json, key)?;
        let south = number(json, "south_latitude")?;
        let west = number(json, "west_longitude")?;
        let north = number(json, "north_latitude")?;
        let east = number(json, "east_longitude")?;
        checked(GeographicBoundingBox::new(west, south, east, north))
    })?;
    let heights = optional(json, "vertical_extent", |json, key| {
        let json = object(json, key)?;
        Ok(VerticalExtent::new(
            number(json, "minimum")?,
            number(json, "maximum")?,
            optional(json, "unit", unit)?.unwrap_or(UnitOfMeasure::METRE),
        ))
    })?;
    let times = optional(json, "temporal_extent", |json, key| {
        let json = object(json, key)?;
        Ok(TemporalExtent::new(
            text(json, "start")?,
            text(json, "end")?,
        ))
    })?;
    let has_extent = area.is_some() || bounds.is_some() || heights.is_some() || times.is_some();
    let extent = has_extent.then(|| {
        Extent::new(
            area,
            bounds.into_iter().collect(),
            heights.into_iter().collect(),
            times.into_iter().collect(),
        )
    });
    Ok((scope.is_some() || has_extent).then(|| ObjectDomain::new(scope, extent)))
}

pub(super) fn unit(json: &Object, key: &'static str) -> Read<UnitOfMeasure> {
    let json = match member(json, key)? {
        Value::String(name) => {
            return [
                UnitOfMeasure::METRE,
                UnitOfMeasure::DEGREE,
                UnitOfMeasure::SCALE_UNITY,
            ]
            .into_iter()
            .find(|unit| unit.name() == name)
            .ok_or_else(|| error(ParseErrorKind::InvalidValue));
        }
        Value::Object(json) => json,
        _ => return Err(error(ParseErrorKind::WrongType { key })),
    };
    let kind = match text(json, "type")? {
        "LinearUnit" => UnitKind::Linear,
        "AngularUnit" => UnitKind::Angular,
        "ScaleUnit" => UnitKind::Scale,
        "TimeUnit" => UnitKind::Time,
        "ParametricUnit" => UnitKind::Parametric,
        "Unit" => UnitKind::Unknown,
        _ => return Err(error(ParseErrorKind::UnknownType)),
    };
    let factor = number(json, "conversion_factor")?;
    let unit = UnitOfMeasure::new(text(json, "name")?, factor, kind);
    // Upstream writes an `id` object, but reads only these members.
    if json.contains_key("authority") && json.contains_key("code") {
        Ok(unit.with_id(text(json, "authority")?, code(json)?))
    } else {
        Ok(unit)
    }
}

/// Reads an object with a value and a unit.
pub(super) fn measure(json: &Object) -> Read<Measure> {
    Ok(Measure::new(number(json, "value")?, unit(json, "unit")?))
}

/// Reads a number in the usual unit, or an object with a value and a unit.
pub(super) fn measure_or_number(
    json: &Object,
    key: &'static str,
    usual: UnitOfMeasure,
) -> Read<Measure> {
    let value = member(json, key)?;
    if let Some(number) = value.as_f64() {
        return Ok(Measure::new(number, usual));
    }
    match value.as_object() {
        Some(json) => measure(json),
        None => Err(error(ParseErrorKind::WrongType { key })),
    }
}

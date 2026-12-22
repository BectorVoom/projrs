// Upstream: PROJ/src/iso19111/io.cpp

//! Reads ellipsoids, prime meridians, datums, and axes.

use super::catalog::{ensemble_members, member_datum};
use super::member::{
    Details, Object, details, measure_or_number, member, number, object, objects, optional,
    properties, text, unit,
};
use super::{Read, State, checked, error};
use crate::ParseErrorKind;
use crate::catalog::lookup::Lookup;
use crate::coordinate_system::{
    Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind, RangeMeaning,
};
use crate::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, EngineeringDatum, GeodeticDatum, ParametricDatum,
    PrimeMeridian, TemporalDatum, VerticalDatum, guess_celestial_body,
};
use crate::metadata::PositionalAccuracy;
use crate::object::{DateTime, ObjectProperties};
use crate::unit::{Measure, UnitOfMeasure};

pub(super) fn ellipsoid(json: &Object, lookup: Option<&Lookup<'_>>) -> Read<EllipsoidDefinition> {
    let bodies = lookup.map(|lookup| lookup as _);
    if !json.contains_key("semi_major_axis") {
        let radius = measure_or_number(json, "radius", UnitOfMeasure::METRE)?;
        let body = guess_celestial_body(radius.si_value(), "", bodies);
        return Ok(EllipsoidDefinition::sphere(properties(json)?, radius, body));
    }
    let major = measure_or_number(json, "semi_major_axis", UnitOfMeasure::METRE)?;
    let properties = properties(json)?;
    let body = guess_celestial_body(major.si_value(), properties.name(), bodies);
    Ok(if json.contains_key("semi_minor_axis") {
        let minor = measure_or_number(json, "semi_minor_axis", UnitOfMeasure::METRE)?;
        EllipsoidDefinition::two_axis(properties, major, minor, body)
    } else {
        let flattening = number(json, "inverse_flattening")?;
        EllipsoidDefinition::flattened(properties, major, flattening, body)
    })
}

pub(super) fn prime_meridian(json: &Object) -> Read<PrimeMeridian> {
    let longitude = measure_or_number(json, "longitude", UnitOfMeasure::DEGREE)?;
    Ok(PrimeMeridian::new(properties(json)?, longitude))
}

fn year(json: &Object, key: &'static str) -> Read<Measure> {
    Ok(Measure::new(number(json, key)?, UnitOfMeasure::YEAR))
}

/// Reads a datum with one of the types for datums, and returns `None` for other
/// types. `model` is the deformation model that the CRS gives for the datum.
pub(super) fn datum_of_kind(
    json: &Object,
    kind: &str,
    model: Option<&str>,
    lookup: Option<&Lookup<'_>>,
) -> Read<Option<Datum>> {
    Ok(Some(match kind {
        "GeodeticReferenceFrame" => Datum::Geodetic(geodetic(json, None, lookup)?),
        "DynamicGeodeticReferenceFrame" => Datum::Geodetic(geodetic(json, Some(model), lookup)?),
        "VerticalReferenceFrame" => Datum::Vertical(vertical(json, None)?),
        "DynamicVerticalReferenceFrame" => Datum::Vertical(vertical(json, Some(model))?),
        "EngineeringDatum" => Datum::Engineering(engineering(json)?),
        "ParametricDatum" => Datum::Parametric(parametric(json)?),
        "TemporalDatum" => Datum::Temporal(temporal(json)?),
        _ => return Ok(None),
    }))
}

/// The epoch and the deformation model of a dynamic datum.
fn motion(json: &Object, model: Option<&str>) -> Read<(Measure, Option<String>)> {
    let epoch = year(json, "frame_reference_epoch")?;
    let model = optional(json, "deformation_model", text)?.or(model);
    Ok((epoch, model.map(str::to_owned)))
}

/// `model` is `None` if the datum is not dynamic.
fn geodetic(
    json: &Object,
    model: Option<Option<&str>>,
    lookup: Option<&Lookup<'_>>,
) -> Read<GeodeticDatum> {
    let ellipsoid = ellipsoid(object(json, "ellipsoid")?, lookup)?;
    let meridian = optional(json, "prime_meridian", |json, key| {
        prime_meridian(object(json, key)?)
    })?
    .unwrap_or_else(PrimeMeridian::greenwich);
    let Details {
        properties,
        domains,
    } = details(json)?;
    let mut datum = GeodeticDatum::new(properties, ellipsoid, meridian);
    if let Some(anchor) = optional(json, "anchor", text)? {
        datum = datum.with_anchor(anchor);
    }
    if let Some(model) = model {
        let (epoch, model) = motion(json, model)?;
        datum = datum.with_frame_reference_epoch(epoch, model);
    } else if let Some(epoch) = optional(json, "anchor_epoch", year)? {
        datum = datum.with_anchor_epoch(epoch);
    }
    let add = GeodeticDatum::with_domain;
    Ok(Details::add_domains(domains, datum, add))
}

/// `model` is `None` if the datum is not dynamic.
fn vertical(json: &Object, model: Option<Option<&str>>) -> Read<VerticalDatum> {
    let Details {
        properties,
        domains,
    } = details(json)?;
    let mut datum = VerticalDatum::new(properties);
    if let Some(anchor) = optional(json, "anchor", text)? {
        datum = datum.with_anchor(anchor);
    }
    if let Some(model) = model {
        let (epoch, model) = motion(json, model)?;
        datum = datum.with_frame_reference_epoch(epoch, model);
    } else if let Some(epoch) = optional(json, "anchor_epoch", year)? {
        datum = datum.with_anchor_epoch(epoch);
    }
    let add = VerticalDatum::with_domain;
    Ok(Details::add_domains(domains, datum, add))
}

pub(super) fn engineering(json: &Object) -> Read<EngineeringDatum> {
    let details = details(json)?;
    let mut datum = EngineeringDatum::new(details.properties);
    if let Some(anchor) = optional(json, "anchor", text)? {
        datum = datum.with_anchor(anchor);
    }
    let add = EngineeringDatum::with_domain;
    Ok(Details::add_domains(details.domains, datum, add))
}

pub(super) fn parametric(json: &Object) -> Read<ParametricDatum> {
    let details = details(json)?;
    let mut datum = ParametricDatum::new(details.properties);
    if let Some(anchor) = optional(json, "anchor", text)? {
        datum = datum.with_anchor(anchor);
    }
    let add = ParametricDatum::with_domain;
    Ok(Details::add_domains(details.domains, datum, add))
}

pub(super) fn temporal(json: &Object) -> Read<TemporalDatum> {
    let calendar = text(json, "calendar")?;
    let origin = optional(json, "time_origin", text)?.unwrap_or_default();
    let details = details(json)?;
    let datum = TemporalDatum::new(details.properties, DateTime::new(origin), calendar);
    let add = TemporalDatum::with_domain;
    Ok(Details::add_domains(details.domains, datum, add))
}

/// Reads a datum ensemble. Its members are geodetic datums if it has an
/// ellipsoid, and vertical ones otherwise.
pub(super) fn ensemble(json: &Object, lookup: Option<&Lookup<'_>>) -> Read<DatumEnsemble> {
    let members = if json.contains_key("members") {
        objects(json, "members")?
            .into_iter()
            .map(|member| {
                let name = text(member, "name")?;
                if let Some(datum) = member_datum(member, name, lookup) {
                    return Ok(datum);
                }
                let properties = properties(member)?;
                Ok(match optional(json, "ellipsoid", object)? {
                    Some(json) => Datum::Geodetic(GeodeticDatum::new(
                        properties,
                        ellipsoid(json, lookup)?,
                        PrimeMeridian::greenwich(),
                    )),
                    None => Datum::Vertical(VerticalDatum::new(properties)),
                })
            })
            .collect::<Read<Vec<_>>>()?
    } else {
        let name = text(json, "name")?;
        lookup
            .and_then(|lookup| ensemble_members(name, lookup))
            .ok_or_else(|| error(ParseErrorKind::EmptyEnsemble))?
    };
    let details = details(json)?;
    let accuracy = PositionalAccuracy::new(text(json, "accuracy")?);
    let ensemble = checked(DatumEnsemble::new(details.properties, members, accuracy))?;
    let add = DatumEnsemble::with_domain;
    Ok(Details::add_domains(details.domains, ensemble, add))
}

pub(super) fn axis(json: &Object) -> Read<Axis> {
    let invalid = || error(ParseErrorKind::InvalidValue);
    let direction = AxisDirection::from_name(text(json, "direction")?).ok_or_else(invalid)?;
    let unit = optional(json, "unit", unit)?.unwrap_or(UnitOfMeasure::NONE);
    let meaning = match optional(json, "range_meaning", text)? {
        Some(name) => Some(RangeMeaning::from_name(name).ok_or_else(invalid)?),
        None => None,
    };
    let axis = Axis::new(
        properties(json)?,
        text(json, "abbreviation")?,
        direction,
        unit,
    )
    .with_range(
        optional(json, "minimum_value", number)?,
        optional(json, "maximum_value", number)?,
        meaning,
    );
    Ok(match optional(json, "meridian", object)? {
        Some(json) => {
            axis.with_meridian(measure_or_number(json, "longitude", UnitOfMeasure::DEGREE)?)
        }
        None => axis,
    })
}

impl State<'_> {
    pub(super) fn coordinate_system(&mut self, json: &Object) -> Read<CoordinateSystem> {
        let subtype = text(json, "subtype")?;
        member(json, "axis")?;
        let axes = objects(json, "axis")?
            .into_iter()
            .map(axis)
            .collect::<Read<Vec<_>>>()?;
        let kind = CoordinateSystemKind::from_name(subtype)
            .ok_or_else(|| error(ParseErrorKind::InvalidValue))?;
        if kind == CoordinateSystemKind::Cartesian
            && axes.windows(2).any(|pair| match pair {
                [a, b] => a.unit() != b.unit(),
                _ => false,
            })
        {
            self.warnings
                .push(error(ParseErrorKind::DifferentAxisUnits));
        }
        // Upstream does not read the identifiers.
        checked(CoordinateSystem::with_any_units(
            kind,
            ObjectProperties::default(),
            axes,
        ))
    }
}

// Upstream: PROJ/src/iso19111/io.cpp

//! Reads coordinate systems and their axes.

use super::{Read, State, checked, error, number, only_child};
use crate::ParseErrorKind;
use crate::coordinate_system::{
    Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind, RangeMeaning,
};
use crate::number_format::leading_integer;
use crate::object::ObjectProperties;
use crate::unit::{Measure, UnitKind, UnitOfMeasure};
use crate::wkt::WktNode;

/// The coordinate system of a CRS without a `CS` node.
struct Implicit {
    kind: CoordinateSystemKind,
    unit: UnitKind,
    /// The unit to use if there is none.
    default_unit: UnitOfMeasure,
    /// A missing unit is worth a warning.
    needs_unit: bool,
    /// The axes to use if there are none.
    without_axes: fn(UnitOfMeasure) -> CoordinateSystem,
}

fn single_axis(
    kind: CoordinateSystemKind,
    name: &str,
    abbreviation: &str,
    direction: AxisDirection,
    unit: UnitOfMeasure,
) -> CoordinateSystem {
    CoordinateSystem::unnamed(
        kind,
        vec![Axis::new(
            ObjectProperties::new(name),
            abbreviation,
            direction,
            unit,
        )],
    )
}

pub(super) fn depth(unit: UnitOfMeasure) -> CoordinateSystem {
    let (kind, direction) = (CoordinateSystemKind::Vertical, AxisDirection::Down);
    single_axis(kind, "depth", "D", direction, unit)
}

pub(super) fn ellipsoidal_height(unit: UnitOfMeasure) -> CoordinateSystem {
    let (kind, direction) = (CoordinateSystemKind::Vertical, AxisDirection::Up);
    single_axis(kind, "ellipsoidal height", "h", direction, unit)
}

fn unknown_parametric(unit: UnitOfMeasure) -> CoordinateSystem {
    let (kind, direction) = (CoordinateSystemKind::Parametric, AxisDirection::Unspecified);
    single_axis(kind, "unknown parametric", "", direction, unit)
}

fn unknown_temporal(unit: UnitOfMeasure) -> CoordinateSystem {
    let (kind, direction) = (
        CoordinateSystemKind::TemporalDateTime,
        AxisDirection::Future,
    );
    single_axis(kind, "unknown temporal", "", direction, unit)
}

/// Returns whether the WKT of Esri describes a depth.
fn has_down_direction(parent: &WktNode) -> Read<bool> {
    let mut is_down = false;
    if parent.is_one_of(&["VERTCS"]) {
        for parameter in parent.children_named("PARAMETER") {
            if let [name, value] = parameter.children()
                && name.value() == "\"Direction\""
            {
                #[allow(clippy::float_cmp)] // Upstream allows no other value.
                if number(value)? == -1.0 {
                    is_down = true;
                }
            }
        }
    }
    Ok(is_down)
}

fn implicit(parent: &WktNode, angular_unit: &UnitOfMeasure) -> Read<Implicit> {
    use CoordinateSystemKind as Kind;
    let linear = |kind, needs_unit, without_axes| Implicit {
        kind,
        unit: UnitKind::Linear,
        default_unit: UnitOfMeasure::METRE,
        needs_unit,
        without_axes,
    };
    let angular = |needs_unit, without_axes| Implicit {
        kind: Kind::Ellipsoidal,
        unit: UnitKind::Angular,
        default_unit: angular_unit.clone(),
        needs_unit,
        without_axes,
    };
    let keyword = parent.value().to_ascii_uppercase();
    Ok(match keyword.as_str() {
        "GEOCCS" => linear(Kind::Cartesian, true, CoordinateSystem::geocentric),
        "GEOGCS" => angular(true, CoordinateSystem::longitude_latitude),
        "BASEGEODCRS" | "BASEGEOGCRS" => angular(false, CoordinateSystem::latitude_longitude),
        "PROJCS" => linear(Kind::Cartesian, true, CoordinateSystem::easting_northing),
        "BASEPROJCRS" | "BASEENGCRS" => {
            linear(Kind::Cartesian, false, CoordinateSystem::easting_northing)
        }
        "VERT_CS" | "VERTCS" | "BASEVERTCRS" => linear(
            Kind::Vertical,
            keyword != "BASEVERTCRS",
            if has_down_direction(parent)? {
                depth
            } else {
                CoordinateSystem::gravity_related_height
            },
        ),
        "LOCAL_CS" => match parent.count_children_named("AXIS") {
            1 => linear(Kind::Vertical, false, CoordinateSystem::easting_northing),
            0 | 2 | 3 => linear(Kind::Cartesian, false, CoordinateSystem::easting_northing),
            _ => return Err(error(parent, ParseErrorKind::WrongAxisCount)),
        },
        "BASEPARAMCRS" => Implicit {
            kind: Kind::Parametric,
            unit: UnitKind::Linear,
            default_unit: UnitOfMeasure::new("unknown", 1.0, UnitKind::Parametric),
            needs_unit: false,
            without_axes: unknown_parametric,
        },
        "BASETIMECRS" => Implicit {
            kind: temporal_kind(parent),
            unit: UnitKind::Time,
            default_unit: UnitOfMeasure::new("unknown", 1.0, UnitKind::Time),
            needs_unit: false,
            without_axes: unknown_temporal,
        },
        _ => return Err(error(parent, ParseErrorKind::UnknownKeyword)),
    })
}

/// WKT 2 from 2015 does not tell the kinds of temporal coordinate systems
/// apart.
fn temporal_kind(parent: &WktNode) -> CoordinateSystemKind {
    if parent.child_of(&["TIMEUNIT", "UNIT"]).is_some() {
        CoordinateSystemKind::TemporalMeasure
    } else {
        CoordinateSystemKind::TemporalDateTime
    }
}

fn kind_from_name(name: &WktNode, parent: &WktNode) -> Read<CoordinateSystemKind> {
    use CoordinateSystemKind as Kind;
    let kinds = [
        Kind::Ellipsoidal,
        Kind::Cartesian,
        Kind::Affine,
        Kind::Vertical,
        Kind::Spherical,
        Kind::Ordinal,
        Kind::Parametric,
        Kind::TemporalDateTime,
        Kind::TemporalCount,
        Kind::TemporalMeasure,
    ];
    if name.is_one_of(&["temporal"]) {
        return Ok(temporal_kind(parent));
    }
    kinds
        .into_iter()
        .find(|kind| name.is_one_of(&[kind.name()]))
        .ok_or_else(|| error(name, ParseErrorKind::InvalidValue))
}

const fn usual_unit(kind: CoordinateSystemKind) -> UnitKind {
    use CoordinateSystemKind as Kind;
    match kind {
        Kind::Ellipsoidal => UnitKind::Angular,
        Kind::Ordinal => UnitKind::None,
        Kind::Parametric => UnitKind::Parametric,
        Kind::Cartesian | Kind::Vertical | Kind::Affine => UnitKind::Linear,
        Kind::TemporalDateTime | Kind::TemporalCount | Kind::TemporalMeasure => UnitKind::Time,
        Kind::Spherical => UnitKind::Unknown,
    }
}

/// What an axis inherits from its coordinate system.
pub(super) struct AxisContext<'a> {
    pub unit: &'a UnitOfMeasure,
    pub unit_kind: UnitKind,
    pub is_geocentric: bool,
}

impl State<'_> {
    /// Reads the coordinate system of `parent`. WKT 1 and base CRSs have no
    /// `CS` node.
    pub(super) fn coordinate_system(
        &mut self,
        parent: &WktNode,
        angular_unit: &UnitOfMeasure,
    ) -> Read<CoordinateSystem> {
        let actual_count = parent.count_children_named("AXIS");
        let kind = if let Some(node) = parent.child("CS") {
            let [kind, count, ..] = node.children() else {
                return Err(error(node, ParseErrorKind::NotEnoughChildren));
            };
            let count_text = count;
            let count = leading_integer(count.value())
                .ok_or_else(|| error(count_text, ParseErrorKind::InvalidNumber))?;
            if !(1..=3).contains(&count) || usize::try_from(count) != Ok(actual_count) {
                return Err(error(count_text, ParseErrorKind::WrongAxisCount));
            }
            kind_from_name(kind, parent)?
        } else {
            let implicit = implicit(parent, angular_unit)?;
            if actual_count == 0 {
                return self.without_axes(parent, implicit);
            }
            implicit.kind
        };
        if actual_count > 3 {
            return Err(error(parent, ParseErrorKind::WrongAxisCount));
        }
        let unit_kind = usual_unit(kind);
        let mut unit = self.child_unit(parent, unit_kind)?;
        if unit == UnitOfMeasure::NONE && parent.is_one_of(&["VERT_CS", "VERTCS"]) {
            self.warn(parent, ParseErrorKind::MissingUnit)?;
            unit = UnitOfMeasure::METRE;
        }
        let context = AxisContext {
            unit: &unit,
            unit_kind,
            is_geocentric: parent.is_one_of(&["GEOCCS"]),
        };
        let axes = parent
            .children_named("AXIS")
            .enumerate()
            .map(|(index, node)| self.axis(node, &context, index + 1))
            .collect::<Read<Vec<_>>>()?;
        if kind == CoordinateSystemKind::Cartesian
            && axes.windows(2).any(|pair| match pair {
                [a, b] => a.unit() != b.unit(),
                _ => false,
            })
        {
            self.warn(parent, ParseErrorKind::DifferentAxisUnits)?;
        }
        checked(
            parent,
            CoordinateSystem::with_any_units(kind, ObjectProperties::default(), axes),
        )
    }

    fn without_axes(&mut self, parent: &WktNode, implicit: Implicit) -> Read<CoordinateSystem> {
        let mut unit = self.child_unit(parent, implicit.unit)?;
        if unit == UnitOfMeasure::NONE {
            if implicit.needs_unit {
                self.warn(parent, ParseErrorKind::MissingUnit)?;
            }
            unit = implicit.default_unit;
        }
        if parent.is_one_of(&["GEOGCS"])
            && let Some(height_unit) = parent.child("LINUNIT")
        {
            let height_unit = self.unit(height_unit, UnitKind::Linear)?;
            return Ok(CoordinateSystem::longitude_latitude_height(
                unit,
                height_unit,
            ));
        }
        Ok((implicit.without_axes)(unit))
    }

    pub(super) fn axis(
        &mut self,
        node: &WktNode,
        context: &AxisContext<'_>,
        order: usize,
    ) -> Read<Axis> {
        let [designation, direction, ..] = node.children() else {
            return Err(error(node, ParseErrorKind::NotEnoughChildren));
        };
        if let Some(value) = single_child(node, "ORDER")? {
            let actual = leading_integer(value.value())
                .ok_or_else(|| error(value, ParseErrorKind::InvalidNumber))?;
            if usize::try_from(actual) != Ok(order) {
                return Err(error(value, ParseErrorKind::WrongAxisOrder));
            }
        }
        let (mut name, mut abbreviation) = split_designation(designation.text());
        let direction_text = direction.value();
        let mut found = AxisDirection::from_name(direction_text);
        if name.is_empty() {
            name = match (found, abbreviation) {
                (Some(AxisDirection::GeocentricX), "X") => "Geocentric X",
                (Some(AxisDirection::GeocentricY), "Y") => "Geocentric Y",
                (Some(AxisDirection::GeocentricZ), "Z") => "Geocentric Z",
                _ => "",
            }
            .to_owned();
        }
        let is_geocentric = context.is_geocentric;
        match (name.as_str(), direction_text) {
            ("Geocentric X", _) if is_geocentric && found.is_none() => {
                abbreviation = "X";
                found = Some(AxisDirection::GeocentricX);
            }
            ("Geocentric Y", _) if is_geocentric && found.is_none() => {
                abbreviation = "Y";
                found = Some(AxisDirection::GeocentricY);
            }
            ("Geocentric Z", "NORTH" | "OTHER") if is_geocentric => {
                abbreviation = "Z";
                found = Some(AxisDirection::GeocentricZ);
            }
            (_, "OTHER") => found = Some(AxisDirection::Unspecified),
            (_, "UNKNOWN") => {
                self.warn(direction, ParseErrorKind::InvalidValue)?;
                found = Some(AxisDirection::Unspecified);
            }
            _ => {}
        }
        if abbreviation.is_empty() {
            abbreviation = match name.as_str() {
                "Easting" => "E",
                "Northing" => "N",
                _ => "",
            };
        }
        let found = found.ok_or_else(|| error(direction, ParseErrorKind::InvalidValue))?;
        let mut unit = self.child_unit(node, UnitKind::Unknown)?;
        if unit == UnitOfMeasure::NONE {
            unit = context.unit.clone();
            if unit == UnitOfMeasure::NONE
                && !matches!(context.unit_kind, UnitKind::None | UnitKind::Time)
            {
                return Err(error(node, ParseErrorKind::MissingUnit));
            }
        }
        let minimum = single_child(node, "AXISMINVALUE")?.map(number);
        let maximum = single_child(node, "AXISMAXVALUE")?.map(number);
        let meaning = single_child(node, "RANGEMEANING")?.map(|value| {
            RangeMeaning::from_name(value.value())
                .ok_or_else(|| error(value, ParseErrorKind::InvalidValue))
        });
        let properties = self.properties(node)?.with_name(name);
        let axis = Axis::new(properties, abbreviation, found, unit).with_range(
            minimum.transpose()?,
            maximum.transpose()?,
            meaning.transpose()?,
        );
        let Some(meridian) = node.child("MERIDIAN") else {
            return Ok(axis);
        };
        let [longitude, _, ..] = meridian.children() else {
            return Err(error(meridian, ParseErrorKind::NotEnoughChildren));
        };
        let unit = self.child_unit(meridian, UnitKind::Angular)?;
        Ok(axis.with_meridian(Measure::new(number(longitude)?, unit)))
    }
}

/// The only child of a child. Another number of children is an error.
fn single_child<'a>(node: &'a WktNode, keyword: &str) -> Read<Option<&'a WktNode>> {
    node.child(keyword)
        .map(|child| only_child(child).ok_or_else(|| error(child, ParseErrorKind::WrongChildCount)))
        .transpose()
}

/// Splits text such as `geodetic latitude (Lat)` into name and abbreviation.
fn split_designation(text: &str) -> (String, &str) {
    let capitalized = |name: &str| {
        let mut name = name.to_owned();
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        name
    };
    if let Some(inner) = text.strip_suffix(')') {
        if let Some((name, abbreviation)) = inner.split_once(" (") {
            return (capitalized(name), abbreviation);
        }
        if let Some(abbreviation) = inner.strip_prefix('(') {
            let name = match abbreviation {
                "E" => "Easting",
                "N" => "Northing",
                "lat" => "Latitude",
                "lon" => "Longitude",
                _ => "",
            };
            return (name.to_owned(), abbreviation);
        }
    }
    let name = capitalized(text);
    let abbreviation = match name.as_str() {
        "Latitude" => "lat",
        "Longitude" => "lon",
        "Ellipsoidal height" => "h",
        _ => "",
    };
    (name, abbreviation)
}

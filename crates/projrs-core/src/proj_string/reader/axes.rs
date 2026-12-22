// Upstream: PROJ/src/iso19111/io.cpp

//! The coordinate systems of a PROJ string.

use crate::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use crate::object::ObjectProperties;
use crate::parse_error::{ParseError, ParseErrorKind};
use crate::unit::{Measure, UnitKind, UnitOfMeasure};

use super::parameters::{Parameters, error, invalid};
use super::units::{angular_unit, unit};

/// Where a projection is centred. Around a pole, the axes follow meridians.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Pole {
    None,
    North,
    South,
}

fn axis(name: &str, abbreviation: &str, direction: AxisDirection, unit: &UnitOfMeasure) -> Axis {
    Axis::new(
        ObjectProperties::new(name),
        abbreviation,
        direction,
        unit.clone(),
    )
}

/// The axes that a PROJ string can name.
struct Directions {
    east: Axis,
    west: Axis,
    north: Axis,
    south: Axis,
}

impl Directions {
    fn new(unit: &UnitOfMeasure, is_planetocentric: bool, pole: Pole) -> Self {
        let pair = |longitude: (&str, &str), latitude: (&str, &str)| Self {
            east: axis(longitude.0, longitude.1, AxisDirection::East, unit),
            west: axis(longitude.0, longitude.1, AxisDirection::West, unit),
            north: axis(latitude.0, latitude.1, AxisDirection::North, unit),
            south: axis(latitude.0, latitude.1, AxisDirection::South, unit),
        };
        if unit.kind() == UnitKind::Angular {
            return if is_planetocentric {
                pair(
                    ("Planetocentric longitude", "V"),
                    ("Planetocentric latitude", "U"),
                )
            } else {
                pair(("Longitude", "lon"), ("Latitude", "lat"))
            };
        }
        let along = |name, abbreviation, direction, meridian| {
            axis(name, abbreviation, direction, unit)
                .with_meridian(Measure::new(meridian, UnitOfMeasure::DEGREE))
        };
        let (east, north) = match pole {
            Pole::None => (
                axis("Easting", "E", AxisDirection::East, unit),
                axis("Northing", "N", AxisDirection::North, unit),
            ),
            Pole::North => (
                along("Easting", "E", AxisDirection::South, 90.0),
                along("Northing", "N", AxisDirection::South, 180.0),
            ),
            Pole::South => (
                along("Easting", "E", AxisDirection::North, 90.0),
                along("Northing", "N", AxisDirection::North, 0.0),
            ),
        };
        Self {
            east,
            west: axis("Westing", "", AxisDirection::West, unit),
            north,
            south: axis("Southing", "", AxisDirection::South, unit),
        }
    }

    fn of_letter(&self, letter: u8) -> Option<Axis> {
        Some(match letter {
            b'e' => self.east.clone(),
            b'w' => self.west.clone(),
            b'n' => self.north.clone(),
            b's' => self.south.clone(),
            _ => return None,
        })
    }

    fn of_number(&self, number: &str) -> Option<Axis> {
        self.of_letter(match number {
            "1" => b'e',
            "-1" => b'w',
            "2" => b'n',
            "-2" => b's',
            _ => return None,
        })
    }
}

/// The two horizontal axes of a step.
///
/// `+axis` wins over an `axisswap` step, unless `ignores_axis` is set.
pub fn horizontal_axes(
    parameters: &Parameters,
    step: usize,
    unit: &UnitOfMeasure,
    axis_swap: Option<usize>,
    pole: Pole,
    ignores_axis: bool,
) -> Result<Vec<Axis>, ParseError> {
    let is_planetocentric = unit.kind() == UnitKind::Angular && parameters.has(step, "geoc");
    let directions = Directions::new(unit, is_planetocentric, pole);

    let letters = parameters.get(step, "axis").as_bytes();
    if !ignores_axis && !letters.is_empty() {
        let [first, second, _] = letters else {
            return Err(invalid("axis"));
        };
        return [*first, *second]
            .into_iter()
            .map(|letter| directions.of_letter(letter))
            .collect::<Option<_>>()
            .ok_or_else(|| invalid("axis"));
    }
    if let Some(swap) = axis_swap {
        let order: Vec<_> = parameters.get(swap, "order").split(',').collect();
        if order.len() != 2 || parameters.is_inverted(swap) {
            return Err(invalid("order"));
        }
        return order
            .into_iter()
            .map(|number| directions.of_number(number))
            .collect::<Option<_>>()
            .ok_or_else(|| invalid("order"));
    }
    let is_krovak = matches!(parameters.name(step), "krovak" | "mod_krovak");
    Ok(if is_krovak && parameters.has(step, "czech") {
        vec![directions.west, directions.south]
    } else {
        vec![directions.east, directions.north]
    })
}

/// The coordinate system of a geographic step, with a height if the string gives
/// its unit.
pub fn ellipsoidal_system(
    parameters: &Parameters,
    step: usize,
    unit_convert: Option<usize>,
    axis_swap: Option<usize>,
    ignores_axis: bool,
) -> Result<CoordinateSystem, ParseError> {
    let angular = angular_unit(parameters, step, unit_convert)?;
    let mut axes = horizontal_axes(
        parameters,
        step,
        &angular,
        axis_swap,
        Pole::None,
        ignores_axis,
    )?;
    let vertical = unit(parameters, step, "vunits", "vto_meter")?;
    if !parameters.has(step, "geoidgrids")
        && (parameters.has(step, "vunits") || parameters.has(step, "vto_meter"))
    {
        axes.push(axis(
            "Ellipsoidal height",
            "h",
            AxisDirection::Up,
            &vertical,
        ));
    }
    system(CoordinateSystemKind::Ellipsoidal, axes)
}

/// The coordinate system of a geographic step with `+geoc`.
pub fn spherical_system(
    parameters: &Parameters,
    step: usize,
    unit_convert: Option<usize>,
    axis_swap: Option<usize>,
    ignores_axis: bool,
) -> Result<CoordinateSystem, ParseError> {
    let unit = angular_unit(parameters, step, unit_convert)?;
    let axes = horizontal_axes(parameters, step, &unit, axis_swap, Pole::None, ignores_axis)?;
    system(CoordinateSystemKind::Spherical, axes)
}

/// The axes of a plane that touches the Earth in one point.
pub fn topocentric_axes(unit: &UnitOfMeasure) -> Vec<Axis> {
    vec![
        axis("topocentric East", "U", AxisDirection::East, unit),
        axis("topocentric North", "V", AxisDirection::North, unit),
        axis("topocentric Up", "W", AxisDirection::Up, unit),
    ]
}

/// A coordinate system without a name. Its axes may have different units.
pub fn system(kind: CoordinateSystemKind, axes: Vec<Axis>) -> Result<CoordinateSystem, ParseError> {
    CoordinateSystem::with_any_units(kind, ObjectProperties::default(), axes)
        .map_err(|problem| error(ParseErrorKind::Object(problem)))
}

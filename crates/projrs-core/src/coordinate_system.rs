// Upstream: PROJ/src/iso19111/coordinatesystem.cpp
// Upstream: PROJ/src/iso19111/static.cpp

//! Axes and coordinate systems.

use std::fmt;

use crate::CoreError;
use crate::object::{Criterion, ObjectProperties};
use crate::unit::{Measure, UnitOfMeasure};

/// The direction in which the values of an axis increase.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AxisDirection {
    /// `north`.
    North,
    /// `northNorthEast`.
    NorthNorthEast,
    /// `northEast`.
    NorthEast,
    /// `eastNorthEast`.
    EastNorthEast,
    /// `east`.
    East,
    /// `eastSouthEast`.
    EastSouthEast,
    /// `southEast`.
    SouthEast,
    /// `southSouthEast`.
    SouthSouthEast,
    /// `south`.
    South,
    /// `southSouthWest`.
    SouthSouthWest,
    /// `southWest`.
    SouthWest,
    /// `westSouthWest`.
    WestSouthWest,
    /// `west`.
    West,
    /// `westNorthWest`.
    WestNorthWest,
    /// `northWest`.
    NorthWest,
    /// `northNorthWest`.
    NorthNorthWest,
    /// `up`.
    Up,
    /// `down`.
    Down,
    /// `geocentricX`.
    GeocentricX,
    /// `geocentricY`.
    GeocentricY,
    /// `geocentricZ`.
    GeocentricZ,
    /// `columnPositive`.
    ColumnPositive,
    /// `columnNegative`.
    ColumnNegative,
    /// `rowPositive`.
    RowPositive,
    /// `rowNegative`.
    RowNegative,
    /// `displayRight`.
    DisplayRight,
    /// `displayLeft`.
    DisplayLeft,
    /// `displayUp`.
    DisplayUp,
    /// `displayDown`.
    DisplayDown,
    /// `forward`.
    Forward,
    /// `aft`.
    Aft,
    /// `port`.
    Port,
    /// `starboard`.
    Starboard,
    /// `clockwise`.
    Clockwise,
    /// `counterClockwise`.
    CounterClockwise,
    /// `towards`.
    Towards,
    /// `awayFrom`.
    AwayFrom,
    /// `future`.
    Future,
    /// `past`.
    Past,
    /// `unspecified`.
    Unspecified,
}

impl AxisDirection {
    /// All directions.
    pub const ALL: [Self; 40] = [
        Self::North,
        Self::NorthNorthEast,
        Self::NorthEast,
        Self::EastNorthEast,
        Self::East,
        Self::EastSouthEast,
        Self::SouthEast,
        Self::SouthSouthEast,
        Self::South,
        Self::SouthSouthWest,
        Self::SouthWest,
        Self::WestSouthWest,
        Self::West,
        Self::WestNorthWest,
        Self::NorthWest,
        Self::NorthNorthWest,
        Self::Up,
        Self::Down,
        Self::GeocentricX,
        Self::GeocentricY,
        Self::GeocentricZ,
        Self::ColumnPositive,
        Self::ColumnNegative,
        Self::RowPositive,
        Self::RowNegative,
        Self::DisplayRight,
        Self::DisplayLeft,
        Self::DisplayUp,
        Self::DisplayDown,
        Self::Forward,
        Self::Aft,
        Self::Port,
        Self::Starboard,
        Self::Clockwise,
        Self::CounterClockwise,
        Self::Towards,
        Self::AwayFrom,
        Self::Future,
        Self::Past,
        Self::Unspecified,
    ];

    /// The name in WKT 2, such as `north`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::North => "north",
            Self::NorthNorthEast => "northNorthEast",
            Self::NorthEast => "northEast",
            Self::EastNorthEast => "eastNorthEast",
            Self::East => "east",
            Self::EastSouthEast => "eastSouthEast",
            Self::SouthEast => "southEast",
            Self::SouthSouthEast => "southSouthEast",
            Self::South => "south",
            Self::SouthSouthWest => "southSouthWest",
            Self::SouthWest => "southWest",
            Self::WestSouthWest => "westSouthWest",
            Self::West => "west",
            Self::WestNorthWest => "westNorthWest",
            Self::NorthWest => "northWest",
            Self::NorthNorthWest => "northNorthWest",
            Self::Up => "up",
            Self::Down => "down",
            Self::GeocentricX => "geocentricX",
            Self::GeocentricY => "geocentricY",
            Self::GeocentricZ => "geocentricZ",
            Self::ColumnPositive => "columnPositive",
            Self::ColumnNegative => "columnNegative",
            Self::RowPositive => "rowPositive",
            Self::RowNegative => "rowNegative",
            Self::DisplayRight => "displayRight",
            Self::DisplayLeft => "displayLeft",
            Self::DisplayUp => "displayUp",
            Self::DisplayDown => "displayDown",
            Self::Forward => "forward",
            Self::Aft => "aft",
            Self::Port => "port",
            Self::Starboard => "starboard",
            Self::Clockwise => "clockwise",
            Self::CounterClockwise => "counterClockwise",
            Self::Towards => "towards",
            Self::AwayFrom => "awayFrom",
            Self::Future => "future",
            Self::Past => "past",
            Self::Unspecified => "unspecified",
        }
    }

    /// The direction with the given name. Case does not matter.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|direction| direction.name().eq_ignore_ascii_case(name))
    }
}

/// What happens at the ends of the range of an axis.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RangeMeaning {
    /// Values outside the range are not allowed.
    Exact,
    /// After the largest value comes the smallest one.
    Wraparound,
}

impl RangeMeaning {
    /// The name in WKT 2.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Wraparound => "wraparound",
        }
    }

    /// The meaning with the given name. Case does not matter.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Exact, Self::Wraparound]
            .into_iter()
            .find(|meaning| meaning.name().eq_ignore_ascii_case(name))
    }
}

/// One axis of a coordinate system.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    properties: ObjectProperties,
    abbreviation: String,
    direction: AxisDirection,
    unit: UnitOfMeasure,
    minimum: Option<f64>,
    maximum: Option<f64>,
    range_meaning: Option<RangeMeaning>,
    meridian: Option<Measure>,
}

impl Axis {
    /// Creates an axis.
    #[must_use]
    pub fn new(
        properties: ObjectProperties,
        abbreviation: impl Into<String>,
        direction: AxisDirection,
        unit: UnitOfMeasure,
    ) -> Self {
        Self {
            properties,
            abbreviation: abbreviation.into(),
            direction,
            unit,
            minimum: None,
            maximum: None,
            range_meaning: None,
            meridian: None,
        }
    }

    fn named(
        name: &str,
        abbreviation: &str,
        direction: AxisDirection,
        unit: UnitOfMeasure,
    ) -> Self {
        Self::new(ObjectProperties::new(name), abbreviation, direction, unit)
    }

    /// Sets the smallest and largest value, and what happens there.
    #[must_use]
    pub fn with_range(
        mut self,
        minimum: Option<f64>,
        maximum: Option<f64>,
        meaning: Option<RangeMeaning>,
    ) -> Self {
        self.minimum = minimum;
        self.maximum = maximum;
        self.range_meaning = meaning;
        self
    }

    /// Sets the meridian that the axis follows from a pole.
    #[must_use]
    pub fn with_meridian(mut self, longitude: Measure) -> Self {
        self.meridian = Some(longitude);
        self
    }

    /// Returns the axis with another unit. Only the name, abbreviation,
    /// direction, and meridian are kept.
    #[must_use]
    pub fn with_unit(&self, unit: UnitOfMeasure) -> Self {
        Self {
            meridian: self.meridian.clone(),
            ..Self::named(
                self.properties.name(),
                &self.abbreviation,
                self.direction,
                unit,
            )
        }
    }

    /// The name and identifiers.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// The abbreviation, such as `lat`.
    #[must_use]
    pub fn abbreviation(&self) -> &str {
        &self.abbreviation
    }

    /// The direction.
    #[must_use]
    pub const fn direction(&self) -> AxisDirection {
        self.direction
    }

    /// The unit.
    #[must_use]
    pub const fn unit(&self) -> &UnitOfMeasure {
        &self.unit
    }

    /// The smallest value.
    #[must_use]
    pub const fn minimum(&self) -> Option<f64> {
        self.minimum
    }

    /// The largest value.
    #[must_use]
    pub const fn maximum(&self) -> Option<f64> {
        self.maximum
    }

    /// What happens at the ends of the range.
    #[must_use]
    pub const fn range_meaning(&self) -> Option<RangeMeaning> {
        self.range_meaning
    }

    /// The meridian that the axis follows from a pole.
    #[must_use]
    pub const fn meridian(&self) -> Option<&Measure> {
        self.meridian.as_ref()
    }

    /// Compares two axes. Only [`Criterion::Strict`] compares the names.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.direction == other.direction
            && criterion.are_equivalent_units(&self.unit, &other.unit)
            && (criterion != Criterion::Strict
                || self
                    .properties
                    .is_equivalent_to(&other.properties, criterion)
                    && self.abbreviation == other.abbreviation)
    }
}

/// The kind of a coordinate system.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CoordinateSystemKind {
    /// Two or three angles and a distance on a sphere.
    Spherical,
    /// Latitude, longitude, and perhaps a height.
    Ellipsoidal,
    /// A height or depth.
    Vertical,
    /// Two or three perpendicular axes with the same unit.
    Cartesian,
    /// Two or three straight axes.
    Affine,
    /// Integers, such as the rows and columns of an image.
    Ordinal,
    /// A quantity that stands for a height.
    Parametric,
    /// Dates and times.
    TemporalDateTime,
    /// Whole steps of time.
    TemporalCount,
    /// Time as a number.
    TemporalMeasure,
}

impl CoordinateSystemKind {
    /// The name in WKT 2:2019 and PROJJSON.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Spherical => "spherical",
            Self::Ellipsoidal => "ellipsoidal",
            Self::Vertical => "vertical",
            Self::Cartesian => "Cartesian",
            Self::Affine => "affine",
            Self::Ordinal => "ordinal",
            Self::Parametric => "parametric",
            Self::TemporalDateTime => "TemporalDateTime",
            Self::TemporalCount => "TemporalCount",
            Self::TemporalMeasure => "TemporalMeasure",
        }
    }

    /// The kind with a [`Self::name`].
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        const ALL: [CoordinateSystemKind; 10] = [
            CoordinateSystemKind::Spherical,
            CoordinateSystemKind::Ellipsoidal,
            CoordinateSystemKind::Vertical,
            CoordinateSystemKind::Cartesian,
            CoordinateSystemKind::Affine,
            CoordinateSystemKind::Ordinal,
            CoordinateSystemKind::Parametric,
            CoordinateSystemKind::TemporalDateTime,
            CoordinateSystemKind::TemporalCount,
            CoordinateSystemKind::TemporalMeasure,
        ];
        ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// The name in WKT 2:2015, which has only one name for time.
    #[must_use]
    pub const fn wkt2_2015_name(self) -> &'static str {
        match self {
            Self::TemporalDateTime | Self::TemporalCount | Self::TemporalMeasure => "temporal",
            _ => self.name(),
        }
    }

    const fn accepts(self, axes: usize) -> bool {
        match self {
            Self::Spherical | Self::Ellipsoidal | Self::Cartesian | Self::Affine => {
                axes == 2 || axes == 3
            }
            Self::Ordinal => true,
            _ => axes == 1,
        }
    }
}

/// Why axes cannot form a coordinate system.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum AxisProblem {
    /// The kind of coordinate system does not allow this number of axes.
    WrongCount(usize),
    /// The axes of a Cartesian system have different units.
    DifferentUnits,
}

impl fmt::Display for AxisProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongCount(count) => write!(f, "it cannot have {count} axes"),
            Self::DifferentUnits => f.write_str("its axes have different units"),
        }
    }
}

/// The order of latitude and longitude.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AxisOrder {
    /// Latitude to the north, longitude to the east.
    LatitudeLongitude,
    /// Latitude to the north, longitude to the east, height upwards.
    LatitudeLongitudeHeight,
    /// Longitude to the east, latitude to the north.
    LongitudeLatitude,
    /// Longitude to the east, latitude to the north, height upwards.
    LongitudeLatitudeHeight,
    /// Any other order or direction.
    Other,
}

/// The axes of a CRS, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct CoordinateSystem {
    kind: CoordinateSystemKind,
    properties: ObjectProperties,
    axes: Vec<Axis>,
}

impl CoordinateSystem {
    /// Creates a coordinate system.
    ///
    /// # Errors
    /// Returns an error if the number of axes is wrong, or if the axes of a
    /// Cartesian system have different units.
    pub fn new(
        kind: CoordinateSystemKind,
        properties: ObjectProperties,
        axes: Vec<Axis>,
    ) -> Result<Self, CoreError> {
        let has_one_unit = axes.windows(2).all(|pair| match pair {
            [a, b] => a.unit == b.unit,
            _ => true,
        });
        if kind == CoordinateSystemKind::Cartesian && !has_one_unit && kind.accepts(axes.len()) {
            return Err(CoreError::InvalidCoordinateSystem {
                kind,
                problem: AxisProblem::DifferentUnits,
            });
        }
        Self::with_any_units(kind, properties, axes)
    }

    /// Creates a coordinate system without comparing the units of the axes.
    ///
    /// Some definitions combine metres and feet in a Cartesian system.
    ///
    /// # Errors
    /// Returns an error if the number of axes is wrong.
    pub fn with_any_units(
        kind: CoordinateSystemKind,
        properties: ObjectProperties,
        axes: Vec<Axis>,
    ) -> Result<Self, CoreError> {
        if !kind.accepts(axes.len()) {
            return Err(CoreError::InvalidCoordinateSystem {
                kind,
                problem: AxisProblem::WrongCount(axes.len()),
            });
        }
        Ok(Self {
            kind,
            properties,
            axes,
        })
    }

    /// For the functions below, which always use a correct number of axes.
    pub(crate) fn unnamed(kind: CoordinateSystemKind, axes: Vec<Axis>) -> Self {
        Self {
            kind,
            properties: ObjectProperties::default(),
            axes,
        }
    }

    /// Latitude and longitude.
    #[must_use]
    pub fn latitude_longitude(unit: UnitOfMeasure) -> Self {
        let axes = vec![latitude(unit.clone()), longitude(unit)];
        Self::unnamed(CoordinateSystemKind::Ellipsoidal, axes)
    }

    /// Latitude, longitude, and height above the ellipsoid.
    #[must_use]
    pub fn latitude_longitude_height(angular: UnitOfMeasure, linear: UnitOfMeasure) -> Self {
        let mut system = Self::latitude_longitude(angular);
        system.axes.push(ellipsoidal_height(linear));
        system
    }

    /// Longitude and latitude.
    #[must_use]
    pub fn longitude_latitude(unit: UnitOfMeasure) -> Self {
        let axes = vec![longitude(unit.clone()), latitude(unit)];
        Self::unnamed(CoordinateSystemKind::Ellipsoidal, axes)
    }

    /// Longitude, latitude, and height above the ellipsoid.
    #[must_use]
    pub fn longitude_latitude_height(angular: UnitOfMeasure, linear: UnitOfMeasure) -> Self {
        let mut system = Self::longitude_latitude(angular);
        system.axes.push(ellipsoidal_height(linear));
        system
    }

    /// Easting and northing.
    #[must_use]
    pub fn easting_northing(unit: UnitOfMeasure) -> Self {
        Self::plane(
            ("Easting", "E", AxisDirection::East),
            ("Northing", "N", AxisDirection::North),
            unit,
        )
    }

    /// Northing and easting.
    #[must_use]
    pub fn northing_easting(unit: UnitOfMeasure) -> Self {
        Self::plane(
            ("Northing", "N", AxisDirection::North),
            ("Easting", "E", AxisDirection::East),
            unit,
        )
    }

    /// Westing and southing, as in South Africa. Upstream names the axes
    /// `Easting` and `Northing`.
    #[must_use]
    pub fn westing_southing(unit: UnitOfMeasure) -> Self {
        Self::plane(
            ("Easting", "Y", AxisDirection::West),
            ("Northing", "X", AxisDirection::South),
            unit,
        )
    }

    /// Axes at the north pole. Both point south, along the meridians 90° E and
    /// 180° E.
    #[must_use]
    pub fn north_pole(unit: UnitOfMeasure) -> Self {
        Self::pole(AxisDirection::South, 180.0, unit)
    }

    /// Axes at the south pole. Both point north, along the meridians 90° E and
    /// 0° E.
    #[must_use]
    pub fn south_pole(unit: UnitOfMeasure) -> Self {
        Self::pole(AxisDirection::North, 0.0, unit)
    }

    fn pole(direction: AxisDirection, northing_meridian: f64, unit: UnitOfMeasure) -> Self {
        let degrees = |value| Measure::new(value, UnitOfMeasure::DEGREE);
        let axes = vec![
            Axis::named("Easting", "E", direction, unit.clone()).with_meridian(degrees(90.0)),
            Axis::named("Northing", "N", direction, unit).with_meridian(degrees(northing_meridian)),
        ];
        Self::unnamed(CoordinateSystemKind::Cartesian, axes)
    }

    fn plane(
        first: (&str, &str, AxisDirection),
        second: (&str, &str, AxisDirection),
        unit: UnitOfMeasure,
    ) -> Self {
        let axes = vec![
            Axis::named(first.0, first.1, first.2, unit.clone()),
            Axis::named(second.0, second.1, second.2, unit),
        ];
        Self::unnamed(CoordinateSystemKind::Cartesian, axes)
    }

    /// X, Y, and Z from the centre of the Earth.
    #[must_use]
    pub fn geocentric(unit: UnitOfMeasure) -> Self {
        let axes = [
            ("Geocentric X", "X", AxisDirection::GeocentricX),
            ("Geocentric Y", "Y", AxisDirection::GeocentricY),
            ("Geocentric Z", "Z", AxisDirection::GeocentricZ),
        ]
        .map(|(name, abbreviation, direction)| {
            Axis::named(name, abbreviation, direction, unit.clone())
        });
        Self::unnamed(CoordinateSystemKind::Cartesian, axes.into())
    }

    /// A height that follows gravity.
    #[must_use]
    pub fn gravity_related_height(unit: UnitOfMeasure) -> Self {
        let axis = Axis::named("Gravity-related height", "H", AxisDirection::Up, unit);
        Self::unnamed(CoordinateSystemKind::Vertical, vec![axis])
    }

    /// The kind.
    #[must_use]
    pub const fn kind(&self) -> CoordinateSystemKind {
        self.kind
    }

    /// The name and identifiers. The name is usually empty.
    #[must_use]
    pub const fn properties(&self) -> &ObjectProperties {
        &self.properties
    }

    /// The axes, in order.
    #[must_use]
    pub fn axes(&self) -> &[Axis] {
        &self.axes
    }

    /// The order of latitude and longitude in an ellipsoidal system.
    #[must_use]
    pub fn axis_order(&self) -> AxisOrder {
        use AxisDirection::{East, North, Up};
        if self.kind != CoordinateSystemKind::Ellipsoidal {
            return AxisOrder::Other;
        }
        let directions: Vec<_> = self.axes.iter().map(Axis::direction).collect();
        match directions.as_slice() {
            [North, East] => AxisOrder::LatitudeLongitude,
            [North, East, Up] => AxisOrder::LatitudeLongitudeHeight,
            [East, North] => AxisOrder::LongitudeLatitude,
            [East, North, Up] => AxisOrder::LongitudeLatitudeHeight,
            _ => AxisOrder::Other,
        }
    }

    /// Returns the system with another unit on all axes.
    #[must_use]
    pub fn with_unit(&self, unit: &UnitOfMeasure) -> Self {
        self.map_axes(|_| Some(unit))
    }

    /// Returns an ellipsoidal system with another unit for the angles.
    #[must_use]
    pub fn with_angular_unit(&self, unit: &UnitOfMeasure) -> Self {
        self.map_axes(|position| (position < 2).then_some(unit))
    }

    /// Returns an ellipsoidal system with another unit for the height.
    #[must_use]
    pub fn with_linear_unit(&self, unit: &UnitOfMeasure) -> Self {
        self.map_axes(|position| (position == 2).then_some(unit))
    }

    fn map_axes<'a>(&self, new_unit: impl Fn(usize) -> Option<&'a UnitOfMeasure>) -> Self {
        let change = |(position, axis): (usize, &Axis)| match new_unit(position) {
            Some(unit) => axis.with_unit(unit.clone()),
            None => axis.clone(),
        };
        let axes = self.axes.iter().enumerate().map(change).collect();
        Self::unnamed(self.kind, axes)
    }

    /// Compares two coordinate systems.
    #[must_use]
    pub fn is_equivalent_to(&self, other: &Self, criterion: Criterion) -> bool {
        self.kind == other.kind
            && self
                .properties
                .is_equivalent_to(&other.properties, criterion)
            && self.axes.len() == other.axes.len()
            && self
                .axes
                .iter()
                .zip(&other.axes)
                .all(|(a, b)| a.is_equivalent_to(b, criterion))
    }
}

fn latitude(unit: UnitOfMeasure) -> Axis {
    Axis::named("Latitude", "lat", AxisDirection::North, unit)
}

fn longitude(unit: UnitOfMeasure) -> Axis {
    Axis::named("Longitude", "lon", AxisDirection::East, unit)
}

fn ellipsoidal_height(unit: UnitOfMeasure) -> Axis {
    Axis::named("Ellipsoidal height", "h", AxisDirection::Up, unit)
}

// Upstream: PROJ/src/iso19111/metadata.cpp

use crate::CoreError;
use crate::unit::UnitOfMeasure;

/// An area between two meridians and two parallels, in degrees.
///
/// If the western bound is larger than the eastern one, the area crosses the
/// antimeridian.
#[derive(Clone, Debug, PartialEq)]
pub struct GeographicBoundingBox {
    west: f64,
    south: f64,
    east: f64,
    north: f64,
}

impl GeographicBoundingBox {
    /// Creates a bounding box. A box without a width or height gets the smallest
    /// possible one, so that it intersects the areas around it.
    ///
    /// # Errors
    /// Returns an error if a bound is NaN, or if `south` is above `north`.
    pub fn new(west: f64, south: f64, east: f64, north: f64) -> Result<Self, CoreError> {
        let has_nan = [west, south, east, north]
            .iter()
            .any(|bound| bound.is_nan());
        if has_nan || south > north {
            return Err(CoreError::InvalidBoundingBox {
                west,
                south,
                east,
                north,
            });
        }
        let (west, east) = widen(west, east, 180.0);
        let (south, north) = widen(south, north, 90.0);
        Ok(Self {
            west,
            south,
            east,
            north,
        })
    }

    /// The western bound, from -180 to 180.
    #[must_use]
    pub const fn west(&self) -> f64 {
        self.west
    }

    /// The southern bound.
    #[must_use]
    pub const fn south(&self) -> f64 {
        self.south
    }

    /// The eastern bound, from -180 to 180.
    #[must_use]
    pub const fn east(&self) -> f64 {
        self.east
    }

    /// The northern bound.
    #[must_use]
    pub const fn north(&self) -> f64 {
        self.north
    }

    fn is_around_the_world(&self) -> bool {
        self.west == -180.0 && self.east == 180.0
    }

    fn crosses_antimeridian(&self) -> bool {
        self.west > self.east
    }

    /// Returns whether `other` lies in this box.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        if !(self.south <= other.south && self.north >= other.north) {
            return false;
        }
        if self.is_around_the_world() {
            // `new` makes sure that every box has a width.
            return true;
        }
        if other.is_around_the_world() {
            return false;
        }
        let is_between = self.west <= other.west && self.east >= other.east;
        match (self.west < self.east, other.west < other.east) {
            (true, true) | (false, false) => is_between,
            (true, false) => false,
            (false, true) => other.west >= self.west || other.east <= self.east,
        }
    }

    /// Returns whether the two boxes have a common area.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        if self.north < other.south || self.south > other.north {
            return false;
        }
        match (self.crosses_antimeridian(), other.crosses_antimeridian()) {
            (true, true) => true,
            (true, false) => other.intersects(self),
            (false, false) => self.west.max(other.west) < self.east.min(other.east),
            (false, true) => {
                if self.is_around_the_world() {
                    return true;
                }
                other
                    .halves()
                    .is_some_and(|halves| halves.iter().any(|half| self.intersects(half)))
            }
        }
    }

    /// The common area of two boxes. If it has two parts, the wider one.
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let common = self.raw_intersection(other)?;
        // This also gives an area without a height the smallest possible one.
        Self::new(common.west, common.south, common.east, common.north).ok()
    }

    fn raw_intersection(&self, other: &Self) -> Option<Self> {
        if self.north < other.south || self.south > other.north {
            return None;
        }
        let between = |west: f64, east: f64| Self {
            west,
            south: self.south.max(other.south),
            east,
            north: self.north.min(other.north),
        };
        match (self.crosses_antimeridian(), other.crosses_antimeridian()) {
            (true, true) => Some(between(
                self.west.max(other.west),
                self.east.min(other.east),
            )),
            (true, false) => other.raw_intersection(self),
            (false, false) => {
                let west = self.west.max(other.west);
                let east = self.east.min(other.east);
                (west < east).then(|| between(west, east))
            }
            (false, true) => {
                if self.is_around_the_world() {
                    return Some(between(other.west, other.east));
                }
                let [first, second] = other.halves()?.map(|half| self.raw_intersection(&half));
                match (first, second) {
                    (Some(first), Some(second)) => {
                        let is_first_wider = first.east - first.west > second.east - second.west;
                        Some(if is_first_wider { first } else { second })
                    }
                    (first, second) => first.or(second),
                }
            }
        }
    }

    /// The parts on both sides of the antimeridian, unless the bounds are
    /// outside the usual range.
    fn halves(&self) -> Option<[Self; 2]> {
        if self.west > 180.0 || self.east < -180.0 {
            return None;
        }
        Some([
            Self {
                east: 180.0,
                ..self.clone()
            },
            Self {
                west: -180.0,
                ..self.clone()
            },
        ])
    }
}

/// Moves equal bounds apart by the smallest step, but not past `limit`.
fn widen(lower: f64, upper: f64, limit: f64) -> (f64, f64) {
    if lower != upper {
        return (lower, upper);
    }
    let wider_lower = if lower > -limit {
        lower.next_down()
    } else {
        lower
    };
    let wider_upper = if upper < limit {
        upper.next_up()
    } else {
        upper
    };
    (wider_lower, wider_upper)
}

/// A range of heights or depths.
#[derive(Clone, Debug, PartialEq)]
pub struct VerticalExtent {
    minimum: f64,
    maximum: f64,
    unit: UnitOfMeasure,
}

impl VerticalExtent {
    /// Creates a range.
    #[must_use]
    pub fn new(minimum: f64, maximum: f64, unit: UnitOfMeasure) -> Self {
        Self {
            minimum,
            maximum,
            unit,
        }
    }

    /// The lowest value.
    #[must_use]
    pub const fn minimum(&self) -> f64 {
        self.minimum
    }

    /// The highest value.
    #[must_use]
    pub const fn maximum(&self) -> f64 {
        self.maximum
    }

    /// The unit of both values.
    #[must_use]
    pub const fn unit(&self) -> &UnitOfMeasure {
        &self.unit
    }

    fn si_bounds(&self) -> (f64, f64) {
        let factor = self.unit.conversion_to_si();
        (self.minimum * factor, self.maximum * factor)
    }

    /// Returns whether `other` lies in this range.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        let (minimum, maximum) = self.si_bounds();
        let (other_minimum, other_maximum) = other.si_bounds();
        minimum <= other_minimum && maximum >= other_maximum
    }

    /// Returns whether the two ranges have a common value.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        let (minimum, maximum) = self.si_bounds();
        let (other_minimum, other_maximum) = other.si_bounds();
        minimum <= other_maximum && maximum >= other_minimum
    }
}

/// A range of time. The bounds are texts, usually ISO 8601 dates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TemporalExtent {
    start: String,
    stop: String,
}

impl TemporalExtent {
    /// Creates a range.
    #[must_use]
    pub fn new(start: impl Into<String>, stop: impl Into<String>) -> Self {
        Self {
            start: start.into(),
            stop: stop.into(),
        }
    }

    /// The first moment.
    #[must_use]
    pub fn start(&self) -> &str {
        &self.start
    }

    /// The last moment.
    #[must_use]
    pub fn stop(&self) -> &str {
        &self.stop
    }

    /// Returns whether `other` lies in this range. Texts are compared, so both
    /// ranges need the same date format.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        self.start <= other.start && self.stop >= other.stop
    }

    /// Returns whether the two ranges have a common moment.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.start <= other.stop && self.stop >= other.start
    }
}

/// Where, at which heights, and when an object can be used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extent {
    description: Option<String>,
    geographic_elements: Vec<GeographicBoundingBox>,
    vertical_elements: Vec<VerticalExtent>,
    temporal_elements: Vec<TemporalExtent>,
}

impl Extent {
    /// Creates an extent from its parts.
    #[must_use]
    pub fn new(
        description: Option<String>,
        geographic_elements: Vec<GeographicBoundingBox>,
        vertical_elements: Vec<VerticalExtent>,
        temporal_elements: Vec<TemporalExtent>,
    ) -> Self {
        Self {
            description,
            geographic_elements,
            vertical_elements,
            temporal_elements,
        }
    }

    /// Creates an extent of one bounding box, in degrees.
    ///
    /// # Errors
    /// Returns an error if [`GeographicBoundingBox::new`] does.
    pub fn from_bounds(west: f64, south: f64, east: f64, north: f64) -> Result<Self, CoreError> {
        let bounds = GeographicBoundingBox::new(west, south, east, north)?;
        Ok(Self {
            geographic_elements: vec![bounds],
            ..Self::default()
        })
    }

    /// The whole world.
    #[must_use]
    pub fn world() -> Self {
        Self {
            description: Some("World".to_owned()),
            geographic_elements: vec![GeographicBoundingBox {
                west: -180.0,
                south: -90.0,
                east: 180.0,
                north: 90.0,
            }],
            ..Self::default()
        }
    }

    /// Sets the description.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The description.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// The areas.
    #[must_use]
    pub fn geographic_elements(&self) -> &[GeographicBoundingBox] {
        &self.geographic_elements
    }

    /// The ranges of heights.
    #[must_use]
    pub fn vertical_elements(&self) -> &[VerticalExtent] {
        &self.vertical_elements
    }

    /// The ranges of time.
    #[must_use]
    pub fn temporal_elements(&self) -> &[TemporalExtent] {
        &self.temporal_elements
    }

    /// Returns whether `other` lies in this extent.
    ///
    /// A kind of element counts only if both extents have exactly one.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        both_single(
            &self.geographic_elements,
            &other.geographic_elements,
            GeographicBoundingBox::contains,
        ) && both_single(
            &self.vertical_elements,
            &other.vertical_elements,
            VerticalExtent::contains,
        ) && both_single(
            &self.temporal_elements,
            &other.temporal_elements,
            TemporalExtent::contains,
        )
    }

    /// Returns whether the two extents have something in common.
    ///
    /// A kind of element counts only if both extents have exactly one.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        both_single(
            &self.geographic_elements,
            &other.geographic_elements,
            GeographicBoundingBox::intersects,
        ) && both_single(
            &self.vertical_elements,
            &other.vertical_elements,
            VerticalExtent::intersects,
        ) && both_single(
            &self.temporal_elements,
            &other.temporal_elements,
            TemporalExtent::intersects,
        )
    }

    /// The common part of two extents, if both have exactly one area.
    ///
    /// If one extent contains the other, the result is the inner one. Otherwise
    /// it has only an area.
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let ([area], [other_area]) = (
            self.geographic_elements.as_slice(),
            other.geographic_elements.as_slice(),
        ) else {
            return None;
        };
        if self.contains(other) {
            return Some(other.clone());
        }
        if other.contains(self) {
            return Some(self.clone());
        }
        Some(Self {
            geographic_elements: vec![area.intersection(other_area)?],
            ..Self::default()
        })
    }
}

fn both_single<T>(a: &[T], b: &[T], test: impl FnOnce(&T, &T) -> bool) -> bool {
    match (a, b) {
        ([a], [b]) => test(a, b),
        _ => true,
    }
}

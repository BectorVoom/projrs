// Upstream: PROJ/src/trans.cpp
// Upstream: PROJ/src/coord_operation.cpp

//! Choosing one of several operations for a point.
//!
//! The rules are modeled by `docs/design/quint/operation_choice.qnt`.

use std::sync::Arc;

use projrs_core::{Coord, Operation, TransformError};

/// A point can be tried with this many operations before the fallback.
const MAX_TRIES: usize = 3;

/// Names of operations that a smaller area of use does not replace: the NADCON5
/// grids for NAD83(HARN), and the null transformations of GDA94 and GDA2020.
const PRIORITY_NAMES: [&str; 6] = [
    "NAD83 to NAD83(HARN) (47)",
    "NAD83 to NAD83(HARN) (48)",
    "NAD83 to NAD83(HARN) (49)",
    "NAD83 to NAD83(HARN) (50)",
    "GDA94 to WGS 84 (1)",
    "GDA2020 to WGS 84 (2)",
];

/// Where the longitude in degrees is, for CRSs that allow other turns of it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LongitudeAxis {
    /// The CRS is not geographic, or not in degrees.
    #[default]
    None,
    /// The first component.
    First,
    /// The second component.
    Second,
}

/// The area of use in the coordinates of the source or target CRS.
#[derive(Clone, Debug)]
pub struct Extent {
    /// Smallest first and second component.
    pub min: [f64; 2],
    /// Largest first and second component.
    pub max: [f64; 2],
    /// Which component is a longitude in degrees.
    pub longitude: LongitudeAxis,
    /// For a geocentric CRS: the way to longitude and latitude in degrees. The
    /// limits are in these units then.
    pub to_degrees: Option<Arc<dyn Operation>>,
}

impl Extent {
    const WORLD: ([f64; 2], [f64; 2]) = ([-180.0, -90.0], [180.0, 90.0]);

    /// Whether the area contains the point.
    #[must_use]
    pub fn contains(&self, coord: Coord) -> bool {
        if let Some(to_degrees) = &self.to_degrees {
            return (self.min, self.max) == Self::WORLD
                || to_degrees
                    .forward(coord)
                    .is_ok_and(|degrees| self.contains_xy(degrees.x, degrees.y));
        }
        let Coord { x, y, .. } = coord;
        self.contains_xy(x, y)
            || match self.longitude {
                LongitudeAxis::None => false,
                LongitudeAxis::First => self.contains_xy(normalize_degrees(x), y),
                LongitudeAxis::Second => self.contains_xy(x, normalize_degrees(y)),
            }
    }

    fn contains_xy(&self, x: f64, y: f64) -> bool {
        x >= self.min[0] && y >= self.min[1] && x <= self.max[0] && y <= self.max[1]
    }
}

/// Moves a longitude into -180° to 180°. Below -540° upstream's formula gives a
/// value that is still too small, and so does this one.
fn normalize_degrees(mut longitude: f64) -> f64 {
    if longitude > 180.0 {
        longitude -= 360.0;
        if longitude > 180.0 {
            longitude = (longitude + 180.0) % 360.0 - 180.0;
        }
    } else if longitude < -180.0 {
        longitude += 360.0;
        if longitude < -180.0 {
            longitude = (longitude + 180.0) % 360.0 - 180.0;
        }
    }
    longitude
}

/// One operation between two CRSs, with what decides whether it is used.
#[derive(Clone, Debug)]
pub struct Candidate {
    /// Name of the operation.
    pub name: String,
    /// The operation, or `None` if it cannot be created, as without its grids.
    pub operation: Option<Arc<dyn Operation>>,
    /// Whether the operation uses grids.
    pub needs_grid: bool,
    /// Accuracy in metres, or a negative number if it is unknown.
    pub accuracy: f64,
    /// Name of the area of use.
    pub area_name: String,
    /// Size of the area of use on a unit sphere.
    pub area: f64,
    /// Area of use in the source CRS.
    pub source: Extent,
    /// Area of use in the target CRS.
    pub target: Extent,
}

impl Candidate {
    fn is_offshore(&self) -> bool {
        self.area_name.contains("- offshore")
    }

    fn is_unnamed(&self) -> bool {
        self.area_name.is_empty() || self.area_name == "unknown"
    }

    fn has_priority(&self) -> bool {
        PRIORITY_NAMES.iter().any(|name| self.name.contains(name))
    }

    #[expect(clippy::float_cmp, reason = "equal accuracies come from the catalog")]
    fn replaces(&self, other: &Self) -> bool {
        let is_better = self.accuracy >= 0.0 && self.accuracy < other.accuracy;
        let is_smaller = self.accuracy == other.accuracy
            && self.area < other.area
            && (!self.is_unnamed() || other.is_unnamed())
            && !other.has_priority();
        (is_better || is_smaller) && !self.is_offshore()
    }

    fn transform(&self, is_forward: bool, coord: Coord) -> Result<Coord, TransformError> {
        let operation = self.operation.as_ref();
        let operation = operation.ok_or(TransformError::NoOperation)?;
        if is_forward {
            operation.forward(coord)
        } else {
            operation.inverse(coord)
        }
    }
}

/// The operations between two CRSs, in the order of the planner.
#[derive(Clone, Debug)]
pub struct Candidates {
    /// The operations.
    pub list: Vec<Candidate>,
    /// Whether the best operation for a point must be used, even if its grids are
    /// missing and the point fails.
    pub only_best: bool,
}

impl Candidates {
    /// Position of the best operation for the point, without the `excluded` ones.
    #[must_use]
    pub fn best(&self, is_forward: bool, coord: Coord, excluded: &[usize]) -> Option<usize> {
        self.find(is_forward, coord, |index, candidate| {
            !excluded.contains(&index) && (self.only_best || candidate.operation.is_some())
        })
    }

    /// Position of the best operation for the point, also if it cannot run.
    #[must_use]
    pub fn suggested(&self, is_forward: bool, coord: Coord) -> Option<usize> {
        self.find(is_forward, coord, |_, _| true)
    }

    fn find(
        &self,
        is_forward: bool,
        coord: Coord,
        is_allowed: impl Fn(usize, &Candidate) -> bool,
    ) -> Option<usize> {
        let mut best: Option<(usize, &Candidate)> = None;
        for (index, candidate) in self.list.iter().enumerate() {
            let extent = if is_forward {
                &candidate.source
            } else {
                &candidate.target
            };
            if is_allowed(index, candidate)
                && extent.contains(coord)
                && best.is_none_or(|(_, best)| candidate.replaces(best))
            {
                best = Some((index, candidate));
            }
        }
        best.map(|(index, _)| index)
    }

    /// Transforms a point, and says which operation did it.
    ///
    /// If the best operation fails, the next best ones follow, and then the first
    /// operation without grids, wherever its area of use is. Nothing follows if a file
    /// could not be loaded from the server.
    ///
    /// # Errors
    /// Returns an error if no operation can transform the point.
    pub fn transform(
        &self,
        is_forward: bool,
        coord: Coord,
    ) -> Result<(usize, Coord), TransformError> {
        let mut tried = Vec::new();
        while tried.len() < MAX_TRIES
            && let Some(index) = self.best(is_forward, coord, &tried)
            && let Some(candidate) = self.list.get(index)
        {
            match candidate.transform(is_forward, coord) {
                Ok(result) => return Ok((index, result)),
                // Another operation could give a less accurate result without a sign that
                // the server was the problem.
                Err(error @ TransformError::NetworkFailure) => return Err(error),
                Err(_) if self.only_best => return Err(TransformError::NoOperation),
                Err(_) => tried.push(index),
            }
        }
        let mut list = self.list.iter().enumerate();
        let (index, fallback) = list
            .find(|(_, candidate)| !candidate.needs_grid)
            .ok_or(TransformError::NoOperation)?;
        Ok((index, fallback.transform(is_forward, coord)?))
    }
}

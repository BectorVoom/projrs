// Upstream: PROJ/src/grids.cpp
// Upstream: PROJ/src/grids.hpp

use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// The area of a grid and the distance between its nodes.
///
/// Values are in radians for a geographic grid, and in units of the CRS otherwise.
/// `west` to `north` are the positions of the outermost nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    /// Whether the grid uses longitudes and latitudes.
    pub is_geographic: bool,
    /// Position of the first column.
    pub west: f64,
    /// Position of the first row.
    pub south: f64,
    /// Position of the last column.
    pub east: f64,
    /// Position of the last row.
    pub north: f64,
    /// Distance between columns.
    pub step_x: f64,
    /// Distance between rows.
    pub step_y: f64,
    /// `1 / step_x`.
    pub per_step_x: f64,
    /// `1 / step_y`.
    pub per_step_y: f64,
}

impl Extent {
    /// The whole world, as the grid `null` covers it.
    #[must_use]
    pub fn world() -> Self {
        Self::geographic([-PI, -FRAC_PI_2, PI, FRAC_PI_2], [PI, FRAC_PI_2])
    }

    /// An extent in radians. `bounds` are west, south, east, and north.
    #[must_use]
    pub fn geographic(bounds: [f64; 4], steps: [f64; 2]) -> Self {
        Self::new(true, bounds, steps)
    }

    /// An extent from its bounds (west, south, east, north) and steps.
    #[must_use]
    pub fn new(is_geographic: bool, bounds: [f64; 4], steps: [f64; 2]) -> Self {
        let [west, south, east, north] = bounds;
        let [step_x, step_y] = steps;
        Self {
            is_geographic,
            west,
            south,
            east,
            north,
            step_x,
            step_y,
            per_step_x: 1.0 / step_x,
            per_step_y: 1.0 / step_y,
        }
    }

    /// Whether the columns go around the whole world.
    #[must_use]
    pub fn is_full_circle(&self) -> bool {
        self.is_geographic && self.east - self.west + self.step_x >= TAU - 1e-10
    }

    /// Whether `other` lies inside.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        other.west >= self.west
            && other.east <= self.east
            && other.south >= self.south
            && other.north <= self.north
    }

    /// Whether the south-western corner of `other` lies inside and is not on the
    /// eastern or northern side.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        other.west < self.east
            && self.west <= other.west
            && other.south < self.north
            && self.south <= other.south
    }

    /// Whether a point lies inside, or at most `tolerance` outside. Longitudes may
    /// be off by one turn.
    #[must_use]
    pub fn contains_point(&self, x: f64, y: f64, tolerance: f64) -> bool {
        if !(y + tolerance >= self.south && y - tolerance <= self.north) {
            return false;
        }
        if self.is_full_circle() {
            return true;
        }
        let mut x = x;
        if self.is_geographic {
            if x + tolerance < self.west {
                x += TAU;
            } else if x - tolerance > self.east {
                x -= TAU;
            }
        }
        x + tolerance >= self.west && x - tolerance <= self.east
    }

    /// Whether the bounds are usable for a grid with geographic coordinates, as
    /// upstream checks it for NTv1 and NTv2.
    pub(crate) fn is_plausible(&self) -> bool {
        self.west.abs() <= 4.0 * PI
            && self.east.abs() <= 4.0 * PI
            && self.north.abs() <= PI + 1e-5
            && self.south.abs() <= PI + 1e-5
            && self.west < self.east
            && self.south < self.north
            && self.step_x > 1e-10
            && self.step_y > 1e-10
    }

    /// The numbers of columns and rows that follow from the bounds and steps.
    pub(crate) fn node_counts(&self) -> (f64, f64) {
        (
            ((self.east - self.west) * self.per_step_x + 0.5).abs() + 1.0,
            ((self.north - self.south) * self.per_step_y + 0.5).abs() + 1.0,
        )
    }
}

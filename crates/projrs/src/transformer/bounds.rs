// Upstream: PROJ/src/trans_bounds.cpp

//! The area that a transformed area covers.
//!
//! The edges of the area get more points, because a straight edge can become a
//! curve. All results are the smallest and largest values of these points and of
//! points inside the area.

use projrs_core::{Coord, TransformError};

use crate::Error;

/// Largest number of extra points for one edge.
const MAX_POINTS: usize = 10_000;
/// A step of more than this many degrees between two neighbors in the ring crosses
/// the antimeridian. With two extra points on each edge, the largest step without
/// a crossing is about 120°, and the smallest one with a crossing about 240°.
const CROSSING: f64 = 200.0;

/// Smallest and largest coordinates of an area.
///
/// If the smallest longitude in degrees is larger than the largest one, the area
/// crosses the antimeridian.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Smallest values of the first, second, and third component.
    pub min: [f64; 3],
    /// Largest values of the first, second, and third component.
    pub max: [f64; 3],
}

impl Bounds {
    /// Bounds without a height.
    #[must_use]
    pub const fn from_xy(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Self {
        Self {
            min: [min_x, min_y, 0.0],
            max: [max_x, max_y, 0.0],
        }
    }

    const NOTHING: Self = Self {
        min: [f64::INFINITY; 3],
        max: [f64::NEG_INFINITY; 3],
    };

    fn add(&mut self, point: [f64; 3]) {
        for ((min, max), value) in self.min.iter_mut().zip(&mut self.max).zip(point) {
            *min = min.min(value);
            *max = max.max(value);
        }
    }

    fn swap_xy(&mut self) {
        self.min.swap(0, 1);
        self.max.swap(0, 1);
    }
}

/// What the first two components of a CRS mean.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HorizontalAxes {
    /// Not geographic, or not in degrees.
    Other,
    /// Longitude and latitude in degrees.
    LongitudeLatitude,
    /// Latitude and longitude in degrees.
    LatitudeLongitude,
    /// Geocentric coordinates.
    Geocentric,
}

impl HorizontalAxes {
    fn is_degrees(self) -> bool {
        matches!(self, Self::LongitudeLatitude | Self::LatitudeLongitude)
    }
}

type Transform<'a> = &'a dyn Fn(Coord) -> Result<Coord, TransformError>;

/// A transformation in one direction, as [`Self::transform`] needs it.
#[derive(Clone, Copy)]
pub struct BoundsTransform<'a> {
    /// The transformation.
    pub forward: Transform<'a>,
    /// The opposite direction. It is used to find the poles.
    pub inverse: Transform<'a>,
    /// Axes of the input.
    pub input: HorizontalAxes,
    /// Axes of the output.
    pub output: HorizontalAxes,
}

/// Steps along the edges of an area.
struct Grid {
    area: Bounds,
    side: usize,
    delta: [f64; 3],
}

#[expect(clippy::cast_precision_loss, reason = "at most 10,001 steps")]
fn steps(start: f64, count: usize, delta: f64) -> f64 {
    start + count as f64 * delta
}

impl Grid {
    fn new(area: Bounds, side: usize, input: HorizontalAxes) -> Result<Self, Error> {
        let mut delta = [0.0; 3];
        for (axis, delta) in delta.iter_mut().enumerate() {
            let range = area.max[axis] - area.min[axis];
            let is_longitude = match input {
                HorizontalAxes::LongitudeLatitude => axis == 0,
                HorizontalAxes::LatitudeLongitude => axis == 1,
                _ => false,
            };
            let is_reversed = input.is_degrees() && axis < 2 && range < 0.0;
            if is_reversed && !is_longitude {
                return Err(Error::InvalidBounds("the latitudes are in the wrong order"));
            }
            let range = if is_reversed { range + 360.0 } else { range };
            #[expect(clippy::cast_precision_loss, reason = "at most 10,001")]
            let count = side as f64;
            *delta = range / count;
        }
        Ok(Self { area, side, delta })
    }

    /// A ring around the area at one height. The order matters for finding the
    /// antimeridian.
    fn ring(&self, z: f64) -> impl Iterator<Item = Coord> {
        let Bounds { min, max } = self.area;
        let [dx, dy, _] = self.delta;
        let side = self.side;
        (0..4).flat_map(move |edge| {
            (0..side).map(move |i| {
                let (x, y) = match edge {
                    0 => (min[0], steps(max[1], i, -dy)),
                    1 => (steps(min[0], i, dx), min[1]),
                    2 => (max[0], steps(min[1], i, dy)),
                    _ => (steps(max[0], i, -dx), max[1]),
                };
                Coord::new(x, y, z, f64::INFINITY)
            })
        })
    }

    /// The four edges in the direction of the third axis.
    fn vertical_edges(&self) -> impl Iterator<Item = Coord> {
        let Bounds { min, max } = self.area;
        let dz = self.delta[2];
        let corners = [
            (min[0], min[1]),
            (min[0], max[1]),
            (max[0], min[1]),
            (max[0], max[1]),
        ];
        let side = self.side;
        corners.into_iter().flat_map(move |(x, y)| {
            (0..side).map(move |i| Coord::new(x, y, steps(min[2], i, dz), f64::INFINITY))
        })
    }

    /// Points inside the area at one height.
    fn inside(&self, z: f64) -> impl Iterator<Item = Coord> {
        let [x, y, _] = self.area.min;
        let [dx, dy, _] = self.delta;
        let side = self.side;
        (1..side.saturating_sub(1)).flat_map(move |j| {
            (0..side).map(move |i| Coord::new(steps(x, i, dx), steps(y, j, dy), z, f64::INFINITY))
        })
    }

    /// Whether the point lies inside, not on the edge.
    fn contains(&self, point: Coord) -> bool {
        let Bounds { min, max } = self.area;
        min[0] < point.x && point.x < max[0] && max[1] > point.y && point.y > min[1]
    }
}

impl BoundsTransform<'_> {
    /// Transforms an area. Each edge gets `points` extra points; 21 is a good
    /// number.
    ///
    /// The heights of the area are only used if `has_height`.
    ///
    /// # Errors
    /// Returns an error if the area or the number of points is wrong, or if no
    /// point of the area can be transformed.
    pub fn transform(
        &self,
        area: Bounds,
        has_height: bool,
        points: usize,
    ) -> Result<Bounds, Error> {
        if points > MAX_POINTS {
            return Err(Error::InvalidBounds("more than 10000 points for an edge"));
        }
        if self.output.is_degrees() && points < 2 {
            return Err(Error::InvalidBounds(
                "geographic results need at least 2 points for an edge",
            ));
        }
        let grid = Grid::new(area, points + 1, self.input)?;
        let [low, high] = [area.min[2], area.max[2]];
        let heights: &[f64] = if has_height { &[low, high] } else { &[0.0] };
        let mut result = Bounds::NOTHING;
        if has_height && self.input == HorizontalAxes::Geocentric {
            for &z in heights {
                self.add_points(&mut result, grid.ring(z));
            }
            self.add_points(&mut result, grid.vertical_edges());
        } else {
            for &z in heights {
                self.add_layer(&mut result, &grid, z);
            }
        }
        if self.output == HorizontalAxes::LatitudeLongitude {
            result.swap_xy();
        }
        // Without any point, the smallest values are still infinite.
        if result
            .min
            .iter()
            .chain(&result.max)
            .any(|value| value.is_infinite())
        {
            return Err(TransformError::OutsideDomain.into());
        }
        Ok(result)
    }

    /// The transformed point with the longitude first, if it is valid.
    fn point(&self, coord: Coord) -> Option<[f64; 3]> {
        let Coord { x, y, z, .. } = (self.forward)(coord).ok()?;
        let is_valid = x.is_finite() && y.is_finite() && z.is_finite();
        is_valid.then_some(if self.output == HorizontalAxes::LatitudeLongitude {
            [y, x, z]
        } else {
            [x, y, z]
        })
    }

    fn add_points(&self, result: &mut Bounds, points: impl Iterator<Item = Coord>) {
        points
            .filter_map(|coord| self.point(coord))
            .for_each(|point| result.add(point));
    }

    fn contains_pole(&self, grid: &Grid, latitude: f64) -> bool {
        let pole = match self.output {
            HorizontalAxes::LongitudeLatitude => (0.0, latitude),
            HorizontalAxes::LatitudeLongitude => (latitude, 0.0),
            _ => return false,
        };
        let pole = Coord::new(pole.0, pole.1, 0.0, f64::INFINITY);
        (self.inverse)(pole).is_ok_and(|pole| grid.contains(pole))
    }

    /// Adds the points at one height.
    fn add_layer(&self, result: &mut Bounds, grid: &Grid, z: f64) {
        let ring: Vec<_> = grid.ring(z).filter_map(|coord| self.point(coord)).collect();
        let mut layer = Bounds::NOTHING;
        ring.iter().for_each(|point| layer.add(*point));
        let mut crosses_antimeridian = false;
        if self.output.is_degrees() && !ring.is_empty() {
            let has_north_pole = self.contains_pole(grid, 90.0);
            if has_north_pole || self.contains_pole(grid, -90.0) {
                (layer.min[0], layer.max[0]) = (-180.0, 180.0);
                if has_north_pole {
                    layer.max[1] = 90.0;
                } else {
                    layer.min[1] = -90.0;
                }
            } else {
                let longitudes: Vec<_> = ring.iter().map(|[longitude, ..]| *longitude).collect();
                let mirrored: Vec<_> = longitudes.iter().map(|longitude| -longitude).collect();
                layer.min[0] = western_end(&longitudes);
                layer.max[0] = -western_end(&mirrored);
                crosses_antimeridian = layer.min[0] > layer.max[0];
            }
        }
        for (all, new) in result.min.iter_mut().zip(layer.min) {
            *all = all.min(new);
        }
        for (all, new) in result.max.iter_mut().zip(layer.max) {
            *all = all.max(new);
        }
        if !crosses_antimeridian {
            self.add_points(result, grid.inside(z));
        }
    }
}

/// The western end of a ring of longitudes, which can cross the antimeridian.
fn western_end(ring: &[f64]) -> f64 {
    let previous = ring.iter().cycle().skip(ring.len().saturating_sub(1));
    let mut smallest = f64::INFINITY;
    let mut smallest_before_crossing = f64::INFINITY;
    let mut crossings = 0;
    let mut is_before_crossing = false;
    for (&longitude, previous) in ring.iter().zip(previous) {
        let step = previous - longitude;
        if step.abs() >= CROSSING {
            is_before_crossing = step < 0.0;
            if crossings == 0 {
                smallest_before_crossing = if is_before_crossing {
                    longitude
                } else {
                    smallest
                };
            }
            crossings += 1;
        }
        if is_before_crossing {
            smallest_before_crossing = smallest_before_crossing.min(longitude);
        }
        smallest = smallest.min(longitude);
    }
    match crossings {
        2 => smallest_before_crossing,
        // The area is wider than the whole world.
        4 => -180.0,
        _ => smallest,
    }
}

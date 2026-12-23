//! The cases of `tests/equivalence/cases` and the points that they stand for.

use anyhow::{Result, bail};
use serde::Deserialize;

/// Degrees to radians, with upstream's digits.
const DEG_TO_RAD: f64 = 0.017_453_292_519_943_296;

/// `x`, `y`, `z`, and `t`.
pub type Point = [f64; 4];

/// One operation and its inputs.
///
/// A grid of geographic points has `longitude` and `latitude` in degrees; any
/// other grid has `x` and `y`, which are used as they are. With `height` or
/// `time`, the case has four dimensions.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub definition: String,
    longitude: Option<Range>,
    latitude: Option<Range>,
    x: Option<Range>,
    y: Option<Range>,
    /// Values of `z`.
    height: Option<Range>,
    /// Values of `t`.
    time: Option<Range>,
    /// Leaves out the unusual times, for which upstream does not come to an
    /// end with some time units.
    #[serde(default)]
    usual_times_only: bool,
    /// Leaves out points with an `x` farther from zero. Upstream's `defmodel` adds turns
    /// to infinite ones without an end, and grids around the whole globe turn them into
    /// a column that depends on the processor.
    largest_x: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Range {
    start: f64,
    end: f64,
    count: u32,
}

impl Range {
    fn values(self) -> impl Iterator<Item = f64> {
        let step = (self.end - self.start) / f64::from(self.count.max(2) - 1);
        (0..self.count).map(move |index| self.start + step * f64::from(index))
    }
}

const INF: f64 = f64::INFINITY;
const NAN: f64 = f64::NAN;

/// Geographic points in degrees that all cases share.
const GEOGRAPHIC_SPECIALS: [[f64; 2]; 29] = [
    [0.0, 0.0],
    [0.0, 90.0],
    [0.0, -90.0],
    [10.0, 90.0],
    [10.0, -90.0],
    [180.0, 10.0],
    [-180.0, 10.0],
    [180.0 + 1e-9, 10.0],
    [190.0, 10.0],
    [-350.0, 10.0],
    [0.0, 90.0 + 1e-12],
    [0.0, 90.0 + 1e-9],
    [0.0, 91.0],
    [0.0, -91.0],
    [600.0, 0.0],
    [90.0, 0.0],
    [-90.0, 0.0],
    [93.0, 0.0],
    [89.999, 0.0],
    [1e-9, 1e-9],
    [INF, 0.0],
    [-INF, 0.0],
    [0.0, INF],
    [0.0, -INF],
    [INF, INF],
    [NAN, 0.0],
    [0.0, NAN],
    [NAN, NAN],
    [NAN, INF],
];

/// Points in metres, for inverse directions and for other grids.
const LINEAR_SPECIALS: [[f64; 2]; 19] = [
    [0.0, 0.0],
    [1e7, 0.0],
    [-1e7, 0.0],
    [0.0, 1e7],
    [0.0, -1e7],
    [3e7, 3e7],
    [1e9, 0.0],
    [0.0, 1e9],
    [1e9, 1e9],
    [1e12, -1e12],
    [INF, 0.0],
    [-INF, 0.0],
    [0.0, INF],
    [0.0, -INF],
    [INF, INF],
    [NAN, 0.0],
    [0.0, NAN],
    [NAN, NAN],
    [NAN, INF],
];

impl Case {
    /// The number of components of each point: 2 or 4.
    pub fn dimensions(&self) -> usize {
        if self.height.is_some() || self.time.is_some() {
            4
        } else {
            2
        }
    }

    fn first_height(&self) -> f64 {
        self.height.map_or(0.0, |range| range.start)
    }

    fn first_time(&self) -> f64 {
        self.time.map_or(0.0, |range| range.start)
    }

    /// Unusual heights and times at one place.
    fn special_heights_and_times(&self, x: f64, y: f64) -> Vec<Point> {
        let (z, t) = (self.first_height(), self.first_time());
        if self.dimensions() == 2 {
            return Vec::new();
        }
        let mut points = vec![
            [x, y, INF, t],
            [x, y, NAN, t],
            [x, y, -6.4e6, t],
            [x, y, 1e7, t],
        ];
        if !self.usual_times_only {
            points.extend([[x, y, z, INF], [x, y, z, 0.0], [x, y, z, NAN]]);
        }
        points
    }

    /// The grid, then the special points. Geographic points are in radians.
    pub fn forward_inputs(&self) -> Result<Vec<Point>> {
        let (first, second, specials, factor): (_, _, &[[f64; 2]], _) =
            match (self.longitude, self.latitude, self.x, self.y) {
                (Some(longitude), Some(latitude), None, None) => {
                    (longitude, latitude, &GEOGRAPHIC_SPECIALS, DEG_TO_RAD)
                }
                (None, None, Some(x), Some(y)) => (x, y, &LINEAR_SPECIALS, 1.0),
                _ => bail!("give `longitude` and `latitude`, or `x` and `y`"),
            };
        let flat = |range: Option<Range>| {
            range.map_or_else(|| vec![0.0], |range| range.values().collect())
        };
        let (heights, times) = (flat(self.height), flat(self.time));
        let mut points = Vec::new();
        for x in first.values() {
            for y in second.values() {
                for &z in &heights {
                    for &t in &times {
                        points.push([x * factor, y * factor, z, t]);
                    }
                }
            }
        }
        let (z, t) = (self.first_height(), self.first_time());
        points.extend(specials.iter().map(|[x, y]| [x * factor, y * factor, z, t]));
        let middle = |range: Range| (range.start + range.end) / 2.0 * factor;
        points.extend(self.special_heights_and_times(middle(first), middle(second)));
        self.leave_out(&mut points);
        Ok(points)
    }

    /// Finite forward results, then special points.
    pub fn inverse_inputs(&self, forward_results: &[String]) -> Vec<Point> {
        let dimensions = self.dimensions();
        let mut points: Vec<Point> = forward_results
            .iter()
            .filter_map(|line| {
                let mut values = line
                    .split(' ')
                    .map(|digits| u64::from_str_radix(digits, 16));
                let mut point = [0.0; 4];
                for value in point.iter_mut().take(dimensions) {
                    *value = f64::from_bits(values.next()?.ok()?);
                }
                point.iter().take(3).all(|v| v.is_finite()).then_some(point)
            })
            .collect();
        let (z, t) = (self.first_height(), self.first_time());
        points.extend(LINEAR_SPECIALS.iter().map(|&[x, y]| [x, y, z, t]));
        points.extend(self.special_heights_and_times(1000.0, 1000.0));
        self.leave_out(&mut points);
        points
    }

    fn leave_out(&self, points: &mut Vec<Point>) {
        if let Some(largest) = self.largest_x {
            points.retain(|point| point[0].is_nan() || point[0].abs() <= largest);
        }
    }
}

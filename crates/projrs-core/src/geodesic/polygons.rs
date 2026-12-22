// Upstream: PROJ/src/geodesic.c
// Upstream: PROJ/src/geodesic.h
//! Geodesic polygons: perimeters and areas with twofold accumulation.
//!
//! Areas and perimeters accumulate at twice the working precision so that
//! many-sided polygons stay accurate.

use super::inverse::inverse_raw;
use super::series::{angle_diff, normalize_angle, sum_two};
use super::{GenFlags, Geodesic};
use crate::float_math::remainder;

/// A twofold sum: `sum` holds the rounded total and `extra` its error.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Acc {
    /// Rounded total.
    sum: f64,
    /// Neglected error.
    extra: f64,
}

impl Acc {
    /// Empty accumulator.
    fn zero() -> Self {
        Self {
            sum: 0.0,
            extra: 0.0,
        }
    }

    /// Adds a value, keeping the rounding error.
    fn add(&mut self, value: f64) {
        let (head, error) = sum_two(value, self.extra);
        let (sum, extra) = sum_two(head, self.sum);
        self.sum = sum;
        self.extra = extra;
        if self.sum == 0.0 {
            self.sum = error;
        } else {
            self.extra += error;
        }
    }

    /// Returns the rounded total.
    fn total(&self) -> f64 {
        self.sum
    }

    /// Returns the total with a value added, keeping this accumulator.
    fn combined(&self, value: f64) -> f64 {
        let mut copy = *self;
        copy.add(value);
        copy.sum
    }

    /// Negates the accumulator.
    fn negate(&mut self) {
        self.sum = -self.sum;
        self.extra = -self.extra;
    }

    /// Reduces the total modulo `modulus`, keeping the error small.
    fn reduce(&mut self, modulus: f64) {
        self.sum = remainder(self.sum, modulus);
        self.add(0.0);
    }
}

/// How to report a polygon area: winding direction and range.
///
/// Pass [`AreaFlags::SIGNED`] for areas in `(-area/2, area/2]`, or combine
/// with [`AreaFlags::REVERSE`] to change the sign. The empty set reports
/// areas in `[0, area)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaFlags(u32);

impl AreaFlags {
    /// No extra mode.
    pub const NONE: Self = Self(0);
    /// Reverse the sign of the area.
    pub const REVERSE: Self = Self(1);
    /// Report signed areas instead of positive ones.
    pub const SIGNED: Self = Self(2);

    /// Returns true when the mode is set.
    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for AreaFlags {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOrAssign for AreaFlags {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// Totals of a polygon or polyline.
#[derive(Clone, Copy, Debug)]
pub struct PolygonTotals {
    /// Number of vertices.
    pub points: u32,
    /// Area in square metres; absent for polylines.
    pub area: Option<f64>,
    /// Perimeter in metres.
    pub perimeter: f64,
}

/// A polygon or polyline on the ellipsoid.
///
/// Add vertices with [`GeodesicPolygon::add_point`] or edges with
/// [`GeodesicPolygon::add_edge`], then read the totals. More vertices may
/// follow a computation.
#[derive(Clone, Debug)]
pub struct GeodesicPolygon {
    latitude: f64,
    longitude: f64,
    first_latitude: f64,
    first_longitude: f64,
    area: Acc,
    perimeter: Acc,
    polyline: bool,
    crossings: i32,
    count: u32,
}

impl GeodesicPolygon {
    /// Starts an empty polygon.
    #[must_use]
    pub fn polygon() -> Self {
        Self::with_kind(false)
    }

    /// Starts an empty polyline, which reports no area.
    #[must_use]
    pub fn polyline() -> Self {
        Self::with_kind(true)
    }

    /// Clears every vertex, allowing a new polygon to start.
    pub fn clear(&mut self) {
        self.first_latitude = f64::NAN;
        self.first_longitude = f64::NAN;
        self.latitude = f64::NAN;
        self.longitude = f64::NAN;
        self.area = Acc::zero();
        self.perimeter = Acc::zero();
        self.count = 0;
        self.crossings = 0;
    }

    /// Adds a vertex in degrees.
    pub fn add_point(&mut self, geodesic: &Geodesic, latitude: f64, longitude: f64) {
        if self.count == 0 {
            self.first_latitude = latitude;
            self.first_longitude = longitude;
            self.latitude = latitude;
            self.longitude = longitude;
        } else {
            let raw = inverse_raw(geodesic, self.latitude, self.longitude, latitude, longitude);
            self.perimeter.add(raw.distance);
            if !self.polyline {
                self.area.add(raw.area);
                self.crossings += crossing(self.longitude, longitude);
            }
            self.latitude = latitude;
            self.longitude = longitude;
        }
        self.count += 1;
    }

    /// Adds an edge of `distance` metres leaving on `azimuth` degrees.
    ///
    /// Does nothing when no vertex has been added yet.
    pub fn add_edge(&mut self, geodesic: &Geodesic, azimuth: f64, distance: f64) {
        if self.count == 0 {
            return;
        }
        let end = geodesic.gen_direct(
            self.latitude,
            self.longitude,
            azimuth,
            GenFlags::LONG_UNROLL,
            distance,
        );
        self.perimeter.add(distance);
        if !self.polyline {
            self.area.add(end.area);
            self.crossings += direct_crossing(self.longitude, end.longitude);
        }
        self.latitude = end.latitude;
        self.longitude = end.longitude;
        self.count += 1;
    }

    /// Returns the totals, closing the polygon with a final edge.
    #[must_use]
    pub fn compute(&self, geodesic: &Geodesic, flags: AreaFlags) -> PolygonTotals {
        if self.count < 2 {
            return PolygonTotals {
                points: self.count,
                area: self.area_or_none(0.0),
                perimeter: 0.0,
            };
        }
        if self.polyline {
            return PolygonTotals {
                points: self.count,
                area: None,
                perimeter: self.perimeter.total(),
            };
        }
        let raw = inverse_raw(
            geodesic,
            self.latitude,
            self.longitude,
            self.first_latitude,
            self.first_longitude,
        );
        let mut area = self.area;
        area.add(raw.area);
        PolygonTotals {
            points: self.count,
            area: Some(reduce_area_sum(
                &mut area,
                4.0 * std::f64::consts::PI * geodesic.c2,
                self.crossings + crossing(self.longitude, self.first_longitude),
                flags,
            )),
            perimeter: self.perimeter.combined(raw.distance),
        }
    }

    /// Returns the totals with a tentative final vertex that is not saved.
    #[must_use]
    pub fn test_point(
        &self,
        geodesic: &Geodesic,
        latitude: f64,
        longitude: f64,
        flags: AreaFlags,
    ) -> PolygonTotals {
        let points = self.count + 1;
        if points == 1 {
            return PolygonTotals {
                points,
                area: self.area_or_none(0.0),
                perimeter: 0.0,
            };
        }
        let mut perimeter = self.perimeter.total();
        let mut tempsum = self.plain_area();
        let mut crossings = self.crossings;
        let legs = if self.polyline { 1 } else { 2 };
        for index in 0..legs {
            let (from_lat, from_lon, to_lat, to_lon) = if index == 0 {
                (self.latitude, self.longitude, latitude, longitude)
            } else {
                (
                    latitude,
                    longitude,
                    self.first_latitude,
                    self.first_longitude,
                )
            };
            let raw = inverse_raw(geodesic, from_lat, from_lon, to_lat, to_lon);
            perimeter += raw.distance;
            if !self.polyline {
                tempsum += raw.area;
                crossings += if index == 0 {
                    crossing(self.longitude, longitude)
                } else {
                    crossing(longitude, self.first_longitude)
                };
            }
        }
        if self.polyline {
            return PolygonTotals {
                points,
                area: None,
                perimeter,
            };
        }
        PolygonTotals {
            points,
            area: Some(reduce_area_plain(
                tempsum,
                4.0 * std::f64::consts::PI * geodesic.c2,
                crossings,
                flags,
            )),
            perimeter,
        }
    }

    /// Returns the totals with a tentative final edge that is not saved.
    ///
    /// Returns `None` when no starting vertex exists yet.
    #[must_use]
    pub fn test_edge(
        &self,
        geodesic: &Geodesic,
        azimuth: f64,
        distance: f64,
        flags: AreaFlags,
    ) -> Option<PolygonTotals> {
        if self.count == 0 {
            return None;
        }
        let points = self.count + 1;
        let mut perimeter = self.perimeter.total() + distance;
        if self.polyline {
            return Some(PolygonTotals {
                points,
                area: None,
                perimeter,
            });
        }
        let mut tempsum = self.area.total();
        let mut crossings = self.crossings;
        let end = geodesic.gen_direct(
            self.latitude,
            self.longitude,
            azimuth,
            GenFlags::LONG_UNROLL,
            distance,
        );
        tempsum += end.area;
        crossings += direct_crossing(self.longitude, end.longitude);
        let raw = inverse_raw(
            geodesic,
            end.latitude,
            end.longitude,
            self.first_latitude,
            self.first_longitude,
        );
        perimeter += raw.distance;
        tempsum += raw.area;
        crossings += crossing(end.longitude, self.first_longitude);
        Some(PolygonTotals {
            points,
            area: Some(reduce_area_plain(
                tempsum,
                4.0 * std::f64::consts::PI * geodesic.c2,
                crossings,
                flags,
            )),
            perimeter,
        })
    }

    /// Returns the number of vertices added so far.
    #[must_use]
    pub const fn point_count(&self) -> u32 {
        self.count
    }

    /// Starts an accumulator pair of the given kind.
    fn with_kind(polyline: bool) -> Self {
        let mut polygon = Self {
            latitude: f64::NAN,
            longitude: f64::NAN,
            first_latitude: f64::NAN,
            first_longitude: f64::NAN,
            area: Acc::zero(),
            perimeter: Acc::zero(),
            polyline,
            crossings: 0,
            count: 0,
        };
        polygon.clear();
        polygon
    }

    /// Zero area for polygons, none for polylines.
    const fn area_or_none(&self, value: f64) -> Option<f64> {
        if self.polyline { None } else { Some(value) }
    }

    /// Plain area sum, zero for polylines.
    fn plain_area(&self) -> f64 {
        if self.polyline {
            0.0
        } else {
            self.area.total()
        }
    }
}

/// Counts a prime-meridian crossing between two longitudes.
fn crossing(lon1: f64, lon2: f64) -> i32 {
    let diff = angle_diff(lon1, lon2).0;
    let lon1 = normalize_angle(lon1);
    let lon2 = normalize_angle(lon2);
    if diff > 0.0 && ((lon1 < 0.0 && lon2 >= 0.0) || (lon1 > 0.0 && lon2 == 0.0)) {
        1
    } else if diff < 0.0 && lon1 >= 0.0 && lon2 < 0.0 {
        -1
    } else {
        0
    }
}

/// Counts a prime-meridian crossing toward an unrolled longitude.
fn direct_crossing(lon1: f64, lon2: f64) -> i32 {
    fn outside_half_turn(value: f64) -> i32 {
        if (0.0..360.0).contains(&value) { 0 } else { 1 }
    }
    let lon1 = remainder(lon1, 720.0);
    let lon2 = remainder(lon2, 720.0);
    outside_half_turn(lon2) - outside_half_turn(lon1)
}

/// Reduces a twofold area sum to the signed range.
fn reduce_area_sum(area: &mut Acc, area0: f64, crossings: i32, flags: AreaFlags) -> f64 {
    area.reduce(area0);
    if (crossings & 1) != 0 {
        area.add((if area.total() < 0.0 { 1.0 } else { -1.0 }) * area0 / 2.0);
    }
    if !flags.contains(AreaFlags::REVERSE) {
        area.negate();
    }
    if flags.contains(AreaFlags::SIGNED) {
        if area.total() > area0 / 2.0 {
            area.add(-area0);
        } else if area.total() <= -area0 / 2.0 {
            area.add(area0);
        }
    } else if area.total() >= area0 {
        area.add(-area0);
    } else if area.total() < 0.0 {
        area.add(area0);
    }
    0.0 + area.total()
}

/// Reduces a plain area sum to the signed range.
fn reduce_area_plain(mut area: f64, area0: f64, crossings: i32, flags: AreaFlags) -> f64 {
    area = remainder(area, area0);
    if (crossings & 1) != 0 {
        area += (if area < 0.0 { 1.0 } else { -1.0 }) * area0 / 2.0;
    }
    if !flags.contains(AreaFlags::REVERSE) {
        area *= -1.0;
    }
    if flags.contains(AreaFlags::SIGNED) {
        if area > area0 / 2.0 {
            area -= area0;
        } else if area <= -area0 / 2.0 {
            area += area0;
        }
    } else {
        if area >= area0 {
            area -= area0;
        } else if area < 0.0 {
            area += area0;
        }
    }
    0.0 + area
}

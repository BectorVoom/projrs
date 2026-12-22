// Upstream: PROJ/src/geodesic.c
// Upstream: PROJ/src/geodesic.h
//! Geodesics on an ellipsoid.
//!
//! This ports the C implementation by C. F. F. Karney of the algorithms in
//! "Algorithms for geodesics", J. Geodesy 87 (2013). Angles are in degrees
//! and distances in metres, as upstream. The order of floating-point
//! operations matches upstream exactly; transcendental functions go through
//! [`crate::float_math`] so results agree on every platform.

mod inverse;
mod lines;
mod polygons;
mod series;

pub use lines::{GeodesicLine, LinePosition};
pub use polygons::{AreaFlags, GeodesicPolygon, PolygonTotals};

use crate::Coord;
use crate::float_math::{atan, atanh};

use inverse::inverse_raw;
use series::{a3_coeffs, atan2_deg, c3_coeffs, c4_coeffs};

/// Order of the series expansions.
pub(crate) const ORDER: usize = 6;

/// Length of the scratch area shared by the solvers.
pub(crate) const SCRATCH_LEN: usize = ORDER + 1;

/// Degrees per radian, as the ratio upstream uses for exact reduction.
pub(crate) const DEGREE: f64 = std::f64::consts::PI / 180.0;

/// Mask for the output bits of a capability set.
pub(crate) const OUT_ALL: u32 = 0x7F80;

/// Bits selecting the series a line keeps ready.
pub(crate) const CAP_C1: u32 = 1 << 0;
/// Bits selecting the series a line keeps ready.
pub(crate) const CAP_C1P: u32 = 1 << 1;
/// Bits selecting the series a line keeps ready.
pub(crate) const CAP_C2: u32 = 1 << 2;
/// Bits selecting the series a line keeps ready.
pub(crate) const CAP_C3: u32 = 1 << 3;
/// Bits selecting the series a line keeps ready.
pub(crate) const CAP_C4: u32 = 1 << 4;

/// Bit answering whether a distance may be given as input.
pub(crate) const DISTANCE_IN_BITS: u32 = 0x7F80 & 0x803;

/// Capabilities of a [`GeodesicLine`]: which quantities its positions report.
///
/// Combine values with `|`; [`Caps::ALL`] asks for everything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps(u32);

impl Caps {
    /// No capability.
    pub const NONE: Self = Self(0);
    /// Report the latitude.
    pub const LATITUDE: Self = Self(1 << 7);
    /// Report the longitude.
    pub const LONGITUDE: Self = Self((1 << 8) | (1 << 3));
    /// Report the azimuth.
    pub const AZIMUTH: Self = Self(1 << 9);
    /// Report the distance.
    pub const DISTANCE: Self = Self((1 << 10) | (1 << 0));
    /// Allow the distance as input.
    pub const DISTANCE_IN: Self = Self((1 << 11) | (1 << 0) | (1 << 1));
    /// Report the reduced length.
    pub const REDUCED_LENGTH: Self = Self((1 << 12) | (1 << 0) | (1 << 2));
    /// Report the geodesic scales.
    pub const GEODESIC_SCALE: Self = Self((1 << 13) | (1 << 0) | (1 << 2));
    /// Report the area.
    pub const AREA: Self = Self((1 << 14) | (1 << 4));
    /// Every capability.
    pub const ALL: Self = Self(0x7F80 | 0x1F);

    /// Returns true when every bit of `other` is set.
    #[must_use]
    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Returns true when no bit is set.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Adds the longitude-unroll bit that every line carries.
    pub(crate) fn with_unroll(self) -> Self {
        Self(self.0 | (1 << 15))
    }

    /// Raw bits, for masking against output sets.
    pub(crate) fn bits(self) -> u32 {
        self.0
    }
}

impl std::ops::BitOr for Caps {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOrAssign for Caps {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

impl std::ops::BitAnd for Caps {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

/// Extra modes for the general direct problem and line positions.
///
/// Combine values with `|`; [`GenFlags::NONE`] takes a distance in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GenFlags(u32);

impl GenFlags {
    /// No extra mode.
    pub const NONE: Self = Self(0);
    /// Take the input as an arc length in degrees instead of a distance.
    pub const ARC_MODE: Self = Self(1 << 0);
    /// Leave the longitude unrolled instead of normalizing it.
    pub const LONG_UNROLL: Self = Self(1 << 15);

    /// Returns true when the input is an arc length in degrees.
    #[must_use]
    pub fn arc_mode(self) -> bool {
        self.0 & Self::ARC_MODE.0 != 0
    }

    /// Returns true when the longitude stays unrolled.
    #[must_use]
    pub fn long_unroll(self) -> bool {
        self.0 & Self::LONG_UNROLL.0 != 0
    }
}

impl std::ops::BitOr for GenFlags {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOrAssign for GenFlags {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

/// The end point of a direct calculation: latitude, longitude, azimuth.
#[derive(Clone, Copy, Debug)]
pub struct Direct {
    /// Latitude of the second point, in degrees.
    pub latitude: f64,
    /// Longitude of the second point, in degrees.
    pub longitude: f64,
    /// Forward azimuth at the second point, in degrees.
    pub azimuth: f64,
}

/// The result of an inverse calculation.
#[derive(Clone, Copy, Debug)]
pub struct Inverse {
    /// Distance from the first point to the second, in metres.
    pub distance: f64,
    /// Azimuth at the first point, in degrees.
    pub azimuth1: f64,
    /// Forward azimuth at the second point, in degrees.
    pub azimuth2: f64,
}

/// Every quantity of a general direct calculation.
#[derive(Clone, Copy, Debug)]
pub struct GeneralDirect {
    /// Latitude of the second point, in degrees.
    pub latitude: f64,
    /// Longitude of the second point, in degrees.
    pub longitude: f64,
    /// Forward azimuth at the second point, in degrees.
    pub azimuth: f64,
    /// Distance from the first point to the second, in metres.
    pub distance: f64,
    /// Reduced length of the geodesic, in metres.
    pub reduced_length: f64,
    /// Geodesic scale at the second point.
    pub scale12: f64,
    /// Geodesic scale at the first point.
    pub scale21: f64,
    /// Area under the geodesic, in square metres.
    pub area: f64,
    /// Arc length from the first point to the second, in degrees.
    pub arc: f64,
}

/// Every quantity of a general inverse calculation.
#[derive(Clone, Copy, Debug)]
pub struct GeneralInverse {
    /// Arc length from the first point to the second, in degrees.
    pub arc: f64,
    /// Distance from the first point to the second, in metres.
    pub distance: f64,
    /// Azimuth at the first point, in degrees.
    pub azimuth1: f64,
    /// Forward azimuth at the second point, in degrees.
    pub azimuth2: f64,
    /// Reduced length of the geodesic, in metres.
    pub reduced_length: f64,
    /// Geodesic scale at the second point.
    pub scale12: f64,
    /// Geodesic scale at the first point.
    pub scale21: f64,
    /// Area under the geodesic, in square metres.
    pub area: f64,
}

/// A solver for geodesics on one ellipsoid.
///
/// Angles are in degrees and distances in metres. Create lines and polygons
/// from a solver; the same solver serves every point of a polygon.
#[derive(Clone, Copy, Debug)]
pub struct Geodesic {
    /// Equatorial radius, in metres.
    a: f64,
    /// Flattening.
    f: f64,
    f1: f64,
    e2: f64,
    ep2: f64,
    n: f64,
    b: f64,
    pub(crate) c2: f64,
    etol2: f64,
    a3x: [f64; ORDER],
    c3x: [f64; ORDER * (ORDER - 1) / 2],
    c4x: [f64; ORDER * (ORDER + 1) / 2],
}

impl Geodesic {
    /// Creates a solver for an ellipsoid with the given equatorial radius in
    /// metres and flattening.
    #[must_use]
    pub fn new(semi_major: f64, flattening: f64) -> Self {
        let f1 = 1.0 - flattening;
        let e2 = flattening * (2.0 - flattening);
        let ep2 = e2 / (f1 * f1);
        let n = flattening / (2.0 - flattening);
        let b = semi_major * f1;
        let c2 = (semi_major * semi_major + b * b * authalic(e2)) / 2.0;
        let tolerance = f64::EPSILON.sqrt();
        let etol2 = 0.1 * tolerance
            / (0.001f64.max(flattening.abs()) * (1.0f64.min(1.0 - flattening / 2.0)) / 2.0).sqrt();
        let mut geodesic = Self {
            a: semi_major,
            f: flattening,
            f1,
            e2,
            ep2,
            n,
            b,
            c2,
            etol2,
            a3x: [0.0; ORDER],
            c3x: [0.0; ORDER * (ORDER - 1) / 2],
            c4x: [0.0; ORDER * (ORDER + 1) / 2],
        };
        a3_coeffs(&mut geodesic);
        c3_coeffs(&mut geodesic);
        c4_coeffs(&mut geodesic);
        geodesic
    }

    /// Returns the equatorial radius in metres.
    #[must_use]
    pub const fn semi_major(&self) -> f64 {
        self.a
    }

    /// Returns the flattening.
    #[must_use]
    pub const fn flattening(&self) -> f64 {
        self.f
    }

    /// Solves the direct problem: the point at distance `s12` in metres from
    /// (`lat1`, `lon1`) on the geodesic starting with azimuth `azimuth1`.
    #[must_use]
    pub fn direct(&self, lat1: f64, lon1: f64, azimuth1: f64, s12: f64) -> Direct {
        let full = self.gen_direct(lat1, lon1, azimuth1, GenFlags::NONE, s12);
        Direct {
            latitude: full.latitude,
            longitude: full.longitude,
            azimuth: full.azimuth,
        }
    }

    /// Solves the general direct problem. With [`GenFlags::ARC_MODE`] the
    /// input is an arc length in degrees, otherwise a distance in metres.
    #[must_use]
    pub fn gen_direct(
        &self,
        lat1: f64,
        lon1: f64,
        azimuth1: f64,
        flags: GenFlags,
        s12_a12: f64,
    ) -> GeneralDirect {
        let line = GeodesicLine::new(self, lat1, lon1, azimuth1, Caps::ALL);
        let raw = line.position_raw(flags, s12_a12);
        GeneralDirect {
            latitude: raw.latitude,
            longitude: raw.longitude,
            azimuth: raw.azimuth,
            distance: raw.distance,
            reduced_length: raw.reduced_length,
            scale12: raw.scale12,
            scale21: raw.scale21,
            area: raw.area,
            arc: raw.arc,
        }
    }

    /// Solves the inverse problem: the distance in metres and the azimuths
    /// in degrees between two points.
    #[must_use]
    pub fn inverse(&self, lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> Inverse {
        let full = self.gen_inverse(lat1, lon1, lat2, lon2);
        Inverse {
            distance: full.distance,
            azimuth1: full.azimuth1,
            azimuth2: full.azimuth2,
        }
    }

    /// Solves the general inverse problem, reporting every quantity.
    #[must_use]
    pub fn gen_inverse(&self, lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> GeneralInverse {
        let raw = inverse_raw(self, lat1, lon1, lat2, lon2);
        GeneralInverse {
            arc: raw.arc,
            distance: raw.distance,
            azimuth1: atan2_deg(raw.salp1, raw.calp1),
            azimuth2: atan2_deg(raw.salp2, raw.calp2),
            reduced_length: raw.reduced_length,
            scale12: raw.scale12,
            scale21: raw.scale21,
            area: raw.area,
        }
    }

    /// Geodesic distance in metres between two points with angular
    /// coordinates in radians: longitude in `x`, latitude in `y`.
    ///
    /// This is `proj_lp_dist`: the inputs are turned into degrees inside.
    #[must_use]
    pub fn lp_distance(&self, first: Coord, second: Coord) -> f64 {
        self.inverse(
            to_degrees(first.y),
            to_degrees(first.x),
            to_degrees(second.y),
            to_degrees(second.x),
        )
        .distance
    }

    /// Geodesic distance in metres between two points with angular
    /// coordinates in radians, combined with their vertical offset.
    ///
    /// This is `proj_lpz_dist`: the horizontal part is [`Geodesic::lp_distance`].
    #[must_use]
    pub fn lpz_distance(&self, first: Coord, second: Coord) -> f64 {
        if first.x == f64::INFINITY || second.x == f64::INFINITY {
            return f64::INFINITY;
        }
        crate::float_math::hypot(self.lp_distance(first, second), first.z - second.z)
    }

    /// Solves the inverse problem for coordinates in radians.
    ///
    /// This is `proj_geod`: longitude in `x`, latitude in `y`, both in
    /// radians. The result holds the distance in metres in `x` and the two
    /// azimuths in degrees in `y` and `z`, as upstream.
    #[must_use]
    pub fn inverse_coords(&self, first: Coord, second: Coord) -> Coord {
        let result = self.inverse(
            to_degrees(first.y),
            to_degrees(first.x),
            to_degrees(second.y),
            to_degrees(second.x),
        );
        Coord::new(result.distance, result.azimuth1, result.azimuth2, 0.0)
    }

    /// Solves the direct problem for coordinates in radians.
    ///
    /// This is `proj_geod_direct`: the start holds longitude in `x` and
    /// latitude in `y`, both in radians, and `azimuth` is in radians. The
    /// result holds longitude, latitude, and forward azimuth, all in radians.
    #[must_use]
    pub fn direct_coords(&self, start: Coord, azimuth: f64, distance: f64) -> Coord {
        let end = self.direct(
            to_degrees(start.y),
            to_degrees(start.x),
            to_degrees(azimuth),
            distance,
        );
        Coord::new(
            to_radians(end.longitude),
            to_radians(end.latitude),
            to_radians(end.azimuth),
            0.0,
        )
    }

    /// Area and perimeter of the polygon through the given latitudes and
    /// longitudes in degrees. Pairs stop at the shorter slice.
    #[must_use]
    pub fn polygon_area(&self, latitudes: &[f64], longitudes: &[f64]) -> PolygonTotals {
        let mut polygon = GeodesicPolygon::polygon();
        for (&latitude, &longitude) in latitudes.iter().zip(longitudes.iter()) {
            polygon.add_point(self, latitude, longitude);
        }
        polygon.compute(self, AreaFlags::SIGNED)
    }
}

/// Authalic radius factor of [`Geodesic::new`]: `atanh` of the eccentricity
/// over it for oblate ellipsoids, `atan` of it for prolate ones, one for the
/// sphere.
fn authalic(eccentricity_squared: f64) -> f64 {
    if eccentricity_squared == 0.0 {
        1.0
    } else if eccentricity_squared > 0.0 {
        atanh(eccentricity_squared.sqrt()) / eccentricity_squared.abs().sqrt()
    } else {
        atan((-eccentricity_squared).sqrt()) / eccentricity_squared.abs().sqrt()
    }
}

/// Degrees from radians, exactly as upstream `PJ_TODEG`.
fn to_degrees(radians: f64) -> f64 {
    radians * 180.0 / std::f64::consts::PI
}

/// Radians from degrees, exactly as upstream `PJ_TORAD`.
fn to_radians(degrees: f64) -> f64 {
    degrees * std::f64::consts::PI / 180.0
}

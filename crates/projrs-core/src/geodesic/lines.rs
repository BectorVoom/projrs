// Upstream: PROJ/src/geodesic.c
// Upstream: PROJ/src/geodesic.h
//! Single geodesics: line setup, positions, and the direct solvers.

use super::inverse::inverse_raw;
use super::series::{
    a1m1_factor, a2m1_factor, a3_factor, atan2_deg, c1_factors, c1p_factors, c2_factors,
    c3_factors, c4_factors, fix_latitude, normalize_angle, round_angle, series_sum, sin_cos_deg,
    unit_vector,
};
use super::{
    CAP_C1, CAP_C1P, CAP_C2, CAP_C3, CAP_C4, Caps, DEGREE, DISTANCE_IN_BITS, Direct, GenFlags,
    Geodesic, ORDER, OUT_ALL, SCRATCH_LEN,
};
use crate::float_math::{atan2, cos, hypot, sin};

/// Every quantity of one position, before masking by capabilities.
pub(crate) struct FullPosition {
    /// Latitude in degrees.
    pub latitude: f64,
    /// Longitude in degrees.
    pub longitude: f64,
    /// Forward azimuth in degrees.
    pub azimuth: f64,
    /// Distance in metres.
    pub distance: f64,
    /// Reduced length in metres.
    pub reduced_length: f64,
    /// Scale of the second point.
    pub scale12: f64,
    /// Scale of the first point.
    pub scale21: f64,
    /// Area in square metres.
    pub area: f64,
    /// Arc length in degrees, NaN when the input cannot be taken.
    pub arc: f64,
}

impl FullPosition {
    /// All quantities zero.
    fn zero() -> Self {
        Self {
            latitude: 0.0,
            longitude: 0.0,
            azimuth: 0.0,
            distance: 0.0,
            reduced_length: 0.0,
            scale12: 0.0,
            scale21: 0.0,
            area: 0.0,
            arc: 0.0,
        }
    }
}

/// The quantities of one line position that the line can report.
///
/// Fields the line was not built for are `None`; the arc length is always
/// present, as NaN when the input cannot be taken.
#[derive(Clone, Copy, Debug)]
pub struct LinePosition {
    /// Latitude of the second point, in degrees.
    pub latitude: f64,
    /// Longitude of the second point, in degrees.
    pub longitude: Option<f64>,
    /// Forward azimuth at the second point, in degrees.
    pub azimuth: f64,
    /// Distance from the first point to the second, in metres.
    pub distance: Option<f64>,
    /// Reduced length of the geodesic, in metres.
    pub reduced_length: Option<f64>,
    /// Geodesic scale of the second point.
    pub scale12: Option<f64>,
    /// Geodesic scale of the first point.
    pub scale21: Option<f64>,
    /// Area under the geodesic, in square metres.
    pub area: Option<f64>,
    /// Arc length from the first point to the second, in degrees.
    pub arc: f64,
}

/// One geodesic with its series ready: positions along it are cheap.
#[derive(Clone, Debug)]
pub struct GeodesicLine {
    lat1: f64,
    lon1: f64,
    azi1: f64,
    f: f64,
    salp1: f64,
    calp1: f64,
    ref_arc: f64,
    ref_distance: f64,
    b: f64,
    c2: f64,
    f1: f64,
    salp0: f64,
    calp0: f64,
    k2: f64,
    ssig1: f64,
    csig1: f64,
    dn1: f64,
    stau1: f64,
    ctau1: f64,
    somg1: f64,
    comg1: f64,
    a1m1: f64,
    a2m1: f64,
    a3c: f64,
    b11: f64,
    b21: f64,
    b31: f64,
    a4: f64,
    b41: f64,
    c1a: [f64; SCRATCH_LEN],
    c1pa: [f64; SCRATCH_LEN],
    c2a: [f64; SCRATCH_LEN],
    c3a: [f64; ORDER],
    c4a: [f64; ORDER],
    caps: Caps,
}

/// Picks the value when the capability bits ask for it.
fn selected(bits: u32, flag: Caps, value: f64) -> Option<f64> {
    if bits & flag.bits() != 0 {
        Some(value)
    } else {
        None
    }
}

impl GeodesicLine {
    /// Starts a line through (`lat1`, `lon1`) with azimuth `azimuth1`.
    ///
    /// An empty `caps` selects the standard direct calculation.
    #[must_use]
    pub fn new(geodesic: &Geodesic, lat1: f64, lon1: f64, azimuth1: f64, caps: Caps) -> Self {
        let azimuth = normalize_angle(azimuth1);
        let (salp1, calp1) = sin_cos_deg(round_angle(azimuth));
        Self::init_line(geodesic, lat1, lon1, azimuth, salp1, calp1, caps)
    }

    /// Starts a line for the direct problem with reference distance `s12`.
    #[must_use]
    pub fn direct(
        geodesic: &Geodesic,
        lat1: f64,
        lon1: f64,
        azimuth1: f64,
        s12: f64,
        caps: Caps,
    ) -> Self {
        let mut line = Self::new(geodesic, lat1, lon1, azimuth1, caps);
        line.set_distance(s12);
        line
    }

    /// Starts a line for the general direct problem.
    #[must_use]
    pub fn general_direct(
        geodesic: &Geodesic,
        lat1: f64,
        lon1: f64,
        azimuth1: f64,
        flags: GenFlags,
        s12_a12: f64,
        caps: Caps,
    ) -> Self {
        let mut line = Self::new(geodesic, lat1, lon1, azimuth1, caps);
        line.set_span(flags, s12_a12);
        line
    }

    /// Starts a line through two points for the inverse problem.
    #[must_use]
    pub fn inverse(
        geodesic: &Geodesic,
        lat1: f64,
        lon1: f64,
        lat2: f64,
        lon2: f64,
        caps: Caps,
    ) -> Self {
        let raw = inverse_raw(geodesic, lat1, lon1, lat2, lon2);
        let base = if caps.is_empty() {
            Caps::DISTANCE_IN | Caps::LONGITUDE
        } else {
            caps
        };
        let mut caps = base;
        if caps.bits() & (OUT_ALL & Caps::DISTANCE_IN.bits()) != 0 {
            caps |= Caps::DISTANCE;
        }
        let mut line = Self::init_line(
            geodesic,
            lat1,
            lon1,
            atan2_deg(raw.salp1, raw.calp1),
            raw.salp1,
            raw.calp1,
            caps,
        );
        line.set_arc(raw.arc);
        line
    }

    /// Position at distance `s12` in metres along the line.
    ///
    /// Returns `None` when the line cannot take a distance.
    #[must_use]
    pub fn position(&self, s12: f64) -> Option<Direct> {
        if self.caps.bits() & DISTANCE_IN_BITS == 0 {
            return None;
        }
        let raw = self.position_raw(GenFlags::NONE, s12);
        Some(Direct {
            latitude: raw.latitude,
            longitude: raw.longitude,
            azimuth: raw.azimuth,
        })
    }

    /// General position at distance `s12_a12` in metres, or at an arc length
    /// in degrees with [`GenFlags::ARC_MODE`].
    #[must_use]
    pub fn gen_position(&self, flags: GenFlags, s12_a12: f64) -> LinePosition {
        let raw = self.position_raw(flags, s12_a12);
        let bits = self.caps.bits() & OUT_ALL;
        LinePosition {
            latitude: raw.latitude,
            longitude: selected(bits, Caps::LONGITUDE, raw.longitude),
            azimuth: raw.azimuth,
            distance: selected(bits, Caps::DISTANCE, raw.distance),
            reduced_length: selected(bits, Caps::REDUCED_LENGTH, raw.reduced_length),
            scale12: selected(bits, Caps::GEODESIC_SCALE, raw.scale12),
            scale21: selected(bits, Caps::GEODESIC_SCALE, raw.scale21),
            area: selected(bits, Caps::AREA, raw.area),
            arc: raw.arc,
        }
    }

    /// Moves the reference point to distance `s13` in metres.
    pub fn set_distance(&mut self, s13: f64) {
        self.ref_distance = s13;
        self.ref_arc = self.position_raw(GenFlags::NONE, self.ref_distance).arc;
    }

    /// Moves the reference point to a distance in metres, or to an arc
    /// length in degrees with [`GenFlags::ARC_MODE`].
    pub fn set_span(&mut self, flags: GenFlags, s13_a13: f64) {
        if flags.arc_mode() {
            self.set_arc(s13_a13);
        } else {
            self.set_distance(s13_a13);
        }
    }

    /// Returns the latitude of the start point, in degrees.
    #[must_use]
    pub const fn start_latitude(&self) -> f64 {
        self.lat1
    }

    /// Returns the longitude of the start point, in degrees.
    #[must_use]
    pub const fn start_longitude(&self) -> f64 {
        self.lon1
    }

    /// Returns the starting azimuth, in degrees.
    #[must_use]
    pub const fn start_azimuth(&self) -> f64 {
        self.azi1
    }

    /// Returns the arc length to the reference point, in degrees.
    #[must_use]
    pub const fn reference_arc(&self) -> f64 {
        self.ref_arc
    }

    /// Returns the distance to the reference point, in metres.
    #[must_use]
    pub const fn reference_distance(&self) -> f64 {
        self.ref_distance
    }

    /// Moves the reference point to arc length `a13` in degrees.
    fn set_arc(&mut self, a13: f64) {
        self.ref_arc = a13;
        self.ref_distance = f64::NAN;
        if self.caps.bits() & OUT_ALL & Caps::DISTANCE.bits() != 0 {
            self.ref_distance = self.position_raw(GenFlags::ARC_MODE, self.ref_arc).distance;
        }
    }

    /// Shared setup of every constructor.
    fn init_line(
        geodesic: &Geodesic,
        lat1: f64,
        lon1: f64,
        azimuth1: f64,
        salp1: f64,
        calp1: f64,
        caps: Caps,
    ) -> Self {
        let tiny = f64::MIN_POSITIVE.sqrt();
        let base = if caps.is_empty() {
            Caps::DISTANCE_IN | Caps::LONGITUDE
        } else {
            caps
        };
        let caps = (base | Caps::LATITUDE | Caps::AZIMUTH).with_unroll();
        let bits = caps.bits();
        let lat1 = fix_latitude(lat1);
        let (mut sbet1, mut cbet1) = sin_cos_deg(round_angle(lat1));
        sbet1 *= geodesic.f1;
        unit_vector(&mut sbet1, &mut cbet1);
        cbet1 = tiny.max(cbet1);
        let dn1 = (1.0 + geodesic.ep2 * (sbet1 * sbet1)).sqrt();

        let salp0 = salp1 * cbet1;
        let calp0 = hypot(calp1, salp1 * sbet1);
        let csig_comg = if sbet1 != 0.0 || calp1 != 0.0 {
            cbet1 * calp1
        } else {
            1.0
        };
        let ssig1 = sbet1;
        let somg1 = salp0 * sbet1;
        let (mut ssig1, mut csig1) = (ssig1, csig_comg);
        unit_vector(&mut ssig1, &mut csig1);

        let k2 = calp0 * calp0 * geodesic.ep2;
        let eps = k2 / (2.0 * (1.0 + (1.0 + k2).sqrt()) + k2);

        let mut a1m1 = 0.0;
        let mut b11 = 0.0;
        let mut stau1 = 0.0;
        let mut ctau1 = 0.0;
        let mut c1a = [0.0; SCRATCH_LEN];
        if bits & CAP_C1 != 0 {
            a1m1 = a1m1_factor(eps);
            c1_factors(eps, &mut c1a);
            b11 = series_sum(true, ssig1, csig1, &c1a[1..]);
            let sine = sin(b11);
            let cosine = cos(b11);
            stau1 = ssig1 * cosine + csig1 * sine;
            ctau1 = csig1 * cosine - ssig1 * sine;
        }

        let mut c1pa = [0.0; SCRATCH_LEN];
        if bits & CAP_C1P != 0 {
            c1p_factors(eps, &mut c1pa);
        }

        let mut a2m1 = 0.0;
        let mut b21 = 0.0;
        let mut c2a = [0.0; SCRATCH_LEN];
        if bits & CAP_C2 != 0 {
            a2m1 = a2m1_factor(eps);
            c2_factors(eps, &mut c2a);
            b21 = series_sum(true, ssig1, csig1, &c2a[1..]);
        }

        let mut a3c = 0.0;
        let mut b31 = 0.0;
        let mut c3a = [0.0; ORDER];
        if bits & CAP_C3 != 0 {
            c3_factors(geodesic, eps, &mut c3a);
            a3c = -geodesic.f * salp0 * a3_factor(geodesic, eps);
            b31 = series_sum(true, ssig1, csig1, &c3a[1..]);
        }

        let mut a4 = 0.0;
        let mut b41 = 0.0;
        let mut c4a = [0.0; ORDER];
        if bits & CAP_C4 != 0 {
            c4_factors(geodesic, eps, &mut c4a);
            a4 = geodesic.a * geodesic.a * calp0 * salp0 * geodesic.e2;
            b41 = series_sum(false, ssig1, csig1, &c4a);
        }

        Self {
            lat1,
            lon1,
            azi1: azimuth1,
            f: geodesic.f,
            salp1,
            calp1,
            ref_arc: f64::NAN,
            ref_distance: f64::NAN,
            b: geodesic.b,
            c2: geodesic.c2,
            f1: geodesic.f1,
            salp0,
            calp0,
            k2,
            ssig1,
            csig1,
            dn1,
            stau1,
            ctau1,
            somg1,
            comg1: csig_comg,
            a1m1,
            a2m1,
            a3c,
            b11,
            b21,
            b31,
            a4,
            b41,
            c1a,
            c1pa,
            c2a,
            c3a,
            c4a,
            caps,
        }
    }

    /// Raw position used by every public position method.
    pub(crate) fn position_raw(&self, flags: GenFlags, s12_a12: f64) -> FullPosition {
        let tiny = f64::MIN_POSITIVE.sqrt();
        let bits = self.caps.bits() & OUT_ALL;
        let arc_mode = flags.arc_mode();
        let mut out = FullPosition::zero();
        if !(arc_mode || self.caps.bits() & DISTANCE_IN_BITS != 0) {
            out.arc = f64::NAN;
            return out;
        }

        let mut sig12;
        let mut ssig12;
        let mut csig12;
        let mut b12 = 0.0;
        if arc_mode {
            sig12 = s12_a12 * DEGREE;
            (ssig12, csig12) = sin_cos_deg(s12_a12);
        } else {
            let tau12 = s12_a12 / (self.b * (1.0 + self.a1m1));
            let sine = sin(tau12);
            let cosine = cos(tau12);
            b12 = -series_sum(
                true,
                self.stau1 * cosine + self.ctau1 * sine,
                self.ctau1 * cosine - self.stau1 * sine,
                &self.c1pa[1..],
            );
            sig12 = tau12 - (b12 - self.b11);
            ssig12 = sin(sig12);
            csig12 = cos(sig12);
            if self.f.abs() > 0.01 {
                let near_sine = self.ssig1 * csig12 + self.csig1 * ssig12;
                let near_cosine = self.csig1 * csig12 - self.ssig1 * ssig12;
                b12 = series_sum(true, near_sine, near_cosine, &self.c1a[1..]);
                let error = (1.0 + self.a1m1) * (sig12 + (b12 - self.b11)) - s12_a12 / self.b;
                sig12 -= error / (1.0 + self.k2 * (near_sine * near_sine)).sqrt();
                ssig12 = sin(sig12);
                csig12 = cos(sig12);
            }
        }

        let ssig2 = self.ssig1 * csig12 + self.csig1 * ssig12;
        let mut csig2 = self.csig1 * csig12 - self.ssig1 * ssig12;
        let dn2 = (1.0 + self.k2 * (ssig2 * ssig2)).sqrt();
        let mut ab1 = 0.0;
        if bits
            & (Caps::DISTANCE.bits() | Caps::REDUCED_LENGTH.bits() | Caps::GEODESIC_SCALE.bits())
            != 0
        {
            if arc_mode || self.f.abs() > 0.01 {
                b12 = series_sum(true, ssig2, csig2, &self.c1a[1..]);
            }
            ab1 = (1.0 + self.a1m1) * (b12 - self.b11);
        }
        let sbet2 = self.calp0 * ssig2;
        let mut cbet2 = hypot(self.salp0, self.calp0 * csig2);
        if cbet2 == 0.0 {
            cbet2 = tiny;
            csig2 = tiny;
        }
        let salp2 = self.salp0;
        let calp2 = self.calp0 * csig2;

        if bits & Caps::DISTANCE.bits() != 0 {
            out.distance = if flags.arc_mode() {
                self.b * ((1.0 + self.a1m1) * sig12 + ab1)
            } else {
                s12_a12
            };
        }

        if bits & Caps::LONGITUDE.bits() != 0 {
            let east = 1.0f64.copysign(self.salp0);
            let somg2 = self.salp0 * ssig2;
            let comg2 = csig2;
            let omg12 = if flags.long_unroll() {
                east * (sig12 - (atan2(ssig2, csig2) - atan2(self.ssig1, self.csig1))
                    + (atan2(east * somg2, comg2) - atan2(east * self.somg1, self.comg1)))
            } else {
                atan2(
                    somg2 * self.comg1 - comg2 * self.somg1,
                    comg2 * self.comg1 + somg2 * self.somg1,
                )
            };
            let lam12 = omg12
                + self.a3c * (sig12 + (series_sum(true, ssig2, csig2, &self.c3a[1..]) - self.b31));
            let lon12 = lam12 / DEGREE;
            out.longitude = if flags.long_unroll() {
                self.lon1 + lon12
            } else {
                normalize_angle(normalize_angle(self.lon1) + normalize_angle(lon12))
            };
        }

        if bits & Caps::LATITUDE.bits() != 0 {
            out.latitude = atan2_deg(sbet2, self.f1 * cbet2);
        }

        if bits & Caps::AZIMUTH.bits() != 0 {
            out.azimuth = atan2_deg(salp2, calp2);
        }

        if bits & (Caps::REDUCED_LENGTH.bits() | Caps::GEODESIC_SCALE.bits()) != 0 {
            let b22 = series_sum(true, ssig2, csig2, &self.c2a[1..]);
            let ab2 = (1.0 + self.a2m1) * (b22 - self.b21);
            let j12 = (self.a1m1 - self.a2m1) * sig12 + (ab1 - ab2);
            if bits & Caps::REDUCED_LENGTH.bits() != 0 {
                out.reduced_length = self.b
                    * ((dn2 * (self.csig1 * ssig2) - self.dn1 * (self.ssig1 * csig2))
                        - self.csig1 * csig2 * j12);
            }
            if bits & Caps::GEODESIC_SCALE.bits() != 0 {
                let scaled =
                    self.k2 * (ssig2 - self.ssig1) * (ssig2 + self.ssig1) / (self.dn1 + dn2);
                out.scale12 = csig12 + (scaled * ssig2 - csig2 * j12) * self.ssig1 / self.dn1;
                out.scale21 = csig12 - (scaled * self.ssig1 - self.csig1 * j12) * ssig2 / dn2;
            }
        }

        if bits & Caps::AREA.bits() != 0 {
            let b42 = series_sum(false, ssig2, csig2, &self.c4a);
            let (salp12, calp12) = if self.calp0 == 0.0 || self.salp0 == 0.0 {
                (
                    salp2 * self.calp1 - calp2 * self.salp1,
                    calp2 * self.calp1 + salp2 * self.salp1,
                )
            } else {
                (
                    self.calp0
                        * self.salp0
                        * if csig12 <= 0.0 {
                            self.csig1 * (1.0 - csig12) + ssig12 * self.ssig1
                        } else {
                            ssig12 * (self.csig1 * ssig12 / (1.0 + csig12) + self.ssig1)
                        },
                    self.salp0 * self.salp0 + self.calp0 * self.calp0 * self.csig1 * csig2,
                )
            };
            out.area = self.c2 * atan2(salp12, calp12) + self.a4 * (b42 - self.b41);
        }

        out.arc = if flags.arc_mode() {
            s12_a12
        } else {
            sig12 / DEGREE
        };
        out
    }
}

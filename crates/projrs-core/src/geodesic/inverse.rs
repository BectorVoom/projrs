// Upstream: PROJ/src/geodesic.c
//! The inverse geodesic problem: Newton's method with a bisection fallback.

use super::series::{
    BetPoint, SinCos, SpherePoint, a3_factor, angle_diff, asteroid, c3_factors, c4_factors,
    fix_latitude, round_angle, series_sum, sin_cos_deg, sin_cos_deg_err, sphere_lengths,
    unit_vector,
};
use super::{Geodesic, ORDER};
use crate::float_math::{atan2, cos, sin};

/// Iteration cap of the Newton stage.
const MAX_ITER_A: u32 = 20;
/// Iteration cap of the bisection fallback.
const MAX_ITER_B: u32 = MAX_ITER_A + f64::MANTISSA_DIGITS + 10;

/// Starting guess for Newton's method: a negative arc length means the guess
/// needs refining, otherwise the short-line values are final.
pub(crate) struct StartGuess {
    /// Arc length, or `-1` when Newton's method must run.
    pub sig12: f64,
    /// Sine of the first azimuth.
    pub salp1: f64,
    /// Cosine of the first azimuth.
    pub calp1: f64,
    /// Sine of the second azimuth, valid only for short lines.
    pub salp2: f64,
    /// Cosine of the second azimuth, valid only for short lines.
    pub calp2: f64,
    /// Auxiliary-sphere scale, valid only for short lines.
    pub dnm: f64,
}

/// Width of one Newton step: the solved longitude, the endpoint geometry,
/// and the slope when asked for it.
pub(crate) struct LambdaHit {
    /// Value that vanishes at the solution.
    pub value: f64,
    /// Sine of the second azimuth.
    pub salp2: f64,
    /// Cosine of the second azimuth.
    pub calp2: f64,
    /// Arc length.
    pub sig12: f64,
    /// Sine of sigma at the first point.
    pub ssig1: f64,
    /// Cosine of sigma at the first point.
    pub csig1: f64,
    /// Sine of sigma at the second point.
    pub ssig2: f64,
    /// Cosine of sigma at the second point.
    pub csig2: f64,
    /// Third-flattening factor at the solution.
    pub eps: f64,
    /// Correction from the longitude series.
    pub domg12: f64,
    /// Slope of the value, valid only when asked for.
    pub dlam12: f64,
}

/// Every quantity of the inverse calculation on the ellipsoid.
pub(crate) struct InverseRaw {
    /// Arc length in degrees.
    pub arc: f64,
    /// Distance in metres.
    pub distance: f64,
    /// Reduced length in metres.
    pub reduced_length: f64,
    /// Scale of the second point.
    pub scale12: f64,
    /// Scale of the first point.
    pub scale21: f64,
    /// Area under the geodesic in square metres.
    pub area: f64,
    /// Sine of the first azimuth.
    pub salp1: f64,
    /// Cosine of the first azimuth.
    pub calp1: f64,
    /// Sine of the second azimuth.
    pub salp2: f64,
    /// Cosine of the second azimuth.
    pub calp2: f64,
}

/// Starting azimuths from the spherical guess, refined for antipodal cases.
pub(crate) fn inverse_start(
    geodesic: &Geodesic,
    first: &BetPoint,
    second: &BetPoint,
    lam12: f64,
    slam12: f64,
    clam12: f64,
) -> StartGuess {
    let tolerance1 = 200.0 * f64::EPSILON;
    let xthresh = 1000.0 * f64::EPSILON.sqrt();
    let mut salp1;
    let mut calp1;
    let mut salp2 = 0.0;
    let mut calp2 = 0.0;
    let mut dnm = 0.0;
    let mut sig12 = -1.0;
    let sbet12 = second.sine * first.cosine - second.cosine * first.sine;
    let cbet12 = second.cosine * first.cosine + second.sine * first.sine;
    let sbet12a = second.sine * first.cosine + second.cosine * first.sine;
    let shortline = cbet12 >= 0.0 && sbet12 < 0.5 && second.cosine * lam12 < 0.5;
    let (mut somg12, mut comg12);
    if shortline {
        let mut sbetm2 = (first.sine + second.sine) * (first.sine + second.sine);
        sbetm2 /= sbetm2 + (first.cosine + second.cosine) * (first.cosine + second.cosine);
        dnm = (1.0 + geodesic.ep2 * sbetm2).sqrt();
        let omg12 = lam12 / (geodesic.f1 * dnm);
        somg12 = sin(omg12);
        comg12 = cos(omg12);
    } else {
        somg12 = slam12;
        comg12 = clam12;
    }

    salp1 = second.cosine * somg12;
    calp1 = if comg12 >= 0.0 {
        sbet12 + second.cosine * first.sine * (somg12 * somg12) / (1.0 + comg12)
    } else {
        sbet12a - second.cosine * first.sine * (somg12 * somg12) / (1.0 - comg12)
    };

    let ssig12 = crate::float_math::hypot(salp1, calp1);
    let csig12 = first.sine * second.sine + first.cosine * second.cosine * comg12;

    if shortline && ssig12 < geodesic.etol2 {
        salp2 = first.cosine * somg12;
        calp2 = sbet12
            - first.cosine * second.sine * {
                if comg12 >= 0.0 {
                    somg12 * somg12 / (1.0 + comg12)
                } else {
                    1.0 - comg12
                }
            };
        unit_vector(&mut salp2, &mut calp2);
        sig12 = atan2(ssig12, csig12);
    } else if geodesic.n.abs() > 0.1
        || csig12 >= 0.0
        || ssig12 >= 6.0 * geodesic.n.abs() * std::f64::consts::PI * (first.cosine * first.cosine)
    {
        // Nothing to do, zeroth order spherical approximation is OK.
    } else {
        let lam12x = atan2(-slam12, -clam12);
        let (x, y, lamscale);
        if geodesic.f >= 0.0 {
            let k2 = first.sine * first.sine * geodesic.ep2;
            let eps = k2 / (2.0 * (1.0 + (1.0 + k2).sqrt()) + k2);
            lamscale = geodesic.f * first.cosine * a3_factor(geodesic, eps) * std::f64::consts::PI;
            let betscale = lamscale * first.cosine;
            x = lam12x / lamscale;
            y = sbet12a / betscale;
        } else {
            let cbet12a = second.cosine * first.cosine - second.sine * first.sine;
            let bet12a = atan2(sbet12a, cbet12a);
            let lens = sphere_lengths(
                geodesic,
                geodesic.n,
                std::f64::consts::PI + bet12a,
                &SpherePoint {
                    sine: first.sine,
                    cosine: -first.cosine,
                    scale: first.scale,
                    cbeta: first.cosine,
                },
                &SpherePoint {
                    sine: second.sine,
                    cosine: second.cosine,
                    scale: second.scale,
                    cbeta: second.cosine,
                },
                false,
            );
            x = -1.0
                + lens.reduced
                    / (first.cosine * second.cosine * lens.normal * std::f64::consts::PI);
            let betscale = if x < -0.01 {
                sbet12a / x
            } else {
                -geodesic.f * (first.cosine * first.cosine) * std::f64::consts::PI
            };
            lamscale = betscale / first.cosine;
            y = lam12x / lamscale;
        }

        if y > -tolerance1 && x > -1.0 - xthresh {
            if geodesic.f >= 0.0 {
                salp1 = (-x).min(1.0);
                calp1 = -(1.0 - salp1 * salp1).sqrt();
            } else {
                let floor: f64 = if x > -tolerance1 { 0.0 } else { -1.0 };
                calp1 = floor.max(x);
                salp1 = (1.0 - calp1 * calp1).sqrt();
            }
        } else {
            let k = asteroid(x, y);
            let omg12a = lamscale
                * if geodesic.f >= 0.0 {
                    -x * k / (1.0 + k)
                } else {
                    -y * (1.0 + k) / k
                };
            somg12 = sin(omg12a);
            comg12 = -cos(omg12a);
            salp1 = second.cosine * somg12;
            calp1 = sbet12a - second.cosine * first.sine * (somg12 * somg12) / (1.0 - comg12);
        }
    }
    if salp1 <= 0.0 {
        salp1 = 1.0;
        calp1 = 0.0;
    } else {
        unit_vector(&mut salp1, &mut calp1);
    }

    StartGuess {
        sig12,
        salp1,
        calp1,
        salp2,
        calp2,
        dnm,
    }
}

/// Longitude error and geometry for one azimuth guess.
pub(crate) fn lambda12(
    geodesic: &Geodesic,
    first: &BetPoint,
    second: &BetPoint,
    azimuth: &SinCos,
    wave: &SinCos,
    want_slope: bool,
) -> LambdaHit {
    let tiny = f64::MIN_POSITIVE.sqrt();
    let (salp1, mut calp1) = (azimuth.sine, azimuth.cosine);
    if first.sine == 0.0 && calp1 == 0.0 {
        calp1 = -tiny;
    }

    let salp0 = salp1 * first.cosine;
    let calp0 = crate::float_math::hypot(calp1, salp1 * first.sine);

    let mut ssig1 = first.sine;
    let somg1 = salp0 * first.sine;
    let mut csig1 = calp1 * first.cosine;
    let comg1 = calp1 * first.cosine;
    unit_vector(&mut ssig1, &mut csig1);

    let salp2 = if second.cosine != first.cosine {
        salp0 / second.cosine
    } else {
        salp1
    };
    let calp2 = if second.cosine != first.cosine || second.sine.abs() != -first.sine {
        ((calp1 * first.cosine) * (calp1 * first.cosine)
            + if first.cosine < -first.sine {
                (second.cosine - first.cosine) * (first.cosine + second.cosine)
            } else {
                (first.sine - second.sine) * (first.sine + second.sine)
            })
        .sqrt()
            / second.cosine
    } else {
        calp1.abs()
    };
    let mut ssig2 = second.sine;
    let somg2 = salp0 * second.sine;
    let mut csig2 = calp2 * second.cosine;
    let comg2 = calp2 * second.cosine;
    unit_vector(&mut ssig2, &mut csig2);

    let sig12 = atan2(
        (0.0f64.max(csig1 * ssig2 - ssig1 * csig2)) + 0.0,
        csig1 * csig2 + ssig1 * ssig2,
    );

    let somg12 = (0.0f64.max(comg1 * somg2 - somg1 * comg2)) + 0.0;
    let comg12 = comg1 * comg2 + somg1 * somg2;
    let eta = atan2(
        somg12 * wave.cosine - comg12 * wave.sine,
        comg12 * wave.cosine + somg12 * wave.sine,
    );
    let k2 = calp0 * calp0 * geodesic.ep2;
    let eps = k2 / (2.0 * (1.0 + (1.0 + k2).sqrt()) + k2);
    let mut c3 = [0.0; ORDER];
    c3_factors(geodesic, eps, &mut c3);
    let b312 = series_sum(true, ssig2, csig2, &c3[1..]) - series_sum(true, ssig1, csig1, &c3[1..]);
    let domg12 = -geodesic.f * a3_factor(geodesic, eps) * salp0 * (sig12 + b312);
    let value = eta + domg12;

    let mut dlam12 = 0.0;
    if want_slope {
        if calp2 == 0.0 {
            dlam12 = -2.0 * geodesic.f1 * first.scale / first.sine;
        } else {
            let lens = sphere_lengths(
                geodesic,
                eps,
                sig12,
                &SpherePoint {
                    sine: ssig1,
                    cosine: csig1,
                    scale: first.scale,
                    cbeta: first.cosine,
                },
                &SpherePoint {
                    sine: ssig2,
                    cosine: csig2,
                    scale: second.scale,
                    cbeta: second.cosine,
                },
                false,
            );
            dlam12 = lens.reduced * (geodesic.f1 / (calp2 * second.cosine));
        }
    }

    LambdaHit {
        value,
        salp2,
        calp2,
        sig12,
        ssig1,
        csig1,
        ssig2,
        csig2,
        eps,
        domg12,
        dlam12,
    }
}

/// Full inverse solution between two points in degrees.
// The -0.7071 guard below copies upstream's exact threshold; it is not meant
// as the square root of one half.
#[allow(clippy::approx_constant)]
pub(crate) fn inverse_raw(
    geodesic: &Geodesic,
    lat1: f64,
    lon1: f64,
    lat2: f64,
    lon2: f64,
) -> InverseRaw {
    let tol0 = f64::EPSILON;
    let tol2 = tol0.sqrt();
    let tolb = tol0;
    let tiny = f64::MIN_POSITIVE.sqrt();
    let degree = super::DEGREE;
    let pi = std::f64::consts::PI;

    let mut distance = 0.0;
    let mut reduced = 0.0;
    let mut scale12 = 0.0;
    let mut scale21 = 0.0;
    let area;
    let mut arc = 0.0;
    let mut salp1 = 0.0;
    let mut calp1 = 0.0;
    let mut salp2 = 0.0;
    let mut calp2 = 0.0;
    let mut omg12 = 0.0;
    let mut somg12 = 2.0;
    let mut comg12 = 0.0;
    let mut meridian;

    let (mut lon12, mut lon12s) = angle_diff(lon1, lon2);
    let lonsign = if lon12.is_sign_negative() { -1.0 } else { 1.0 };
    lon12 *= lonsign;
    lon12s *= lonsign;
    let lam12 = lon12 * degree;
    let (slam12, clam12) = sin_cos_deg_err(lon12, lon12s);
    lon12s = (180.0 - lon12) - lon12s;

    let mut lat1 = round_angle(fix_latitude(lat1));
    let mut lat2 = round_angle(fix_latitude(lat2));
    let swapp = if lat1.abs() < lat2.abs() || lat2.is_nan() {
        -1.0
    } else {
        1.0
    };
    let mut lonsign = lonsign;
    if swapp < 0.0 {
        lonsign *= -1.0;
        std::mem::swap(&mut lat1, &mut lat2);
    }
    let latsign = if lat1.is_sign_negative() { 1.0 } else { -1.0 };
    lat1 *= latsign;
    lat2 *= latsign;

    let (mut sbet1, mut cbet1) = sin_cos_deg(lat1);
    sbet1 *= geodesic.f1;
    unit_vector(&mut sbet1, &mut cbet1);
    cbet1 = tiny.max(cbet1);

    let (mut sbet2, mut cbet2) = sin_cos_deg(lat2);
    sbet2 *= geodesic.f1;
    unit_vector(&mut sbet2, &mut cbet2);
    cbet2 = tiny.max(cbet2);

    if cbet1 < -sbet1 {
        if cbet2 == cbet1 {
            sbet2 = sbet1.copysign(sbet2);
        }
    } else if sbet2.abs() == -sbet1 {
        cbet2 = cbet1;
    }

    let dn1 = (1.0 + geodesic.ep2 * (sbet1 * sbet1)).sqrt();
    let dn2 = (1.0 + geodesic.ep2 * (sbet2 * sbet2)).sqrt();

    meridian = lat1 == -QUARTER_TURN_MARK || slam12 == 0.0;

    if meridian {
        let ssig1 = sbet1;
        let csig1 = clam12 * cbet1;
        let ssig2 = sbet2;
        let csig2 = cbet2;
        calp1 = clam12;
        salp1 = slam12;
        calp2 = 1.0;
        salp2 = 0.0;

        let mut sig12 = atan2(
            (0.0f64.max(csig1 * ssig2 - ssig1 * csig2)) + 0.0,
            csig1 * csig2 + ssig1 * ssig2,
        );
        let lens = sphere_lengths(
            geodesic,
            geodesic.n,
            sig12,
            &SpherePoint {
                sine: ssig1,
                cosine: csig1,
                scale: dn1,
                cbeta: cbet1,
            },
            &SpherePoint {
                sine: ssig2,
                cosine: csig2,
                scale: dn2,
                cbeta: cbet2,
            },
            true,
        );
        let mut s12x = lens.distance;
        let mut m12x = lens.reduced;
        scale12 = lens.scale12;
        scale21 = lens.scale21;

        if sig12 < tol2 || m12x >= 0.0 {
            if sig12 < 3.0 * tiny || (sig12 < tol0 && (s12x < 0.0 || m12x < 0.0)) {
                sig12 = 0.0;
                m12x = 0.0;
                s12x = 0.0;
            }
            m12x *= geodesic.b;
            s12x *= geodesic.b;
            arc = sig12 / degree;
        } else {
            meridian = false;
        }
        if meridian {
            distance = 0.0 + s12x;
            reduced = 0.0 + m12x;
        }
    }

    if !meridian && sbet1 == 0.0 && (geodesic.f <= 0.0 || lon12s >= geodesic.f * 180.0) {
        calp1 = 0.0;
        salp1 = 1.0;
        calp2 = 0.0;
        salp2 = 1.0;
        let s12x = geodesic.a * lam12;
        let sig12 = lam12 / geodesic.f1;
        omg12 = sig12;
        let m12x = geodesic.b * sin(sig12);
        scale12 = cos(sig12);
        scale21 = scale12;
        arc = lon12 / geodesic.f1;
        distance = 0.0 + s12x;
        reduced = 0.0 + m12x;
    } else if !meridian {
        let first = BetPoint {
            sine: sbet1,
            cosine: cbet1,
            scale: dn1,
        };
        let second = BetPoint {
            sine: sbet2,
            cosine: cbet2,
            scale: dn2,
        };
        let start = inverse_start(geodesic, &first, &second, lam12, slam12, clam12);
        salp1 = start.salp1;
        calp1 = start.calp1;
        if start.sig12 >= 0.0 {
            salp2 = start.salp2;
            calp2 = start.calp2;
            let s12x = start.sig12 * geodesic.b * start.dnm;
            let m12x = start.dnm * start.dnm * geodesic.b * sin(start.sig12 / start.dnm);
            scale12 = cos(start.sig12 / start.dnm);
            scale21 = scale12;
            arc = start.sig12 / degree;
            omg12 = lam12 / (geodesic.f1 * start.dnm);
            distance = 0.0 + s12x;
            reduced = 0.0 + m12x;
        } else {
            let mut ssig1;
            let mut csig1;
            let mut ssig2;
            let mut csig2;
            let mut eps;
            let mut domg12;
            let mut salp1a = tiny;
            let mut calp1a = 1.0;
            let mut salp1b = tiny;
            let mut calp1b = -1.0;
            let mut tripn = false;
            let mut tripb = false;
            let mut numit: u32 = 0;
            loop {
                let hit = lambda12(
                    geodesic,
                    &first,
                    &second,
                    &SinCos {
                        sine: salp1,
                        cosine: calp1,
                    },
                    &SinCos {
                        sine: slam12,
                        cosine: clam12,
                    },
                    numit < MAX_ITER_A,
                );
                let value = hit.value;
                let slope = hit.dlam12;
                salp2 = hit.salp2;
                calp2 = hit.calp2;
                let sig12 = hit.sig12;
                ssig1 = hit.ssig1;
                csig1 = hit.csig1;
                ssig2 = hit.ssig2;
                csig2 = hit.csig2;
                eps = hit.eps;
                domg12 = hit.domg12;
                let unsettled = value.abs() >= (if tripn { 8.0 } else { 1.0 }) * tol0;
                if tripb || !unsettled || numit == MAX_ITER_B {
                    let lens = sphere_lengths(
                        geodesic,
                        eps,
                        sig12,
                        &SpherePoint {
                            sine: ssig1,
                            cosine: csig1,
                            scale: dn1,
                            cbeta: cbet1,
                        },
                        &SpherePoint {
                            sine: ssig2,
                            cosine: csig2,
                            scale: dn2,
                            cbeta: cbet2,
                        },
                        true,
                    );
                    let m12x = lens.reduced * geodesic.b;
                    let s12x = lens.distance * geodesic.b;
                    arc = sig12 / degree;
                    scale12 = lens.scale12;
                    scale21 = lens.scale21;
                    distance = 0.0 + s12x;
                    reduced = 0.0 + m12x;
                    let sdomg12 = sin(domg12);
                    let cdomg12 = cos(domg12);
                    somg12 = slam12 * cdomg12 - clam12 * sdomg12;
                    comg12 = clam12 * cdomg12 + slam12 * sdomg12;
                    break;
                }
                if value > 0.0 && (numit > MAX_ITER_A || calp1 / salp1 > calp1b / salp1b) {
                    salp1b = salp1;
                    calp1b = calp1;
                } else if value < 0.0 && (numit > MAX_ITER_A || calp1 / salp1 < calp1a / salp1a) {
                    salp1a = salp1;
                    calp1a = calp1;
                }
                if numit < MAX_ITER_A && slope > 0.0 {
                    let dalp1 = -value / slope;
                    if dalp1.abs() < pi {
                        let sdalp1 = sin(dalp1);
                        let cdalp1 = cos(dalp1);
                        let nsalp1 = salp1 * cdalp1 + calp1 * sdalp1;
                        if nsalp1 > 0.0 {
                            calp1 = calp1 * cdalp1 - salp1 * sdalp1;
                            salp1 = nsalp1;
                            unit_vector(&mut salp1, &mut calp1);
                            tripn = value.abs() <= 16.0 * tol0;
                            numit += 1;
                            continue;
                        }
                    }
                }
                salp1 = (salp1a + salp1b) / 2.0;
                calp1 = (calp1a + calp1b) / 2.0;
                unit_vector(&mut salp1, &mut calp1);
                tripn = false;
                tripb = (salp1a - salp1).abs() + (calp1a - calp1) < tolb
                    || (salp1 - salp1b).abs() + (calp1 - calp1b) < tolb;
                numit += 1;
            }
        }
    }

    {
        let salp0 = salp1 * cbet1;
        let calp0 = crate::float_math::hypot(calp1, salp1 * sbet1);
        let mut s12 = 0.0;
        if calp0 != 0.0 && salp0 != 0.0 {
            let (mut ssig1, mut csig1) = (sbet1, calp1 * cbet1);
            let (mut ssig2, mut csig2) = (sbet2, calp2 * cbet2);
            unit_vector(&mut ssig1, &mut csig1);
            unit_vector(&mut ssig2, &mut csig2);
            let k2 = calp0 * calp0 * geodesic.ep2;
            let eps = k2 / (2.0 * (1.0 + (1.0 + k2).sqrt()) + k2);
            let mut c4 = [0.0; ORDER];
            c4_factors(geodesic, eps, &mut c4);
            let b41 = series_sum(false, ssig1, csig1, &c4);
            let b42 = series_sum(false, ssig2, csig2, &c4);
            s12 = (geodesic.a * geodesic.a) * calp0 * salp0 * geodesic.e2 * (b42 - b41);
        }

        if !meridian && somg12 == 2.0 {
            somg12 = sin(omg12);
            comg12 = cos(omg12);
        }

        if !meridian && comg12 > -0.7071 && sbet2 - sbet1 < 1.75 {
            let domg12 = 1.0 + comg12;
            let dbet1 = 1.0 + cbet1;
            let dbet2 = 1.0 + cbet2;
            let alp12 = 2.0
                * atan2(
                    somg12 * (sbet1 * dbet2 + sbet2 * dbet1),
                    domg12 * (sbet1 * sbet2 + dbet1 * dbet2),
                );
            s12 += geodesic.c2 * alp12;
            s12 *= swapp * lonsign * latsign;
            s12 += 0.0;
        } else {
            let salp12 = salp2 * calp1 - calp2 * salp1;
            let calp12 = calp2 * calp1 + salp2 * salp1;
            let mut fixed_salp = salp12;
            let mut fixed_calp = calp12;
            if salp12 == 0.0 && calp12 < 0.0 {
                fixed_salp = tiny * calp1;
                fixed_calp = -1.0;
            }
            let alp12 = atan2(fixed_salp, fixed_calp);
            s12 += geodesic.c2 * alp12;
            s12 *= swapp * lonsign * latsign;
            s12 += 0.0;
        }
        area = s12;
    }

    if swapp < 0.0 {
        std::mem::swap(&mut salp1, &mut salp2);
        std::mem::swap(&mut calp1, &mut calp2);
        std::mem::swap(&mut scale12, &mut scale21);
    }

    salp1 *= swapp * lonsign;
    calp1 *= swapp * latsign;
    salp2 *= swapp * lonsign;
    calp2 *= swapp * latsign;

    InverseRaw {
        arc,
        distance,
        reduced_length: reduced,
        scale12,
        scale21,
        area,
        salp1,
        calp1,
        salp2,
        calp2,
    }
}

/// Quarter turn marker used in the meridian test.
const QUARTER_TURN_MARK: f64 = 90.0;

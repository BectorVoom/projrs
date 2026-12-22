// Upstream: PROJ/src/geodesic.c
//! Series expansions and auxiliary-sphere lengths of the geodesic solver.
//!
//! Angles stay in degrees here, matching upstream. Every sum keeps the order
//! of operations of the C code, including the error-free transforms.

use super::{Geodesic, ORDER, SCRATCH_LEN};
use crate::float_math::{atan2, cos, remainder, remquo, sin};

/// Quarter turn in degrees.
pub(crate) const QUARTER_TURN: f64 = 90.0;

/// Adds without losing the rounding error: `first + second` rounds to the
/// returned sum plus the returned error term.
pub(crate) fn sum_two(first: f64, second: f64) -> (f64, f64) {
    let sum = first + second;
    let up = sum - second;
    let other = sum - up;
    let up = up - first;
    let other = other - second;
    let error = if sum != 0.0 { 0.0 - (up + other) } else { sum };
    (sum, error)
}

/// Value of the polynomial with the given coefficients at `x`, in the same
/// Horner order as upstream.
pub(crate) fn poly_value(coeffs: &[f64], x: f64) -> f64 {
    let mut values = coeffs.iter();
    let mut result = values.next().copied().unwrap_or(0.0);
    for &next in values {
        result = result * x + next;
    }
    result
}

/// Value of the polynomial with `count` coefficients starting at `start`.
fn poly_offset(table: &[f64], start: usize, count: usize, x: f64) -> f64 {
    let mut result = entry(table, start);
    for index in 1..count {
        result = result * x + entry(table, start + index);
    }
    result
}

/// Reads one entry of a fixed coefficient table. Every index used below stays
/// in range, so a miss yields zero instead of failing.
fn entry(table: &[f64], index: usize) -> f64 {
    table.get(index).copied().unwrap_or(0.0)
}

/// Normalizes a sine and cosine pair to unit length.
pub(crate) fn unit_vector(sine: &mut f64, cosine: &mut f64) {
    let radius = crate::float_math::hypot(*sine, *cosine);
    *sine /= radius;
    *cosine /= radius;
}

/// Sine and cosine of one angle.
pub(crate) struct SinCos {
    /// Sine.
    pub sine: f64,
    /// Cosine.
    pub cosine: f64,
}

/// Reduced latitude and scale factor at one endpoint.
pub(crate) struct BetPoint {
    /// Sine of beta.
    pub sine: f64,
    /// Cosine of beta.
    pub cosine: f64,
    /// Scale factor `dn`.
    pub scale: f64,
}

/// Reduces an angle to [-180, 180] degrees.
pub(crate) fn normalize_angle(angle: f64) -> f64 {
    let reduced = remainder(angle, 360.0);
    if reduced.abs() == 180.0 {
        180.0f64.copysign(angle)
    } else {
        reduced
    }
}

/// Rejects latitudes past the poles with NaN.
pub(crate) fn fix_latitude(latitude: f64) -> f64 {
    if latitude.abs() > QUARTER_TURN {
        f64::NAN
    } else {
        latitude
    }
}

/// Difference of two angles in [-180, 180] degrees plus its error term.
pub(crate) fn angle_diff(first: f64, second: f64) -> (f64, f64) {
    let (mut result, mut error) = sum_two(remainder(-first, 360.0), remainder(second, 360.0));
    (result, error) = sum_two(remainder(result, 360.0), error);
    if result == 0.0 || result.abs() == 180.0 {
        result = result.copysign(if error == 0.0 { second - first } else { -error });
    }
    (result, error)
}

/// Rounds tiny angles toward zero so that nearby values compare equal.
pub(crate) fn round_angle(angle: f64) -> f64 {
    let z = 1.0 / 16.0;
    let near = angle.abs();
    let wide = z - near;
    let near = if wide > 0.0 { z - wide } else { near };
    near.copysign(angle)
}

/// Applies the quadrant bits of `quotient` to a sine and cosine pair.
fn apply_quadrant(quotient: i32, sine: &mut f64, cosine: &mut f64) {
    let (old_sine, old_cosine) = (*sine, *cosine);
    match (quotient as u32) & 3 {
        1 => {
            *sine = old_cosine;
            *cosine = -old_sine;
        }
        2 => {
            *sine = -old_sine;
            *cosine = -old_cosine;
        }
        3 => {
            *sine = -old_cosine;
            *cosine = old_sine;
        }
        _ => {}
    }
}

/// Sine and cosine of an angle in degrees, reduced exactly first.
pub(crate) fn sin_cos_deg(angle: f64) -> (f64, f64) {
    let (mut reduced, quotient) = remquo(angle, QUARTER_TURN);
    reduced *= super::DEGREE;
    let (mut sine, mut cosine) = (sin(reduced), cos(reduced));
    apply_quadrant(quotient, &mut sine, &mut cosine);
    cosine += 0.0;
    if sine == 0.0 {
        sine = sine.copysign(angle);
    }
    (sine, cosine)
}

/// Sine and cosine of `angle + error` in degrees, rounded before conversion.
pub(crate) fn sin_cos_deg_err(angle: f64, error: f64) -> (f64, f64) {
    let (reduced, quotient) = remquo(angle, QUARTER_TURN);
    let scaled = round_angle(reduced + error) * super::DEGREE;
    let (mut sine, mut cosine) = (sin(scaled), cos(scaled));
    apply_quadrant(quotient, &mut sine, &mut cosine);
    cosine += 0.0;
    if sine == 0.0 {
        sine = sine.copysign(angle);
    }
    (sine, cosine)
}

/// Arctangent of `y / x` in degrees, folded to the right quadrant first so
/// the library call sees an angle in [-45, 45] degrees.
pub(crate) fn atan2_deg(mut y: f64, mut x: f64) -> f64 {
    let mut quadrant = 0;
    if y.abs() > x.abs() {
        std::mem::swap(&mut x, &mut y);
        quadrant = 2;
    }
    if x.is_sign_negative() {
        x = -x;
        quadrant += 1;
    }
    let mut angle = atan2(y, x) / super::DEGREE;
    match quadrant {
        1 => {
            angle = 180.0f64.copysign(y) - angle;
        }
        2 => {
            angle = QUARTER_TURN - angle;
        }
        3 => {
            angle -= QUARTER_TURN;
        }
        _ => {}
    }
    angle
}

/// Clenshaw sum of a sine or cosine Fourier series with the given
/// coefficients, in exactly the evaluation order of upstream.
pub(crate) fn series_sum(sine_part: bool, sinx: f64, cosx: f64, coeffs: &[f64]) -> f64 {
    let count = coeffs.len();
    let ar = 2.0 * (cosx - sinx) * (cosx + sinx);
    let mut values = coeffs.iter().rev();
    let mut even = if (count & 1) == 1 {
        values.next().copied().unwrap_or(0.0)
    } else {
        0.0
    };
    let mut odd = 0.0;
    while let (Some(&first), Some(&second)) = (values.next(), values.next()) {
        odd = ar * even - odd + first;
        even = ar * odd - even + second;
    }
    if sine_part {
        2.0 * sinx * cosx * even
    } else {
        cosx * (even - odd)
    }
}

/// Scale factor `A1 - 1`: mean value of `(d/dsigma) I1 - 1`.
pub(crate) fn a1m1_factor(eps: f64) -> f64 {
    const COEFF: [f64; 5] = [1.0, 4.0, 64.0, 0.0, 256.0];
    let scaled = poly_value(&COEFF[..4], eps * eps) / COEFF[4];
    (scaled + eps) / (1.0 - eps)
}

/// Coefficients `C1[1..=6]` of the Fourier expansion of `B1`.
pub(crate) fn c1_factors(eps: f64, target: &mut [f64; SCRATCH_LEN]) {
    const COEFF: [f64; 18] = [
        -1.0, 6.0, -16.0, 32.0, //
        -9.0, 64.0, -128.0, 2048.0, //
        9.0, -16.0, 768.0, //
        3.0, -5.0, 512.0, //
        -7.0, 1280.0, //
        -7.0, 2048.0,
    ];
    let eps2 = eps * eps;
    let mut scale = eps;
    let mut offset = 0;
    for (index, slot) in target.iter_mut().enumerate().skip(1) {
        let order = (ORDER - index) / 2;
        *slot = scale * poly_offset(&COEFF, offset, order + 1, eps2)
            / entry(&COEFF, offset + order + 1);
        offset += order + 2;
        scale *= eps;
    }
}

/// Coefficients `C1p[1..=6]` of the Fourier expansion of `B1p`.
pub(crate) fn c1p_factors(eps: f64, target: &mut [f64; SCRATCH_LEN]) {
    const COEFF: [f64; 18] = [
        205.0, -432.0, 768.0, 1536.0, //
        4005.0, -4736.0, 3840.0, 12288.0, //
        -225.0, 116.0, 384.0, //
        -7173.0, 2695.0, 7680.0, //
        3467.0, 7680.0, //
        38081.0, 61440.0,
    ];
    let eps2 = eps * eps;
    let mut scale = eps;
    let mut offset = 0;
    for (index, slot) in target.iter_mut().enumerate().skip(1) {
        let order = (ORDER - index) / 2;
        *slot = scale * poly_offset(&COEFF, offset, order + 1, eps2)
            / entry(&COEFF, offset + order + 1);
        offset += order + 2;
        scale *= eps;
    }
}

/// Scale factor `A2 - 1`: mean value of `(d/dsigma) I2 - 1`.
pub(crate) fn a2m1_factor(eps: f64) -> f64 {
    const COEFF: [f64; 5] = [-11.0, -28.0, -192.0, 0.0, 256.0];
    let scaled = poly_value(&COEFF[..4], eps * eps) / COEFF[4];
    (scaled - eps) / (1.0 + eps)
}

/// Coefficients `C2[1..=6]` of the Fourier expansion of `B2`.
pub(crate) fn c2_factors(eps: f64, target: &mut [f64; SCRATCH_LEN]) {
    const COEFF: [f64; 18] = [
        1.0, 2.0, 16.0, 32.0, //
        35.0, 64.0, 384.0, 2048.0, //
        15.0, 80.0, 768.0, //
        7.0, 35.0, 512.0, //
        63.0, 1280.0, //
        77.0, 2048.0,
    ];
    let eps2 = eps * eps;
    let mut scale = eps;
    let mut offset = 0;
    for (index, slot) in target.iter_mut().enumerate().skip(1) {
        let order = (ORDER - index) / 2;
        *slot = scale * poly_offset(&COEFF, offset, order + 1, eps2)
            / entry(&COEFF, offset + order + 1);
        offset += order + 2;
        scale *= eps;
    }
}

/// Mean value of `(d/dsigma) I3`.
pub(crate) fn a3_factor(geodesic: &Geodesic, eps: f64) -> f64 {
    poly_value(&geodesic.a3x, eps)
}

/// Coefficients `C3[1..=5]` of the Fourier expansion of `B3`.
pub(crate) fn c3_factors(geodesic: &Geodesic, eps: f64, target: &mut [f64; ORDER]) {
    let mut scale = 1.0;
    let mut offset = 0;
    for (index, slot) in target.iter_mut().enumerate().skip(1) {
        let order = ORDER - index - 1;
        scale *= eps;
        *slot = scale * poly_offset(&geodesic.c3x, offset, order + 1, eps);
        offset += order + 1;
    }
}

/// Coefficients `C4[0..=5]` of the Fourier expansion of `I4`.
pub(crate) fn c4_factors(geodesic: &Geodesic, eps: f64, target: &mut [f64; ORDER]) {
    let mut scale = 1.0;
    let mut offset = 0;
    for (index, slot) in target.iter_mut().enumerate() {
        let order = ORDER - index - 1;
        *slot = scale * poly_offset(&geodesic.c4x, offset, order + 1, eps);
        offset += order + 1;
        scale *= eps;
    }
}

/// Fills the `A3` expansion coefficients of a solver.
pub(crate) fn a3_coeffs(geodesic: &mut Geodesic) {
    const COEFF: [f64; 18] = [
        -3.0, 128.0, //
        -2.0, -3.0, 64.0, //
        -1.0, -3.0, -1.0, 16.0, //
        3.0, -1.0, -2.0, 8.0, //
        1.0, -1.0, 2.0, //
        1.0, 1.0,
    ];
    let third = geodesic.n;
    let mut slots = geodesic.a3x.iter_mut();
    let mut offset = 0;
    for degree in (0..ORDER).rev() {
        let rest = ORDER - degree - 1;
        let order = rest.min(degree);
        let value =
            poly_offset(&COEFF, offset, order + 1, third) / entry(&COEFF, offset + order + 1);
        if let Some(slot) = slots.next() {
            *slot = value;
        }
        offset += order + 2;
    }
}

/// Fills the `C3` expansion coefficients of a solver.
pub(crate) fn c3_coeffs(geodesic: &mut Geodesic) {
    const COEFF: [f64; 45] = [
        3.0, 128.0, //
        2.0, 5.0, 128.0, //
        -1.0, 3.0, 3.0, 64.0, //
        -1.0, 0.0, 1.0, 8.0, //
        -1.0, 1.0, 4.0, //
        5.0, 256.0, //
        1.0, 3.0, 128.0, //
        -3.0, -2.0, 3.0, 64.0, //
        1.0, -3.0, 2.0, 32.0, //
        7.0, 512.0, //
        -10.0, 9.0, 384.0, //
        5.0, -9.0, 5.0, 192.0, //
        7.0, 512.0, //
        -14.0, 7.0, 512.0, //
        21.0, 2560.0,
    ];
    let third = geodesic.n;
    let mut slots = geodesic.c3x.iter_mut();
    let mut offset = 0;
    for low in 1..ORDER {
        for degree in (low..ORDER).rev() {
            let rest = ORDER - degree - 1;
            let order = rest.min(degree);
            let value =
                poly_offset(&COEFF, offset, order + 1, third) / entry(&COEFF, offset + order + 1);
            if let Some(slot) = slots.next() {
                *slot = value;
            }
            offset += order + 2;
        }
    }
}

/// Fills the `C4` expansion coefficients of a solver.
pub(crate) fn c4_coeffs(geodesic: &mut Geodesic) {
    const COEFF: [f64; 77] = [
        97.0, 15015.0, //
        1088.0, 156.0, 45045.0, //
        -224.0, -4784.0, 1573.0, 45045.0, //
        -10656.0, 14144.0, -4576.0, -858.0, 45045.0, //
        64.0, 624.0, -4576.0, 6864.0, -3003.0, 15015.0, //
        100.0, 208.0, 572.0, 3432.0, -12012.0, 30030.0, 45045.0, //
        1.0, 9009.0, //
        -2944.0, 468.0, 135135.0, //
        5792.0, 1040.0, -1287.0, 135135.0, //
        5952.0, -11648.0, 9152.0, -2574.0, 135135.0, //
        -64.0, -624.0, 4576.0, -6864.0, 3003.0, 135135.0, //
        8.0, 10725.0, //
        1856.0, -936.0, 225225.0, //
        -8448.0, 4992.0, -1144.0, 225225.0, //
        -1440.0, 4160.0, -4576.0, 1716.0, 225225.0, //
        -136.0, 63063.0, //
        1024.0, -208.0, 105105.0, //
        3584.0, -3328.0, 1144.0, 315315.0, //
        -128.0, 135135.0, //
        -2560.0, 832.0, 405405.0, //
        128.0, 99099.0,
    ];
    let third = geodesic.n;
    let mut slots = geodesic.c4x.iter_mut();
    let mut offset = 0;
    for low in 0..ORDER {
        for degree in (low..ORDER).rev() {
            let order = ORDER - degree - 1;
            let value =
                poly_offset(&COEFF, offset, order + 1, third) / entry(&COEFF, offset + order + 1);
            if let Some(slot) = slots.next() {
                *slot = value;
            }
            offset += order + 2;
        }
    }
}

/// One endpoint on the auxiliary sphere: sine and cosine of sigma, the scale
/// factor, and the cosine of beta.
pub(crate) struct SpherePoint {
    /// Sine of sigma.
    pub sine: f64,
    /// Cosine of sigma.
    pub cosine: f64,
    /// Scale factor `dn`.
    pub scale: f64,
    /// Cosine of beta.
    pub cbeta: f64,
}

/// Lengths on the auxiliary sphere: distance, reduced length, secular term,
/// and the two geodesic scales, all divided by the semi-minor axis.
pub(crate) struct SphereLengths {
    /// Distance over the semi-minor axis.
    pub distance: f64,
    /// Reduced length over the semi-minor axis.
    pub reduced: f64,
    /// Coefficient of the secular term.
    pub normal: f64,
    /// Scale of the second point.
    pub scale12: f64,
    /// Scale of the first point.
    pub scale21: f64,
}

/// Lengths of the arc from the first point to the second.
///
/// `need_distance` selects the series path upstream takes when the distance
/// itself is wanted; the reduced length always follows the same path.
pub(crate) fn sphere_lengths(
    geodesic: &Geodesic,
    eps: f64,
    sig12: f64,
    first: &SpherePoint,
    second: &SpherePoint,
    need_distance: bool,
) -> SphereLengths {
    let mut ca = [0.0; SCRATCH_LEN];
    let mut cb = [0.0; SCRATCH_LEN];
    let a1raw = a1m1_factor(eps);
    c1_factors(eps, &mut ca);
    let a2raw = a2m1_factor(eps);
    c2_factors(eps, &mut cb);
    let normal = a1raw - a2raw;
    let a1 = 1.0 + a1raw;
    let a2 = 1.0 + a2raw;
    let mut distance = 0.0;
    let j12 = if need_distance {
        let b1 = series_sum(true, second.sine, second.cosine, &ca[1..])
            - series_sum(true, first.sine, first.cosine, &ca[1..]);
        distance = a1 * (sig12 + b1);
        let b2 = series_sum(true, second.sine, second.cosine, &cb[1..])
            - series_sum(true, first.sine, first.cosine, &cb[1..]);
        normal * sig12 + (a1 * b1 - a2 * b2)
    } else {
        let saved = cb;
        for ((slot, &over), &under) in cb
            .iter_mut()
            .skip(1)
            .zip(ca.iter().skip(1))
            .zip(saved.iter().skip(1))
        {
            *slot = a1 * over - a2 * under;
        }
        normal * sig12
            + (series_sum(true, second.sine, second.cosine, &cb[1..])
                - series_sum(true, first.sine, first.cosine, &cb[1..]))
    };
    let reduced = second.scale * (first.cosine * second.sine)
        - first.scale * (first.sine * second.cosine)
        - first.cosine * second.cosine * j12;
    let csig12 = first.cosine * second.cosine + first.sine * second.sine;
    let scaled = geodesic.ep2 * (first.cbeta - second.cbeta) * (first.cbeta + second.cbeta)
        / (first.scale + second.scale);
    let scale12 = csig12 + (scaled * second.sine - second.cosine * j12) * first.sine / first.scale;
    let scale21 = csig12 - (scaled * first.sine - first.cosine * j12) * second.sine / second.scale;
    SphereLengths {
        distance,
        reduced,
        normal,
        scale12,
        scale21,
    }
}

/// Positive root of the astroid equation for antipodal starting guesses.
pub(crate) fn asteroid(x: f64, y: f64) -> f64 {
    let square_x = x * x;
    let square_y = y * y;
    let radius = (square_x + square_y - 1.0) / 6.0;
    if square_y == 0.0 && radius <= 0.0 {
        return 0.0;
    }
    let mixed = square_x * square_y / 4.0;
    let square_r = radius * radius;
    let cube_r = radius * square_r;
    let discriminant = mixed * (mixed + 2.0 * cube_r);
    let mut u = radius;
    if discriminant >= 0.0 {
        let mut triple = mixed + cube_r;
        triple += if triple < 0.0 {
            -discriminant.sqrt()
        } else {
            discriminant.sqrt()
        };
        let single = crate::float_math::cbrt(triple);
        u += single
            + if single != 0.0 {
                square_r / single
            } else {
                0.0
            };
    } else {
        let angle = atan2((-discriminant).sqrt(), -(mixed + cube_r));
        u += 2.0 * radius * cos(angle / 3.0);
    }
    let root = (u * u + square_y).sqrt();
    let shifted = if u < 0.0 {
        square_y / (root - u)
    } else {
        u + root
    };
    let half = (shifted - square_y) / (2.0 * root);
    shifted / ((shifted + half * half).sqrt() + half)
}

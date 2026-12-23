// Upstream: PROJ/src/zpoly1.cpp

//! Polynomials of complex numbers.

/// The real and the imaginary part.
pub(super) type Complex = (f64, f64);

/// `z * factor + term`, in upstream's order.
fn step((r, i): Complex, factor: Complex, term: Complex) -> Complex {
    (
        term.0 + r * factor.0 - i * factor.1,
        term.1 + r * factor.1 + i * factor.0,
    )
}

/// `z * factor`.
fn last_step((r, i): Complex, factor: Complex) -> Complex {
    (r * factor.0 - i * factor.1, r * factor.1 + i * factor.0)
}

/// The value of a polynomial (`pj_zpoly1`). The coefficients start with that of
/// `z`; there is no constant term.
pub(super) fn evaluate(z: Complex, coefficients: &[Complex]) -> Complex {
    let Some((&highest, rest)) = coefficients.split_last() else {
        return (0.0, 0.0);
    };
    let sum = rest
        .iter()
        .rev()
        .fold(highest, |sum, &term| step(z, sum, term));
    last_step(z, sum)
}

/// The value of a polynomial and of its derivative (`pj_zpolyd1`).
pub(super) fn evaluate_with_derivative(z: Complex, coefficients: &[Complex]) -> (Complex, Complex) {
    let Some((&highest, rest)) = coefficients.split_last() else {
        return ((0.0, 0.0), (0.0, 0.0));
    };
    let (mut value, mut derivative) = (highest, highest);
    for (index, &term) in rest.iter().rev().enumerate() {
        if index > 0 {
            derivative = step(z, derivative, value);
        }
        value = step(z, value, term);
    }
    derivative = step(z, derivative, value);
    (last_step(z, value), derivative)
}

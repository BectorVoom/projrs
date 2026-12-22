//! Correct rounding of the shared math helpers.

use projrs_core::float_math::hypot;

/// Checks the exact bits, since the point is correct rounding.
fn check_bits(x: f64, y: f64, bits: u64) {
    assert_eq!(hypot(x, y).to_bits(), bits);
    assert_eq!(hypot(y, x).to_bits(), bits);
    assert_eq!(hypot(-x, y).to_bits(), bits);
    assert_eq!(hypot(x, -y).to_bits(), bits);
}

#[test]
fn hypot_is_correctly_rounded() {
    check_bits(3.0, 4.0, 0x4014_0000_0000_0000);
    check_bits(1.5, -2.5, 0x4007_52e5_0db3_a3a2);
    check_bits(123_456.789, 987_654.321, 0x412e_6018_ecdd_4a49);
    check_bits(1e308, 1.0, 0x7fe1_ccf3_85eb_c8a0);
    // A case where the system library rounds differently than `libm`.
    check_bits(
        0.701_548_776_318_807,
        2.524_225_367_246_477_6,
        0x4004_f58e_f83f_19d2,
    );
    // Subnormals stay subnormal, without underflowing to zero.
    check_bits(1e-320, 1e-320, 0x0000_0000_0000_0b2e);
    check_bits(5e-324, 0.0, 0x0000_0000_0000_0001);
    // Large inputs stay finite instead of overflowing.
    check_bits(1e308, 1e308, 0x7fe9_2c80_954c_51f5);
    // Overflow still overflows instead of wrapping.
    assert_eq!(
        hypot(1.797_693_134_862_315_7e308, 1.797_693_134_862_315_7e308),
        f64::INFINITY
    );
}

#[test]
fn hypot_special_values_match_ieee() {
    assert_eq!(hypot(f64::INFINITY, f64::NAN), f64::INFINITY);
    assert!(hypot(f64::NAN, 1.0).is_nan());
    assert!(hypot(1.0, f64::NAN).is_nan());
    assert_eq!(hypot(0.0, -0.0).to_bits(), 0.0f64.to_bits());
}

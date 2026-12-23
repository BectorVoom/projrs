// Upstream: PROJ/src/projections/adams.cpp
use std::f64::consts::{FRAC_2_PI, FRAC_PI_2, FRAC_PI_4, PI};

use projrs_core::TransformError;
use projrs_core::float_math::{cos, sin, tan};
use projrs_core::latitude::{clamped_acos, clamped_asin};

use super::{Projection, newton, spherical_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::Setup;

const TOLERANCE: f64 = 1e-9;
/// `1 / √2`.
const RSQRT2: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// Constant and coefficients of the Chebyshev series of the elliptic integral.
const C0: f64 = 2.191_745_708_310_38;
const C: [f64; 7] = [
    -8.586_910_036_364_95e-7,
    2.026_921_156_536_89e-7,
    3.129_604_807_653_14e-5,
    5.303_947_399_210_63e-5,
    -0.001_280_464_468_061_3,
    -0.005_755_748_368_302_88,
    0.091_420_303_340_821_1,
];
/// `y` of the pole in the Guyou projection.
const GUYOU_POLE: f64 = 1.85407;
/// Twice the complete elliptic integral of the first kind with `m = 0.5`, the
/// shift between the hemispheres of the quincunx.
const SHIFT: f64 = 1.854_074_677_301_371_9 * 2.0;
/// Northing of the pole and easting of the date line of `adams_ws2`, for the
/// first guess of the inverse.
const WS2_MAX_Y: f64 = 2.621_813_47;
const WS2_MAX_X: f64 = 2.622_057_60;
/// Convergence of the inverses.
const INVERSE_TOLERANCE: f64 = 1e-10;

/// The arrangement of the Peirce quincuncial projection (`+shape`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PeirceShape {
    /// `square`
    Square,
    /// `diamond`
    #[default]
    Diamond,
    /// `nhemisphere`
    NorthernHemisphere,
    /// `shemisphere`
    SouthernHemisphere,
    /// `horizontal`, shifted by `+scrollx`, a part of the width.
    Horizontal {
        /// From -1 to 1.
        scroll: f64,
    },
    /// `vertical`, shifted by `+scrolly`, a part of the height.
    Vertical {
        /// From -1 to 1.
        scroll: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Guyou,
    PeirceQuincuncial(PeirceShape),
    Hemisphere,
    World1,
    World2,
}

/// The conformal projections of a sphere into squares: Guyou (`guyou`), Peirce
/// quincuncial (`peirce_q`), and Adams (`adams_hemi`, `adams_ws1`,
/// `adams_ws2`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adams(Mode);

/// The elliptic integral of the first kind with `k² = 0.5`.
fn elliptic_integral(phi: f64) -> f64 {
    let mut y = phi * FRAC_2_PI;
    y = 2.0 * y * y - 1.0;
    let y2 = 2.0 * y;
    let mut d1 = 0.0;
    let mut d2 = 0.0;
    for c in C {
        let temp = d1;
        d1 = y2 * d1 - d2 + c;
        d2 = temp;
    }
    phi * (y * d1 - d2 + 0.5 * C0)
}

/// `std::min` and `std::max` of C++, which differ from `f64::min` for NaN.
fn lesser(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

fn greater(a: f64, b: f64) -> f64 {
    if a < b { b } else { a }
}

/// The two angles of the square, and whether the results are negative.
struct Angles {
    a: f64,
    b: f64,
    sm: bool,
    sn: bool,
}

impl Adams {
    /// The Guyou projection.
    #[must_use]
    pub const fn guyou() -> Self {
        Self(Mode::Guyou)
    }

    /// The Peirce quincuncial projection. The scroll of a shape must be from -1
    /// to 1.
    ///
    /// # Errors
    /// Returns an error if the scroll is out of range.
    pub fn peirce_quincuncial(shape: PeirceShape) -> Result<Self, OperationError> {
        let (parameter, scroll) = match shape {
            PeirceShape::Horizontal { scroll } => ("scrollx", scroll),
            PeirceShape::Vertical { scroll } => ("scrolly", scroll),
            _ => ("", 0.0),
        };
        if scroll > 1.0 || scroll < -1.0 {
            return Err(OperationError::InvalidParameter {
                parameter,
                value: scroll,
                requirement: "must be between -1 and 1",
            });
        }
        Ok(Self(Mode::PeirceQuincuncial(shape)))
    }

    /// The Adams hemisphere in a square.
    #[must_use]
    pub const fn hemisphere() -> Self {
        Self(Mode::Hemisphere)
    }

    /// The Adams world in a square I.
    #[must_use]
    pub const fn world_1() -> Self {
        Self(Mode::World1)
    }

    /// The Adams world in a square II.
    #[must_use]
    pub const fn world_2() -> Self {
        Self(Mode::World2)
    }

    fn angles(&self, lam: f64, phi: f64) -> Result<Angles, TransformError> {
        Ok(match self.0 {
            Mode::Guyou => {
                let sl = sin(lam);
                let sp = sin(phi);
                let cp = cos(phi);
                Angles {
                    a: clamped_acos((cp * sl - sp) * RSQRT2)?,
                    b: clamped_acos((cp * sl + sp) * RSQRT2)?,
                    sm: lam < 0.0,
                    sn: phi < 0.0,
                }
            }
            Mode::PeirceQuincuncial(shape) => {
                if shape == PeirceShape::NorthernHemisphere && phi < -TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                if shape == PeirceShape::SouthernHemisphere && phi > -TOLERANCE {
                    return Err(TransformError::OutsideDomain);
                }
                let sl = sin(lam);
                let cl = cos(lam);
                let cp = cos(phi);
                Angles {
                    a: clamped_acos(cp * (sl + cl) * RSQRT2)?,
                    b: clamped_acos(cp * (sl - cl) * RSQRT2)?,
                    sm: sl < 0.0,
                    sn: cl > 0.0,
                }
            }
            Mode::Hemisphere => {
                let sp = sin(phi);
                if (lam.abs() - TOLERANCE) > FRAC_PI_2 {
                    return Err(TransformError::OutsideDomain);
                }
                let a = cos(phi) * sin(lam);
                Angles {
                    sm: (sp + a) < 0.0,
                    sn: (sp - a) < 0.0,
                    a: clamped_acos(a)?,
                    b: FRAC_PI_2 - phi,
                }
            }
            Mode::World1 => {
                let sp = tan(0.5 * phi);
                let b = cos(clamped_asin(sp)?) * sin(0.5 * lam);
                Angles {
                    a: clamped_acos((b - sp) * RSQRT2)?,
                    b: clamped_acos((b + sp) * RSQRT2)?,
                    sm: lam < 0.0,
                    sn: phi < 0.0,
                }
            }
            Mode::World2 => {
                let spp = tan(0.5 * phi);
                let a = cos(clamped_asin(spp)?) * sin(0.5 * lam);
                Angles {
                    sm: (spp + a) < 0.0,
                    sn: (spp - a) < 0.0,
                    b: clamped_acos(spp)?,
                    a: clamped_acos(a)?,
                }
            }
        })
    }

    /// Arranges the hemispheres of the quincunx.
    fn arrange(shape: PeirceShape, lam: f64, phi: f64, (mut x, mut y): (f64, f64)) -> (f64, f64) {
        // The southern hemisphere turns out into the triangles of the quincunx.
        if matches!(shape, PeirceShape::Square | PeirceShape::Diamond) && phi < 0.0 {
            if lam < (-0.75 * PI) {
                y = SHIFT - y;
            }
            if (-0.75 * PI..-0.25 * PI).contains(&lam) {
                x = -SHIFT - x;
            }
            if (-0.25 * PI..0.25 * PI).contains(&lam) {
                y = -SHIFT - y;
            }
            if (0.25 * PI..0.75 * PI).contains(&lam) {
                x = SHIFT - x;
            }
            if lam >= (0.75 * PI) {
                y = SHIFT - y;
            }
        }
        match shape {
            // Rotate by 45°.
            PeirceShape::Square => {
                let temp = x;
                x = RSQRT2 * (x - y);
                y = RSQRT2 * (temp + y);
            }
            PeirceShape::Horizontal { scroll } => {
                if phi < 0.0 {
                    x = SHIFT - x;
                }
                x -= SHIFT / 2.0;
                if scroll != 0.0 {
                    x = scrolled(x, scroll);
                }
            }
            PeirceShape::Vertical { scroll } => {
                if phi < 0.0 {
                    y = SHIFT - y;
                }
                y -= SHIFT / 2.0;
                if scroll != 0.0 {
                    y = scrolled(y, scroll);
                }
            }
            _ => {}
        }
        (x, y)
    }

    fn forward(&self, lam: f64, phi: f64) -> Result<(f64, f64), TransformError> {
        if self.0 == Mode::Guyou {
            if (lam.abs() - TOLERANCE) > FRAC_PI_2 {
                return Err(TransformError::OutsideDomain);
            }
            if (phi.abs() - FRAC_PI_2).abs() < TOLERANCE {
                let y = if phi < 0.0 { -GUYOU_POLE } else { GUYOU_POLE };
                return Ok((0.0, y));
            }
        }
        let Angles { a, b, sm, sn } = self.angles(lam, phi)?;
        let mut m = clamped_asin((1.0 + lesser(0.0, cos(a + b))).sqrt())?;
        if sm {
            m = -m;
        }
        let mut n = clamped_asin((1.0 - greater(0.0, cos(a - b))).abs().sqrt())?;
        if sn {
            n = -n;
        }
        let (mut x, mut y) = (elliptic_integral(m), elliptic_integral(n));
        if let Mode::PeirceQuincuncial(shape) = self.0 {
            (x, y) = Self::arrange(shape, lam, phi, (x, y));
        }
        if matches!(self.0, Mode::Hemisphere | Mode::World2) {
            let temp = x;
            x = RSQRT2 * (x - y);
            y = RSQRT2 * (temp + y);
        }
        Ok((x, y))
    }

    fn invert(&self, xy: (f64, f64), guess: (f64, f64)) -> Result<(f64, f64), TransformError> {
        let project = |lam, phi| self.forward(lam, phi);
        newton::invert(project, xy, guess, INVERSE_TOLERANCE)
    }

    fn invert_square(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        // Guesses that upstream found by trial.
        let mut phi = 0.0;
        let lam;
        if x == 0.0 && y < 0.0 {
            lam = -PI / 4.0;
            if y.abs() < 2.622_057_580_396 {
                phi = PI / 4.0;
            }
        } else if x > 0.0 && y.abs() < 1e-7 {
            lam = PI / 4.0;
        } else if x < 0.0 && y.abs() < 1e-7 {
            lam = -3.0 * PI / 4.0;
            phi = PI / 2.0 / 2.622_057_574_224 * x + PI / 2.0;
        } else if x.abs() < 1e-7 && y > 0.0 {
            lam = 3.0 * PI / 4.0;
        } else if x >= 0.0 && y <= 0.0 {
            lam = 0.0;
            if x == 0.0 && y == 0.0 {
                return Ok((lam, PI / 2.0));
            }
        } else if x >= 0.0 && y >= 0.0 {
            lam = PI / 2.0;
        } else if x <= 0.0 && y >= 0.0 {
            lam = if x.abs() < y.abs() {
                PI * 0.9
            } else {
                -PI * 0.9
            };
        } else {
            lam = -PI / 2.0;
        }
        self.invert((x, y), (lam, phi))
    }

    fn invert_diamond(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let mut phi = 0.0;
        let mut lam;
        if x >= 0.0 && y <= 0.0 {
            lam = PI / 4.0;
            if x > 0.0 && y == 0.0 {
                lam = PI / 2.0;
                phi = 0.0;
            } else if x == 0.0 && y == 0.0 {
                return Ok((0.0, PI / 2.0));
            } else if x == 0.0 && y < 0.0 {
                lam = 0.0;
                phi = PI / 4.0;
            }
        } else if x >= 0.0 && y >= 0.0 {
            lam = 3.0 * PI / 4.0;
        } else if x <= 0.0 && y >= 0.0 {
            lam = -3.0 * PI / 4.0;
        } else {
            lam = -PI / 4.0;
        }
        if x.abs() > 1.854_074_677_301_371_9 + 1e-3 || y.abs() > 1.854_074_677_301_371_9 + 1e-3 {
            phi = -FRAC_PI_4;
        }
        self.invert((x, y), (lam, phi))
    }
}

/// A coordinate shifted by a part of the whole size, wrapped around.
fn scrolled(value: f64, scroll: f64) -> f64 {
    let scale = 2.0;
    let threshold = SHIFT / 2.0;
    let mut value = value + (scroll * (threshold * 2.0 * scale));
    if value >= (threshold * scale) {
        value -= SHIFT * scale;
    } else if value < -(threshold * scale) {
        value += SHIFT * scale;
    }
    value
}

impl Projection for Adams {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        self.forward(longitude, latitude)
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        match self.0 {
            Mode::World2 => {
                let phi = greater(lesser(y / WS2_MAX_Y, 1.0), -1.0) * FRAC_PI_2;
                let lam = if phi.abs() >= FRAC_PI_2 {
                    0.0
                } else {
                    greater(lesser(x / WS2_MAX_X / cos(phi), 1.0), -1.0) * PI
                };
                self.invert((x, y), (lam, phi))
            }
            Mode::PeirceQuincuncial(PeirceShape::Square) => self.invert_square(x, y),
            Mode::PeirceQuincuncial(PeirceShape::Diamond) => self.invert_diamond(x, y),
            _ => Err(TransformError::NoInverse),
        }
    }

    fn has_inverse(&self) -> bool {
        matches!(
            self.0,
            Mode::World2 | Mode::PeirceQuincuncial(PeirceShape::Square | PeirceShape::Diamond)
        )
    }
}

fn setup(frame: &mut Frame, projection: Adams) -> Result<Setup, OperationError> {
    spherical_setup(frame, projection)
}

fn peirce_shape(parameters: &Parameters) -> Result<PeirceShape, OperationError> {
    Ok(match parameters.text("shape") {
        None | Some("diamond") => PeirceShape::Diamond,
        Some("square") => PeirceShape::Square,
        Some("nhemisphere") => PeirceShape::NorthernHemisphere,
        Some("shemisphere") => PeirceShape::SouthernHemisphere,
        Some("horizontal") => PeirceShape::Horizontal {
            scroll: parameters.number("scrollx").unwrap_or(0.0),
        },
        Some("vertical") => PeirceShape::Vertical {
            scroll: parameters.number("scrolly").unwrap_or(0.0),
        },
        Some(text) => return Err(invalid_text("shape", text)),
    })
}

pub(super) fn create_guyou(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(frame, Adams::guyou())
}

pub(super) fn create_peirce_q(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    let shape = peirce_shape(parameters)?;
    setup(frame, Adams::peirce_quincuncial(shape)?)
}

pub(super) fn create_hemi(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(frame, Adams::hemisphere())
}

pub(super) fn create_ws1(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(frame, Adams::world_1())
}

pub(super) fn create_ws2(_: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    setup(frame, Adams::world_2())
}

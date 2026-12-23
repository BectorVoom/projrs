// Upstream: PROJ/src/transformations/helmert.cpp
// Upstream: PROJ/src/datum_set.cpp

//! Shifts, rotations, and scalings: Helmert and Molodensky-Badekas.

use projrs_core::device_program::{HelmertForm, OpCode, Program};
use projrs_core::float_math::{cos, sin};
use projrs_core::sexagesimal::leading_number;
use projrs_core::{Coord, DEG_TO_RAD, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::{Kernel, NoProgram, Setup, Units};

const ARCSEC_TO_RAD: f64 = DEG_TO_RAD / 3600.0;

/// The factor that upstream uses for the rotations of `towgs84`.
#[allow(clippy::excessive_precision)]
const SEC_TO_RAD: f64 = 4.848_136_811_095_359_935_899_141_023_57e-6;

/// Which rotation the angles describe.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RotationConvention {
    /// The angles rotate the point (`position_vector`).
    PositionVector,
    /// The angles rotate the axes (`coordinate_frame`).
    CoordinateFrame,
}

/// The seven values of a shift, or their changes per year.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SevenParameters {
    /// Shift of the axes in metres.
    pub translation: [f64; 3],
    /// Rotations about the axes in radians.
    pub rotation: [f64; 3],
    /// Change of scale in parts per million.
    pub scale: f64,
}

/// The values at one time.
#[derive(Clone, Copy, Debug, PartialEq)]
struct State {
    shift: SevenParameters,
    /// Rotation of the 2D form in radians.
    theta: f64,
    matrix: [[f64; 3]; 3],
}

/// Values that change with time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rates {
    shift: SevenParameters,
    theta: f64,
    epoch: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// Three dimensions, with a reference point for Molodensky-Badekas.
    Space { reference: [f64; 3] },
    /// Two dimensions (`theta`). The shift of `x` and `y` does not change with
    /// time.
    Plane { translation: [f64; 2] },
}

/// A Helmert transformation (`helmert`, `molobadekas`).
///
/// With rates, the values are those at the time of each point; a point without
/// a time (`t = ∞`) takes the values at the reference epoch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helmert {
    /// Values at the reference epoch. With a reference point, the translation
    /// includes it.
    base: SevenParameters,
    theta: f64,
    rates: Rates,
    /// The values at time 0 of `t - epoch`.
    at_epoch: State,
    form: Form,
    is_exact: bool,
    convention: RotationConvention,
    /// Only a translation: no rotation, now or later.
    has_rotation: bool,
}

impl Helmert {
    /// Creates a shift of geocentric coordinates.
    #[must_use]
    pub fn new(values: SevenParameters, convention: RotationConvention) -> Self {
        let form = Form::Space {
            reference: [0.0; 3],
        };
        Self::with_form(values, 0.0, form, convention)
    }

    /// Creates a Molodensky-Badekas transformation, which rotates and scales
    /// about a reference point.
    #[must_use]
    pub fn molodensky_badekas(
        values: SevenParameters,
        reference: [f64; 3],
        convention: RotationConvention,
    ) -> Self {
        let mut values = values;
        for (translation, point) in values.translation.iter_mut().zip(reference) {
            *translation += point;
        }
        let mut helmert = Self::with_form(values, 0.0, Form::Space { reference }, convention);
        // There is no shortcut for a plain translation.
        helmert.has_rotation = true;
        helmert
    }

    /// Creates a 2D shift of the plane: a rotation by `theta` radians, a scale
    /// factor, and a translation in metres.
    #[must_use]
    pub fn in_plane(translation: [f64; 2], theta: f64, scale: f64) -> Self {
        let values = SevenParameters {
            scale,
            ..SevenParameters::default()
        };
        let form = Form::Plane { translation };
        Self::with_form(values, theta, form, RotationConvention::CoordinateFrame)
    }

    fn with_form(
        base: SevenParameters,
        theta: f64,
        form: Form,
        convention: RotationConvention,
    ) -> Self {
        let has_rotation = base.rotation != [0.0; 3];
        let mut helmert = Self {
            base,
            theta,
            rates: Rates::default(),
            at_epoch: State {
                shift: base,
                theta,
                matrix: [[0.0; 3]; 3],
            },
            form,
            is_exact: false,
            convention,
            has_rotation,
        };
        helmert.at_epoch = helmert.state(0.0);
        helmert
    }

    /// Uses the exact rotation matrix, not the one for small angles.
    #[must_use]
    pub fn exact(mut self) -> Self {
        self.is_exact = true;
        self.at_epoch = self.state(0.0);
        self
    }

    /// Lets the values change: `rates` and `theta_rate` are changes per year
    /// from the reference `epoch`. The convention stays.
    #[must_use]
    pub fn with_rates(mut self, rates: SevenParameters, theta_rate: f64, epoch: f64) -> Self {
        if rates.rotation != [0.0; 3] {
            self.has_rotation = true;
        }
        self.rates = Rates {
            shift: rates,
            theta: theta_rate,
            epoch,
        };
        self.at_epoch = self.state(0.0);
        self
    }

    /// The values `years` after the reference epoch.
    fn state(&self, years: f64) -> State {
        let (base, rates) = (&self.base, &self.rates.shift);
        let change = |value: [f64; 3], rate: [f64; 3]| {
            let [x, y, z] = value;
            let [dx, dy, dz] = rate;
            [x + dx * years, y + dy * years, z + dz * years]
        };
        let shift = SevenParameters {
            translation: change(base.translation, rates.translation),
            rotation: change(base.rotation, rates.rotation),
            scale: base.scale + rates.scale * years,
        };
        State {
            shift,
            theta: self.theta + self.rates.theta * years,
            matrix: self.matrix(shift.rotation),
        }
    }

    fn matrix(&self, [f, t, p]: [f64; 3]) -> [[f64; 3]; 3] {
        // For the coordinate frame convention.
        let matrix = if self.is_exact {
            let cf = cos(f);
            let sf = sin(f);
            let ct = cos(t);
            let st = sin(t);
            let cp = cos(p);
            let sp = sin(p);
            [
                [ct * cp, cf * sp + sf * st * cp, sf * sp - cf * st * cp],
                [-ct * sp, cf * cp - sf * st * sp, sf * cp + cf * st * sp],
                [st, -sf * ct, cf * ct],
            ]
        } else {
            [[1.0, p, -t], [-p, 1.0, f], [t, -f, 1.0]]
        };
        match self.convention {
            RotationConvention::CoordinateFrame => matrix,
            RotationConvention::PositionVector => {
                let [[a, b, c], [d, e, f], [g, h, i]] = matrix;
                [[a, d, g], [b, e, h], [c, f, i]]
            }
        }
    }

    fn state_at(&self, time: f64) -> State {
        if self.rates == Rates::default() || time == f64::INFINITY {
            return self.at_epoch;
        }
        let years = time - self.rates.epoch;
        if years == 0.0 {
            self.at_epoch
        } else {
            self.state(years)
        }
    }

    fn is_translation(&self, state: &State) -> bool {
        !self.has_rotation && state.shift.scale == 0.0
    }
}

impl Kernel for Helmert {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let state = self.state_at(coord.t);
        let [tx, ty, tz] = state.shift.translation;
        let reference = match self.form {
            Form::Plane {
                translation: [x0, y0],
            } => {
                let cr = cos(state.theta) * state.shift.scale;
                let sr = sin(state.theta) * state.shift.scale;
                let (x, y) = (coord.x, coord.y);
                return Ok(Coord {
                    x: cr * x + sr * y + x0,
                    y: -sr * x + cr * y + y0,
                    ..coord
                });
            }
            Form::Space { reference } => reference,
        };
        if self.is_translation(&state) {
            return Ok(Coord {
                x: coord.x + tx,
                y: coord.y + ty,
                z: coord.z + tz,
                t: coord.t,
            });
        }
        let scale = 1.0 + state.shift.scale * 1e-6;
        let [px, py, pz] = reference;
        let (x, y, z) = (coord.x - px, coord.y - py, coord.z - pz);
        let [[r00, r01, r02], [r10, r11, r12], [r20, r21, r22]] = state.matrix;
        let mut result = Coord {
            x: scale * (r00 * x + r01 * y + r02 * z),
            y: scale * (r10 * x + r11 * y + r12 * z),
            z: scale * (r20 * x + r21 * y + r22 * z),
            t: coord.t,
        };
        result.x += tx;
        result.y += ty;
        result.z += tz;
        Ok(result)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let state = self.state_at(coord.t);
        let [tx, ty, tz] = state.shift.translation;
        let reference = match self.form {
            Form::Plane {
                translation: [x0, y0],
            } => {
                let cr = cos(state.theta) / state.shift.scale;
                let sr = sin(state.theta) / state.shift.scale;
                let (x, y) = (coord.x - x0, coord.y - y0);
                return Ok(Coord {
                    x: x * cr - y * sr,
                    y: x * sr + y * cr,
                    ..coord
                });
            }
            Form::Space { reference } => reference,
        };
        if self.is_translation(&state) {
            return Ok(Coord {
                x: coord.x - tx,
                y: coord.y - ty,
                z: coord.z - tz,
                t: coord.t,
            });
        }
        let scale = 1.0 + state.shift.scale * 1e-6;
        let x = (coord.x - tx) / scale;
        let y = (coord.y - ty) / scale;
        let z = (coord.z - tz) / scale;
        // The transpose is the inverse rotation.
        let [[r00, r01, r02], [r10, r11, r12], [r20, r21, r22]] = state.matrix;
        let [px, py, pz] = reference;
        Ok(Coord {
            x: (r00 * x + r10 * y + r20 * z) + px,
            y: (r01 * x + r11 * y + r21 * z) + py,
            z: (r02 * x + r12 * y + r22 * z) + pz,
            t: coord.t,
        })
    }

    fn write_program(&self, is_forward: bool, program: &mut Program) -> Result<(), NoProgram> {
        let mut push = |form, parameters: &[f64]| {
            program.push(OpCode::Helmert { form, is_forward }, parameters);
        };
        let has_rates = self.rates != Rates::default();
        let state = &self.at_epoch;
        match self.form {
            Form::Plane {
                translation: [x0, y0],
            } if has_rates => push(
                HelmertForm::PlaneWithRates,
                &[
                    self.theta,
                    self.rates.theta,
                    self.base.scale,
                    self.rates.shift.scale,
                    self.rates.epoch,
                    x0,
                    y0,
                ],
            ),
            Form::Plane {
                translation: [x0, y0],
            } => {
                let (cos, sin) = (cos(state.theta), sin(state.theta));
                let scale = state.shift.scale;
                let (cr, sr) = if is_forward {
                    (cos * scale, sin * scale)
                } else {
                    (cos / scale, sin / scale)
                };
                push(HelmertForm::Plane, &[cr, sr, x0, y0]);
            }
            Form::Space { reference } if has_rates => {
                let (base, rates) = (&self.base, &self.rates.shift);
                let mut parameters = Vec::with_capacity(18);
                for values in [base, rates] {
                    parameters.extend_from_slice(&values.translation);
                    parameters.extend_from_slice(&values.rotation);
                    parameters.push(values.scale);
                }
                parameters.push(self.rates.epoch);
                parameters.extend_from_slice(&reference);
                let form = HelmertForm::SpaceWithRates {
                    is_exact: self.is_exact,
                    is_position_vector: self.convention == RotationConvention::PositionVector,
                    has_rotation: self.has_rotation,
                };
                push(form, &parameters);
            }
            Form::Space { .. } if self.is_translation(state) => {
                push(HelmertForm::Translation, &state.shift.translation);
            }
            Form::Space { reference } => {
                let mut parameters = Vec::with_capacity(16);
                parameters.push(1.0 + state.shift.scale * 1e-6);
                parameters.extend_from_slice(&state.shift.translation);
                parameters.extend_from_slice(&reference);
                parameters.extend_from_slice(state.matrix.as_flattened());
                push(HelmertForm::Space, &parameters);
            }
        }
        Ok(())
    }
}

/// Reads the parameters that both operations share: `x`, `y`, `z`, `rx`, `ry`,
/// and `rz`.
fn read_six(parameters: &Parameters) -> SevenParameters {
    let number = |key| parameters.number(key).unwrap_or(0.0);
    SevenParameters {
        translation: ["x", "y", "z"].map(number),
        rotation: ["rx", "ry", "rz"].map(|key| number(key) * ARCSEC_TO_RAD),
        scale: 0.0,
    }
}

/// Reads `convention`, which rotations require.
fn read_convention(parameters: &Parameters) -> Result<RotationConvention, OperationError> {
    let name = parameters
        .text("convention")
        .ok_or(OperationError::MissingParameter {
            parameter: "convention",
        })?;
    let convention = match name {
        "position_vector" => RotationConvention::PositionVector,
        "coordinate_frame" => RotationConvention::CoordinateFrame,
        _ => return Err(invalid_text("convention", name)),
    };
    // `towgs84` always meant position vector.
    if parameters.has("towgs84") && convention != RotationConvention::PositionVector {
        return Err(invalid_text("convention", name));
    }
    Ok(convention)
}

/// Replaces the values with those of `towgs84`, as upstream reads it for every
/// datum: the rotations and the scale count only if one of them is not 0, and
/// nothing counts if there are grids.
fn apply_towgs84(parameters: &Parameters, values: &mut SevenParameters) {
    let Some(text) = parameters.text("towgs84") else {
        return;
    };
    let mut numbers = [0.0; 7];
    if !parameters.has("nadgrids") {
        for (number, word) in numbers.iter_mut().zip(text.split(',')) {
            *number = leading_number(word).0;
        }
    }
    let [x, y, z, rx, ry, rz, scale] = numbers;
    values.translation = [x, y, z];
    values.rotation = [0.0; 3];
    values.scale = 0.0;
    if [rx, ry, rz, scale].iter().any(|value| *value != 0.0) {
        values.rotation = [rx * SEC_TO_RAD, ry * SEC_TO_RAD, rz * SEC_TO_RAD];
        // To a factor and back, which keeps upstream's rounding.
        let factor = (scale / 1_000_000.0) + 1.0;
        if factor != 0.0 {
            values.scale = (factor - 1.0) * 1e6;
        }
    }
}

pub(super) fn create(parameters: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    let number = |key| parameters.number(key).unwrap_or(0.0);
    let mut values = read_six(parameters);
    if let Some(text) = parameters.text("transpose") {
        return Err(invalid_text("transpose", text));
    }
    apply_towgs84(parameters, &mut values);
    let is_plane = parameters.has("theta");
    let mut theta = 0.0;
    if is_plane {
        theta = number("theta") * ARCSEC_TO_RAD;
        values.scale = 1.0;
    }
    if let Some(scale) = parameters.number("s") {
        if scale <= -1.0e6 || is_plane && scale == 0.0 {
            return Err(OperationError::InvalidParameter {
                parameter: "s",
                value: scale,
                requirement: "must be greater than -1000000, and not 0 with theta",
            });
        }
        values.scale = scale;
    }
    let rates = SevenParameters {
        translation: ["dx", "dy", "dz"].map(number),
        rotation: ["drx", "dry", "drz"].map(|key| number(key) * ARCSEC_TO_RAD),
        scale: number("ds"),
    };
    let theta_rate = number("dtheta") * ARCSEC_TO_RAD;
    let is_exact = parameters.flag("exact")?;
    let has_rotation = values.rotation != [0.0; 3] || rates.rotation != [0.0; 3];
    // Upstream reads the convention only if there is a rotation. Without one,
    // both conventions give the same results.
    let convention = if has_rotation {
        read_convention(parameters)?
    } else {
        RotationConvention::CoordinateFrame
    };
    let (mut helmert, units) = if is_plane {
        let [x, y, _] = values.translation;
        let helmert = Helmert::in_plane([x, y], theta, values.scale);
        (helmert, Units::Projected)
    } else {
        (Helmert::new(values, convention), Units::Cartesian)
    };
    if is_exact {
        helmert = helmert.exact();
    }
    let helmert = helmert.with_rates(rates, theta_rate, number("t_epoch"));
    Ok(Setup::new(helmert, units, units))
}

pub(super) fn create_molodensky_badekas(
    parameters: &Parameters,
    _: &mut Frame,
) -> Result<Setup, OperationError> {
    let mut values = read_six(parameters);
    values.scale = parameters.number("s").unwrap_or(0.0);
    let is_exact = parameters.flag("exact")?;
    let convention = read_convention(parameters)?;
    let reference = ["px", "py", "pz"].map(|key| parameters.number(key).unwrap_or(0.0));
    let mut helmert = Helmert::molodensky_badekas(values, reference, convention);
    if is_exact {
        helmert = helmert.exact();
    }
    Ok(Setup::new(helmert, Units::Cartesian, Units::Cartesian))
}

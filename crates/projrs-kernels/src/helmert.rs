// Upstream: PROJ/src/transformations/helmert.cpp
//! Shifts, rotations, and scalings, as in `projrs_ops::transformation`.

use cubecl::prelude::*;
use projrs_core::device_program::HelmertForm;

use crate::bits::is_positive_infinity;
use crate::point::{Point, moved, moved_in_space};
use crate::transcendental::sin_cos;

/// The rows of a rotation matrix.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct Matrix {
    r00: f64,
    r01: f64,
    r02: f64,
    r10: f64,
    r11: f64,
    r12: f64,
    r20: f64,
    r21: f64,
    r22: f64,
}

/// Runs one direction of a Helmert transformation.
#[cube]
pub fn run(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] form: HelmertForm,
    #[comptime] is_forward: bool,
) -> Point {
    match form {
        HelmertForm::Translation => translate(point, parameters, at, is_forward),
        HelmertForm::Space => space(point, parameters, at, is_forward),
        HelmertForm::SpaceWithRates { .. } => {
            space_with_rates(point, parameters, at, form, is_forward)
        }
        HelmertForm::Plane => {
            let cr = parameters[at];
            let sr = parameters[at + 1];
            let x0 = parameters[at + 2];
            let y0 = parameters[at + 3];
            plane(point, cr, sr, x0, y0, is_forward)
        }
        HelmertForm::PlaneWithRates => plane_with_rates(point, parameters, at, is_forward),
    }
}

#[cube]
fn translate(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] is_forward: bool,
) -> Point {
    let tx = parameters[at];
    let ty = parameters[at + 1];
    let tz = parameters[at + 2];
    if comptime!(is_forward) {
        moved_in_space(point, point.x + tx, point.y + ty, point.z + tz)
    } else {
        moved_in_space(point, point.x - tx, point.y - ty, point.z - tz)
    }
}

/// The general form in space.
#[cube]
fn rotate(
    point: Point,
    matrix: Matrix,
    scale: f64,
    tx: f64,
    ty: f64,
    tz: f64,
    px: f64,
    py: f64,
    pz: f64,
    #[comptime] is_forward: bool,
) -> Point {
    if comptime!(is_forward) {
        let x = point.x - px;
        let y = point.y - py;
        let z = point.z - pz;
        moved_in_space(
            point,
            fma(
                scale,
                fma(matrix.r02, z, fma(matrix.r00, x, matrix.r01 * y)),
                tx,
            ),
            fma(
                scale,
                fma(matrix.r12, z, fma(matrix.r10, x, matrix.r11 * y)),
                ty,
            ),
            fma(
                scale,
                fma(matrix.r22, z, fma(matrix.r20, x, matrix.r21 * y)),
                tz,
            ),
        )
    } else {
        let x = (point.x - tx) / scale;
        let y = (point.y - ty) / scale;
        let z = (point.z - tz) / scale;
        // The transpose is the inverse rotation.
        moved_in_space(
            point,
            fma(matrix.r20, z, fma(matrix.r00, x, matrix.r10 * y)) + px,
            fma(matrix.r21, z, fma(matrix.r01, x, matrix.r11 * y)) + py,
            fma(matrix.r22, z, fma(matrix.r02, x, matrix.r12 * y)) + pz,
        )
    }
}

#[cube]
fn space(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] is_forward: bool,
) -> Point {
    let matrix = Matrix {
        r00: parameters[at + 7],
        r01: parameters[at + 8],
        r02: parameters[at + 9],
        r10: parameters[at + 10],
        r11: parameters[at + 11],
        r12: parameters[at + 12],
        r20: parameters[at + 13],
        r21: parameters[at + 14],
        r22: parameters[at + 15],
    };
    rotate(
        point,
        matrix,
        parameters[at],
        parameters[at + 1],
        parameters[at + 2],
        parameters[at + 3],
        parameters[at + 4],
        parameters[at + 5],
        parameters[at + 6],
        is_forward,
    )
}

/// The rotation matrix of the angles.
#[cube]
fn rotation_matrix(f: f64, t: f64, p: f64, #[comptime] is_exact: bool) -> Matrix {
    // For the coordinate frame convention.
    if comptime!(is_exact) {
        let about_x = sin_cos(f);
        let about_y = sin_cos(t);
        let about_z = sin_cos(p);
        let cf = about_x.cos;
        let sf = about_x.sin;
        let ct = about_y.cos;
        let st = about_y.sin;
        let cp = about_z.cos;
        let sp = about_z.sin;
        Matrix {
            r00: ct * cp,
            r01: fma(cf, sp, sf * st * cp),
            r02: fma(sf, sp, -(cf * st * cp)),
            r10: -ct * sp,
            r11: fma(cf, cp, -(sf * st * sp)),
            r12: fma(sf, cp, cf * st * sp),
            r20: st,
            r21: -sf * ct,
            r22: cf * ct,
        }
    } else {
        Matrix {
            r00: 1.0f64,
            r01: p,
            r02: -t,
            r10: -p,
            r11: 1.0f64,
            r12: f,
            r20: t,
            r21: -f,
            r22: 1.0f64,
        }
    }
}

#[cube]
fn transpose(matrix: Matrix) -> Matrix {
    Matrix {
        r00: matrix.r00,
        r01: matrix.r10,
        r02: matrix.r20,
        r10: matrix.r01,
        r11: matrix.r11,
        r12: matrix.r21,
        r20: matrix.r02,
        r21: matrix.r12,
        r22: matrix.r22,
    }
}

/// The years from the reference epoch. A point without a time is at the epoch.
#[cube]
fn years_since(t: f64, epoch: f64) -> f64 {
    select(is_positive_infinity(t), 0.0f64, t - epoch)
}

#[cube]
fn space_with_rates(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] form: HelmertForm,
    #[comptime] is_forward: bool,
) -> Point {
    let is_exact = comptime!(matches!(
        form,
        HelmertForm::SpaceWithRates { is_exact: true, .. }
    ));
    let is_position_vector = comptime!(matches!(
        form,
        HelmertForm::SpaceWithRates {
            is_position_vector: true,
            ..
        }
    ));
    let has_rotation = comptime!(matches!(
        form,
        HelmertForm::SpaceWithRates {
            has_rotation: true,
            ..
        }
    ));
    let years = years_since(point.t, parameters[at + 14]);
    let tx = fma(parameters[at + 7], years, parameters[at]);
    let ty = fma(parameters[at + 8], years, parameters[at + 1]);
    let tz = fma(parameters[at + 9], years, parameters[at + 2]);
    let rx = fma(parameters[at + 10], years, parameters[at + 3]);
    let ry = fma(parameters[at + 11], years, parameters[at + 4]);
    let rz = fma(parameters[at + 12], years, parameters[at + 5]);
    let ppm = fma(parameters[at + 13], years, parameters[at + 6]);
    let frame = rotation_matrix(rx, ry, rz, is_exact);
    let matrix = if comptime!(is_position_vector) {
        transpose(frame)
    } else {
        frame
    };
    let general = rotate(
        point,
        matrix,
        fma(ppm, 1e-6f64, 1.0f64),
        tx,
        ty,
        tz,
        parameters[at + 15],
        parameters[at + 16],
        parameters[at + 17],
        is_forward,
    );
    if comptime!(has_rotation) {
        general
    } else {
        // With a rate of the scale, this depends on the time.
        let is_translation = ppm == 0.0f64;
        let shifted_x = if comptime!(is_forward) {
            point.x + tx
        } else {
            point.x - tx
        };
        let shifted_y = if comptime!(is_forward) {
            point.y + ty
        } else {
            point.y - ty
        };
        let shifted_z = if comptime!(is_forward) {
            point.z + tz
        } else {
            point.z - tz
        };
        moved_in_space(
            point,
            select(is_translation, shifted_x, general.x),
            select(is_translation, shifted_y, general.y),
            select(is_translation, shifted_z, general.z),
        )
    }
}

/// The 2D form. The factors are those of the direction.
#[cube]
fn plane(point: Point, cr: f64, sr: f64, x0: f64, y0: f64, #[comptime] is_forward: bool) -> Point {
    if comptime!(is_forward) {
        moved(
            point,
            fma(cr, point.x, sr * point.y) + x0,
            fma(cr, point.y, -sr * point.x) + y0,
        )
    } else {
        let x = point.x - x0;
        let y = point.y - y0;
        moved(point, fma(x, cr, -(y * sr)), fma(x, sr, y * cr))
    }
}

#[cube]
fn plane_with_rates(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] is_forward: bool,
) -> Point {
    let years = years_since(point.t, parameters[at + 4]);
    let theta = sin_cos(fma(parameters[at + 1], years, parameters[at]));
    let scale = fma(parameters[at + 3], years, parameters[at + 2]);
    let cr = if comptime!(is_forward) {
        theta.cos * scale
    } else {
        theta.cos / scale
    };
    let sr = if comptime!(is_forward) {
        theta.sin * scale
    } else {
        theta.sin / scale
    };
    plane(
        point,
        cr,
        sr,
        parameters[at + 5],
        parameters[at + 6],
        is_forward,
    )
}

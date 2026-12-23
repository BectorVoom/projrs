use cubecl::prelude::*;
use projrs_core::TransformError;
use projrs_core::device_program::OpCode;

use crate::bits::{infinity, is_nan, is_positive_infinity, nan};
use crate::plan::Shape;
use crate::point::{Point, failed_if, snapshot};
use crate::{conversion, grid, helmert, projection, status};

/// Runs one instruction for a point that is ready.
#[cube]
fn run_instruction(
    point: Point,
    parameters: &[f64],
    nodes: &[f32],
    #[comptime] code: OpCode,
    #[comptime] at: usize,
) -> Point {
    match code {
        OpCode::SetTime => conversion::set_time(point, parameters, at),
        OpCode::PassNan => pass_nan(point),
        OpCode::RequireFinite(error) => {
            let is_infinite = is_positive_infinity(point.x)
                || is_positive_infinity(point.y)
                || is_positive_infinity(point.z);
            failed_if(point, is_infinite, comptime!(status::code(error)))
        }
        OpCode::RequireFiniteX => failed_if(
            point,
            is_positive_infinity(point.x),
            comptime!(status::code(TransformError::OutsideDomain)),
        ),
        OpCode::CheckGeographic { keeps_range } => conversion::check_geographic(point, keeps_range),
        OpCode::NormalizeLongitude => conversion::normalize_longitude(point),
        OpCode::CenterLongitude => conversion::center_longitude(point, parameters, at),
        OpCode::ScaleLatitude => conversion::scale_latitude(point, parameters, at),
        OpCode::AddThenScale => conversion::add_then_scale(point, parameters, at),
        OpCode::ScaleThenAdd => conversion::scale_then_add(point, parameters, at),
        OpCode::ZeroInfiniteTime => conversion::zero_infinite_time(point),
        OpCode::SwapAxes(sources) => conversion::swap_axes(point, sources),
        OpCode::CartesianForward => conversion::cartesian_forward(point, parameters, at),
        OpCode::CartesianInverse => conversion::cartesian_inverse(point, parameters, at),
        OpCode::Helmert { form, is_forward } => {
            helmert::run(point, parameters, at, form, is_forward)
        }
        OpCode::Projection { kind, is_forward } => {
            projection::run(point, parameters, at, kind, is_forward)
        }
        OpCode::HorizontalShift {
            is_forward,
            has_limit,
        } => grid::horizontal(point, parameters, nodes, at, is_forward, has_limit),
        OpCode::VerticalShift {
            is_forward,
            has_limit,
        } => grid::vertical(point, parameters, nodes, at, is_forward, has_limit),
        // `run_program` does these itself, and nothing else is ever compiled.
        _ => point,
    }
}

#[cube]
fn pass_nan(point: Point) -> Point {
    let has_nan = is_nan(point.x) || is_nan(point.y) || is_nan(point.z) || is_nan(point.t);
    failed_if(point, has_nan, status::NAN_INPUT)
}

/// Transforms the points in place.
///
/// `coords` has four numbers per point, and `statuses` gets one number per point, as
/// [`status`] describes. A failed point gets infinite coordinates. `nodes` holds the
/// values of the grids, or one number if there are none.
#[cube(launch)]
pub fn run_program(
    coords: &mut [f64],
    statuses: &mut [u32],
    parameters: &[f64],
    nodes: &[f32],
    #[comptime] shape: Shape,
) {
    let index = ABSOLUTE_POS;
    if index < statuses.len() {
        let first = index * 4;
        let mut point = Point {
            x: coords[first],
            y: coords[first + 1],
            z: coords[first + 2],
            t: coords[first + 3],
            status: status::READY,
        };
        let mut slots = Array::<f64>::new(comptime!(shape.slots()));
        #[unroll]
        for step in 0..comptime!(shape.len()) {
            let code = comptime!(shape.code(step));
            match code {
                OpCode::Save { component, slot } => {
                    slots[comptime!(slot as usize)] = conversion::component(point, component);
                }
                OpCode::Load { component, slot } => {
                    point = conversion::with_component(
                        snapshot(point),
                        component,
                        slots[comptime!(slot as usize)],
                    );
                }
                _ => {
                    if point.status == status::READY {
                        point = run_instruction(
                            snapshot(point),
                            parameters,
                            nodes,
                            code,
                            comptime!(shape.offset(step)),
                        );
                    }
                }
            }
        }
        // The input had no NaN, so the kernel met a value that it cannot handle.
        let is_lost = is_nan(point.x) || is_nan(point.y) || is_nan(point.z) || is_nan(point.t);
        point = failed_if(snapshot(point), is_lost, status::NEEDS_CPU);
        let is_ready = point.status == status::READY;
        let other = select(point.status == status::NAN_INPUT, nan(), infinity());
        coords[first] = select(is_ready, point.x, other);
        coords[first + 1] = select(is_ready, point.y, other);
        coords[first + 2] = select(is_ready, point.z, other);
        coords[first + 3] = select(is_ready, point.t, other);
        statuses[index] = point.status;
    }
}

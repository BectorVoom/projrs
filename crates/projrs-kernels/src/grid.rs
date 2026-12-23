// Upstream: PROJ/src/grids.cpp
// Upstream: PROJ/src/transformations/hgridshift.cpp
// Upstream: PROJ/src/transformations/vgridshift.cpp

//! Shifts by grids, as in `projrs_grids::interpolation`.
//!
//! The grids are a [`GridTable`](projrs_core::device_program::GridTable): headers in
//! the parameters and values in the buffer of nodes.

use std::f64::consts::TAU;

use cubecl::prelude::*;
use projrs_core::TransformError;
use projrs_core::device_program::grid_header as header;

use crate::bits::{is_finite, is_nan, is_nan_f32, is_sign_negative, nan};
use crate::conversion::in_range;
use crate::point::{Point, failed_if, moved, moved_in_space};
use crate::status;

/// The inverse stops after this many steps.
const MAX_ITERATIONS: u32 = 10;

/// The inverse stops when a step is smaller, in radians.
const PRECISION: f64 = 1e-12;

/// `EDGE_TOLERANCE` of `projrs-grids`: how far a point may lie outside, in cells.
const EDGE_TOLERANCE: f64 = 1e-5;

/// The nodes with data must have more weight together, or the CPU decides. This is only
/// for cells where a node has no data.
const SMALLEST_WEIGHT: f64 = 1e-6;

/// No grid covers the point.
const NONE: u32 = u32::MAX;

/// The grids of one instruction.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct Grids {
    /// Where the first header starts in the parameters.
    headers: usize,
    count: u32,
    /// Where the values of the table start in the nodes.
    nodes: usize,
}

#[cube]
fn grids_of(parameters: &[f64], #[comptime] at: usize) -> Grids {
    Grids {
        headers: usize::cast_from(parameters[at]),
        count: u32::cast_from(parameters[at + 1]),
        nodes: usize::cast_from(parameters[at + 2]),
    }
}

/// Where the header of a grid starts.
#[cube]
fn header_of(grids: Grids, index: u32) -> usize {
    let offset = usize::cast_from(index) * comptime!(header::LENGTH);
    grids.headers + offset
}

/// `Extent::contains_point` with the tolerance of the grid, or the grid `null`.
#[cube]
fn covers(parameters: &[f64], grid: usize, x: f64, y: f64) -> bool {
    let west = parameters[grid + comptime!(header::WEST)];
    let east = parameters[grid + comptime!(header::EAST)];
    let tolerance = parameters[grid + comptime!(header::TOLERANCE)];
    let is_null = parameters[grid + comptime!(header::IS_NULL)] != 0.0f64;
    let is_full_circle = parameters[grid + comptime!(header::IS_FULL_CIRCLE)] != 0.0f64;
    let in_y = y + tolerance >= parameters[grid + comptime!(header::SOUTH)]
        && y - tolerance <= parameters[grid + comptime!(header::NORTH)];
    let turned = select(
        x + tolerance < west,
        x + TAU,
        select(x - tolerance > east, x - TAU, x),
    );
    let in_x = is_full_circle || (turned + tolerance >= west && turned - tolerance <= east);
    is_null || (in_y && in_x)
}

/// The finest grid of the first file that covers a point, or [`NONE`].
#[cube]
fn find(parameters: &[f64], grids: Grids, x: f64, y: f64) -> u32 {
    let mut found = NONE.runtime();
    let mut index = 0u32;
    let mut end = grids.count;
    while index < end {
        let grid = header_of(grids, index);
        let is_inside = covers(parameters, grid, x, y);
        let next = u32::cast_from(parameters[grid + comptime!(header::NEXT)]);
        // After a grid that covers the point, only those inside it can be finer.
        found = select(is_inside, index, found);
        end = select(is_inside, next, end);
        index = select(is_inside, index + 1u32, next);
    }
    found
}

/// The position of a point from the south-western corner of a grid.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct Place {
    x: f64,
    y: f64,
}

#[cube]
fn to_local(parameters: &[f64], grid: usize, tolerance: f64, x: f64, y: f64) -> Place {
    let west = parameters[grid + comptime!(header::WEST)];
    let span = parameters[grid + comptime!(header::EAST)] - west;
    let local = x - west;
    Place {
        x: select(
            local + tolerance < 0.0f64,
            local + TAU,
            select(local - tolerance > span, local - TAU, local),
        ),
        y: y - parameters[grid + comptime!(header::SOUTH)],
    }
}

/// The first node of a cell and the position in it.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct Cell {
    is_inside: bool,
    first: u32,
    fraction: f64,
}

/// A position just outside belongs to the outermost cell.
#[cube]
fn cell(position: f64, count: u32) -> Cell {
    let first = Floor::floor(position);
    let fraction = position - first;
    let last = f64::cast_from(count) - 1.0f64;
    let is_below = first < 0.0f64;
    let is_above = !is_below && first + 1.0f64 > last;
    let is_low_edge = is_below
        && first == -1.0f64
        && fraction > comptime!(1.0 - 10.0 * EDGE_TOLERANCE)
        && count > 1u32;
    let is_high_edge =
        is_above && first == last && fraction < comptime!(10.0 * EDGE_TOLERANCE) && count > 1u32;
    let is_between = !is_below && !is_above && first >= 0.0f64;
    let index = u32::cast_from(select(is_between, first, 0.0f64));
    let second_last = select(count > 1u32, count - 2u32, 0u32);
    Cell {
        is_inside: is_low_edge || is_high_edge || is_between,
        first: select(is_high_edge, second_last, index),
        fraction: select(is_between, fraction, select(is_high_edge, 1.0f64, 0.0f64)),
    }
}

/// The shift of a horizontal grid at a place, if it is inside.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct Sample {
    is_inside: bool,
    longitude: f64,
    latitude: f64,
}

/// Not for the grid `null`, which has no nodes.
#[cube]
fn sample(parameters: &[f64], nodes: &[f32], grids: Grids, index: u32, x: f64, y: f64) -> Sample {
    let grid = header_of(grids, index);
    let width = u32::cast_from(parameters[grid + comptime!(header::WIDTH)]);
    let height = u32::cast_from(parameters[grid + comptime!(header::HEIGHT)]);
    let column = cell(x / parameters[grid + comptime!(header::STEP_X)], width);
    let row = cell(y / parameters[grid + comptime!(header::STEP_Y)], height);
    let is_inside = column.is_inside && row.is_inside;
    // Indexes outside the grid are not used, but must be valid.
    let left = select(is_inside, column.first, 0u32);
    let bottom = select(is_inside, row.first, 0u32);
    let right = select(left + 1u32 < width, left + 1u32, left);
    let top = select(bottom + 1u32 < height, bottom + 1u32, bottom);
    let first = grids.nodes + usize::cast_from(parameters[grid + comptime!(header::FIRST_NODE)]);
    // A node has two values.
    let row_length = usize::cast_from(width) * 2;
    let lower_row = usize::cast_from(bottom) * row_length;
    let upper_row = usize::cast_from(top) * row_length;
    let left_value = usize::cast_from(left) * 2;
    let right_value = usize::cast_from(right) * 2;
    let n00 = first + lower_row + left_value;
    let n10 = first + lower_row + right_value;
    let n01 = first + upper_row + left_value;
    let n11 = first + upper_row + right_value;
    let x = column.fraction;
    let y = row.fraction;
    let other_x = 1.0f64 - x;
    let other_y = 1.0f64 - y;
    let m00 = other_x * other_y;
    let m10 = x * other_y;
    let m01 = other_x * y;
    let m11 = x * y;
    let longitude = fma(
        m11,
        f64::cast_from(nodes[n11]),
        fma(
            m01,
            f64::cast_from(nodes[n01]),
            fma(
                m00,
                f64::cast_from(nodes[n00]),
                m10 * f64::cast_from(nodes[n10]),
            ),
        ),
    );
    let latitude = fma(
        m11,
        f64::cast_from(nodes[n11 + 1]),
        fma(
            m01,
            f64::cast_from(nodes[n01 + 1]),
            fma(
                m00,
                f64::cast_from(nodes[n00 + 1]),
                m10 * f64::cast_from(nodes[n10 + 1]),
            ),
        ),
    );
    Sample {
        is_inside,
        longitude,
        latitude,
    }
}

/// Whether a shift applies to a point with this time (`TimeLimit::includes`).
#[cube]
fn applies(t: f64, event: f64) -> bool {
    // Of the times that are not finite, only -inf is before an event.
    let is_before_all = !is_finite(t) && !is_nan(t) && is_sign_negative(t);
    select(is_finite(t), t < event, is_before_all)
}

/// The new position, or what went wrong. A NaN in `x` leaves the point to the CPU.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct Shifted {
    x: f64,
    y: f64,
    is_outside: bool,
}

/// `GridList<Horizontal>::try_apply`.
#[cube]
fn apply_horizontal(
    point: Point,
    parameters: &[f64],
    nodes: &[f32],
    grids: Grids,
    #[comptime] is_forward: bool,
) -> Shifted {
    let mut out_x = point.x;
    let mut out_y = point.y;
    let mut is_outside = false;
    let first = find(parameters, grids, point.x, point.y);
    if first == NONE {
        is_outside = true;
    } else {
        let grid = header_of(grids, first);
        if parameters[grid + comptime!(header::IS_NULL)] == 0.0f64 {
            // Upstream keeps the tolerance of the first grid when it takes another one.
            let tolerance = parameters[grid + comptime!(header::TOLERANCE)];
            let target = to_local(parameters, grid, tolerance, point.x, point.y);
            let shift = sample(parameters, nodes, grids, first, target.x, target.y);
            if !shift.is_inside {
                is_outside = true;
            } else if !is_finite(shift.longitude) || !is_finite(shift.latitude) {
                out_x = nan();
            } else if comptime!(is_forward) {
                out_x = point.x + shift.longitude;
                out_y = point.y + shift.latitude;
            } else {
                let mut found = first;
                let mut target_x = target.x;
                let mut target_y = target.y;
                let mut guess_x = target.x - shift.longitude;
                let mut guess_y = target.y - shift.latitude;
                let mut left = MAX_ITERATIONS.runtime();
                let mut is_running = true;
                let mut is_lost = false;
                while is_running {
                    let shift = sample(parameters, nodes, grids, found, guess_x, guess_y);
                    let mut is_step = false;
                    let mut is_done = false;
                    if shift.is_inside {
                        if !is_finite(shift.longitude) || !is_finite(shift.latitude) {
                            is_lost = true;
                            is_running = false;
                        } else {
                            let error_x = guess_x + shift.longitude - target_x;
                            let error_y = guess_y + shift.latitude - target_y;
                            let next_x = guess_x - error_x;
                            let next_y = guess_y - error_y;
                            let squared = fma(error_x, error_x, error_y * error_y);
                            // The values are finite, so `squared` is no NaN.
                            is_done = squared <= comptime!(PRECISION * PRECISION);
                            guess_x = next_x;
                            guess_y = next_y;
                            is_step = true;
                        }
                    } else {
                        // The guess is outside this grid, but another one may cover it.
                        let current = header_of(grids, found);
                        let place_x = guess_x + parameters[current + comptime!(header::WEST)];
                        let place_y = guess_y + parameters[current + comptime!(header::SOUTH)];
                        let other = find(parameters, grids, place_x, place_y);
                        let mut is_other = false;
                        if other != NONE && other != found {
                            let next = header_of(grids, other);
                            is_other = parameters[next + comptime!(header::IS_NULL)] == 0.0f64;
                        }
                        if is_other {
                            let next = header_of(grids, other);
                            let next_x = place_x - parameters[next + comptime!(header::WEST)];
                            let next_y = place_y - parameters[next + comptime!(header::SOUTH)];
                            let next_target =
                                to_local(parameters, next, tolerance, point.x, point.y);
                            found = other;
                            guess_x = next_x;
                            guess_y = next_y;
                            target_x = next_target.x;
                            target_y = next_target.y;
                            is_step = true;
                        } else {
                            // At the edge of the grids, the first guess has to do.
                            is_running = false;
                        }
                    }
                    if is_step {
                        left -= 1u32;
                        // Also if the last step was small enough.
                        if left == 0u32 {
                            is_outside = true;
                        }
                        is_running = !is_done && left != 0u32;
                    }
                }
                let last = header_of(grids, found);
                let longitude = in_range(guess_x + parameters[last + comptime!(header::WEST)]);
                let latitude = guess_y + parameters[last + comptime!(header::SOUTH)];
                out_x = select(is_lost, nan(), longitude);
                out_y = latitude;
            }
        }
    }
    Shifted {
        x: out_x,
        y: out_y,
        is_outside,
    }
}

/// `hgridshift`: parameters are the grids and the time of the event.
#[cube]
#[allow(clippy::fn_params_excessive_bools)]
pub fn horizontal(
    point: Point,
    parameters: &[f64],
    nodes: &[f32],
    #[comptime] at: usize,
    #[comptime] is_forward: bool,
    #[comptime] has_limit: bool,
) -> Point {
    let mut is_shifted = true;
    if comptime!(has_limit) {
        is_shifted = applies(point.t, parameters[at + 3]);
    }
    let mut out_x = point.x;
    let mut out_y = point.y;
    let mut is_outside = false;
    if is_shifted {
        if is_finite(point.x) && is_finite(point.y) {
            let grids = grids_of(parameters, at);
            let shifted = apply_horizontal(point, parameters, nodes, grids, is_forward);
            out_x = shifted.x;
            out_y = shifted.y;
            is_outside = shifted.is_outside;
        } else {
            out_x = nan();
        }
    }
    failed_if(
        moved(point, out_x, out_y),
        is_outside,
        comptime!(status::code(TransformError::OutsideGrid)),
    )
}

/// The remainder of `x / width` in `[0, width)`, for the columns around the world.
#[cube]
fn wrap(x: f64, width: f64) -> f64 {
    let remainder = fma(-Floor::floor(x / width), width, x);
    let positive = select(remainder < 0.0f64, remainder + width, remainder);
    select(positive >= width, positive - width, positive)
}

/// A value of a vertical grid, times the factor.
#[derive(CubeType, Clone, Copy)]
#[expand(derive(Clone, Copy))]
struct Height {
    value: f64,
    is_outside: bool,
    has_no_value: bool,
}

/// `interpolate` of the vertical grids. Not for the grid `null`.
#[cube]
fn value_at(
    parameters: &[f64],
    nodes: &[f32],
    grids: Grids,
    index: u32,
    longitude: f64,
    latitude: f64,
    multiplier: f64,
) -> Height {
    let grid = header_of(grids, index);
    let west = parameters[grid + comptime!(header::WEST)];
    let east = parameters[grid + comptime!(header::EAST)];
    let per_step_x = parameters[grid + comptime!(header::PER_STEP_X)];
    let is_full_circle = parameters[grid + comptime!(header::IS_FULL_CIRCLE)] != 0.0f64;
    let columns = parameters[grid + comptime!(header::WIDTH)];
    let rows = parameters[grid + comptime!(header::HEIGHT)];
    let width = u32::cast_from(columns);
    let height = u32::cast_from(rows);
    let is_west = longitude < west;
    let plain = (longitude - west) * per_step_x;
    let wrapped = wrap(wrap(plain + columns, columns) + columns, columns);
    let turned = select(
        is_west,
        (longitude + TAU - west) * per_step_x,
        (longitude - TAU - west) * per_step_x,
    );
    let x = select(
        is_west || longitude > east,
        select(is_full_circle, wrapped, turned),
        plain,
    );
    let y = (latitude - parameters[grid + comptime!(header::SOUTH)])
        * parameters[grid + comptime!(header::PER_STEP_Y)];
    let first_x = Floor::floor(x);
    let first_y = Floor::floor(y);
    let is_inside = first_x >= 0.0f64 && first_x < columns && first_y >= 0.0f64 && first_y < rows;
    let x = x - first_x;
    let y = y - first_y;
    // Indexes outside the grid are not used, but must be valid.
    let column = u32::cast_from(select(is_inside, first_x, 0.0f64));
    let row = u32::cast_from(select(is_inside, first_y, 0.0f64));
    let next_column = select(
        column + 1u32 < width,
        column + 1u32,
        select(is_full_circle, 0u32, width - 1u32),
    );
    let next_row = select(row + 1u32 < height, row + 1u32, height - 1u32);
    let first = grids.nodes + usize::cast_from(parameters[grid + comptime!(header::FIRST_NODE)]);
    let lower_row = usize::cast_from(row) * usize::cast_from(width);
    let upper_row = usize::cast_from(next_row) * usize::cast_from(width);
    let lower = first + lower_row;
    let upper = first + upper_row;
    let n00 = nodes[lower + usize::cast_from(column)];
    let n10 = nodes[lower + usize::cast_from(next_column)];
    let n01 = nodes[upper + usize::cast_from(column)];
    let n11 = nodes[upper + usize::cast_from(next_column)];
    let both = x * y;
    let w00 = fma(x, y, 1.0f64 - x - y);
    let w10 = fma(-x, y, x);
    let w01 = fma(-x, y, y);
    let w11 = both;
    let has00 = !is_nan_f32(n00);
    let has10 = !is_nan_f32(n10);
    let has01 = !is_nan_f32(n01);
    let has11 = !is_nan_f32(n11);
    let value = select(has00, f64::cast_from(n00) * w00, 0.0f64);
    let value = select(has10, fma(f64::cast_from(n10), w10, value), value);
    let value = select(has01, fma(f64::cast_from(n01), w01, value), value);
    let value = select(has11, fma(f64::cast_from(n11), w11, value), value);
    let total = select(has00, w00, 0.0f64);
    let total = total + select(has10, w10, 0.0f64);
    let total = total + select(has01, w01, 0.0f64);
    let total = total + select(has11, w11, 0.0f64);
    let is_complete = has00 && has10 && has01 && has11;
    // Nodes with a weight of 0 are the only ones with data: the CPU gets a NaN. Rounding
    // can make a small number of the 0, and decides the value if the weight is small.
    let is_weightless = total < SMALLEST_WEIGHT;
    let divisor = select(is_weightless, 1.0f64, total);
    let partial = select(is_weightless, nan(), value / divisor);
    let value = select(is_complete, value, partial);
    Height {
        value: value * multiplier,
        is_outside: !is_inside,
        has_no_value: is_inside && !(has00 || has10 || has01 || has11),
    }
}

/// `vgridshift`: parameters are the grids, the time of the event, and the factor.
#[cube]
#[allow(clippy::fn_params_excessive_bools)]
pub fn vertical(
    point: Point,
    parameters: &[f64],
    nodes: &[f32],
    #[comptime] at: usize,
    #[comptime] is_forward: bool,
    #[comptime] has_limit: bool,
) -> Point {
    let mut is_shifted = true;
    if comptime!(has_limit) {
        is_shifted = applies(point.t, parameters[at + 3]);
    }
    let mut shift = 0.0f64;
    let mut is_outside = false;
    let mut has_no_value = false;
    if is_shifted {
        if is_finite(point.x) && is_finite(point.y) {
            let grids = grids_of(parameters, at);
            let found = find(parameters, grids, point.x, point.y);
            if found == NONE {
                is_outside = true;
            } else {
                let grid = header_of(grids, found);
                if parameters[grid + comptime!(header::IS_NULL)] == 0.0f64 {
                    let height = value_at(
                        parameters,
                        nodes,
                        grids,
                        found,
                        point.x,
                        point.y,
                        parameters[at + 4],
                    );
                    shift = height.value;
                    is_outside = height.is_outside;
                    has_no_value = height.has_no_value;
                }
            }
        } else {
            shift = nan();
        }
    }
    let z = if comptime!(is_forward) {
        point.z + shift
    } else {
        point.z - shift
    };
    let outside = failed_if(
        moved_in_space(point, point.x, point.y, z),
        is_outside,
        comptime!(status::code(TransformError::OutsideGrid)),
    );
    failed_if(
        outside,
        has_no_value,
        comptime!(status::code(TransformError::GridWithoutValue)),
    )
}

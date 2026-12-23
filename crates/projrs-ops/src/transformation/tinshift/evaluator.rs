// Upstream: PROJ/src/transformations/tinshift_json_impl.hpp
// Upstream: PROJ/src/transformations/tinshift_gpkg.cpp
// Upstream: PROJ/src/transformations/tinshift_iface.hpp

//! Finds the triangle for a point and interpolates in it.

use std::sync::OnceLock;

use projrs_core::{Coord, TransformError};

use super::file::{EPS, Fallback, Triangulation};
use super::quadtree::{QuadTree, Rect};
use crate::step::Kernel;

/// The corners of a triangle.
type Corners = [[f64; 2]; 3];

/// Moves points as the triangles around them move.
#[derive(Debug)]
pub(super) struct TinShift {
    file: Triangulation,
    source_index: OnceLock<QuadTree>,
    target_index: OnceLock<QuadTree>,
}

impl TinShift {
    pub(super) const fn new(file: Triangulation) -> Self {
        Self {
            file,
            source_index: OnceLock::new(),
            target_index: OnceLock::new(),
        }
    }

    fn apply(&self, coord: Coord, is_forward: bool) -> Result<Coord, TransformError> {
        let file = &self.file;
        let uses_target = file.components.is_horizontal && !is_forward;
        let (index, columns) = if uses_target {
            (&self.target_index, [2, 3])
        } else {
            (&self.source_index, [0, 1])
        };
        let index = index.get_or_init(|| build_index(file, columns));
        let (triangle, [lambda1, lambda2, lambda3]) =
            find_triangle(file, index, columns, coord.x, coord.y)
                .ok_or(TransformError::OutsideDomain)?;
        let interpolate = |column: usize| {
            let [v1, v2, v3] = triangle.map(|vertex| value(file, vertex, column));
            v1 * lambda1 + v2 * lambda2 + v3 * lambda3
        };
        let mut result = coord;
        if file.components.is_horizontal {
            let first = if is_forward { 2 } else { 0 };
            result.x = interpolate(first);
            result.y = interpolate(first + 1);
        }
        if file.components.is_vertical {
            let shift = interpolate(file.column_count - 1);
            result.z = if is_forward {
                coord.z + shift
            } else {
                coord.z - shift
            };
        }
        Ok(result)
    }
}

impl Kernel for TinShift {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.apply(coord, true)
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.apply(coord, false)
    }
}

fn value(file: &Triangulation, vertex: u32, column: usize) -> f64 {
    // The vertices were checked when the file was read.
    let position = vertex as usize * file.column_count + column;
    file.vertices.get(position).copied().unwrap_or(f64::NAN)
}

/// The triangle for a point, and the weights of its corners.
fn find_triangle(
    file: &Triangulation,
    index: &QuadTree,
    columns: [usize; 2],
    x: f64,
    y: f64,
) -> Option<([u32; 3], [f64; 3])> {
    let mut found = Vec::new();
    index.search(x, y, &mut found);
    for number in found {
        let Some(triangle) = file.triangles.get(number as usize) else {
            continue;
        };
        // Without a least determinant, a triangle without an area gives numbers here
        // that are not in any of the ranges.
        let (determinant, weights) = barycentric(corners(file, *triangle, columns), x, y);
        let [lambda1, lambda2, lambda3] = weights;
        if determinant.abs() >= file.least_determinant
            && (-EPS..=1.0 + EPS).contains(&lambda1)
            && (-EPS..=1.0 + EPS).contains(&lambda2)
            && lambda3 >= file.least_weight
        {
            return Some((*triangle, weights));
        }
    }
    if file.fallback == Fallback::None {
        return None;
    }
    let triangle = find_nearest(file, columns, x, y)?;
    let (determinant, weights) = barycentric(corners(file, triangle, columns), x, y);
    (determinant.abs() >= EPS).then_some((triangle, weights))
}

/// The triangle with the nearest side or centroid. Triangles with a side of no length
/// do not count.
///
/// For a GeoPackage, upstream looks only at the triangles around the point and makes
/// that area larger until there is one. This can miss a nearer triangle.
fn find_nearest(file: &Triangulation, columns: [usize; 2], x: f64, y: f64) -> Option<[u32; 3]> {
    let mut closest_dist = f64::INFINITY;
    let mut closest_dist2 = f64::INFINITY;
    let mut closest = None;
    for triangle in &file.triangles {
        let corners = corners(file, *triangle, columns);
        let bounds = bounds_of(corners);
        if x + closest_dist < bounds.minx
            || x - closest_dist > bounds.maxx
            || y + closest_dist < bounds.miny
            || y - closest_dist > bounds.maxy
        {
            continue;
        }
        let [[x1, y1], [x2, y2], [x3, y3]] = corners;
        let dist12 = squared_distance(x1, y1, x2, y2);
        let dist23 = squared_distance(x2, y2, x3, y3);
        let dist13 = squared_distance(x1, y1, x3, y3);
        if dist12 < EPS || dist23 < EPS || dist13 < EPS {
            continue;
        }
        let mut consider = |dist2: f64| {
            if dist2 < closest_dist2 {
                closest_dist2 = dist2;
                closest_dist = dist2.sqrt();
                closest = Some(*triangle);
            }
        };
        if file.fallback == Fallback::NearestSide {
            consider(distance_point_segment(x, y, x1, y1, x2, y2, dist12));
            consider(distance_point_segment(x, y, x2, y2, x3, y3, dist23));
            consider(distance_point_segment(x, y, x1, y1, x3, y3, dist13));
        } else {
            let c_x = (x1 + x2 + x3) / 3.0;
            let c_y = (y1 + y2 + y3) / 3.0;
            consider(squared_distance(x, y, c_x, c_y));
        }
    }
    closest
}

/// The determinant of a triangle, and the weights of its corners for a point.
fn barycentric([[x1, y1], [x2, y2], [x3, y3]]: Corners, x: f64, y: f64) -> (f64, [f64; 3]) {
    let det_t = (y2 - y3) * (x1 - x3) + (x3 - x2) * (y1 - y3);
    let lambda1 = ((y2 - y3) * (x - x3) + (x3 - x2) * (y - y3)) / det_t;
    let lambda2 = ((y3 - y1) * (x - x3) + (x1 - x3) * (y - y3)) / det_t;
    let lambda3 = 1.0 - lambda1 - lambda2;
    (det_t, [lambda1, lambda2, lambda3])
}

fn corners(file: &Triangulation, triangle: [u32; 3], columns: [usize; 2]) -> Corners {
    triangle.map(|vertex| columns.map(|column| value(file, vertex, column)))
}

fn bounds_of([[x1, y1], [x2, y2], [x3, y3]]: Corners) -> Rect {
    Rect::new(
        x1.min(x2).min(x3),
        y1.min(y2).min(y3),
        x1.max(x2).max(x3),
        y1.max(y2).max(y3),
    )
}

fn build_index(file: &Triangulation, columns: [usize; 2]) -> QuadTree {
    let mut bounds = Rect::new(f64::MAX, f64::MAX, -f64::MAX, -f64::MAX);
    for vertex in file.vertices.chunks_exact(file.column_count) {
        let [x, y] = columns.map(|column| vertex.get(column).copied().unwrap_or(f64::NAN));
        bounds.minx = bounds.minx.min(x);
        bounds.miny = bounds.miny.min(y);
        bounds.maxx = bounds.maxx.max(x);
        bounds.maxy = bounds.maxy.max(y);
    }
    let mut index = QuadTree::new(bounds);
    for (number, triangle) in (0..).zip(&file.triangles) {
        index.insert(number, bounds_of(corners(file, *triangle, columns)));
    }
    index
}

fn squared_distance(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let (x, y) = (x1 - x2, y1 - y2);
    x * x + y * y
}

/// The squared distance of a point to a side with the squared length `dist12`.
fn distance_point_segment(x: f64, y: f64, x1: f64, y1: f64, x2: f64, y2: f64, dist12: f64) -> f64 {
    let t = ((x - x1) * (x2 - x1) + (y - y1) * (y2 - y1)) / dist12;
    if t <= 0.0 {
        return squared_distance(x, y, x1, y1);
    }
    if t >= 1.0 {
        return squared_distance(x, y, x2, y2);
    }
    squared_distance(x, y, x1 + t * (x2 - x1), y1 + t * (y2 - y1))
}

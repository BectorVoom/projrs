// Upstream: PROJ/src/projections/polyhedral/unfold.h

//! Lays the faces of a polyhedron flat into a net, along an unfolding tree.

use std::collections::VecDeque;
use std::f64::consts::PI;

use super::polyhedra::Polyhedron;
use super::vec3::{Vec3, vec3};

/// The net of a polyhedron.
pub(super) struct Net {
    pub(super) vertices: Vec<Vec3>,
    pub(super) faces: Vec<Vec<usize>>,
}

fn at(vertices: &[Vec3], index: usize) -> Vec3 {
    vertices.get(index).copied().unwrap_or_default()
}

fn centroid(vertices: &[Vec3], face: &[usize]) -> Vec3 {
    let mut sum = Vec3::default();
    for &index in face {
        sum = sum.add(at(vertices, index));
    }
    sum.scale(1.0 / face.len() as f64)
}

/// The rigid transform from the plane of a face to the plane `z = 0`, which
/// sends `poly_a` to `net_a` and the direction to `poly_b` onto that to `net_b`.
struct Transform {
    r0: Vec3,
    r1: Vec3,
    t0: f64,
    t1: f64,
}

impl Transform {
    fn new(normal: Vec3, (poly_a, net_a): (Vec3, Vec3), (poly_b, net_b): (Vec3, Vec3)) -> Self {
        let u = poly_b.subtract(poly_a).normalized();
        let v = normal.cross(u);
        let edge = net_b.subtract(net_a).normalized();
        let r0 = u.scale(edge.x).subtract(v.scale(edge.y));
        let r1 = u.scale(edge.y).add(v.scale(edge.x));
        let t0 = net_a.x - r0.dot(poly_a);
        let t1 = net_a.y - r1.dot(poly_a);
        Self { r0, r1, t0, t1 }
    }

    fn apply(&self, v: Vec3) -> Vec3 {
        let Self { r0, r1, t0, t1 } = *self;
        vec3(
            r0.x * v.x + r0.y * v.y + r0.z * v.z + t0,
            r1.x * v.x + r1.y * v.y + r1.z * v.z + t1,
            0.0 * v.x + 0.0 * v.y + 0.0 * v.z + 0.0,
        )
    }
}

fn area(vertices: &[Vec3], face: &[usize]) -> f64 {
    let mut sum = 0.0;
    for (&first, &second) in face.iter().zip(face.iter().cycle().skip(1)) {
        sum += at(vertices, first).cross(at(vertices, second)).z;
    }
    sum.abs() * 0.5
}

/// The net, scaled to the area of the unit sphere, with the centroid of the root
/// face at the origin and `up` pointing along +y on it.
pub(super) fn unfold(polyhedron: &Polyhedron, parents: &[usize], up: Vec3) -> Net {
    let mut vertices: Vec<Vec3> = Vec::new();
    let mut faces: Vec<Vec<usize>> = vec![Vec::new(); polyhedron.faces.len()];
    let face_of = |index: usize| polyhedron.faces.get(index).copied().unwrap_or_default();

    let root = parents.iter().position(|&parent| parent == 0).unwrap_or(0);
    let root_face = face_of(root);

    let origin_net = Vec3::default();
    let offset_net = vec3(0.0, 1.0, 0.0);
    let origin_poly = centroid(polyhedron.vertices, root_face);
    let normal = origin_poly.normalized();

    // `up`, projected onto the face.
    let step = up.subtract(normal.scale(up.dot(normal)));
    let offset_poly = if step.length() < 1e-12 {
        // The face is on the axis: its first corner is up.
        let first = root_face.first().copied().unwrap_or(0);
        at(polyhedron.vertices, first)
    } else {
        origin_poly.add(step)
    };

    let to_plane = Transform::new(normal, (origin_poly, origin_net), (offset_poly, offset_net));
    let mut placed = Vec::with_capacity(root_face.len());
    for &index in root_face {
        placed.push(vertices.len());
        vertices.push(to_plane.apply(at(polyhedron.vertices, index)));
    }
    if let Some(face) = faces.get_mut(root) {
        *face = placed;
    }

    let children = |parent: usize| {
        parents
            .iter()
            .enumerate()
            .filter(move |(_, number)| **number == parent + 1)
            .map(|(child, _)| child)
    };
    let mut queue: VecDeque<usize> = children(root).collect();

    // Hinge each child onto its parent at the shared edge.
    while let Some(child) = queue.pop_front() {
        let parent = parents
            .get(child)
            .map_or(0, |number| number.saturating_sub(1));
        let child_face = face_of(child);
        let parent_face = face_of(parent);

        let mut shared = child_face.iter().enumerate().flat_map(|(kc, corner)| {
            parent_face
                .iter()
                .enumerate()
                .filter(move |(_, other)| *other == corner)
                .map(move |(kp, _)| (kc, kp, *corner))
        });
        let (Some((ia_c, ia_p, a)), Some((ib_c, ib_p, b))) = (shared.next(), shared.next()) else {
            continue;
        };

        let net_of = |k: usize| {
            let face = faces.get(parent);
            face.and_then(|face| face.get(k)).copied().unwrap_or(0)
        };
        let na = net_of(ia_p);
        let nb = net_of(ib_p);
        let normal = centroid(polyhedron.vertices, child_face).normalized();
        let to_plane = Transform::new(
            normal,
            (at(polyhedron.vertices, a), at(&vertices, na)),
            (at(polyhedron.vertices, b), at(&vertices, nb)),
        );
        let mut placed = Vec::with_capacity(child_face.len());
        for (k, &index) in child_face.iter().enumerate() {
            if k == ia_c {
                placed.push(na);
            } else if k == ib_c {
                placed.push(nb);
            } else {
                placed.push(vertices.len());
                vertices.push(to_plane.apply(at(polyhedron.vertices, index)));
            }
        }
        if let Some(face) = faces.get_mut(child) {
            *face = placed;
        }
        queue.extend(children(child));
    }

    let mut total_area = 0.0;
    for face in &faces {
        total_area += area(&vertices, face);
    }
    let scale = (4.0 * PI / total_area).sqrt();

    let middle = faces
        .get(root)
        .map_or_else(Vec3::default, |face| centroid(&vertices, face));
    for vertex in &mut vertices {
        *vertex = vertex.subtract(middle).scale(scale);
    }
    Net { vertices, faces }
}

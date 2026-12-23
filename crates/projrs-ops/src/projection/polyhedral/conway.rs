// Upstream: PROJ/src/projections/polyhedral/conway.h

//! The meta operation of Conway, which cuts each face with `n` corners into `2n`
//! triangles around its center.

use super::vec3::Vec3;

/// Where the points of a mesh lie.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Surface {
    /// A polyhedron: the points are moved onto the unit sphere.
    Sphere,
    /// A net.
    Plane,
}

/// The triangles `[center, midpoint, corner]` of all faces. `is_dual` swaps
/// centers and corners.
pub(super) fn meta(
    vertices: &[Vec3],
    faces: &[&[usize]],
    surface: Surface,
    is_dual: bool,
) -> Vec<[Vec3; 3]> {
    let mut triangles = Vec::new();
    for face in faces {
        let corner = |index: &usize| vertices.get(*index).copied().unwrap_or_default();
        let mut fan = Vec::with_capacity(2 * face.len());
        let mut center = Vec3::default();
        for (first, second) in face.iter().zip(face.iter().cycle().skip(1)) {
            let va = corner(first);
            let vb = corner(second);
            fan.push(va);
            fan.push(va.lerp(vb, 0.5));
            center = center.add(va);
        }

        if surface == Surface::Sphere {
            for point in &mut fan {
                *point = point.normalized();
            }
            center = center.normalized();
        } else {
            center = center.scale(1.0 / face.len() as f64);
        }

        let pairs = fan.iter().zip(fan.iter().cycle().skip(1));
        for (k, (&here, &next)) in pairs.enumerate() {
            let (vertex, midpoint) = if k % 2 == 0 {
                (here, next)
            } else {
                (next, here)
            };
            triangles.push(if is_dual {
                [vertex, midpoint, center]
            } else {
                [center, midpoint, vertex]
            });
        }
    }
    triangles
}

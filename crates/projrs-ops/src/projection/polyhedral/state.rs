// Upstream: PROJ/src/projections/polyhedral/state.h

//! The triangles of a polyhedron, its orientation, and the conversion between
//! longitude and latitude and unit vectors.

use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{cos, sin};
use projrs_core::latitude::{AuthalicCoefficients, atan2_or_zero, clamped_asin};
use projrs_core::{DEG_TO_RAD, TransformError, normalize_longitude};

use super::conway::{self, Surface};
use super::polyhedra::Polyhedron;
use super::snyder::{Face2d, Triangle};
use super::unfold::unfold;
use super::vec3::{Vec3, vec3};

type Rotation = [Vec3; 3];

/// Where the projected origin is if `+lat_0` and `+lon_0` are not given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum DefaultOrigin {
    /// Mean of the corners of the root face.
    FaceCentroid,
    /// Center of the bounding box of the root face.
    FaceBoxCenter,
}

/// The rotation of the polyhedron in degrees. The latitude is authalic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Orientation {
    pub(super) latitude: f64,
    pub(super) longitude: f64,
    pub(super) azimuth: f64,
}

impl Orientation {
    /// Geographic north in coordinates of the polyhedron.
    fn up(self) -> Vec3 {
        let lat = self.latitude * DEG_TO_RAD;
        let az = self.azimuth * DEG_TO_RAD;
        vec3(-cos(az) * cos(lat), -sin(az) * cos(lat), sin(lat))
    }
}

/// The cut faces of a polyhedron, on the sphere and on its net.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mesh {
    pub(super) triangles: Vec<Triangle>,
    fan_size: usize,
    root_face: usize,
}

impl Mesh {
    /// The net is made with the default orientation, also if another one is
    /// used later.
    pub(super) fn new(
        polyhedron: &Polyhedron,
        parents: &[usize],
        default: Orientation,
        is_dual: bool,
    ) -> Self {
        let net = unfold(polyhedron, parents, default.up());
        let net_faces: Vec<&[usize]> = net.faces.iter().map(Vec::as_slice).collect();
        let sphere = conway::meta(
            polyhedron.vertices,
            polyhedron.faces,
            Surface::Sphere,
            is_dual,
        );
        let plane = conway::meta(&net.vertices, &net_faces, Surface::Plane, is_dual);
        let triangles = sphere
            .into_iter()
            .zip(plane)
            .map(|(sphere, plane)| Triangle {
                sphere,
                plane: plane.map(|corner| Face2d {
                    x: corner.x,
                    y: corner.y,
                }),
            })
            .collect();
        Self {
            triangles,
            fan_size: 2 * polyhedron.faces.first().map_or(0, |face| face.len()),
            root_face: parents.iter().position(|&parent| parent == 0).unwrap_or(0),
        }
    }

    /// The default origin on the net.
    pub(super) fn reference_point(&self, kind: DefaultOrigin) -> Face2d {
        let corners = self
            .triangles
            .iter()
            .skip(self.fan_size * self.root_face)
            .take(self.fan_size)
            .flat_map(|triangle| triangle.plane);
        let n = 3 * self.fan_size;
        let (mut sum_x, mut sum_y) = (0.0, 0.0);
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for v in corners {
            sum_x += v.x;
            sum_y += v.y;
            if v.x < min_x {
                min_x = v.x;
            }
            if v.x > max_x {
                max_x = v.x;
            }
            if v.y < min_y {
                min_y = v.y;
            }
            if v.y > max_y {
                max_y = v.y;
            }
        }
        match kind {
            DefaultOrigin::FaceBoxCenter => Face2d {
                x: 0.5 * (min_x + max_x),
                y: 0.5 * (min_y + max_y),
            },
            DefaultOrigin::FaceCentroid => Face2d {
                x: sum_x / n as f64,
                y: sum_y / n as f64,
            },
        }
    }

    /// The first triangle of the sphere that contains a unit vector.
    pub(super) fn find(&self, v: Vec3) -> Option<&Triangle> {
        self.triangles.iter().find(|triangle| {
            let [a, b, c] = triangle.sphere;
            if v.dot(a) <= 0.0 {
                return false;
            }
            let t1 = super::sphere::triple_product(v, a, b);
            let t2 = super::sphere::triple_product(v, b, c);
            let t3 = super::sphere::triple_product(v, c, a);
            (t1 >= 0.0 && t2 >= 0.0 && t3 >= 0.0) || (t1 <= 0.0 && t2 <= 0.0 && t3 <= 0.0)
        })
    }
}

/// The rotation of the unit sphere, and the authalic latitude of an ellipsoid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placement {
    orient: Rotation,
    inverse: Rotation,
    authalic: Option<AuthalicCoefficients>,
}

fn rotate(rows: &Rotation, v: Vec3) -> Vec3 {
    let [x, y, z] = rows.map(|row| row.x * v.x + row.y * v.y + row.z * v.z);
    vec3(x, y, z)
}

impl Placement {
    /// Takes the point at the latitude and longitude of the orientation to the
    /// north pole, then turns by the azimuth.
    pub(super) fn new(orientation: Orientation, authalic: Option<AuthalicCoefficients>) -> Self {
        let lat = orientation.latitude * DEG_TO_RAD;
        let lon = orientation.longitude * DEG_TO_RAD;
        let az = orientation.azimuth * DEG_TO_RAD;
        let alpha = FRAC_PI_2 - lat;
        let (ca, sa) = (cos(alpha), sin(alpha));
        let (cl, sl) = (cos(lon), sin(lon));
        let (cz, sz) = (cos(az), sin(az));

        let (r00, r01, r02) = (ca * cl, ca * sl, -sa);
        let (r10, r11, r12) = (-sl, cl, 0.0);
        let (r20, r21, r22) = (sa * cl, sa * sl, ca);

        let row_0 = vec3(
            cz * r00 - sz * r10,
            cz * r01 - sz * r11,
            cz * r02 - sz * r12,
        );
        let row_1 = vec3(
            sz * r00 + cz * r10,
            sz * r01 + cz * r11,
            sz * r02 + cz * r12,
        );
        let row_2 = vec3(r20, r21, r22);
        let orient = [row_0, row_1, row_2];
        let inverse = [
            vec3(row_0.x, row_1.x, row_2.x),
            vec3(row_0.y, row_1.y, row_2.y),
            vec3(row_0.z, row_1.z, row_2.z),
        ];
        Self {
            orient,
            inverse,
            authalic,
        }
    }

    pub(super) fn vector_of(&self, lam: f64, phi: f64) -> Vec3 {
        let auth_lat = self
            .authalic
            .map_or(phi, |authalic| authalic.latitude(phi, sin(phi), cos(phi)));
        let (ca, sa) = (cos(auth_lat), sin(auth_lat));
        let (cl, sl) = (cos(lam), sin(lam));
        rotate(&self.orient, vec3(ca * cl, ca * sl, sa))
    }

    pub(super) fn geographic_of(&self, v: Vec3) -> Result<(f64, f64), TransformError> {
        let g = rotate(&self.inverse, v);
        let auth_lat = clamped_asin(g.z)?;
        let phi = self
            .authalic
            .map_or(auth_lat, |authalic| authalic.inverse(auth_lat));
        let lam = normalize_longitude(atan2_or_zero(g.y, g.x));
        Ok((lam, phi))
    }
}

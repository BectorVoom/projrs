// Upstream: PROJ/src/projections/polyhedral.cpp

//! Snyder equal-area projections on polyhedra, derived from A5 (Apache-2.0),
//! see the upstream file.

mod conway;
mod nets;
mod polyhedra;
mod snyder;
mod sphere;
mod state;
mod unfold;
mod vec3;

use std::f64::consts::PI;

use projrs_core::float_math::{atan, cos, sin};
use projrs_core::latitude::AuthalicCoefficients;
use projrs_core::{DEG_TO_RAD, Ellipsoid, TransformError};

use super::{Projection, relative_setup};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::Setup;
use polyhedra::{DA, DODECAHEDRON, ICOSAHEDRON, Polyhedron, TETRAHEDRON};
use snyder::{Face2d, face_to_barycentric};
use state::{DefaultOrigin, Mesh, Orientation, Placement};

/// Slack of the barycentric coordinates at the edges of a triangle.
const EDGE_TOLERANCE: f64 = -1e-10;
/// Authalic latitude and longitudes of Snyder's orientation of the icosahedron.
const ISEA_LATITUDE: f64 = 58.282_525_588_539;
const ISEA_LONGITUDE_SPHERE: f64 = 11.25;
const ISEA_LONGITUDE_ELLIPSOID: f64 = 11.20;

/// The polyhedron and the way it is unfolded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PolyhedralNet {
    /// Tetrahedron, `+net=tsea`.
    Tsea,
    /// Tetrahedron, `+net=triangle`.
    Triangle,
    /// Dodecahedron, `+net=dsea`.
    Dsea,
    /// Dodecahedron, `+net=a5`.
    A5,
    /// Dodecahedron, `+net=crescent`.
    Crescent,
    /// Dodecahedron, `+net=flower`.
    Flower,
    /// Icosahedron, with Snyder's orientation (`+orient=isea`).
    Isea,
    /// Icosahedron, with a corner at the pole (`+orient=pole`).
    IseaPole,
}

impl PolyhedralNet {
    fn parts(
        self,
        ellipsoid: &Ellipsoid,
    ) -> (
        &'static Polyhedron,
        &'static [usize],
        Orientation,
        DefaultOrigin,
    ) {
        let orientation = |latitude, longitude, azimuth| Orientation {
            latitude,
            longitude,
            azimuth,
        };
        let tetrahedron = |net| {
            let default = orientation(90.0, 0.0, 0.0);
            (&TETRAHEDRON, net, default, DefaultOrigin::FaceCentroid)
        };
        // The default rotation brings the center of the first face to the pole.
        let dodecahedron = |net, longitude| {
            let latitude = atan((1.0 + 2.0 * DA) / 2.0) * 180.0 / PI;
            let default = orientation(latitude, longitude, 240.0);
            (&DODECAHEDRON, net, default, DefaultOrigin::FaceCentroid)
        };
        let icosahedron = |default| {
            (
                &ICOSAHEDRON,
                nets::ISEA,
                default,
                DefaultOrigin::FaceBoxCenter,
            )
        };
        match self {
            Self::Tsea => tetrahedron(nets::TSEA),
            Self::Triangle => tetrahedron(nets::TRIANGLE),
            Self::Dsea => dodecahedron(nets::DSEA, -36.0),
            // The shift of the A5 code base.
            Self::A5 => dodecahedron(nets::A5, -36.0 - 93.0),
            Self::Crescent => dodecahedron(nets::CRESCENT, -36.0),
            Self::Flower => dodecahedron(nets::FLOWER, -36.0),
            Self::Isea => {
                let longitude = if ellipsoid.is_sphere() {
                    ISEA_LONGITUDE_SPHERE
                } else {
                    ISEA_LONGITUDE_ELLIPSOID
                };
                icosahedron(orientation(ISEA_LATITUDE, longitude, 0.0))
            }
            Self::IseaPole => icosahedron(orientation(90.0, 0.0, 0.0)),
        }
    }
}

/// Changes to the default position of a polyhedral projection.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PolyhedralPosition {
    /// `+orient_lat`: geodetic latitude in degrees.
    pub orient_latitude: Option<f64>,
    /// `+orient_lon` in degrees.
    pub orient_longitude: Option<f64>,
    /// `+azi` in degrees.
    pub azimuth: Option<f64>,
    /// `+lon_0` and `+lat_0` in radians: the point at the plane origin.
    pub origin: Option<(f64, f64)>,
}

/// A polyhedral Snyder equal-area projection (`tsea`, `dsea`, `isea`, `ivea`).
#[derive(Clone, Debug, PartialEq)]
pub struct Polyhedral {
    mesh: Mesh,
    placement: Placement,
    x_offset: f64,
    y_offset: f64,
    /// Radius of the authalic sphere relative to the semi-major axis.
    radius: f64,
}

impl Polyhedral {
    /// Creates the projection. With `is_dual`, the face centers and corners of
    /// the polyhedron change places.
    ///
    /// # Errors
    /// Returns an error if no face contains the origin.
    pub fn new(
        ellipsoid: &Ellipsoid,
        net: PolyhedralNet,
        is_dual: bool,
        position: &PolyhedralPosition,
    ) -> Result<Self, OperationError> {
        let (polyhedron, parents, default, origin_kind) = net.parts(ellipsoid);
        let mesh = Mesh::new(polyhedron, parents, default, is_dual);

        let mut radius = 1.0;
        let mut authalic = None;
        if ellipsoid.eccentricity_squared() != 0.0 {
            let qp = AuthalicCoefficients::quotient(
                1.0,
                ellipsoid.eccentricity(),
                ellipsoid.one_minus_eccentricity_squared(),
            );
            radius = (0.5 * qp).sqrt();
            authalic = Some(AuthalicCoefficients::new(ellipsoid));
        }

        let mut orientation = default;
        if let Some(latitude) = position.orient_latitude {
            orientation.latitude = authalic.map_or(latitude, |authalic| {
                let phi = latitude * DEG_TO_RAD;
                authalic.latitude(phi, sin(phi), cos(phi)) / DEG_TO_RAD
            });
        }
        if let Some(longitude) = position.orient_longitude {
            orientation.longitude = longitude;
        }
        if let Some(azimuth) = position.azimuth {
            orientation.azimuth = azimuth;
        }
        let placement = Placement::new(orientation, authalic);

        let origin = match position.origin {
            Some((lon, lat)) => {
                let v = placement.vector_of(lon, lat);
                let triangle = mesh.find(v).ok_or(OperationError::InvalidParameter {
                    parameter: "lat_0",
                    value: lat,
                    requirement: "the origin must be on the polyhedron",
                })?;
                triangle.forward(v)
            }
            None => mesh.reference_point(origin_kind),
        };
        Ok(Self {
            mesh,
            placement,
            x_offset: origin.x,
            y_offset: origin.y,
            radius,
        })
    }
}

impl Projection for Polyhedral {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let v = self.placement.vector_of(longitude, latitude);
        let triangle = self.mesh.find(v).ok_or(TransformError::OutsideDomain)?;
        let result = triangle.forward(v);
        Ok((
            (result.x - self.x_offset) * self.radius,
            (result.y - self.y_offset) * self.radius,
        ))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let point = Face2d {
            x: x / self.radius + self.x_offset,
            y: y / self.radius + self.y_offset,
        };
        let triangle = self
            .mesh
            .triangles
            .iter()
            .find(|triangle| {
                face_to_barycentric(point, triangle.plane)
                    .iter()
                    .all(|&weight| weight >= EDGE_TOLERANCE)
            })
            .ok_or(TransformError::OutsideDomain)?;
        self.placement.geographic_of(triangle.inverse(point))
    }
}

/// The user's changes to the position.
fn position(parameters: &Parameters) -> Result<PolyhedralPosition, OperationError> {
    let origin = if parameters.has("lat_0") || parameters.has("lon_0") {
        let lat = parameters.angle("lat_0")?.unwrap_or(0.0);
        let lon = parameters.angle("lon_0")?.unwrap_or(0.0);
        Some((lon, lat))
    } else {
        None
    };
    Ok(PolyhedralPosition {
        orient_latitude: parameters.number("orient_lat"),
        orient_longitude: parameters.number("orient_lon"),
        azimuth: parameters.number("azi"),
        origin,
    })
}

fn setup(
    parameters: &Parameters,
    frame: &mut Frame,
    net: PolyhedralNet,
    is_dual: bool,
) -> Result<Setup, OperationError> {
    let projection = Polyhedral::new(&frame.ellipsoid, net, is_dual, &position(parameters)?)?;
    // `+lat_0` and `+lon_0` are applied by the orientation, not as shifts.
    frame.central_meridian = 0.0;
    frame.origin_latitude = 0.0;
    Ok(relative_setup(projection))
}

fn dodecahedron_setup(
    parameters: &Parameters,
    frame: &mut Frame,
    is_dual: bool,
) -> Result<Setup, OperationError> {
    let net = match parameters.text("net") {
        None | Some("dsea") => PolyhedralNet::Dsea,
        Some("a5") => PolyhedralNet::A5,
        Some("crescent") => PolyhedralNet::Crescent,
        Some("flower") => PolyhedralNet::Flower,
        Some(text) => return Err(invalid_text("net", text)),
    };
    setup(parameters, frame, net, is_dual)
}

fn icosahedron_setup(
    parameters: &Parameters,
    frame: &mut Frame,
    is_dual: bool,
) -> Result<Setup, OperationError> {
    let net = match parameters.text("orient") {
        None | Some("isea") => PolyhedralNet::Isea,
        Some("pole") => PolyhedralNet::IseaPole,
        Some(text) => return Err(invalid_text("orient", text)),
    };
    setup(parameters, frame, net, is_dual)
}

pub(super) fn create_tsea(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    let is_dual = parameters.flag("dual")?;
    let net = match parameters.text("net") {
        None | Some("tsea") => PolyhedralNet::Tsea,
        Some("triangle") => PolyhedralNet::Triangle,
        Some(text) => return Err(invalid_text("net", text)),
    };
    setup(parameters, frame, net, is_dual)
}

pub(super) fn create_dsea(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    if parameters.flag("dual")? {
        icosahedron_setup(parameters, frame, true)
    } else {
        dodecahedron_setup(parameters, frame, false)
    }
}

pub(super) fn create_isea(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    if parameters.flag("dual")? {
        dodecahedron_setup(parameters, frame, true)
    } else {
        icosahedron_setup(parameters, frame, false)
    }
}

pub(super) fn create_ivea(
    parameters: &Parameters,
    frame: &mut Frame,
) -> Result<Setup, OperationError> {
    icosahedron_setup(parameters, frame, true)
}

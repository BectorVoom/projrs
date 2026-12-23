// Upstream: PROJ/src/projections/ob_tran.cpp

//! A projection of a globe that is turned first.

use std::f64::consts::FRAC_PI_2;

use projrs_core::float_math::{atan, atan2, cos, sin, tan};
use projrs_core::latitude::{atan2_or_zero, clamped_asin};
use projrs_core::{Coord, TransformError, normalize_longitude};

use crate::OperationError;
use crate::frame::Frame;
use crate::operation::{Resources, create_part};
use crate::parameters::{Parameters, invalid_text, invalid_value};
use crate::step::{Kernel, Setup, Units};

const TOLERANCE: f64 = 1e-10;

/// The projection of `+o_proj` with a turned globe.
#[derive(Debug)]
struct Oblique {
    projection: Box<dyn Kernel>,
    /// Whether the inner operation takes longitude and latitude. Any other one, such as
    /// `helmert`, can be named, but has no direction here.
    is_projection: bool,
    /// Longitude of the new pole.
    pole_longitude: f64,
    /// Sine and cosine of the latitude of the new pole, or `None` if it is on the
    /// equator, which has shorter formulas.
    pole_latitude: Option<(f64, f64)>,
}

impl Kernel for Oblique {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        let coslam = cos(coord.x);
        let sinphi = sin(coord.y);
        let cosphi = cos(coord.y);
        let y = cosphi * sin(coord.x);
        let (x, sine) = match self.pole_latitude {
            // Snyder, "Map projections: a working manual", formulas 5-8b and 5-7.
            Some((sphip, cphip)) => (
                sphip * cosphi * coslam + cphip * sinphi,
                sphip * sinphi - cphip * cosphi * coslam,
            ),
            None => (sinphi, -cosphi * coslam),
        };
        self.projection.forward(Coord {
            x: normalize_longitude(atan2_or_zero(y, x) + self.pole_longitude),
            y: clamped_asin(sine)?,
            ..coord
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        let turned = self.projection.inverse(coord)?;
        if turned.x == f64::INFINITY {
            return Ok(turned);
        }
        let longitude = turned.x - self.pole_longitude;
        let coslam = cos(longitude);
        let sinphi = sin(turned.y);
        let cosphi = cos(turned.y);
        let y = cosphi * sin(longitude);
        let (x, sine) = match self.pole_latitude {
            // Formulas 5-10b and 5-9.
            Some((sphip, cphip)) => (
                sphip * cosphi * coslam - cphip * sinphi,
                sphip * sinphi + cphip * cosphi * coslam,
            ),
            None => (-sinphi, cosphi * coslam),
        };
        Ok(Coord {
            x: atan2_or_zero(y, x),
            y: clamped_asin(sine)?,
            ..turned
        })
    }

    fn has_inverse(&self) -> bool {
        self.is_projection && self.projection.has_inverse()
    }

    fn has_forward(&self) -> bool {
        self.is_projection && self.projection.has_forward()
    }
}

/// Longitude and latitude of the new pole.
fn read_pole(parameters: &Parameters) -> Result<(f64, f64), OperationError> {
    let angle = |key| Ok::<_, OperationError>(parameters.angle(key)?.unwrap_or(0.0));
    if parameters.has("o_alpha") {
        let (lamc, phic) = (angle("o_lon_c")?, angle("o_lat_c")?);
        let alpha = angle("o_alpha")?;
        if (phic.abs() - FRAC_PI_2).abs() <= TOLERANCE {
            return Err(invalid_value("o_lat_c", phic, "must not be a pole"));
        }
        let longitude = lamc + atan2_or_zero(-cos(alpha), -sin(alpha) * sin(phic));
        // A product of a sine and a cosine is never beyond 1.
        let latitude = clamped_asin(cos(phic) * sin(alpha)).unwrap_or(FRAC_PI_2);
        return Ok((longitude, latitude));
    }
    if parameters.has("o_lat_p") {
        return Ok((angle("o_lon_p")?, angle("o_lat_p")?));
    }
    let (lam1, phi1) = (angle("o_lon_1")?, angle("o_lat_1")?);
    let (lam2, phi2) = (angle("o_lon_2")?, angle("o_lat_2")?);
    for (parameter, value) in [("o_lat_1", phi1), ("o_lat_2", phi2)] {
        if value.abs() > FRAC_PI_2 - TOLERANCE {
            return Err(invalid_value(parameter, value, "must not be a pole"));
        }
    }
    if (phi1 - phi2).abs() < TOLERANCE {
        return Err(invalid_value("o_lat_2", phi2, "must differ from o_lat_1"));
    }
    if phi1.abs() < TOLERANCE {
        return Err(invalid_value("o_lat_1", phi1, "must not be zero"));
    }
    let longitude = atan2(
        cos(phi1) * sin(phi2) * cos(lam1) - sin(phi1) * cos(phi2) * cos(lam2),
        sin(phi1) * cos(phi2) * sin(lam2) - cos(phi1) * sin(phi2) * sin(lam1),
    );
    Ok((longitude, atan(-cos(longitude - lam1) / tan(phi1))))
}

pub(super) fn create(
    parameters: &Parameters,
    _: &mut Frame,
    resources: &dyn Resources,
) -> Result<Setup, OperationError> {
    let name = parameters.text("o_proj");
    let missing = || OperationError::MissingParameter {
        parameter: "o_proj",
    };
    let name = name.ok_or_else(missing)?;
    let mut words: Vec<String> = parameters
        .words()
        .filter(|word| word != "proj=ob_tran" && word != "inv")
        .collect();
    let inner = words.iter_mut().find_map(|word| {
        let name = word.strip_prefix("o_proj=")?.to_owned();
        Some((word, name))
    });
    if let Some((word, name)) = inner {
        if name == "ob_tran" {
            return Err(missing());
        }
        *word = format!("proj={name}");
    }
    // Upstream reports every problem of the inner projection in this way.
    let part = create_part(&words, resources).map_err(|_| invalid_text("o_proj", name))?;
    let (pole_longitude, latitude) = read_pole(parameters)?;
    let output = if part.output == Units::Radians {
        Units::Any
    } else {
        Units::Relative
    };
    let kernel = Oblique {
        projection: part.kernel,
        is_projection: part.input == Units::Radians,
        pole_longitude,
        pole_latitude: (latitude.abs() > TOLERANCE).then(|| (sin(latitude), cos(latitude))),
    };
    Ok(Setup::new(kernel, Units::Radians, output))
}

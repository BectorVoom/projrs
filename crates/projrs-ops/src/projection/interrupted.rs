// Upstream: PROJ/src/projections/interrupted.cpp
use std::f64::consts::PI;

use projrs_core::{Ellipsoid, TransformError};

use super::{
    Cassini, GeneralSinusoidal, Polyconic, Projection, TransverseMercator,
    TransverseMercatorAlgorithm, relative_setup,
};
use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::Setup;

/// Margins that the last gore gets, in radians and on the plane.
const LONGITUDE_MARGIN: f64 = 1.0;
const EASTING_MARGIN: f64 = 100.0;
/// Most gores. Upstream has no limit but the memory.
const MAX_GORES: f64 = 1_000_000.0;

/// The projection of each gore of [`Interrupted`].
#[derive(Clone, Debug, PartialEq)]
pub enum InterruptedBase {
    /// `+base=cass`
    Cassini(Cassini),
    /// `+base=poly`
    Polyconic(Polyconic),
    /// `+base=sinu`
    Sinusoidal(GeneralSinusoidal),
    /// `+base=tmerc`
    TransverseMercator(Box<TransverseMercator>),
}

impl InterruptedBase {
    fn get(&self) -> &dyn Projection {
        match self {
            Self::Cassini(projection) => projection,
            Self::Polyconic(projection) => projection,
            Self::Sinusoidal(projection) => projection,
            Self::TransverseMercator(projection) => projection.as_ref(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Gore {
    /// East border in longitude and on the plane.
    lam_border: f64,
    x_border: f64,
    lam_center: f64,
    x_center: f64,
}

/// A projection cut into gores (`interrupted`).
#[derive(Clone, Debug, PartialEq)]
pub struct Interrupted {
    base: InterruptedBase,
    gores: Vec<Gore>,
}

impl Interrupted {
    /// Creates the projection from the relative widths of the gores, west to
    /// east.
    ///
    /// # Errors
    /// Returns an error if there is no gore, or if `base` cannot project the
    /// edge of a gore.
    pub fn new(base: InterruptedBase, sizes: &[f64]) -> Result<Self, OperationError> {
        if sizes.is_empty() {
            return Err(invalid_text("gores", ""));
        }
        let total_size = sizes.iter().fold(0.0, |sum, size| sum + size);
        let mut lam_start = -PI;
        let mut gores = Vec::with_capacity(sizes.len());
        let mut semi_widths = Vec::with_capacity(sizes.len());
        for size in sizes {
            let lam_semi_width = size * PI / total_size;
            let (semi_width, _) = base
                .get()
                .project(lam_semi_width, 0.0)
                .map_err(|_| OperationError::OutsideDomain { parameter: "gores" })?;
            semi_widths.push(semi_width);
            let lam_center = lam_start + lam_semi_width;
            let lam_end = lam_start + lam_semi_width * 2.0;
            gores.push(Gore {
                lam_border: lam_end,
                x_border: 0.0,
                lam_center,
                x_center: 0.0,
            });
            lam_start = lam_end;
        }
        let mut x_start = -semi_widths.iter().fold(0.0, |sum, width| sum + width);
        for (gore, semi_width) in gores.iter_mut().zip(&semi_widths) {
            gore.x_center = x_start + semi_width;
            gore.x_border = x_start + semi_width * 2.0;
            x_start = gore.x_border;
        }
        if let Some(last) = gores.last_mut() {
            last.lam_border += LONGITUDE_MARGIN;
            last.x_border += EASTING_MARGIN;
        }
        Ok(Self { base, gores })
    }
}

impl Projection for Interrupted {
    fn project(&self, longitude: f64, latitude: f64) -> Result<(f64, f64), TransformError> {
        let gore = self.gores.iter().find(|gore| longitude <= gore.lam_border);
        let (lam_center, x_center) =
            gore.map_or((0.0, 0.0), |gore| (gore.lam_center, gore.x_center));
        let (x, y) = self.base.get().project(longitude - lam_center, latitude)?;
        Ok((x + x_center, y))
    }

    fn unproject(&self, x: f64, y: f64) -> Result<(f64, f64), TransformError> {
        let (mut center_lam, mut center_x, mut start_lam, mut end_lam) = (0.0, 0.0, 0.0, 0.0);
        let mut previous_border = -PI;
        for (index, gore) in self.gores.iter().enumerate() {
            if x <= gore.x_border {
                center_lam = gore.lam_center;
                center_x = gore.x_center;
                end_lam = if index + 1 == self.gores.len() {
                    PI
                } else {
                    gore.lam_border
                };
                start_lam = previous_border;
                break;
            }
            previous_border = gore.lam_border;
        }
        let (lam, phi) = self.base.get().unproject(x - center_x, y)?;
        let lam = lam + center_lam;
        if lam > end_lam || lam < start_lam {
            return Err(TransformError::OutsideDomain);
        }
        Ok((lam, phi))
    }
}

/// Reads the widths of the gores. One number is the count of equal gores.
fn gore_sizes(parameters: &Parameters) -> Result<Vec<f64>, OperationError> {
    let mut sizes = Vec::new();
    let text = parameters.text("gores");
    if let Some(text) = text {
        for gore in text.split(',').filter(|gore| !gore.is_empty()) {
            match gore.trim_start().parse::<f64>() {
                Ok(size) if size.is_finite() => sizes.push(size),
                _ => return Err(invalid_text("gores", text)),
            }
        }
    } else {
        sizes.push(3.0);
    }
    if let &[count] = sizes.as_slice() {
        if !(0.0..=MAX_GORES).contains(&count) {
            return Err(invalid_text("gores", text.unwrap_or_default()));
        }
        // Truncation is what upstream does.
        sizes = vec![1.0; count as usize];
    }
    Ok(sizes)
}

fn base(name: &str, ellipsoid: &Ellipsoid, scale: f64) -> Result<InterruptedBase, OperationError> {
    Ok(match name {
        "cass" => InterruptedBase::Cassini(Cassini::new(ellipsoid, 0.0, false)),
        "sinu" => InterruptedBase::Sinusoidal(GeneralSinusoidal::sinusoidal(ellipsoid)),
        "tmerc" => InterruptedBase::TransverseMercator(Box::new(TransverseMercator::new(
            ellipsoid,
            0.0,
            scale,
            TransverseMercatorAlgorithm::default(),
        )?)),
        "poly" => InterruptedBase::Polyconic(Polyconic::new(ellipsoid, 0.0)),
        _ => return Err(invalid_text("base", name)),
    })
}

pub(super) fn create(parameters: &Parameters, frame: &mut Frame) -> Result<Setup, OperationError> {
    let name = parameters.text("base").unwrap_or_default();
    // A wrong name is reported before wrong gores, as upstream does.
    if !["cass", "poly", "sinu", "tmerc"].contains(&name) {
        return Err(invalid_text("base", name));
    }
    let sizes = gore_sizes(parameters)?;
    if sizes.is_empty() {
        return Err(invalid_text(
            "gores",
            parameters.text("gores").unwrap_or_default(),
        ));
    }
    let base = base(name, &frame.ellipsoid, frame.scale)?;
    Ok(relative_setup(Interrupted::new(base, &sizes)?))
}

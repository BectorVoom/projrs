//! Map projections. Each file has the formulas of the file with the same name in
//! `projrs_ops::projection`.

mod aea;
mod laea;
mod lcc;
mod merc;
mod stere;
mod tmerc;

use cubecl::prelude::*;
use projrs_core::device_program::ProjectionKind;

use crate::point::Point;

/// Runs one direction of a projection.
#[cube]
pub fn run(
    point: Point,
    parameters: &[f64],
    #[comptime] at: usize,
    #[comptime] kind: ProjectionKind,
    #[comptime] is_forward: bool,
) -> Point {
    match kind {
        ProjectionKind::LambertConformal => {
            if is_forward {
                lcc::project(point, parameters, at)
            } else {
                lcc::unproject(point, parameters, at)
            }
        }
        ProjectionKind::LambertConformalSphere => {
            if is_forward {
                lcc::project_sphere(point, parameters, at)
            } else {
                lcc::unproject_sphere(point, parameters, at)
            }
        }
        ProjectionKind::Albers { has_series } => {
            if is_forward {
                aea::project(point, parameters, at, false)
            } else {
                aea::unproject(point, parameters, at, has_series)
            }
        }
        ProjectionKind::AlbersSphere => {
            if is_forward {
                aea::project(point, parameters, at, true)
            } else {
                aea::unproject_sphere(point, parameters, at)
            }
        }
        ProjectionKind::AzimuthalEqualArea { aspect, has_series } => {
            if is_forward {
                laea::project(point, parameters, at, aspect, has_series)
            } else {
                laea::unproject(point, parameters, at, aspect, has_series)
            }
        }
        ProjectionKind::AzimuthalEqualAreaSphere(aspect) => {
            if is_forward {
                laea::project_sphere(point, parameters, at, aspect)
            } else {
                laea::unproject_sphere(point, parameters, at, aspect)
            }
        }
        ProjectionKind::Mercator => {
            if is_forward {
                merc::project(point, parameters, at)
            } else {
                merc::unproject(point, parameters, at)
            }
        }
        ProjectionKind::MercatorSphere => {
            if is_forward {
                merc::project_sphere(point, parameters, at)
            } else {
                merc::unproject_sphere(point, parameters, at)
            }
        }
        ProjectionKind::TransverseMercatorSphere => {
            if is_forward {
                tmerc::project_sphere(point, parameters, at)
            } else {
                tmerc::unproject_sphere(point, parameters, at)
            }
        }
        ProjectionKind::TransverseMercatorApproximate => {
            if is_forward {
                tmerc::project_approximate(point, parameters, at)
            } else {
                tmerc::unproject_approximate(point, parameters, at)
            }
        }
        ProjectionKind::TransverseMercatorExact => {
            if is_forward {
                tmerc::project_exact(point, parameters, at)
            } else {
                tmerc::unproject_exact(point, parameters, at)
            }
        }
        ProjectionKind::TransverseMercatorAuto => {
            if is_forward {
                tmerc::project_auto(point, parameters, at)
            } else {
                tmerc::unproject_auto(point, parameters, at)
            }
        }
        ProjectionKind::Stereographic(aspect) => {
            if is_forward {
                stere::project(point, parameters, at, aspect)
            } else {
                stere::unproject(point, parameters, at, aspect)
            }
        }
        ProjectionKind::StereographicSphere(aspect) => {
            if is_forward {
                stere::project_sphere(point, parameters, at, aspect)
            } else {
                stere::unproject_sphere(point, parameters, at, aspect)
            }
        }
        // `projrs-ops` writes only the kinds above.
        _ => point,
    }
}

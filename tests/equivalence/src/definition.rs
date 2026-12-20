use std::collections::HashMap;

use anyhow::{Context, Result, bail, ensure};
use projrs_core::{DEG_TO_RAD, Ellipsoid, Operation};
use projrs_ops::projection::{
    LambertConformalConic, MapProjection, Mercator, MercatorScale, ProjectionFrame,
    TransverseMercator, TransverseMercatorAlgorithm,
};

/// Builds the operation for a PROJ string in a reference file.
///
/// This covers only what the reference files use. The real parser arrives with
/// `projrs_core::proj_string` in Phase 1 and replaces this function.
///
/// # Errors
/// Returns an error for unknown keys and invalid values.
pub fn build_operation(definition: &str) -> Result<Box<dyn Operation>> {
    let mut parameters = definition
        .split_whitespace()
        .map(|word| {
            let word = word.strip_prefix('+').context("parameter without `+`")?;
            word.split_once('=').context("parameter without `=`")
        })
        .collect::<Result<HashMap<_, _>>>()?;
    let name = parameters.remove("proj").context("no `+proj`")?;
    let algorithm = match parameters.remove("algo") {
        None | Some("poder_engsager") => TransverseMercatorAlgorithm::PoderEngsager,
        Some("evenden_snyder") => TransverseMercatorAlgorithm::EvendenSnyder,
        Some("auto") => TransverseMercatorAlgorithm::Auto,
        Some(other) => bail!("unknown algorithm `{other}`"),
    };
    let mut number = |key: &str| -> Result<Option<f64>> {
        parameters
            .remove(key)
            .map(|text| text.parse().context("bad number"))
            .transpose()
    };

    let ellipsoid = if let Some(radius) = number("R")? {
        Ellipsoid::sphere(radius)?
    } else {
        let semi_major = number("a")?.context("no `+a`")?;
        match number("b")? {
            Some(semi_minor) => Ellipsoid::from_axes(semi_major, semi_minor)?,
            None => {
                Ellipsoid::from_inverse_flattening(semi_major, number("rf")?.context("no `+rf`")?)?
            }
        }
    };
    let frame = ProjectionFrame {
        semi_major: ellipsoid.semi_major(),
        central_meridian: number("lon_0")?.unwrap_or(0.0) * DEG_TO_RAD,
        false_easting: number("x_0")?.unwrap_or(0.0),
        false_northing: number("y_0")?.unwrap_or(0.0),
    };
    let scale = number("k_0")?.unwrap_or(1.0);
    let origin_latitude = number("lat_0")?.map(|value| value * DEG_TO_RAD);

    let operation: Box<dyn Operation> = match name {
        "merc" => {
            let scale = match number("lat_ts")? {
                Some(latitude) => MercatorScale::TrueScaleLatitude(latitude * DEG_TO_RAD),
                None => MercatorScale::Factor(scale),
            };
            Box::new(MapProjection::new(Mercator::new(&ellipsoid, scale)?, frame))
        }
        "tmerc" => {
            let origin = origin_latitude.unwrap_or(0.0);
            let projection = TransverseMercator::new(&ellipsoid, origin, scale, algorithm)?;
            Box::new(MapProjection::new(projection, frame))
        }
        "lcc" => {
            let parallel_1 = number("lat_1")?.context("no `+lat_1`")? * DEG_TO_RAD;
            let projection = match number("lat_2")? {
                Some(parallel_2) => LambertConformalConic::with_two_parallels(
                    &ellipsoid,
                    origin_latitude.unwrap_or(0.0),
                    parallel_1,
                    parallel_2 * DEG_TO_RAD,
                    scale,
                )?,
                None => LambertConformalConic::with_one_parallel(&ellipsoid, parallel_1, scale)?,
            };
            Box::new(MapProjection::new(projection, frame))
        }
        other => bail!("unknown projection `{other}`"),
    };
    ensure!(parameters.is_empty(), "unused parameters {parameters:?}");
    Ok(operation)
}

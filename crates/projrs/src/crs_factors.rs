// Upstream: PROJ/src/factors.cpp

//! Scale and distortion of the projection of a CRS.

use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, GeodeticCrs, ProjectedCrs};
use projrs_core::datum::{GeodeticDatum, PrimeMeridian};
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::{Coord, TransformError};
use projrs_ops::{Factors, ProjOperation};

use crate::{Context, Error, Transformer};

/// Measures the scale and distortion of the projection of a CRS.
///
/// Upstream: `proj_factors` with a projected CRS, a derived projected CRS, or a
/// compound CRS that starts with one of them.
#[derive(Debug)]
pub struct CrsFactors {
    operation: ProjOperation,
    metres_per_unit: Option<f64>,
}

impl CrsFactors {
    /// Prepares the projection of the CRS.
    ///
    /// # Errors
    /// Returns [`Error::WrongObject`] if the CRS has no projection, or another
    /// error if its projection cannot run.
    pub fn new(context: &Context, crs: &Crs) -> Result<Self, Error> {
        let horizontal = match crs {
            Crs::Compound(compound) => compound.components().first().map_or(crs, |crs| &**crs),
            _ => crs,
        };
        match horizontal {
            Crs::Projected(projected) => {
                let metres = ProjectedCrs::new(
                    ObjectProperties::new(projected.properties().name()),
                    projected.base().clone(),
                    projected.conversion().clone(),
                    CoordinateSystem::easting_northing(UnitOfMeasure::METRE),
                )?;
                let definition = definition(context, projected.base(), &metres.into())?;
                Ok(Self {
                    operation: ProjOperation::with_resources(&definition, context)?,
                    metres_per_unit: None,
                })
            }
            Crs::DerivedProjected(derived) => {
                let definition = definition(context, derived.base().base(), horizontal)?;
                let axis = derived.coordinate_system().axes().first();
                let unit = axis.map_or(1.0, |axis| axis.unit().conversion_to_si());
                let steps = without_output_steps(&definition);
                Ok(Self {
                    operation: ProjOperation::with_resources(steps, context)?,
                    metres_per_unit: Some(unit),
                })
            }
            _ => Err(Error::WrongObject {
                expected: "projected CRS",
                text: crs.properties().name().to_owned(),
            }),
        }
    }

    /// Measures at a longitude and latitude in radians, on the datum of the CRS.
    ///
    /// The longitude counts from Greenwich.
    ///
    /// # Errors
    /// As [`ProjOperation::factors`].
    pub fn at(&self, point: Coord) -> Result<Factors, TransformError> {
        match self.metres_per_unit {
            Some(unit) => self.operation.factors_with_output_unit(point, unit),
            None => self.operation.factors(point),
        }
    }
}

/// The PROJ string from longitude and latitude in radians to the CRS.
fn definition(context: &Context, base: &GeodeticCrs, target: &Crs) -> Result<String, Error> {
    let radians = CoordinateSystem::longitude_latitude(UnitOfMeasure::RADIAN);
    let name = ObjectProperties::new("unnamed crs");
    let source = if base.prime_meridian().longitude().value() == 0.0 {
        GeodeticCrs::new(name, base.datum().clone(), radians)?
    } else {
        let greenwich = PrimeMeridian::new(
            ObjectProperties::new("reference prime meridian"),
            Measure::new(0.0, UnitOfMeasure::DEGREE),
        );
        let datum = GeodeticDatum::new(
            ObjectProperties::new("unnamed datum"),
            base.ellipsoid().clone(),
            greenwich,
        );
        GeodeticCrs::new(name, datum, radians)?
    };
    let transformer = Transformer::builder(context).between_crs(&source.into(), target)?;
    let definition = transformer
        .operations()
        .find_map(|operation| operation.definition().map(str::to_owned));
    definition.ok_or_else(|| Error::WrongObject {
        expected: "projected CRS whose method has a PROJ string",
        text: target.properties().name().to_owned(),
    })
}

/// The pipeline without the changes of units and axes at its end. A single
/// step is no pipeline.
fn without_output_steps(definition: &str) -> &str {
    let mut steps = definition;
    while let Some((start, last)) = steps.rsplit_once(" +step ") {
        if !last.starts_with("+proj=unitconvert") && !last.starts_with("+proj=axisswap") {
            break;
        }
        steps = start;
    }
    match steps.strip_prefix("+proj=pipeline +step ") {
        Some(step) if !step.contains("+step ") => step,
        _ => steps,
    }
}

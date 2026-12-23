// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Operations between geodetic CRSs, and from derived CRSs.

use std::sync::Arc;

use projrs_core::conversion::{Conversion, ConversionOperation, CoordinateOperation, codes};
use projrs_core::coordinate_system::{AxisOrder, CoordinateSystem};
use projrs_core::crs::{BoundCrs, Crs, DatumRef, GeodeticCrs};
use projrs_core::datum::GeodeticDatum;
use projrs_core::metadata::Extent;
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::unit::{Measure, UnitOfMeasure};

use super::dispatch::{Session, inverted, is_equivalent};
use super::make::{self, everywhere};
use super::measures::crs_extent;
use super::{PlannerError, arc};

/// A geographic or geocentric CRS on the datum of `crs`, with its areas of use
/// and `suffix` after its name.
fn on_same_datum(
    crs: &GeodeticCrs,
    suffix: &str,
    coordinate_system: CoordinateSystem,
) -> Result<Arc<Crs>, PlannerError> {
    let name = format!("{}{suffix}", crs.properties().name());
    let mut made = GeodeticCrs::new(
        ObjectProperties::new(name),
        crs.datum().clone(),
        coordinate_system,
    )?;
    for domain in crs.domains() {
        made = made.with_domain(domain.clone());
    }
    Ok(arc(made))
}

impl Session<'_> {
    /// Whether two geodetic datums are one, as upstream's `isSameGeodeticDatum`
    /// decides it.
    pub fn is_same_datum(&self, a: &GeodeticDatum, b: &GeodeticDatum) -> bool {
        let unknown = |datum: &GeodeticDatum| datum.properties().name() == "unknown";
        unknown(a) == unknown(b) && a.is_equivalent_to(b, Criterion::Equivalent, self.aliases())
    }

    fn has_equal_datums(&self, a: &GeodeticCrs, b: &GeodeticCrs) -> bool {
        a.single_datum()
            .is_equivalent_to(&b.single_datum(), Criterion::Equivalent, None)
    }

    fn ballpark_offset(
        &self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        force_ballpark: bool,
    ) -> Result<CoordinateOperation, PlannerError> {
        let is_same_datum = !force_ballpark
            && matches!(
                (&**source, &**target),
                (Crs::Geodetic(a), Crs::Geodetic(b))
                    if a.is_geographic()
                        && b.is_geographic()
                        && self.is_same_datum(&a.single_datum(), &b.single_datum())
            );
        let kind = if is_same_datum {
            make::NULL_GEOGRAPHIC
        } else {
            make::BALLPARK_GEOGRAPHIC
        };
        let name = projrs_core::conversion::operation_name(kind, source, target);
        let extent = match (crs_extent(source), crs_extent(target)) {
            (Some(a), Some(b)) if a == b => a,
            _ => Extent::world(),
        };
        make::geographic_offset(name, extent, source, target, is_same_datum)
    }

    pub fn geodetic_to_geodetic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &GeodeticCrs,
        to: &GeodeticCrs,
        results: &mut Vec<CoordinateOperation>,
        force_ballpark: bool,
    ) -> Result<(), PlannerError> {
        const NON_EARTH: &str = "Non-Earth body";
        const SAME_BODY_ERROR: f64 = 0.007;
        let (a, b) = (from.ellipsoid(), to.ellipsoid());
        let (body_a, body_b) = (a.celestial_body(), b.celestial_body());
        if !self.settings.ignore_celestial_body && !(body_a == body_b && body_a != NON_EARTH) {
            let (radius_a, radius_b) = (
                a.semi_major_axis().si_value(),
                b.semi_major_axis().si_value(),
            );
            if (body_a != body_b && body_a != NON_EARTH && body_b != NON_EARTH)
                || (radius_a - radius_b).abs() > SAME_BODY_ERROR * radius_b
            {
                return Err(PlannerError::CelestialBody {
                    from: body_a.to_owned(),
                    to: body_b.to_owned(),
                });
            }
        }
        if from.is_geographic() && to.is_geographic() {
            return self.geographic_to_geographic(
                source,
                target,
                from,
                to,
                results,
                force_ballpark,
            );
        }
        let (source_geocentric, target_geocentric) = (from.is_geocentric(), to.is_geocentric());
        if (source_geocentric && to.is_geographic()) || (from.is_geographic() && target_geocentric)
        {
            if self.has_equal_datums(from, to) {
                if force_ballpark {
                    let mut operation = make::geodetic_to_geodetic(source, target)?;
                    operation.set_ballpark_transformation(true);
                    results.push(operation);
                } else {
                    results.push(make::geographic_geocentric(source, target)?);
                }
            } else if source_geocentric {
                let metre = UnitOfMeasure::METRE;
                let cs = CoordinateSystem::longitude_latitude_height(UnitOfMeasure::DEGREE, metre);
                let middle = on_same_datum(from, " (geographic)", cs)?;
                let first = make::geographic_geocentric(source, &middle)?;
                for second in self.create_without_epochs(&middle, target)? {
                    self.add_chain(results, vec![first.clone(), second])?;
                }
            } else {
                let mut found = Vec::new();
                self.geodetic_to_geodetic(target, source, to, from, &mut found, force_ballpark)?;
                results.extend(inverted(found)?);
            }
            return Ok(());
        }
        if source_geocentric && target_geocentric {
            let is_null = !force_ballpark
                && (is_equivalent(source, target) || self.has_equal_datums(from, to));
            results.push(if is_null {
                make::geocentric_translation(make::NULL_GEOCENTRIC, source, target, Some("0"))?
            } else {
                make::geocentric_translation(make::BALLPARK_GEOCENTRIC, source, target, None)?
            });
            return Ok(());
        }
        results.push(make::geodetic_to_geodetic(source, target)?);
        Ok(())
    }

    fn geographic_to_geographic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &GeodeticCrs,
        to: &GeodeticCrs,
        results: &mut Vec<CoordinateOperation>,
        force_ballpark: bool,
    ) -> Result<(), PlannerError> {
        let (from_meridian, to_meridian) = (
            from.prime_meridian().longitude(),
            to.prime_meridian().longitude(),
        );
        let degree = UnitOfMeasure::DEGREE;
        let meridian_offset = if from_meridian.unit() == to_meridian.unit() {
            Measure::new(
                from_meridian.value() - to_meridian.value(),
                from_meridian.unit().clone(),
            )
        } else {
            Measure::new(
                from_meridian.convert_to(&degree) - to_meridian.convert_to(&degree),
                degree,
            )
        };
        let (from_system, to_system) = (from.coordinate_system(), to.coordinate_system());
        let height_unit = |cs: &CoordinateSystem| match cs.axes() {
            [_, _, height] => height.unit().conversion_to_si(),
            _ => 1.0,
        };
        let (from_unit, to_unit) = (height_unit(from_system), height_unit(to_system));
        let name = format!(
            "Transformation from {} to {}",
            from.properties().name(),
            to.properties().name()
        );
        let same_datum =
            !force_ballpark && self.is_same_datum(&from.single_datum(), &to.single_datum());

        let is_latitude_first = |order| {
            matches!(
                order,
                AxisOrder::LatitudeLongitude | AxisOrder::LatitudeLongitudeHeight
            )
        };
        let is_longitude_first = |order| {
            matches!(
                order,
                AxisOrder::LongitudeLatitude | AxisOrder::LongitudeLatitudeHeight
            )
        };
        let (mut reversal_2d, mut reversal_3d) = (false, false);
        if !from_system.is_equivalent_to(to_system, Criterion::Equivalent) {
            let (a, b) = (from_system.axis_order(), to_system.axis_order());
            if (is_latitude_first(a) && is_longitude_first(b))
                || (is_longitude_first(a) && is_latitude_first(b))
            {
                if from_system.axes().len() == 3 || to_system.axes().len() == 3 {
                    reversal_3d = true;
                } else {
                    reversal_2d = true;
                }
            }
        }
        let same_ellipsoid = from
            .ellipsoid()
            .is_equivalent_to(to.ellipsoid(), Criterion::Equivalent);

        if from_unit != to_unit && same_ellipsoid {
            let mut operation = if meridian_offset.value() == 0.0 && !reversal_2d && !reversal_3d {
                if to_unit == 0.0 {
                    return Err(projrs_core::CoreError::InvalidOperation {
                        reason: "conversion factor of target unit is 0",
                    }
                    .into());
                }
                make::vertical_unit_change(name, from_unit / to_unit, source, target)?
            } else {
                make::geodetic_to_geodetic(source, target)?
            };
            operation.set_ballpark_transformation(!same_datum);
            results.push(operation);
            return Ok(());
        }
        if same_datum && (reversal_2d || reversal_3d) {
            results.push(make::axis_order_change(reversal_3d, source, target)?);
            return Ok(());
        }

        let altered = |base: &str, meridian_of: &str| {
            format!("{base} altered to use prime meridian of {meridian_of}")
        };
        let (from_si, to_si) = (from_meridian.si_value(), to_meridian.si_value());
        let mut steps = Vec::new();
        if same_ellipsoid && from_si != to_si {
            steps.push(make::longitude_rotation(
                name,
                source,
                target,
                meridian_offset,
            )?);
        } else if from_si == 0.0 && to_si != 0.0 {
            let datum = GeodeticDatum::new(
                ObjectProperties::default(),
                to.ellipsoid().clone(),
                from.prime_meridian().clone(),
            );
            let middle_name = altered(to.properties().name(), from.properties().name());
            let middle = GeodeticCrs::new(
                ObjectProperties::new(middle_name.clone()),
                DatumRef::from(datum),
                to_system.clone(),
            )?
            .with_domain(everywhere());
            let middle = arc(middle);
            steps.push(self.ballpark_offset(source, &middle, force_ballpark)?);
            let name = format!(
                "Transformation from {} to {middle_name}",
                from.properties().name()
            );
            steps.push(make::longitude_rotation(
                name,
                &middle,
                target,
                meridian_offset,
            )?);
        } else if from_si != to_si {
            let datum = GeodeticDatum::new(
                ObjectProperties::default(),
                from.ellipsoid().clone(),
                to.prime_meridian().clone(),
            );
            let middle_name = altered(from.properties().name(), to.properties().name());
            let middle = arc(GeodeticCrs::new(
                ObjectProperties::new(middle_name.clone()),
                DatumRef::from(datum),
                from_system.clone(),
            )?);
            let name = format!(
                "Transformation from {} to {middle_name}",
                from.properties().name()
            );
            steps.push(make::longitude_rotation(
                name,
                source,
                &middle,
                meridian_offset,
            )?);
            steps.push(self.ballpark_offset(&middle, target, force_ballpark)?);
        } else {
            steps.push(self.ballpark_offset(source, target, force_ballpark)?);
        }
        let mut operation = self.chain(steps)?;
        operation.set_ballpark_transformation(!same_datum);
        results.push(operation);
        Ok(())
    }

    pub fn operations_from_planetocentric(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let Crs::Geodetic(from) = &**source else {
            return Ok(());
        };
        if let Crs::Geodetic(to) = &**target
            && to.is_geographic()
            && self.has_equal_datums(from, to)
        {
            results.push(make::geocentric_latitude(source, target));
            return Ok(());
        }
        let cs = CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE);
        let middle = on_same_datum(from, " (geographic)", cs)?;
        let first = make::geocentric_latitude(source, &middle);
        for second in self.create(&middle, target)? {
            self.add_chain(results, vec![first.clone(), second])?;
        }
        Ok(())
    }

    pub fn operations_from_bound_planetocentric(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        bound: &BoundCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let Crs::Geodetic(base) = &**bound.base() else {
            return Ok(());
        };
        let cs = CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE);
        let geographic = on_same_datum(base, " (geographic)", cs)?;
        let mut transformation =
            CoordinateOperation::Transformation((**bound.transformation()).clone());
        let hub_side = Arc::clone(bound.transformation().target_crs());
        transformation.set_crs(Arc::clone(&geographic), hub_side);
        let CoordinateOperation::Transformation(transformation) = transformation else {
            return Ok(());
        };
        let middle = arc(BoundCrs::new(
            ObjectProperties::default(),
            Arc::clone(&geographic),
            Arc::clone(bound.hub()),
            transformation,
        ));
        let base = Arc::clone(bound.base());
        let mut first = make::geocentric_latitude(&base, &geographic);
        first.set_crs(Arc::clone(source), Arc::clone(&middle));
        for second in self.create(&middle, target)? {
            let second = make::with_crs(&second, &middle, target);
            self.add_chain(results, vec![first.clone(), second])?;
        }
        Ok(())
    }

    pub fn operations_from_derived(
        &mut self,
        source: &Arc<Crs>,
        base: &Arc<Crs>,
        conversion: &Conversion,
        target: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let forward = CoordinateOperation::Conversion(
            ConversionOperation::new(conversion.clone())
                .with_crs(Arc::clone(base), Arc::clone(source)),
        );
        let first = forward.inverse()?;
        if is_equivalent(base, target) {
            results.push(first);
            return Ok(());
        }
        let seconds = self.create(base, target)?;
        // A vertical base that only gives its height to a geographic target.
        if let [only] = seconds.as_slice()
            && !only.has_ballpark_transformation()
            && matches!(&**base, Crs::Vertical(crs) if crs.base().is_none())
            && matches!(&**target, Crs::Geodetic(crs) if crs.is_geographic() && crs.base().is_none())
            && let CoordinateOperation::Conversion(operation) = only
        {
            let made = operation.conversion();
            let name = format!("Conversion from {0} to {0}", target.properties().name());
            if made.properties().name() == name
                && made.method().epsg_code() == Some(codes::METHOD_CHANGE_VERTICAL_UNIT)
                && made
                    .measure(codes::PARAMETER_UNIT_CONVERSION_SCALAR)
                    .is_some_and(|factor| factor.si_value() == 1.0)
            {
                results.push(first);
                return Ok(());
            }
        }
        for second in seconds {
            self.add_chain(results, vec![first.clone(), second])?;
        }
        Ok(())
    }

    /// Upstream's `createOperationsToGeod`: over the geographic 3D CRS of the
    /// datum of the target.
    pub fn operations_to_geodetic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let Crs::Geodetic(to) = &**target else {
            return Ok(());
        };
        let cs = CoordinateSystem::latitude_longitude_height(
            UnitOfMeasure::DEGREE,
            UnitOfMeasure::METRE,
        );
        let middle = arc(GeodeticCrs::new(
            ObjectProperties::new(to.properties().name()),
            to.datum().clone(),
            cs,
        )?
        .with_domain(everywhere()));
        let firsts = self.create_at_source(source, &middle)?;
        let seconds = self.create_at_target(&middle, target)?;
        if let Some(second) = seconds.first() {
            for first in firsts {
                let first = make::with_crs(&first, source, &middle);
                self.add_chain(results, vec![first, second.clone()])?;
            }
        }
        Ok(())
    }
}

// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Operations of bound CRSs, and between vertical CRSs.

use std::sync::Arc;

use projrs_core::conversion::{
    Conversion, ConversionOperation, CoordinateOperation, OperationMethod, OperationParameter,
    OperationParameterValue, ParameterValue, Transformation, codes,
};
use projrs_core::coordinate_system::AxisDirection;
use projrs_core::crs::{BoundCrs, Crs, DatumRef, VerticalCrs};
use projrs_core::datum::{EllipsoidDefinition, GeodeticDatum};
use projrs_core::metadata::Extent;
use projrs_core::object::{Criterion, ObjectDomain, ObjectProperties};
use projrs_core::unit::{Measure, UnitOfMeasure};

use super::dispatch::{Session, is_equivalent};
use super::measures::crs_extent;
use super::{Operations, PlannerError};

const BALLPARK_VERTICAL: &str = "ballpark vertical transformation";
const BALLPARK_VERTICAL_NO_HEIGHT: &str =
    "ballpark vertical transformation, without ellipsoid height to vertical height correction";
const HEIGHT_DEPTH_REVERSAL: i32 = 1068;

fn transformation_of(bound: &BoundCrs) -> CoordinateOperation {
    CoordinateOperation::Transformation((**bound.transformation()).clone())
}

/// The first axis of a height that the CRS has, as upstream reads it.
fn height_axis(crs: &Crs) -> Option<(f64, AxisDirection)> {
    let axes = crs.coordinate_system()?.axes();
    let axis = match axes {
        [only] => only,
        [_, _, height] => height,
        _ => return Some((1.0, AxisDirection::Up)),
    };
    Some((axis.unit().conversion_to_si(), axis.direction()))
}

/// The factor between two height axes, negative between up and down.
fn height_factor(from: &Crs, to: &Crs) -> Result<(f64, bool, bool), PlannerError> {
    let unknown = PlannerError::Unsupported("a CRS without axes");
    let (Some((from_unit, from_way)), Some((to_unit, to_way))) =
        (height_axis(from), height_axis(to))
    else {
        return Err(unknown);
    };
    if to_unit == 0.0 {
        return Err(projrs_core::CoreError::InvalidOperation {
            reason: "conversion factor of target unit is 0",
        }
        .into());
    }
    let is_reversal = matches!(
        (from_way, to_way),
        (AxisDirection::Up, AxisDirection::Down) | (AxisDirection::Down, AxisDirection::Up)
    );
    let factor = from_unit / to_unit;
    let signed = if is_reversal { -factor } else { factor };
    Ok((signed, from_unit == to_unit, is_reversal))
}

/// The area of both CRSs if they have the same one, or the whole world.
fn shared_area(source: &Crs, target: &Crs) -> ObjectDomain {
    let extent = match (crs_extent(source), crs_extent(target)) {
        (Some(a), Some(b)) if a == b => a,
        _ => Extent::world(),
    };
    ObjectDomain::new(None, Some(extent))
}

fn unit_method() -> Result<OperationMethod, PlannerError> {
    OperationMethod::from_code(codes::METHOD_CHANGE_VERTICAL_UNIT)
        .ok_or(PlannerError::Unsupported("an unknown method"))
}

fn factor_values(factor: f64) -> Vec<OperationParameterValue> {
    OperationParameter::from_code(codes::PARAMETER_UNIT_CONVERSION_SCALAR)
        .map(|parameter| OperationParameterValue {
            parameter,
            value: ParameterValue::Measure(Measure::new(factor, UnitOfMeasure::SCALE_UNITY)),
        })
        .into_iter()
        .collect()
}

fn conversion_between(
    conversion: Conversion,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> CoordinateOperation {
    CoordinateOperation::Conversion(
        ConversionOperation::new(conversion).with_crs(Arc::clone(source), Arc::clone(target)),
    )
}

/// A change of height that only guesses the datum change.
fn ballpark_height(
    qualifier: &str,
    factor: f64,
    source: &Arc<Crs>,
    target: &Arc<Crs>,
) -> Result<CoordinateOperation, PlannerError> {
    let name = format!(
        "Transformation from {} to {} ({qualifier})",
        source.properties().name(),
        target.properties().name()
    );
    let mut operation = CoordinateOperation::Transformation(
        Transformation::new(
            ObjectProperties::new(name),
            Arc::clone(source),
            Arc::clone(target),
            unit_method()?,
            factor_values(factor),
        )
        .with_domain(shared_area(source, target)),
    );
    operation.set_ballpark_transformation(true);
    Ok(operation)
}

pub(super) fn has_same_vertical_datum(a: &VerticalCrs, b: &VerticalCrs) -> bool {
    match (a.datum(), b.datum()) {
        (DatumRef::Datum(a), DatumRef::Datum(b)) => a.is_equivalent_to(b, Criterion::Equivalent),
        (DatumRef::Ensemble(a), DatumRef::Ensemble(b)) => {
            a.is_equivalent_to(b, Criterion::Equivalent)
        }
        _ => false,
    }
}

impl Session<'_> {
    pub fn vertical_to_vertical(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &VerticalCrs,
        to: &VerticalCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let same_datum = has_same_vertical_datum(from, to);
        let (factor, same_unit, is_reversal) = height_factor(source, target)?;
        if !same_datum {
            results.push(ballpark_height(BALLPARK_VERTICAL, factor, source, target)?);
            return Ok(());
        }
        let name = format!(
            "Conversion from {} to {}",
            source.properties().name(),
            target.properties().name()
        );
        let made = if !same_unit || !is_reversal {
            Conversion::new(
                ObjectProperties::new(name),
                unit_method()?,
                factor_values(factor),
            )
        } else {
            let method = OperationMethod::from_code(HEIGHT_DEPTH_REVERSAL)
                .ok_or(PlannerError::Unsupported("an unknown method"))?;
            Conversion::new(ObjectProperties::new(name), method, Vec::new())
        };
        let made = made.with_domain(shared_area(source, target));
        results.push(conversion_between(made, source, target));
        Ok(())
    }

    /// Upstream's `createOperationsVertToGeog`: a vertical CRS that the
    /// catalog knows by its name stands for the source.
    pub fn vertical_to_geographic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &VerticalCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        if let Some(known) = self.known_vertical(source)? {
            results.extend(self.create(&known, target)?);
            return Ok(());
        }
        self.vertical_to_geographic_guessed(source, target, from, results)
    }

    /// The paths of upstream's `createOperationsVertToGeogSynthetized`, without
    /// geoid models.
    pub fn vertical_to_geographic_guessed(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &VerticalCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let Crs::Geodetic(to) = &**target else {
            return Ok(());
        };
        let (factor, _, _) = height_factor(source, target)?;
        let datum_name = match from.datum() {
            DatumRef::Datum(datum) => datum.properties().name(),
            DatumRef::Ensemble(ensemble) => ensemble.properties().name(),
        };
        let target_datum = to.single_datum().properties().name().to_owned();
        let is_beside_target = datum_name == "Ellipsoid"
            && self
                .geographic_of_vertical
                .last()
                .and_then(|crs| crs.geodetic_crs())
                .is_some_and(|crs| crs.single_datum().properties().name() == target_datum);
        if datum_name != "unknown" && (datum_name == target_datum || is_beside_target) {
            let named = if factor == 1.0 { target } else { source };
            let name = format!(
                "Conversion from {} to {}",
                named.properties().name(),
                target.properties().name()
            );
            let made = Conversion::new(
                ObjectProperties::new(name),
                unit_method()?,
                factor_values(factor),
            )
            .with_domain(shared_area(source, target));
            results.push(conversion_between(made, source, target));
        } else {
            results.push(ballpark_height(
                BALLPARK_VERTICAL_NO_HEIGHT,
                factor,
                source,
                target,
            )?);
        }
        Ok(())
    }

    pub fn bound_to_vertical(&mut self, target: &Arc<Crs>, bound: &BoundCrs) -> Operations {
        if matches!(&**bound.base(), Crs::Vertical(_))
            && matches!(&**bound.hub(), Crs::Vertical(_))
            && is_equivalent(target, bound.hub())
        {
            return Ok(vec![transformation_of(bound)]);
        }
        let base = Arc::clone(bound.base());
        self.create(&base, target)
    }

    /// Operations from the base of `bound` to the source of its
    /// transformation, if these differ.
    fn transformation_source(
        &mut self,
        geographic: &Arc<Crs>,
        bound: &BoundCrs,
    ) -> Result<Option<CoordinateOperation>, PlannerError> {
        let wanted = Arc::clone(bound.transformation().source_crs());
        if is_equivalent(geographic, &wanted) {
            return Ok(None);
        }
        Ok(self.create(geographic, &wanted)?.into_iter().next())
    }

    fn chain_all(
        &mut self,
        results: &mut Vec<CoordinateOperation>,
        firsts: &[CoordinateOperation],
        middle: &[CoordinateOperation],
        lasts: &[CoordinateOperation],
    ) -> Result<(), PlannerError> {
        for first in firsts {
            if lasts.is_empty() {
                let mut steps = vec![first.clone()];
                steps.extend_from_slice(middle);
                self.add_chain(results, steps)?;
            }
            for last in lasts {
                let mut steps = vec![first.clone()];
                steps.extend_from_slice(middle);
                steps.push(last.clone());
                self.add_chain(results, steps)?;
            }
        }
        Ok(())
    }

    pub fn bound_to_geographic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        bound: &BoundCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let Crs::Geodetic(to) = &**target else {
            return Ok(());
        };
        let base = Arc::clone(bound.base());
        let hub = Arc::clone(bound.hub());
        let hub_geographic = hub.geographic_crs();
        // The geographic CRS under the base, without a derivation.
        let geographic = base.geographic_crs().map(|crs| {
            let crs = crs.base().map_or(crs, |base| &**base);
            Arc::new(Crs::Geodetic(crs.clone()))
        });
        let datum_of = |crs: &Crs| crs.geodetic_crs().map(|crs| crs.single_datum());
        let equivalent_datums = |session: &Self, a: &GeodeticDatum, b: &GeodeticDatum| {
            a.is_equivalent_to(b, Criterion::Equivalent, session.aliases())
        };
        let target_datum = to.single_datum();
        if let Some(datum) = geographic.as_deref().and_then(datum_of)
            && equivalent_datums(self, &datum, &target_datum)
        {
            *results = self.create(&base, target)?;
            return Ok(());
        }

        let mut tried_hub = false;
        if let (Some(hub_crs), Some(geographic)) = (hub_geographic, &geographic) {
            if hub_crs.is_equivalent_to(to, Criterion::Equivalent, None)
                || hub_crs.is_2d_part_of(to)
            {
                tried_hub = true;
                let middle: Vec<_> = self
                    .transformation_source(geographic, bound)?
                    .into_iter()
                    .collect();
                let transformation = transformation_of(bound);
                let is_base = matches!(
                    &*base,
                    Crs::Geodetic(crs) if crs.is_geographic() && crs.base().is_none()
                );
                if is_base {
                    match middle.into_iter().next() {
                        Some(middle) => {
                            self.add_chain(results, vec![middle, transformation])?;
                        }
                        None => results.push(transformation),
                    }
                    return Ok(());
                }
                let firsts = self.create(&base, geographic)?;
                if !firsts.is_empty() {
                    let mut middle = middle;
                    middle.push(transformation);
                    self.chain_all(results, &firsts, &middle, &[])?;
                    if !results.is_empty() {
                        return Ok(());
                    }
                }
            } else if hub_crs.single_datum().is_equivalent_to(
                &target_datum,
                Criterion::Equivalent,
                None,
            ) {
                let firsts = self.create(&base, geographic)?;
                let lasts = self.create(&hub, target)?;
                if !firsts.is_empty() && !lasts.is_empty() {
                    let mut middle: Vec<_> = self
                        .transformation_source(geographic, bound)?
                        .into_iter()
                        .collect();
                    middle.push(transformation_of(bound));
                    self.chain_all(results, &firsts, &middle, &lasts)?;
                    if !results.is_empty() {
                        return Ok(());
                    }
                }
            } else if let Crs::Geodetic(own) = &**geographic
                && own
                    .ellipsoid()
                    .is_equivalent_to(&EllipsoidDefinition::clarke_1866(), Criterion::Equivalent)
                && equivalent_datums(self, &hub_crs.single_datum(), &GeodeticDatum::epsg_6326())
                && equivalent_datums(self, &target_datum, &GeodeticDatum::epsg_6269())
            {
                let is_base = is_equivalent(&base, geographic);
                let from = if is_base { &base } else { geographic };
                let name = format!(
                    "Transformation from {} to {}",
                    from.properties().name(),
                    target.properties().name()
                );
                let old = bound.transformation();
                let mut renamed = Transformation::new(
                    old.properties().clone().with_name(name),
                    Arc::clone(from),
                    Arc::clone(target),
                    old.method().clone(),
                    old.values().to_vec(),
                );
                for accuracy in old.accuracies() {
                    renamed = renamed.with_accuracy(accuracy.clone());
                }
                for domain in old.domains() {
                    renamed = renamed.with_domain(domain.clone());
                }
                let renamed = CoordinateOperation::Transformation(renamed);
                if is_base {
                    results.push(renamed);
                    return Ok(());
                }
                let firsts = self.create(&base, geographic)?;
                if !firsts.is_empty() {
                    self.chain_all(results, &firsts, &[renamed], &[])?;
                    if !results.is_empty() {
                        return Ok(());
                    }
                }
            }
        }

        if hub_geographic.is_some_and(|crs| crs.is_equivalent_to(to, Criterion::Equivalent, None))
            && matches!(&*base, Crs::Vertical(_))
        {
            let from = Arc::clone(bound.transformation().source_crs());
            if matches!(&*from, Crs::Vertical(_)) && !is_equivalent(&base, &from) {
                for first in self.create(&base, &from)? {
                    self.add_chain(results, vec![first, transformation_of(bound)])?;
                }
                return Ok(());
            }
            results.push(transformation_of(bound));
            return Ok(());
        }

        if !tried_hub && hub_geographic.is_some() && geographic.is_some() {
            let firsts = self.create(source, &hub)?;
            let lasts = self.create(&hub, target)?;
            for first in &firsts {
                for last in &lasts {
                    if lasts.len() > 1 || !last.has_ballpark_transformation() {
                        self.add_chain(results, vec![first.clone(), last.clone()])?;
                    }
                }
            }
            if !results.is_empty() {
                return Ok(());
            }
        }

        if matches!(&*base, Crs::Vertical(_))
            && hub_geographic.is_some_and(|crs| crs.base().is_none())
        {
            let firsts = self.create(source, &hub)?;
            if self.skip_horizontal {
                *results = self.with_height_unit_of(&hub, target, firsts)?;
                return Ok(());
            }
            let lasts = self.create(&hub, target)?;
            for first in &firsts {
                for last in &lasts {
                    if !last.has_ballpark_transformation() {
                        self.add_chain(results, vec![first.clone(), last.clone()])?;
                    }
                }
            }
            if !results.is_empty() {
                return Ok(());
            }
        }

        *results = self.create(&base, target)?;
        Ok(())
    }

    /// The operations to the hub, followed by a change of the height unit to
    /// that of the target.
    fn with_height_unit_of(
        &mut self,
        hub: &Arc<Crs>,
        target: &Arc<Crs>,
        firsts: Vec<CoordinateOperation>,
    ) -> Operations {
        let axes = |crs: &Arc<Crs>| crs.coordinate_system().map(|cs| cs.axes().to_vec());
        let (Some(from), Some(to)) = (axes(hub), axes(target)) else {
            return Ok(firsts);
        };
        let ([_, _, from], [_, _, to]) = (from.as_slice(), to.as_slice()) else {
            return Ok(firsts);
        };
        if firsts.is_empty() || from.is_equivalent_to(to, Criterion::Equivalent) {
            return Ok(firsts);
        }
        let (factor, _, _) = height_factor(hub, target)?;
        let raised = hub
            .demote_to_2d(None, self.crs_source())?
            .promote_with_axis(None, self.crs_source(), to)?;
        let made = Conversion::new(
            ObjectProperties::new("Change of vertical unit"),
            unit_method()?,
            factor_values(factor),
        );
        let change = conversion_between(made, hub, &Arc::new(raised));
        let mut results = Vec::new();
        for first in firsts {
            self.add_chain(&mut results, vec![first, change.clone()])?;
        }
        Ok(results)
    }

    pub fn bound_to_bound(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &BoundCrs,
        to: &BoundCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<(), PlannerError> {
        let hub = Arc::clone(from.hub());
        let same_hub = match (from.hub().geographic_crs(), to.hub().geographic_crs()) {
            (Some(a), Some(b)) => a.is_equivalent_to(b, Criterion::Equivalent, None),
            _ => false,
        };
        let over_hub = |session: &mut Self,
                        results: &mut Vec<CoordinateOperation>|
         -> Result<(), PlannerError> {
            let firsts = session.create(source, &hub)?;
            let lasts = session.create(&hub, target)?;
            for first in &firsts {
                for last in &lasts {
                    session.add_chain(results, vec![first.clone(), last.clone()])?;
                }
            }
            Ok(())
        };
        if same_hub {
            over_hub(self, results)?;
            if !results.is_empty() {
                return Ok(());
            }
        }
        if let (Crs::Vertical(a), Crs::Vertical(b)) = (&**from.base(), &**to.base()) {
            let name_of = |datum: &DatumRef<_>| match datum {
                DatumRef::Datum(datum) => datum_name(datum),
                DatumRef::Ensemble(ensemble) => ensemble.properties().name().to_owned(),
            };
            let (a_name, b_name) = (name_of(a.datum()), name_of(b.datum()));
            if a_name == b_name
                && (a_name != "unknown"
                    || from
                        .transformation()
                        .is_equivalent_to(to.transformation(), Criterion::Equivalent))
            {
                *results = self.create(from.base(), to.base())?;
                return Ok(());
            }
        }
        if same_hub && from.base().vertical_crs().is_some() && to.base().vertical_crs().is_some() {
            over_hub(self, results)?;
            if !results.is_empty() {
                return Ok(());
            }
        }
        *results = self.create(from.base(), to.base())?;
        Ok(())
    }
}

fn datum_name(datum: &projrs_core::datum::VerticalDatum) -> String {
    datum.properties().name().to_owned()
}

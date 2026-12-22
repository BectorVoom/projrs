// Upstream: PROJ/src/iso19111/io.cpp

//! Reads CRSs.

use std::sync::Arc;

use super::datum::{datum_of_kind, engineering, ensemble, parametric, temporal};
use super::member::{Details, Object, details, object, objects, optional, properties, text};
use super::operation::conversion;
use super::{ProjJsonObject, Read, State, checked, error};
use crate::ParseErrorKind;
use crate::catalog::lookup::Lookup;
use crate::conversion::{OperationMethod, Transformation};
use crate::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use crate::crs::{
    CompoundCrs, Crs, DatumRef, DerivedProjectedCrs, EngineeringCrs, GeodeticCrs, ParametricCrs,
    ProjectedCrs, TemporalCrs, VerticalCrs,
};
use crate::datum::{Datum, GeodeticDatum, VerticalDatum};
use crate::object::ObjectProperties;

/// The coordinate systems that the type of a geodetic CRS allows.
#[derive(Clone, Copy, Eq, PartialEq)]
enum GeodeticKind {
    Geographic,
    Geocentric,
    Any,
}

impl GeodeticKind {
    fn allows(self, system: &CoordinateSystem) -> bool {
        match system.kind() {
            CoordinateSystemKind::Ellipsoidal => self != Self::Geocentric,
            CoordinateSystemKind::Cartesian => self != Self::Geographic && system.axes().len() == 3,
            CoordinateSystemKind::Spherical => self != Self::Geographic,
            _ => false,
        }
    }
}

/// A CRS that is the base of another one.
macro_rules! base_crs {
    ($state:expr, $json:expr, $kind:ident) => {
        match $state.crs(object($json, "base_crs")?)? {
            Crs::$kind(base) => base,
            _ => return Err(error(ParseErrorKind::UnexpectedContent)),
        }
    };
}

/// Reads the datum or datum ensemble of a CRS. `select` chooses the right kind.
fn datum_ref<D>(
    json: &Object,
    select: fn(Datum) -> Option<D>,
    lookup: Option<&Lookup<'_>>,
) -> Read<DatumRef<D>>
where
    D: Into<DatumRef<D>>,
{
    let Some(datum) = optional(json, "datum", object)? else {
        return Ok(ensemble(object(json, "datum_ensemble")?, lookup)?.into());
    };
    let model = match optional(json, "deformation_models", objects)?.as_deref() {
        Some([model, ..]) => Some(text(model, "name")?),
        _ => None,
    };
    datum_of_kind(datum, text(datum, "type")?, model, lookup)?
        .and_then(select)
        .map(Into::into)
        .ok_or_else(|| error(ParseErrorKind::UnexpectedContent))
}

impl State<'_> {
    pub(super) fn crs(&mut self, json: &Object) -> Read<Crs> {
        match self.object(json)? {
            ProjJsonObject::Crs(crs) => Ok(crs),
            _ => Err(error(ParseErrorKind::UnexpectedContent)),
        }
    }

    fn system(&mut self, json: &Object) -> Read<CoordinateSystem> {
        self.coordinate_system(object(json, "coordinate_system")?)
    }

    /// Reads a CRS with one of the types for CRSs, and returns `None` for other
    /// types.
    pub(super) fn crs_of_kind(&mut self, json: &Object, kind: &str) -> Read<Option<Crs>> {
        Ok(Some(match kind {
            "GeographicCRS" => self.geodetic_crs(json, GeodeticKind::Geographic)?.into(),
            "GeodeticCRS" => self.geodetic_crs(json, GeodeticKind::Geocentric)?.into(),
            "DerivedGeographicCRS" => self.derived_geodetic_crs(json, true)?.into(),
            "DerivedGeodeticCRS" => self.derived_geodetic_crs(json, false)?.into(),
            "ProjectedCRS" => self.projected_crs(json)?.into(),
            "DerivedProjectedCRS" => self.derived_projected_crs(json)?.into(),
            "VerticalCRS" => self.vertical_crs(json)?.into(),
            "DerivedVerticalCRS" => self.derived_vertical_crs(json)?.into(),
            "TemporalCRS" | "DerivedTemporalCRS" => {
                self.temporal_crs(json, kind.starts_with('D'))?.into()
            }
            "EngineeringCRS" | "DerivedEngineeringCRS" => {
                self.engineering_crs(json, kind.starts_with('D'))?.into()
            }
            "ParametricCRS" | "DerivedParametricCRS" => {
                self.parametric_crs(json, kind.starts_with('D'))?.into()
            }
            "CompoundCRS" => self.compound_crs(json)?.into(),
            "BoundCRS" => self.bound_crs(json)?.into(),
            _ => return Ok(None),
        }))
    }

    fn geodetic_crs(&mut self, json: &Object, kind: GeodeticKind) -> Read<GeodeticCrs> {
        let select = |datum| match datum {
            Datum::Geodetic(datum) => Some(datum),
            _ => None,
        };
        let datum: DatumRef<GeodeticDatum> = datum_ref(json, select, self.lookup)?;
        let system = self.system(json)?;
        if !kind.allows(&system) {
            return Err(error(ParseErrorKind::UnsuitableCoordinateSystem));
        }
        let details = details(json)?;
        let crs = checked(GeodeticCrs::new(details.properties, datum, system))?;
        let add = GeodeticCrs::with_domain;
        Ok(Details::add_domains(details.domains, crs, add))
    }

    fn derived_geodetic_crs(&mut self, json: &Object, is_geographic: bool) -> Read<GeodeticCrs> {
        let base = base_crs!(self, json, Geodetic);
        let system = self.system(json)?;
        if (system.kind() == CoordinateSystemKind::Ellipsoidal) != is_geographic {
            return Err(error(ParseErrorKind::UnsuitableCoordinateSystem));
        }
        let conversion = conversion(object(json, "conversion")?, self.lookup)?;
        let details = details(json)?;
        let crs = GeodeticCrs::derived(details.properties, base, conversion, system);
        let add = GeodeticCrs::with_domain;
        Ok(Details::add_domains(details.domains, checked(crs)?, add))
    }

    fn projected_crs(&mut self, json: &Object) -> Read<ProjectedCrs> {
        let base = self.geodetic_crs(object(json, "base_crs")?, GeodeticKind::Any)?;
        let system = self.system(json)?;
        let conversion = conversion(object(json, "conversion")?, self.lookup)?;
        let details = details(json)?;
        let crs = ProjectedCrs::new(details.properties, base, conversion, system);
        let add = ProjectedCrs::with_domain;
        Ok(Details::add_domains(details.domains, checked(crs)?, add))
    }

    fn derived_projected_crs(&mut self, json: &Object) -> Read<DerivedProjectedCrs> {
        let base = base_crs!(self, json, Projected);
        let system = self.system(json)?;
        let conversion = conversion(object(json, "conversion")?, self.lookup)?;
        let details = details(json)?;
        let crs = DerivedProjectedCrs::new(details.properties, base, conversion, system);
        let add = DerivedProjectedCrs::with_domain;
        Ok(Details::add_domains(details.domains, crs, add))
    }

    fn vertical_crs(&mut self, json: &Object) -> Read<VerticalCrs> {
        let select = |datum| match datum {
            Datum::Vertical(datum) => Some(datum),
            _ => None,
        };
        let datum: DatumRef<VerticalDatum> = datum_ref(json, select, self.lookup)?;
        let system = self.system(json)?;
        let details = details(json)?;
        let mut crs = checked(VerticalCrs::new(
            details.properties,
            datum.clone(),
            system.clone(),
        ))?;
        let models = match optional(json, "geoid_model", object)? {
            Some(model) => vec![model],
            None => optional(json, "geoid_models", objects)?.unwrap_or_default(),
        };
        if !models.is_empty() {
            let source = VerticalCrs::new(ObjectProperties::default(), datum, system);
            let source: Arc<Crs> = checked(source)?.into();
            let target: Arc<Crs> = GeodeticCrs::epsg_4979().into();
            for model in models {
                let mut transformation = Transformation::new(
                    properties(model)?,
                    Arc::clone(&source),
                    Arc::clone(&target),
                    OperationMethod::new(ObjectProperties::default()),
                    Vec::new(),
                );
                if let Some(json) = optional(model, "interpolation_crs", object)? {
                    let crs = Arc::new(self.crs(json)?);
                    transformation = transformation.with_interpolation_crs(crs);
                }
                crs = crs.with_geoid_model(transformation);
            }
        }
        let add = VerticalCrs::with_domain;
        Ok(Details::add_domains(details.domains, crs, add))
    }

    fn derived_vertical_crs(&mut self, json: &Object) -> Read<VerticalCrs> {
        let base = base_crs!(self, json, Vertical);
        let system = self.system(json)?;
        let conversion = conversion(object(json, "conversion")?, self.lookup)?;
        let details = details(json)?;
        let crs = VerticalCrs::derived(details.properties, base, conversion, system);
        let add = VerticalCrs::with_domain;
        Ok(Details::add_domains(details.domains, checked(crs)?, add))
    }

    fn temporal_crs(&mut self, json: &Object, is_derived: bool) -> Read<TemporalCrs> {
        let system = self.system(json)?;
        let details = details(json)?;
        let crs = if is_derived {
            let base = base_crs!(self, json, Temporal);
            let conversion = conversion(object(json, "conversion")?, self.lookup)?;
            TemporalCrs::derived(details.properties, base, conversion, system)
        } else {
            let datum = temporal(object(json, "datum")?)?;
            TemporalCrs::new(details.properties, datum, system)
        };
        let add = TemporalCrs::with_domain;
        Ok(Details::add_domains(details.domains, checked(crs)?, add))
    }

    fn engineering_crs(&mut self, json: &Object, is_derived: bool) -> Read<EngineeringCrs> {
        let system = self.system(json)?;
        let details = details(json)?;
        let crs = if is_derived {
            let base = base_crs!(self, json, Engineering);
            let conversion = conversion(object(json, "conversion")?, self.lookup)?;
            EngineeringCrs::derived(details.properties, base, conversion, system)
        } else {
            let datum = engineering(object(json, "datum")?)?;
            EngineeringCrs::new(details.properties, datum, system)
        };
        let add = EngineeringCrs::with_domain;
        Ok(Details::add_domains(details.domains, crs, add))
    }

    fn parametric_crs(&mut self, json: &Object, is_derived: bool) -> Read<ParametricCrs> {
        let system = self.system(json)?;
        let details = details(json)?;
        let crs = if is_derived {
            let base = base_crs!(self, json, Parametric);
            let conversion = conversion(object(json, "conversion")?, self.lookup)?;
            ParametricCrs::derived(details.properties, base, conversion, system)
        } else {
            let datum = parametric(object(json, "datum")?)?;
            ParametricCrs::new(details.properties, datum, system)
        };
        let add = ParametricCrs::with_domain;
        Ok(Details::add_domains(details.domains, checked(crs)?, add))
    }

    fn compound_crs(&mut self, json: &Object) -> Read<CompoundCrs> {
        let components = objects(json, "components")?
            .into_iter()
            .map(|component| self.crs(component).map(Arc::new))
            .collect::<Read<Vec<_>>>()?;
        let details = details(json)?;
        let crs = checked(CompoundCrs::new(details.properties, components))?;
        let add = CompoundCrs::with_domain;
        Ok(Details::add_domains(details.domains, crs, add))
    }
}

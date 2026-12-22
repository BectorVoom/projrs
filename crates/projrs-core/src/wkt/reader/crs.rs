// Upstream: PROJ/src/iso19111/io.cpp

//! Reads CRSs.

use std::sync::Arc;

use super::catalog::ProjectedBase;
use super::coordinate_system::ellipsoidal_height;
use super::operation::DefaultUnits;
use super::projection::{derived_geographic_crs, is_web_mercator};
use super::property::Details;
use super::{Read, State, checked, error, extension, required};
use crate::ParseErrorKind;
use crate::catalog::ObjectKind;
use crate::conversion::{Conversion, OperationMethod, Transformation, codes};
use crate::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use crate::crs::{
    BoundCrs, CompoundCrs, Crs, DatumRef, DerivedProjectedCrs, EngineeringCrs, GeodeticCrs,
    ParametricCrs, ProjectedCrs, TemporalCrs, VerticalCrs, transformation_source,
};
use crate::datum::{EngineeringDatum, GeodeticDatum, PrimeMeridian, VerticalDatum};
use crate::metadata::{Identifier, is_equivalent_name};
use crate::object::ObjectProperties;
use crate::unit::{Measure, UnitKind, UnitOfMeasure};
use crate::wkt::WktNode;

/// The type in WKT 1 of a datum for ellipsoidal heights.
const ELLIPSOIDAL_HEIGHT_TYPE: &str = "2002";

/// Grids for which upstream uses the name of the CRS instead.
const REPLACED_GEOID_GRIDS: [&str; 2] = [
    "g2003conus.gtx,g2003alaska.gtx,g2003h01.gtx,g2003p01.gtx",
    "g2012a_conus.gtx,g2012a_alaska.gtx,g2012a_guam.gtx,g2012a_hawaii.gtx,\
     g2012a_puertorico.gtx,g2012a_samoa.gtx",
];

/// Methods that work on geocentric coordinates.
const GEOCENTRIC_METHODS: [i32; 6] = [
    codes::METHOD_COORDINATE_FRAME_GEOCENTRIC,
    codes::METHOD_COORDINATE_FRAME_FULL_MATRIX_GEOCENTRIC,
    codes::METHOD_POSITION_VECTOR_GEOCENTRIC,
    codes::METHOD_GEOCENTRIC_TRANSLATION_GEOCENTRIC,
    codes::METHOD_TIME_DEPENDENT_POSITION_VECTOR_GEOCENTRIC,
    codes::METHOD_TIME_DEPENDENT_COORDINATE_FRAME_GEOCENTRIC,
];

fn first_unit(system: &CoordinateSystem) -> UnitOfMeasure {
    system
        .axes()
        .first()
        .map_or(UnitOfMeasure::NONE, |axis| axis.unit().clone())
}

/// Coordinate systems may only be missing in WKT 1 and in base CRSs.
fn check_cs_node(node: &WktNode, optional_in: &[&str]) -> Read<()> {
    if node.is_one_of(optional_in) {
        return Ok(());
    }
    required(node, &["CS"]).map(|_| ())
}

impl State<'_> {
    /// Reads a CRS. Returns `None` if the keyword is not one of a CRS.
    pub(super) fn crs(&mut self, node: &WktNode) -> Read<Option<Crs>> {
        let keyword = node.value().to_ascii_uppercase();
        Ok(Some(match keyword.as_str() {
            "GEODCRS" | "GEODETICCRS" | "GEOGCRS" | "GEOGRAPHICCRS" | "GEOGCS" | "GEOCCS" => {
                let crs = if node.child_of(&["BASEGEOGCRS", "BASEGEODCRS"]).is_some() {
                    self.derived_geodetic_crs(node)?
                } else {
                    self.geodetic_crs(node, false)?
                };
                self.with_wkt1_transformation(node, crs.into())?
            }
            "PROJCS" | "PROJCRS" | "PROJECTEDCRS" => {
                let crs = match derived_geographic_crs(node) {
                    Some(crs) => crs,
                    None => self.projected_crs(node)?.into(),
                };
                self.with_wkt1_transformation(node, crs)?
            }
            "VERT_CS" | "VERTCS" | "VERTCRS" | "VERTICALCRS" => {
                if node.child("BASEVERTCRS").is_some() {
                    self.derived_vertical_crs(node)?.into()
                } else {
                    self.vertical_crs(node)?
                }
            }
            "COMPD_CS" | "COMPOUNDCRS" => self.compound_crs(node)?,
            "BOUNDCRS" => self.bound_crs(node)?.into(),
            "TIMECRS" => self.temporal_crs(node)?.into(),
            "DERIVEDPROJCRS" => self.derived_projected_crs(node)?.into(),
            "ENGCRS" | "ENGINEERINGCRS" => self.engineering_crs(node)?.into(),
            "LOCAL_CS" => self.local_crs(node)?.into(),
            "PARAMETRICCRS" => self.parametric_crs(node)?.into(),
            _ => return Ok(None),
        }))
    }

    /// Adds the transformation to WGS 84 that a datum in WKT 1 may have.
    fn with_wkt1_transformation(&mut self, node: &WktNode, crs: Crs) -> Read<Crs> {
        if let Some(parameters) = self.towgs84.take() {
            return checked(node, BoundCrs::from_towgs84(crs, &parameters)).map(Crs::from);
        }
        Ok(match self.horizontal_grids.take() {
            Some(grids) if !grids.is_empty() => BoundCrs::from_nadgrids(crs, &grids).into(),
            _ => crs,
        })
    }

    /// Reads a geodetic CRS. If `is_geocentric` is true, a base CRS without axes
    /// is geocentric.
    fn geodetic_crs(&mut self, node: &WktNode, is_geocentric: bool) -> Read<GeodeticCrs> {
        let datum_node = node.child_of(&["DATUM", "GEODETICDATUM", "TRF"]);
        if datum_node.is_none() {
            required(node, &["DATUM", "ENSEMBLE"]).or_else(|_| required(node, &["ENSEMBLE"]))?;
        }
        let details = self.details(node)?;
        check_cs_node(node, &["GEOGCS", "GEOCCS", "BASEGEODCRS", "BASEGEOGCRS"])?;
        let meridian_node = node.child_of(&["PRIMEM", "PRIMEMERIDIAN"]);
        if meridian_node.is_none() && node.is_one_of(&["GEOGCS", "GEOCCS"]) {
            self.warn(node, ParseErrorKind::MissingNode { keyword: "PRIMEM" })?;
        }
        let unit_kind = if node.is_one_of(&["GEOGCS"]) {
            UnitKind::Angular
        } else {
            UnitKind::Unknown
        };
        let mut angular_unit = self.child_unit(node, unit_kind)?;
        if angular_unit.kind() != UnitKind::Angular {
            angular_unit = UnitOfMeasure::NONE;
        }
        let meridian = match meridian_node {
            Some(node) => Some(self.prime_meridian(node, &angular_unit)?),
            None => None,
        };
        if angular_unit == UnitOfMeasure::NONE {
            angular_unit = meridian.as_ref().map_or(UnitOfMeasure::DEGREE, |meridian| {
                meridian.longitude().unit().clone()
            });
        }
        let mut details = details;
        if self.is_esri
            && let Some(name) = node.children().first()
            && let Some(official) = self.esri_name(name.text(), ObjectKind::GeodeticCrs)
        {
            details.properties = details.properties.with_name(official);
        }
        let datum = self.geodetic_datum_ref(node, datum_node, meridian.as_ref())?;
        let system = if is_geocentric && node.child("CS").is_none() {
            CoordinateSystem::geocentric(UnitOfMeasure::METRE)
        } else {
            let text_system = self.coordinate_system(node, &angular_unit)?;
            self.base_system(node).unwrap_or(text_system)
        };
        check_geodetic_system(node, &system)?;
        let mut properties = details.properties;
        let mut system = system;
        if system.kind() == CoordinateSystemKind::Ellipsoidal {
            (properties, system) = self.checked_system(node, properties, system, &angular_unit)?;
        }
        let crs = checked(node, GeodeticCrs::new(properties, datum, system))?
            .with_implicit_axes(node.child("AXIS").is_none())
            .with_proj_extension(extension(node, "PROJ4").unwrap_or_default());
        Ok(Details::add_domains(
            details.domains,
            crs,
            GeodeticCrs::with_domain,
        ))
    }

    fn geodetic_datum_ref(
        &mut self,
        node: &WktNode,
        datum: Option<&WktNode>,
        meridian: Option<&PrimeMeridian>,
    ) -> Read<DatumRef<GeodeticDatum>> {
        Ok(match datum {
            Some(datum) => self
                .geodetic_datum(datum, meridian, node.child("DYNAMIC"))?
                .into(),
            None => self
                .ensemble(required(node, &["ENSEMBLE"])?, meridian, true)?
                .into(),
        })
    }

    /// Adds a height to a 2D base CRS.
    fn promoted_base(&self, node: &WktNode, crs: GeodeticCrs) -> Read<GeodeticCrs> {
        if crs.coordinate_system().axes().len() != 2 {
            return Ok(crs);
        }
        match self.promoted(node, Crs::from(crs))? {
            Crs::Geodetic(crs) => Ok(crs),
            _ => Err(error(node, ParseErrorKind::UnexpectedContent)),
        }
    }

    fn derived_geodetic_crs(&mut self, node: &WktNode) -> Read<GeodeticCrs> {
        let conversion = self.deriving_conversion(node)?;
        check_cs_node(node, &[])?;
        let system = self.coordinate_system(node, &UnitOfMeasure::NONE)?;
        check_geodetic_system(node, &system)?;
        let is_geocentric = system.kind() == CoordinateSystemKind::Cartesian
            && conversion
                .method()
                .epsg_code()
                .is_some_and(|code| GEOCENTRIC_METHODS.contains(&code));
        let base_node = required(node, &["BASEGEODCRS", "BASEGEOGCRS"])?;
        let is_geocentric = is_geocentric && base_node.is_one_of(&["BASEGEODCRS"]);
        let mut base = self.geodetic_crs(base_node, is_geocentric)?;
        if system.kind() == CoordinateSystemKind::Ellipsoidal && system.axes().len() == 3 {
            base = self.promoted_base(node, base)?;
        }
        let details = self.details(node)?;
        let crs = GeodeticCrs::derived(details.properties, base, conversion, system);
        Ok(Details::add_domains(
            details.domains,
            checked(node, crs)?,
            GeodeticCrs::with_domain,
        ))
    }

    fn projected_crs(&mut self, node: &WktNode) -> Read<ProjectedCrs> {
        let conversion_node = node.child("CONVERSION");
        if conversion_node.is_none() && node.child("PROJECTION").is_none() {
            required(node, &["CONVERSION"])?;
        }
        let base = self.geodetic_crs(
            required(node, &["BASEGEODCRS", "BASEGEOGCRS", "GEOGCS"])?,
            false,
        )?;
        let details = self.details(node)?;
        check_cs_node(node, &["PROJCS", "BASEPROJCRS"])?;
        let name = node.children().first().map_or("", WktNode::text);
        let mut system = self.projected_system(node, conversion_node, name)?;
        let is_cartesian = system.kind() == CoordinateSystemKind::Cartesian;
        let mut found = ProjectedBase {
            name: name.to_owned(),
            base,
            properties: details.properties,
        };
        self.realized_base(&mut found);
        if let Some(official) = self.esri_projected_name(&found.name, &system) {
            found.properties = found.properties.with_name(official.as_str());
            found.name = official;
        }
        let ProjectedBase {
            name,
            mut base,
            properties,
        } = found;
        let is_pseudo_mercator = is_cartesian
            && (conversion_node.is_none() && is_web_mercator(node)?
                || is_equivalent_name(&name, "WGS_84_Pseudo_Mercator")
                || is_equivalent_name(&name, "WGS_1984_Web_Mercator"));
        let mut linear = UnitOfMeasure::METRE;
        let conversion = if is_pseudo_mercator {
            self.towgs84 = None;
            base = GeodeticCrs::epsg_4326();
            checked(node, pseudo_mercator())?
        } else if let Some(node) = conversion_node {
            self.conversion(node, &linear, &UnitOfMeasure::DEGREE)?
        } else {
            linear = self.child_unit(node, UnitKind::Linear)?;
            let angular = first_unit(base.coordinate_system());
            let units = DefaultUnits {
                linear: &linear,
                angular: &angular,
            };
            self.projection(node, &base, &units)?
        };
        // Some methods have their own axes if the text gives none, also in the
        // base of a derived projected CRS.
        if !is_pseudo_mercator && node.child("CS").is_none() && node.child("AXIS").is_none() {
            system = checked(node, usual_system(&conversion, &linear))?.unwrap_or(system);
        }
        if system.kind() != CoordinateSystemKind::Cartesian {
            return Err(error(node, ParseErrorKind::UnsuitableCoordinateSystem));
        }
        if system.axes().len() == 3 && !is_pseudo_mercator {
            base = self.promoted_base(node, base)?;
        }
        let crs = ProjectedCrs::new(properties, base, conversion, system);
        // Without an AXIS node the axes were not given. Upstream marks the
        // CRS as such, but not the ready-made Pseudo-Mercator one.
        let is_implicit = !is_pseudo_mercator && node.child("AXIS").is_none();
        let mut crs = checked(node, crs)?.with_implicit_axes(is_implicit);
        if !is_pseudo_mercator {
            crs = crs.with_proj_extension(extension(node, "PROJ4").unwrap_or_default());
        }
        Ok(Details::add_domains(
            details.domains,
            crs,
            ProjectedCrs::with_domain,
        ))
    }

    /// Reads the axes of a projected CRS. A base CRS has none, but its
    /// conversion may tell the unit.
    fn projected_system(
        &mut self,
        node: &WktNode,
        conversion: Option<&WktNode>,
        name: &str,
    ) -> Read<CoordinateSystem> {
        if let Some(conversion) = conversion
            && node.child("CS").is_none()
            && node.is_one_of(&["BASEPROJCRS"])
        {
            if let Some(system) = self.projected_base_system(node, name) {
                return Ok(system);
            }
            let conversion =
                self.conversion(conversion, &UnitOfMeasure::METRE, &UnitOfMeasure::DEGREE)?;
            let mut units = conversion
                .values()
                .iter()
                .filter_map(|value| value.value.as_measure())
                .map(Measure::unit)
                .filter(|unit| unit.kind() == UnitKind::Linear);
            if let Some(unit) = units.next()
                && units.all(|other| other == unit)
            {
                return Ok(CoordinateSystem::easting_northing(unit.clone()));
            }
        }
        self.coordinate_system(node, &UnitOfMeasure::NONE)
    }

    fn derived_projected_crs(&mut self, node: &WktNode) -> Read<DerivedProjectedCrs> {
        let mut base = self.projected_crs(required(node, &["BASEPROJCRS"])?)?;
        let linear = self.child_unit(node, UnitKind::Unknown)?;
        let angular = first_unit(base.base().coordinate_system());
        let conversion =
            self.conversion(required(node, &["DERIVINGCONVERSION"])?, &linear, &angular)?;
        check_cs_node(node, &[])?;
        let system = self.coordinate_system(node, &UnitOfMeasure::NONE)?;
        if system.axes().len() == 3 && base.coordinate_system().axes().len() == 2 {
            let promoted = self.promoted(node, Crs::from(base.clone()))?;
            if let Crs::Projected(promoted) = promoted {
                base = promoted;
            }
        }
        let details = self.details(node)?;
        Ok(Details::add_domains(
            details.domains,
            DerivedProjectedCrs::new(details.properties, base, conversion, system),
            DerivedProjectedCrs::with_domain,
        ))
    }

    /// Reads a vertical CRS. The result is a bound CRS if a grid with the height
    /// of the geoid is given.
    pub(super) fn vertical_crs(&mut self, node: &WktNode) -> Read<Crs> {
        let vertical_node = node.child_of(&["VDATUM", "VERT_DATUM", "VERTICALDATUM", "VRF"]);
        let geodetic_node = node.child("DATUM").filter(|_| node.is_one_of(&["VERTCS"]));
        let is_esri = node.children_named("PARAMETER").any(|parameter| {
            matches!(parameter.children(), [name, _] if name.value() == "\"Vertical_Shift\"")
        });
        self.is_esri |= is_esri;
        let mut datum: DatumRef<VerticalDatum> = if let Some(geodetic) = geodetic_node {
            let geodetic = self.geodetic_datum(geodetic, None, None)?;
            VerticalDatum::new(ObjectProperties::new(geodetic.properties().name()))
                .with_wkt1_type(ELLIPSOIDAL_HEIGHT_TYPE)
                .into()
        } else if let Some(vertical) = vertical_node {
            self.vertical_datum(vertical, node.child("DYNAMIC"))?.into()
        } else {
            let ensemble = node.child("ENSEMBLE");
            let missing = ParseErrorKind::MissingNode { keyword: "VDATUM" };
            self.ensemble(ensemble.ok_or_else(|| error(node, missing))?, None, false)?
                .into()
        };
        check_cs_node(node, &["VERT_CS", "VERTCS", "BASEVERTCRS"])?;
        let mut system = self.coordinate_system(node, &UnitOfMeasure::NONE)?;
        let (Some(axis), CoordinateSystemKind::Vertical) =
            (system.axes().first().cloned(), system.kind())
        else {
            return Err(error(node, ParseErrorKind::UnsuitableCoordinateSystem));
        };
        let is_ellipsoidal = datum
            .as_datum()
            .is_some_and(|datum| datum.wkt1_type() == ELLIPSOIDAL_HEIGHT_TYPE);
        if is_ellipsoidal && axis.direction() == AxisDirection::Up {
            system = ellipsoidal_height(axis.unit().clone());
        }
        let Details {
            mut properties,
            domains,
            ..
        } = self.details(node)?;
        if self.is_esri
            && let Some(name) = node.children().first()
            && let Some(official) = self.esri_name(name.text(), ObjectKind::VerticalCrs)
        {
            properties = properties.with_name(official);
        }
        let mut models = Vec::new();
        if node.is_one_of(&["VERT_CS", "VERTCS"])
            && let Some(model) = self.navd88_geoid(properties.name())
        {
            properties = navd88_properties(properties, &axis);
            datum =
                VerticalDatum::new(with_epsg("North American Vertical Datum 1988", 5103)).into();
            models.push(ObjectProperties::new(model.to_ascii_uppercase()));
        }
        if node.child("GEOIDMODEL").is_some() {
            models.clear();
        }
        for model in node.children_named("GEOIDMODEL") {
            if !model.children().is_empty() {
                models.push(self.properties(model)?);
            }
        }
        let mut crs = checked(
            node,
            VerticalCrs::new(properties, datum.clone(), system.clone()),
        )?;
        if !models.is_empty() {
            let placeholder = VerticalCrs::new(ObjectProperties::default(), datum, system);
            let placeholder: Arc<Crs> = Arc::new(checked(node, placeholder)?.into());
            for model in models {
                crs = crs.with_geoid_model(Transformation::new(
                    model,
                    Arc::clone(&placeholder),
                    Arc::clone(&placeholder),
                    OperationMethod::new(ObjectProperties::default()),
                    Vec::new(),
                ));
            }
        }
        let crs = Details::add_domains(domains, crs, VerticalCrs::with_domain).into();
        match vertical_node.and_then(|node| extension(node, "PROJ4_GRIDS")) {
            Some(grids) if !REPLACED_GEOID_GRIDS.contains(&grids) => {
                self.with_geoid_grids(node, crs, grids)
            }
            _ => Ok(crs),
        }
    }

    /// The name of the geoid model that some names of NAVD88 contain.
    fn navd88_geoid(&self, name: &str) -> Option<String> {
        const PREFIXES: [&str; 4] = [
            "NAVD88 - ",
            "NAVD88 via ",
            "NAVD88 height - ",
            "NAVD88 height (ftUS) - ",
        ];
        let model = PREFIXES
            .iter()
            .find_map(|prefix| name.strip_prefix(prefix))
            .and_then(|rest| rest.split([' ', '(']).next())
            .filter(|model| !model.is_empty());
        if let Some(model) = model {
            return Some(model.to_owned());
        }
        let is_nad83 = self
            .compound_geographic
            .as_ref()
            .is_some_and(|crs| crs.properties().name().starts_with("NAD83"));
        let starts_with = |text: &str, start: &str| {
            text.get(..start.len())
                .is_some_and(|found| found.eq_ignore_ascii_case(start))
        };
        if !is_nad83 || !starts_with(name, "Geoid") {
            return None;
        }
        let name = name.replace(' ', "");
        // `Geoid2012` is the same as `Geoid12`.
        let year = name.get(7..).filter(|rest| {
            starts_with(&name, "Geoid20")
                && matches!(rest.as_bytes(), [a, b, ..] if a.is_ascii_digit() && b.is_ascii_digit())
        });
        Some(match year {
            Some(year) => format!("Geoid{year}"),
            None => name,
        })
    }

    fn with_geoid_grids(&self, node: &WktNode, crs: Crs, grids: &str) -> Read<Crs> {
        let geographic = self.compound_geographic.as_ref().filter(|crs| {
            crs.prime_meridian().longitude().si_value() == 0.0
                && first_unit(crs.coordinate_system()) == UnitOfMeasure::DEGREE
        });
        let hub: Arc<Crs> = Arc::new(match geographic {
            Some(crs) => self.promoted(node, Crs::from(crs.clone()))?,
            None => GeodeticCrs::epsg_4979().into(),
        });
        let source = checked(node, transformation_source(&crs, &hub))?;
        let name = format!(
            "{} to {} ellipsoidal height",
            source.properties().name(),
            hub.properties().name()
        );
        let transformation = Transformation::height_to_geographic_3d(
            ObjectProperties::new(name),
            Arc::new(source),
            Arc::clone(&hub),
            grids,
        );
        Ok(BoundCrs::new(ObjectProperties::default(), crs, hub, transformation).into())
    }

    fn derived_vertical_crs(&mut self, node: &WktNode) -> Read<VerticalCrs> {
        let base_node = required(node, &["BASEVERTCRS"])?;
        let base = self.vertical_crs(base_node)?;
        let base = base
            .vertical_crs()
            .ok_or_else(|| error(base_node, ParseErrorKind::UnexpectedContent))?;
        let conversion = self.deriving_conversion(node)?;
        check_cs_node(node, &[])?;
        let system = self.coordinate_system(node, &UnitOfMeasure::NONE)?;
        let details = self.details(node)?;
        let crs = VerticalCrs::derived(details.properties, base.clone(), conversion, system);
        Ok(Details::add_domains(
            details.domains,
            checked(node, crs)?,
            VerticalCrs::with_domain,
        ))
    }

    fn compound_crs(&mut self, node: &WktNode) -> Read<Crs> {
        let mut components = Vec::new();
        for child in node.children() {
            if let Some(crs) = self.crs(child)? {
                if components.is_empty() {
                    self.compound_geographic = crs.geographic_crs().cloned();
                }
                components.push(Arc::new(crs));
            }
        }
        let details = self.details(node)?;
        let crs = if node.is_one_of(&["COMPD_CS"]) {
            let source = self.lookup.map(|lookup| lookup as _);
            checked(
                node,
                CompoundCrs::new_or_3d(details.properties, components, source),
            )?
        } else {
            checked(node, CompoundCrs::new(details.properties, components))?.into()
        };
        Ok(match crs {
            Crs::Compound(crs) => {
                Details::add_domains(details.domains, crs, CompoundCrs::with_domain).into()
            }
            crs => crs,
        })
    }

    fn temporal_crs(&mut self, node: &WktNode) -> Read<TemporalCrs> {
        let base = match node.child("BASETIMECRS") {
            Some(base) => Some((self.temporal_crs(base)?, self.deriving_conversion(node)?)),
            None => None,
        };
        check_cs_node(node, &["BASETIMECRS"])?;
        let system = self.coordinate_system(node, &UnitOfMeasure::NONE)?;
        let details = self.details(node)?;
        let crs = match base {
            Some((base, conversion)) => {
                TemporalCrs::derived(details.properties, base, conversion, system)
            }
            None => {
                let datum = self.temporal_datum(required(node, &["TDATUM", "TIMEDATUM"])?)?;
                TemporalCrs::new(details.properties, datum, system)
            }
        };
        Ok(Details::add_domains(
            details.domains,
            checked(node, crs)?,
            TemporalCrs::with_domain,
        ))
    }

    fn parametric_crs(&mut self, node: &WktNode) -> Read<ParametricCrs> {
        let base = match node.child("BASEPARAMCRS") {
            Some(base) => Some((self.parametric_crs(base)?, self.deriving_conversion(node)?)),
            None => None,
        };
        check_cs_node(node, &["BASEPARAMCRS"])?;
        let system = self.coordinate_system(node, &UnitOfMeasure::NONE)?;
        let details = self.details(node)?;
        let crs = match base {
            Some((base, conversion)) => {
                ParametricCrs::derived(details.properties, base, conversion, system)
            }
            None => {
                let datum =
                    self.parametric_datum(required(node, &["PDATUM", "PARAMETRICDATUM"])?)?;
                ParametricCrs::new(details.properties, datum, system)
            }
        };
        Ok(Details::add_domains(
            details.domains,
            checked(node, crs)?,
            ParametricCrs::with_domain,
        ))
    }

    fn engineering_crs(&mut self, node: &WktNode) -> Read<EngineeringCrs> {
        let base = match node.child("BASEENGCRS") {
            Some(base) => Some((self.engineering_crs(base)?, self.deriving_conversion(node)?)),
            None => None,
        };
        check_cs_node(node, &["BASEENGCRS"])?;
        let system = self.coordinate_system(node, &UnitOfMeasure::NONE)?;
        let details = self.details(node)?;
        let crs = match base {
            Some((base, conversion)) => {
                EngineeringCrs::derived(details.properties, base, conversion, system)
            }
            None => {
                let datum =
                    self.engineering_datum(required(node, &["EDATUM", "ENGINEERINGDATUM"])?)?;
                EngineeringCrs::new(details.properties, datum, system)
            }
        };
        Ok(Details::add_domains(
            details.domains,
            crs,
            EngineeringCrs::with_domain,
        ))
    }

    /// Reads an engineering CRS from WKT 1.
    fn local_crs(&mut self, node: &WktNode) -> Read<EngineeringCrs> {
        let system = self.coordinate_system(node, &UnitOfMeasure::NONE)?;
        let datum = match node.child("LOCAL_DATUM") {
            Some(datum) => self.properties(datum)?,
            None => ObjectProperties::new(EngineeringDatum::UNKNOWN),
        };
        let details = self.details(node)?;
        Ok(Details::add_domains(
            details.domains,
            EngineeringCrs::new(details.properties, EngineeringDatum::new(datum), system),
            EngineeringCrs::with_domain,
        ))
    }
}

fn check_geodetic_system(node: &WktNode, system: &CoordinateSystem) -> Read<()> {
    let is_geographic = node.is_one_of(&["GEOGCRS", "GEOGRAPHICCRS", "BASEGEOGCRS"]);
    let fits = match system.kind() {
        CoordinateSystemKind::Ellipsoidal => !node.is_one_of(&["GEOCCS"]),
        CoordinateSystemKind::Cartesian => !is_geographic && system.axes().len() == 3,
        CoordinateSystemKind::Spherical => !is_geographic,
        _ => false,
    };
    if fits {
        Ok(())
    } else {
        Err(error(node, ParseErrorKind::UnsuitableCoordinateSystem))
    }
}

fn pseudo_mercator() -> Result<Conversion, crate::CoreError> {
    let degrees = Measure::new(0.0, UnitOfMeasure::DEGREE);
    let metres = Measure::new(0.0, UnitOfMeasure::METRE);
    Conversion::from_method_code(
        ObjectProperties::new("unknown"),
        codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR,
        vec![degrees.clone(), degrees, metres.clone(), metres],
    )
}

/// The axes that a projection usually has, if they are not east and north.
fn usual_system(
    conversion: &Conversion,
    unit: &UnitOfMeasure,
) -> Result<Option<CoordinateSystem>, crate::CoreError> {
    let unit = unit.clone();
    let degrees = |code| {
        conversion
            .measure(code)
            .map_or(0.0, |value| value.convert_to(&UnitOfMeasure::DEGREE))
    };
    Ok(match conversion.method().epsg_code() {
        Some(codes::METHOD_KROVAK) => {
            let axis =
                |name, direction, unit| Axis::new(ObjectProperties::new(name), "", direction, unit);
            Some(CoordinateSystem::new(
                CoordinateSystemKind::Cartesian,
                ObjectProperties::default(),
                vec![
                    axis("Southing", AxisDirection::South, unit.clone()),
                    axis("Westing", AxisDirection::West, unit),
                ],
            )?)
        }
        Some(
            codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A
            | codes::METHOD_LAMBERT_AZIMUTHAL_EQUAL_AREA,
        ) => {
            let latitude = degrees(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN);
            if (latitude - 90.0).abs() < 1e-10 {
                Some(CoordinateSystem::north_pole(unit))
            } else if (latitude - -90.0).abs() < 1e-10 {
                Some(CoordinateSystem::south_pole(unit))
            } else {
                None
            }
        }
        Some(codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_B) => {
            let latitude = degrees(codes::PARAMETER_LATITUDE_STD_PARALLEL);
            if latitude > 0.0 {
                Some(CoordinateSystem::north_pole(unit))
            } else if latitude < 0.0 {
                Some(CoordinateSystem::south_pole(unit))
            } else {
                None
            }
        }
        Some(codes::METHOD_TRANSVERSE_MERCATOR_SOUTH_ORIENTATED) => {
            Some(CoordinateSystem::westing_southing(unit))
        }
        _ => None,
    })
}

fn with_epsg(name: &str, code: u32) -> ObjectProperties {
    ObjectProperties::new(name).with_id(Identifier::new(Identifier::EPSG, code))
}

/// Gives a CRS that names a geoid model the usual name of NAVD88 heights.
fn navd88_properties(properties: ObjectProperties, axis: &Axis) -> ObjectProperties {
    if axis.direction() != AxisDirection::Up {
        return properties;
    }
    let (name, code) = match axis.unit().name() {
        "metre" => ("NAVD88 height", 5703),
        "US survey foot" => ("NAVD88 height (ftUS)", 6360),
        _ => return properties,
    };
    let has_id = !properties.identifiers().is_empty();
    let properties = properties.with_name(name);
    if has_id {
        properties
    } else {
        properties.with_id(Identifier::new(Identifier::EPSG, code))
    }
}

// Upstream: PROJ/src/iso19111/io.cpp

//! What the reader asks a catalog: official names, and definitions that the
//! text leaves out.

use std::sync::Arc;

use super::property::identifier;
use super::{Read, State, checked};
use crate::ParseErrorKind;
use crate::catalog::lookup::authority_code;
use crate::catalog::{AuthorityCode, NameType, ObjectKind};
use crate::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use crate::crs::{Crs, GeodeticCrs};
use crate::datum::{GeodeticDatum, PrimeMeridian};
use crate::metadata::{Identifier, is_equivalent_name};
use crate::object::{Criterion, ObjectProperties};
use crate::unit::UnitOfMeasure;
use crate::wkt::WktNode;

const WGS_84: &str = "World Geodetic System 1984";
const ETRS89: &str = "European Terrestrial Reference System 1989";

/// What a text says about a CRS before the catalog is asked.
pub(super) struct ProjectedBase {
    /// The name of the CRS.
    pub name: String,
    /// Its base CRS.
    pub base: GeodeticCrs,
    /// Its name and identifiers.
    pub properties: ObjectProperties,
}

impl State<'_> {
    /// The official ESRI name, if the catalog knows `name`.
    pub(super) fn esri_name(&self, name: &str, kind: ObjectKind) -> Option<String> {
        Some(self.lookup?.esri(name, kind)?.name)
    }

    /// The official name and the identifier of an ESRI name.
    pub(super) fn official(&self, name: &str, kind: ObjectKind) -> Option<(String, Identifier)> {
        let found = self.lookup?.esri(name, kind)?;
        let id = Identifier::new(found.id.authority(), found.id.code());
        Some((found.name, id))
    }

    /// Replaces the names of a geodetic datum that WKT 1 and Esri use.
    pub(super) fn geodetic_datum_properties(
        &mut self,
        node: &WktNode,
        properties: ObjectProperties,
        meridian: Option<&PrimeMeridian>,
    ) -> ObjectProperties {
        let name = node.children().first().map_or("", WktNode::text);
        let known = match name {
            "WGS_1984" | "World Geodetic System 1984 ensemble" => Some(WGS_84),
            "European Terrestrial Reference System 1989 ensemble" => Some(ETRS89),
            "Greenland Reference 1996 ensemble" => Some("Greenland 1996"),
            _ => None,
        };
        if let Some(name) = known {
            return properties.with_name(name);
        }
        // Signs of Esri, which the catalog can confirm.
        let mut official = None;
        if self.may_be_esri && !self.is_esri && !name.starts_with("D_") {
            official = self.official(name, ObjectKind::GeodeticDatum);
            if official.is_some() {
                self.may_be_esri = false;
                self.is_esri = true;
            }
        }
        if !name.starts_with("D_") && !self.is_esri {
            if name.contains('_')
                && let Some(found) = self.datum_by_name(node, name, &properties)
            {
                // Likely from WKT 1.
                return found;
            }
            return properties;
        }
        self.is_esri = true;
        let epsg = |name: &str, code: u32| {
            properties
                .clone()
                .with_name(name)
                .replace_id(Identifier::new(Identifier::EPSG, code))
        };
        match name {
            "D_WGS_1984" => return epsg(WGS_84, 6326),
            "D_ETRS_1989" => return epsg(ETRS89, 6258),
            "D_unknown" => return properties.with_name("unknown"),
            "D_Unknown_based_on_WGS_84_ellipsoid" => {
                return properties.with_name("Unknown based on WGS 84 ellipsoid");
            }
            _ => {}
        }
        let official = official.or_else(|| self.official(name, ObjectKind::GeodeticDatum));
        let Some((mut official, id)) = official else {
            // Such as `D_GDA2020`, which has no ESRI alias of its own.
            return name
                .strip_prefix("D_")
                .and_then(|plain| self.datum_by_name(node, plain, &properties))
                .unwrap_or_else(|| properties.with_name(name));
        };
        if let Some(meridian) = meridian
            && meridian.properties().name() != "Greenwich"
            && let Some(lookup) = self.lookup
        {
            let with_meridian = format!("{official} ({})", meridian.properties().name());
            if lookup.get(lookup.catalog().is_known_datum_name(&with_meridian)) == Some(true) {
                official = with_meridian;
            }
        }
        properties.with_name(official).replace_id(id)
    }

    /// The datum of the catalog with a name or an alias, or with the
    /// identifier of the text.
    fn datum_by_name(
        &self,
        node: &WktNode,
        name: &str,
        properties: &ObjectProperties,
    ) -> Option<ObjectProperties> {
        let lookup = self.lookup?;
        let types = [NameType::GeodeticDatum];
        let hits = lookup.find("", name, &types, true, Some(1));
        let Some(hit) = hits.first() else {
            // The official name of the datum of the `AUTHORITY` node.
            let id = identifier(Some(node), node.child("AUTHORITY")?, self.lookup)?;
            let datum = lookup.get(lookup.catalog().geodetic_datum(&authority_code(&id)?))?;
            return Some(properties.clone().with_name(datum.properties().name()));
        };
        let datum: Arc<GeodeticDatum> = lookup.get(lookup.catalog().geodetic_datum(&hit.id))?;
        let official = datum.properties().name();
        let ids = datum.properties().identifiers();
        let is_alias = || {
            let [id] = ids else {
                return false;
            };
            authority_code(id)
                .and_then(|id| {
                    lookup.get(lookup.catalog().aliases(
                        ObjectKind::GeodeticDatum,
                        Some(&id),
                        official,
                    ))
                })
                .is_some_and(|aliases| aliases.iter().any(|alias| is_equivalent_name(name, alias)))
        };
        if !is_equivalent_name(name, official) && !is_alias() {
            return None;
        }
        let found = properties.clone().with_name(official);
        Some(match ids {
            [id] => {
                let code_space = id.code_space().unwrap_or_default();
                found.replace_id(Identifier::new(code_space, id.code()))
            }
            _ => found,
        })
    }

    /// The axes of a base CRS that the text identifies but does not describe.
    pub(super) fn base_system(&self, node: &WktNode) -> Option<CoordinateSystem> {
        let lookup = self.lookup?;
        if node.child("CS").is_some() || !node.is_one_of(&["BASEGEODCRS"]) {
            return None;
        }
        let ids = node.children().iter().filter_map(|child| {
            child
                .is_one_of(&["ID", "AUTHORITY"])
                .then(|| identifier(Some(node), child, self.lookup))?
        });
        ids.filter_map(|id| lookup.get(lookup.catalog().geodetic_crs(&authority_code(&id)?)))
            .last()
            .map(|crs| crs.coordinate_system().clone())
    }

    /// Compares the axes of a geographic CRS with those of its authority.
    /// Returns the axes and properties to use.
    pub(super) fn checked_system(
        &mut self,
        node: &WktNode,
        properties: ObjectProperties,
        system: CoordinateSystem,
        angular_unit: &UnitOfMeasure,
    ) -> Read<(ObjectProperties, CoordinateSystem)> {
        let found = self.lookup.and_then(|lookup| {
            let id = authority_code(properties.identifiers().first()?)?;
            lookup.get(lookup.catalog().geographic_crs(&id))
        });
        let Some(found) = found else {
            return Ok((properties, system));
        };
        let known = found.coordinate_system();
        let has_axes = node.child("CS").is_some() || node.child("AXIS").is_some();
        if has_axes && !system.is_equivalent_to(known, Criterion::Equivalent) {
            return if self.unsets_identifiers {
                self.warn(node, ParseErrorKind::IncompatibleIdentifier)?;
                Ok((properties.without_ids(), system))
            } else {
                Ok((properties, system))
            };
        }
        let mut altered = known.clone();
        let mut properties = properties;
        if node.child("UNIT").is_some() {
            altered = known.with_angular_unit(angular_unit);
            if self.unsets_identifiers && !altered.is_equivalent_to(known, Criterion::Equivalent) {
                self.warn(node, ParseErrorKind::IncompatibleIdentifier)?;
                properties = properties.without_ids();
            }
        }
        Ok((properties, altered))
    }

    /// The axes of the base CRS of a derived projected CRS, which the catalog
    /// knows by identifier or name.
    pub(super) fn projected_base_system(
        &self,
        node: &WktNode,
        name: &str,
    ) -> Option<CoordinateSystem> {
        let lookup = self.lookup?;
        let by_id = node
            .child("ID")
            .and_then(|child| identifier(Some(node), child, self.lookup))
            .and_then(|id| lookup.get(lookup.catalog().projected_crs(&authority_code(&id)?)));
        let found = by_id.or_else(|| {
            match lookup
                .find("", name, &[NameType::ProjectedCrs], false, Some(2))
                .as_slice()
            {
                [hit] => lookup.get(lookup.catalog().projected_crs(&hit.id)),
                _ => None,
            }
        });
        Some(found?.coordinate_system().clone())
    }

    /// Follows the moves of EPSG from ETRS89 to national realizations.
    pub(super) fn realized_base(&self, crs: &mut ProjectedBase) {
        let Some(lookup) = self.lookup else {
            return;
        };
        let base_name = crs.base.properties().name();
        let is_poland = if self.is_esri {
            crs.name == "ETRF2000-PL_CS92"
                && (base_name == "GCS_ETRF2000-PL" || base_name == "ETRF2000-PL")
        } else {
            crs.name == "ETRF2000-PL / CS92" && base_name == "ETRF2000-PL"
        };
        if is_poland {
            let id = AuthorityCode::new(Identifier::EPSG, "2180");
            if let Some(found) = lookup.get(lookup.catalog().projected_crs(&id)) {
                crs.properties = crs.properties.clone().with_name(found.properties().name());
                crs.base = (**found.base()).clone();
            }
            return;
        }
        let is_etrs89 = (crs.name.starts_with("ETRS89 / ")
            || self.is_esri && crs.name.starts_with("ETRS_1989_"))
            && base_name == "ETRS89";
        let is_moved = (is_etrs89 || crs.name.starts_with("ETRF2000-PL /"))
            && crs.base.is_geographic()
            && crs.base.base().is_none()
            && crs.base.coordinate_system().axes().len() == 2;
        if !is_moved {
            return;
        }
        let hits = lookup.find(
            Identifier::EPSG,
            &crs.name,
            &[NameType::ProjectedCrs],
            false,
            None,
        );
        for hit in hits.iter().filter(|hit| hit.matched == crs.name) {
            let Some(found) = lookup.get(lookup.catalog().projected_crs(&hit.id)) else {
                continue;
            };
            let base = found.base();
            if base.properties().name() != crs.base.properties().name()
                && base.is_equivalent_to(
                    &crs.base,
                    Criterion::EquivalentExceptAxisOrder,
                    Some(lookup),
                )
            {
                crs.properties = crs.properties.clone().with_name(found.properties().name());
                crs.base = (**base).clone();
                return;
            }
        }
    }

    /// The official name of a projected CRS of Esri.
    pub(super) fn esri_projected_name(
        &self,
        name: &str,
        system: &CoordinateSystem,
    ) -> Option<String> {
        const US_FOOT: f64 = 12.0 / 39.37;
        if !self.is_esri || system.kind() != CoordinateSystemKind::Cartesian {
            return None;
        }
        let official = self.esri_name(name, ObjectKind::ProjectedCrs)?;
        // Names of state planes in feet may lack the ending that says so.
        let is_in_feet = system
            .axes()
            .first()
            .is_some_and(|axis| (axis.unit().conversion_to_si() - US_FOOT).abs() < 1e-10 * US_FOOT);
        if name.contains("_FIPS_")
            && !name.contains("_Feet")
            && is_in_feet
            && let Some(official) =
                self.esri_name(&format!("{name}_Feet"), ObjectKind::ProjectedCrs)
        {
            return Some(official);
        }
        Some(official)
    }

    /// Takes the members of an ensemble that the text does not give.
    pub(super) fn ensemble_members(
        &self,
        node: &WktNode,
        name: &str,
    ) -> Read<Vec<crate::datum::Datum>> {
        let missing = || super::error(node, ParseErrorKind::EmptyEnsemble);
        let lookup = self.lookup.ok_or_else(missing)?;
        let hits = lookup.find("", name, &[NameType::DatumEnsemble], true, Some(1));
        let ensemble = hits
            .first()
            .and_then(|hit| lookup.get(lookup.catalog().datum_ensemble(&hit.id)))
            .ok_or_else(missing)?;
        Ok(ensemble.members().to_vec())
    }

    /// `crs` as a CRS with a height, with the 3D form of the catalog.
    pub(super) fn promoted(&self, node: &WktNode, crs: Crs) -> Read<Crs> {
        let source = self.lookup.map(|lookup| lookup as _);
        checked(node, crs.promote_to_3d(None, source))
    }
}

// Upstream: PROJ/src/iso19111/factory.cpp lines 5700-6100

//! Projected, derived projected, and compound CRSs.

use std::sync::Arc;

use projrs_core::catalog::CatalogError;
use projrs_core::conversion::Conversion;
use projrs_core::crs::{CompoundCrs, Crs, DerivedProjectedCrs, ProjectedCrs};
use projrs_core::object::ObjectProperties;

use crate::row::{RowSource, TableId};

use super::crs::rebind;
use super::{Builder, is_set, text};
use crate::values::row_text;

impl<R: RowSource> Builder<'_, R> {
    /// A projected CRS in this authority.
    pub(super) fn projected_crs(&self, code: &str) -> Result<Arc<ProjectedCrs>, CatalogError> {
        const KIND: &str = "projected CRS";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.projected_crs,
            || {
                let row = self.need(TableId::ProjectedCrs, code, KIND)?;
                let name = text(row.value(2));
                let properties = self.properties(code, name, is_set(row.value(11)), None);
                let build = |base, conversion, system| {
                    let mut crs = ProjectedCrs::new(properties, base, conversion, system)
                        .map_err(|problem| self.invalid(code, KIND, problem))?;
                    for domain in self.usages("projected_crs", code)? {
                        crs = crs.with_domain(domain);
                    }
                    Ok(crs)
                };
                let definition = text(row.value(10));
                if !definition.is_empty() {
                    match self.definition(definition, code, KIND)? {
                        Crs::Projected(crs) => {
                            let conversion = rename(crs.conversion(), name);
                            let system = crs.coordinate_system().clone();
                            return build(Arc::clone(crs.base()), conversion, system).map(Arc::new);
                        }
                        Crs::Bound(bound) => {
                            if let Crs::Projected(crs) = bound.base().as_ref() {
                                // Upstream keeps the name of the conversion here.
                                let renamed = build(
                                    Arc::clone(crs.base()),
                                    Arc::clone(crs.conversion()),
                                    crs.coordinate_system().clone(),
                                )?;
                                if let Crs::Projected(crs) = rebind(&bound, Crs::Projected(renamed))
                                {
                                    return Ok(Arc::new(crs));
                                }
                            }
                        }
                        _ => {}
                    }
                    let reason = "text_definition does not define a ProjectedCRS";
                    return Err(self.invalid(code, KIND, reason));
                }
                let system = self
                    .at(text(row.value(4)))
                    .coordinate_system(&row_text(row.value(5)))?;
                let base = self
                    .at(text(row.value(6)))
                    .geodetic_crs(&row_text(row.value(7)))?;
                let conversion = self
                    .at(text(row.value(8)))
                    .conversion(&row_text(row.value(9)))?;
                build(base, with_name(conversion, name), system).map(Arc::new)
            },
        )
    }

    /// A derived projected CRS in this authority.
    pub(super) fn derived_projected_crs(
        &self,
        code: &str,
    ) -> Result<Arc<DerivedProjectedCrs>, CatalogError> {
        const KIND: &str = "derived projected CRS";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.derived_crs,
            || {
                let row = self.need(TableId::DerivedProjectedCrs, code, KIND)?;
                let name = text(row.value(2));
                let definition = text(row.value(10));
                let (base, conversion, system) = if definition.is_empty() {
                    let system = self
                        .at(text(row.value(4)))
                        .coordinate_system(&row_text(row.value(5)))?;
                    let base = self
                        .at(text(row.value(6)))
                        .projected_crs(&row_text(row.value(7)))?;
                    let conversion = self
                        .at(text(row.value(8)))
                        .conversion(&row_text(row.value(9)))?;
                    (base, with_name(conversion, name), system)
                } else {
                    let Crs::DerivedProjected(crs) = self.definition(definition, code, KIND)?
                    else {
                        let reason = "text_definition does not define a DerivedProjectedCRS";
                        return Err(self.invalid(code, KIND, reason));
                    };
                    let conversion = rename(crs.conversion(), name);
                    let system = crs.coordinate_system().clone();
                    (Arc::clone(crs.base()), conversion, system)
                };
                let properties = self.properties(code, name, is_set(row.value(11)), None);
                let mut crs = DerivedProjectedCrs::new(properties, base, conversion, system);
                for domain in self.usages("derived_projected_crs", code)? {
                    crs = crs.with_domain(domain);
                }
                Ok(Arc::new(crs))
            },
        )
    }

    /// A compound CRS in this authority.
    pub(super) fn compound_crs(&self, code: &str) -> Result<Arc<CompoundCrs>, CatalogError> {
        const KIND: &str = "compound CRS";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.compound_crs,
            || {
                let row = self.need(TableId::CompoundCrs, code, KIND)?;
                // No compound part, so a row that names itself cannot loop.
                let horizontal = self
                    .at(text(row.value(4)))
                    .crs_of_kind(&row_text(row.value(5)), false)?;
                let vertical = self
                    .at(text(row.value(6)))
                    .vertical_crs(&row_text(row.value(7)))?;
                let properties =
                    self.properties(code, text(row.value(2)), is_set(row.value(8)), None);
                let parts = vec![
                    Arc::new(horizontal),
                    Arc::new(Crs::Vertical((*vertical).clone())),
                ];
                let mut crs = CompoundCrs::new(properties, parts)
                    .map_err(|problem| self.invalid(code, KIND, problem))?;
                for domain in self.usages("compound_crs", code)? {
                    crs = crs.with_domain(domain);
                }
                Ok(Arc::new(crs))
            },
        )
    }
}

/// A conversion from a text: "unnamed" becomes the name of the CRS.
fn rename(conversion: &Arc<Conversion>, name: &str) -> Arc<Conversion> {
    if conversion.properties().name() != "unnamed" {
        return Arc::clone(conversion);
    }
    Arc::new(Conversion::new(
        ObjectProperties::new(name),
        conversion.method().clone(),
        conversion.values().to_vec(),
    ))
}

/// A conversion from a row: the same, but it keeps its other properties.
fn with_name(conversion: Arc<Conversion>, name: &str) -> Arc<Conversion> {
    if conversion.properties().name() == "unnamed" {
        Arc::new(conversion.with_name(name))
    } else {
        conversion
    }
}

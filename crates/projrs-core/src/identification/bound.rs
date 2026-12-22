// Upstream: PROJ/src/iso19111/crs.cpp lines 6345-6500

//! Finding catalog entries for a bound CRS.
//!
//! Upstream compares the transformation with the operations of Phase 2 from
//! the base CRS to WGS 84. When an operation matches, the entry gets the
//! confidence of the base, and often the transformation of the catalog. This
//! port does what upstream does when no operation matches: it keeps the
//! transformation of the input, with a confidence of at most 70.
//! `docs/test-coverage.toml` lists what this leaves out.

use std::sync::Arc;

use crate::catalog::CatalogError;
use crate::crs::{BoundCrs, Crs, GeodeticCrs};
use crate::identification::{Found, IdentifyCatalog};
use crate::object::{AliasSource, Criterion, ObjectProperties};

impl BoundCrs {
    /// Lists catalog entries for this CRS, with a confidence from 0 to 100.
    ///
    /// Without a catalog, or when the hub is not WGS 84, the list is empty.
    /// Each entry has a geodetic or projected base CRS that
    /// [`Crs::identify`] found, and the transformation of this CRS, with a
    /// confidence of at most 70. Upstream can give more confidence and other
    /// transformations, through operations that are not ported yet.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the catalog cannot be read.
    pub fn identify(
        &self,
        catalog: Option<&dyn IdentifyCatalog>,
    ) -> Result<Vec<Found>, CatalogError> {
        let Some(catalog) = catalog else {
            return Ok(Vec::new());
        };
        let aliases = catalog as &dyn AliasSource;
        let hub = Crs::Geodetic(GeodeticCrs::epsg_4326());
        if !self
            .hub()
            .is_equivalent_to(&hub, Criterion::Equivalent, Some(aliases))
        {
            return Ok(Vec::new());
        }
        Ok(self
            .base()
            .identify(Some(catalog))?
            .into_iter()
            // Only these have a geodetic CRS to start an operation from.
            .filter(|found| matches!(found.crs, Crs::Geodetic(_) | Crs::Projected(_)))
            .map(|found| {
                let crs = BoundCrs::new(
                    ObjectProperties::default(),
                    Arc::new(found.crs),
                    Arc::clone(self.hub()),
                    Arc::clone(self.transformation()),
                );
                Found::new(crs, found.confidence.min(70))
            })
            .collect())
    }
}

// Upstream: PROJ/src/iso19111/crs.cpp lines 1671-1691

//! Finding catalog entries for a CRS of any kind.

use crate::catalog::CatalogError;
use crate::crs::Crs;
use crate::identification::{Found, IdentifyCatalog};

impl Crs {
    /// Lists catalog entries for this CRS, with a confidence from 0 to 100.
    ///
    /// Geodetic, projected, vertical, compound, and bound CRSs have their
    /// own rules. All other kinds give an empty list. A failing catalog is
    /// reported; reading one bad entry is skipped.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the catalog cannot be read.
    pub fn identify(
        &self,
        catalog: Option<&dyn IdentifyCatalog>,
    ) -> Result<Vec<Found>, CatalogError> {
        match self {
            Self::Geodetic(crs) => crs.identify(catalog),
            Self::Projected(crs) => crs.identify(catalog),
            Self::Vertical(crs) => crs.identify(catalog),
            Self::Compound(crs) => crs.identify(catalog),
            Self::Bound(crs) => crs.identify(catalog),
            Self::DerivedProjected(_)
            | Self::Temporal(_)
            | Self::Engineering(_)
            | Self::Parametric(_) => Ok(Vec::new()),
        }
    }
}

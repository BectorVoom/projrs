// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Finds the operations between two CRSs.
//!
//! [`OperationPlanner`] does what upstream's `CoordinateOperationFactory` does
//! with a `CoordinateOperationContext`. Without a catalog it knows only what
//! the two CRSs say.
//!
//! Coordinates can have epochs. If the source and the target epoch differ, the
//! search uses the point motions of the catalog.
//!
//! Not supported yet: geoid models from PROJ.4 grids.

mod bound;
mod combine;
mod compound;
mod compound_pairs;
mod database;
mod dispatch;
mod epochs;
mod filter;
mod geodetic;
mod make;
mod measures;
mod pivot;
mod registry;
mod resolve;
mod settings;
mod sort;
mod vertical;

use std::sync::Arc;

use projrs_core::conversion::CoordinateOperation;
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_core::crs::Crs;
use thiserror::Error;

pub use measures::{grid_names, requires_input_time};
pub use settings::{ExtentUse, GridUse, IntermediateUse, PlannerBuilder, SpatialCriterion};

/// Errors from planning operations.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PlannerError {
    /// An error from `projrs-core`.
    #[error(transparent)]
    Core(#[from] projrs_core::CoreError),
    /// The catalog could not be read.
    #[error(transparent)]
    Catalog(#[from] projrs_core::catalog::CatalogError),
    /// The two CRSs are on different bodies.
    #[error(
        "source and target ellipsoid do not belong to the same celestial body ({from} vs {to})"
    )]
    CelestialBody {
        /// The body of the source.
        from: String,
        /// The body of the target.
        to: String,
    },
    /// The areas of the steps have nothing in common.
    #[error("empty intersection of area of validity of concatenated operations")]
    EmptyIntersection,
    /// The search called itself too often.
    #[error("too deep recursion while searching for operations")]
    TooDeep,
    /// A case that is not ported yet.
    #[error("not supported yet: {0}")]
    Unsupported(&'static str),
}

/// Operations, or why they could not be found.
type Operations = Result<Vec<CoordinateOperation>, PlannerError>;

/// Finds the operations between two CRSs, the best one first.
///
/// Create it with [`OperationPlanner::builder`].
#[derive(Clone, Debug)]
pub struct OperationPlanner {
    settings: settings::Settings,
}

impl OperationPlanner {
    /// Starts with upstream's default settings and no catalog.
    #[must_use]
    pub fn builder() -> PlannerBuilder {
        PlannerBuilder::default()
    }

    /// The operations from `source` to `target`, the best one first.
    ///
    /// # Errors
    /// Returns [`PlannerError`] if the catalog cannot be read, if the CRSs are
    /// on different bodies, or if the case is not supported.
    pub fn operations(&self, source: &Crs, target: &Crs) -> Operations {
        resolve::operations(&self.settings, source, target)
    }

    /// As [`Self::operations`], for coordinates with their epochs.
    ///
    /// # Errors
    /// As [`Self::operations`].
    pub fn operations_between_metadata(
        &self,
        source: &CoordinateMetadata,
        target: &CoordinateMetadata,
    ) -> Operations {
        let mut settings = self.settings.clone();
        settings.source_epoch = source.epoch();
        settings.target_epoch = target.epoch();
        resolve::operations(&settings, source.crs(), target.crs())
    }
}

fn arc(crs: impl Into<Crs>) -> Arc<Crs> {
    Arc::new(crs.into())
}

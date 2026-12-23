// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The settings of upstream's `CoordinateOperationContext`.

use std::fmt;
use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, OperationCatalog};
use projrs_core::metadata::Extent;

use super::OperationPlanner;

/// How the areas of use of the two CRSs are used.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ExtentUse {
    /// Not at all.
    None,
    /// An operation must fit both areas.
    Both,
    /// The common part of both areas is the area of interest.
    Intersection,
    /// The smaller area is the area of interest.
    #[default]
    Smallest,
}

/// How an operation must cover the area of interest.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SpatialCriterion {
    /// Its area must contain the whole area of interest.
    #[default]
    StrictContainment,
    /// Its area must have a part in common with the area of interest.
    PartialIntersection,
}

/// What the availability of grid files means for the results.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum GridUse {
    /// Operations with missing grids come later.
    #[default]
    Sorting,
    /// Operations with missing grids are left out.
    DiscardMissing,
    /// Missing grids do not matter.
    Ignore,
    /// Grids that the catalog knows count as available, and operations with
    /// other missing grids are left out.
    KnownAvailable,
}

/// When to search for a path over a third CRS.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum IntermediateUse {
    /// Always.
    Always,
    /// If there is no direct operation.
    #[default]
    IfNoDirect,
    /// Never.
    Never,
}

type GridCheck = Arc<dyn Fn(&str) -> bool + Send + Sync>;

#[derive(Clone)]
pub(super) struct Settings {
    pub catalog: Option<Arc<dyn OperationCatalog>>,
    /// Which authority's operations are used. Empty means the preferred ones
    /// for the CRSs, `any` means all.
    pub authority: String,
    pub desired_accuracy: f64,
    pub area_of_interest: Option<Extent>,
    pub extent_use: ExtentUse,
    pub spatial_criterion: SpatialCriterion,
    pub grid_use: GridUse,
    pub use_proj_grid_names: bool,
    pub discard_superseded: bool,
    pub allow_ballpark: bool,
    pub ignore_celestial_body: bool,
    pub intermediate_use: IntermediateUse,
    pub intermediates: Vec<AuthorityCode>,
    pub source_epoch: Option<f64>,
    pub target_epoch: Option<f64>,
    pub grid_available: Option<GridCheck>,
}

impl fmt::Debug for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("has_catalog", &self.catalog.is_some())
            .field("authority", &self.authority)
            .field("desired_accuracy", &self.desired_accuracy)
            .field("area_of_interest", &self.area_of_interest)
            .field("extent_use", &self.extent_use)
            .field("spatial_criterion", &self.spatial_criterion)
            .field("grid_use", &self.grid_use)
            .field("intermediate_use", &self.intermediate_use)
            .field("intermediates", &self.intermediates)
            .finish_non_exhaustive()
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            catalog: None,
            authority: String::new(),
            desired_accuracy: 0.0,
            area_of_interest: None,
            extent_use: ExtentUse::default(),
            spatial_criterion: SpatialCriterion::default(),
            grid_use: GridUse::default(),
            use_proj_grid_names: true,
            discard_superseded: true,
            allow_ballpark: true,
            ignore_celestial_body: false,
            intermediate_use: IntermediateUse::default(),
            intermediates: Vec::new(),
            source_epoch: None,
            target_epoch: None,
            grid_available: None,
        }
    }
}

/// Builds an [`OperationPlanner`].
#[derive(Clone, Debug, Default)]
pub struct PlannerBuilder {
    settings: Settings,
}

impl PlannerBuilder {
    /// Searches this catalog.
    #[must_use]
    pub fn catalog(mut self, catalog: Arc<dyn OperationCatalog>) -> Self {
        self.settings.catalog = Some(catalog);
        self
    }

    /// Uses the operations of one authority, or of `any`. By default the
    /// catalog says which authorities suit the CRSs.
    #[must_use]
    pub fn authority(mut self, authority: impl Into<String>) -> Self {
        self.settings.authority = authority.into();
        self
    }

    /// Leaves out operations that are less accurate than this, in metres. 0
    /// means no limit.
    #[must_use]
    pub fn desired_accuracy(mut self, metres: f64) -> Self {
        self.settings.desired_accuracy = metres;
        self
    }

    /// Sets the area where the operations are used.
    #[must_use]
    pub fn area_of_interest(mut self, area: Extent) -> Self {
        self.settings.area_of_interest = Some(area);
        self
    }

    /// Sets how the areas of use of the CRSs are used.
    #[must_use]
    pub fn extent_use(mut self, extent_use: ExtentUse) -> Self {
        self.settings.extent_use = extent_use;
        self
    }

    /// Sets how an operation must cover the area of interest.
    #[must_use]
    pub fn spatial_criterion(mut self, criterion: SpatialCriterion) -> Self {
        self.settings.spatial_criterion = criterion;
        self
    }

    /// Sets what missing grid files mean.
    #[must_use]
    pub fn grid_use(mut self, grid_use: GridUse) -> Self {
        self.settings.grid_use = grid_use;
        self
    }

    /// Says whether a grid file can be read. By default no file can.
    #[must_use]
    pub fn grid_available(mut self, check: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        self.settings.grid_available = Some(Arc::new(check));
        self
    }

    /// Whether grid files have the names that PROJ uses. On by default.
    #[must_use]
    pub fn use_proj_grid_names(mut self, use_them: bool) -> Self {
        self.settings.use_proj_grid_names = use_them;
        self
    }

    /// Whether to leave out operations that others replace. On by default.
    #[must_use]
    pub fn discard_superseded(mut self, discard: bool) -> Self {
        self.settings.discard_superseded = discard;
        self
    }

    /// Whether to return operations that only guess a change of datum. On by
    /// default.
    #[must_use]
    pub fn allow_ballpark(mut self, allow: bool) -> Self {
        self.settings.allow_ballpark = allow;
        self
    }

    /// Whether to connect CRSs on different bodies, such as the Earth and the
    /// Moon. Off by default: they give an error.
    ///
    /// Upstream: the environment variable `PROJ_IGNORE_CELESTIAL_BODY`.
    #[must_use]
    pub fn ignore_celestial_body(mut self, ignore: bool) -> Self {
        self.settings.ignore_celestial_body = ignore;
        self
    }

    /// Sets when to search for a path over a third CRS.
    #[must_use]
    pub fn intermediate_use(mut self, intermediate_use: IntermediateUse) -> Self {
        self.settings.intermediate_use = intermediate_use;
        self
    }

    /// Limits the CRSs in the middle of a path to these.
    #[must_use]
    pub fn intermediates(mut self, intermediates: Vec<AuthorityCode>) -> Self {
        self.settings.intermediates = intermediates;
        self
    }

    /// Sets the epoch of the source coordinates, as a decimal year.
    #[must_use]
    pub fn source_epoch(mut self, year: f64) -> Self {
        self.settings.source_epoch = Some(year);
        self
    }

    /// Sets the epoch of the target coordinates, as a decimal year.
    #[must_use]
    pub fn target_epoch(mut self, year: f64) -> Self {
        self.settings.target_epoch = Some(year);
        self
    }

    /// Creates the planner.
    #[must_use]
    pub fn build(self) -> OperationPlanner {
        OperationPlanner {
            settings: self.settings,
        }
    }
}

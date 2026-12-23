// Upstream: PROJ/src/crs_to_crs.cpp

//! Finding the operations of a [`Transformer`].

use std::sync::Arc;

use projrs_core::catalog::OperationCatalog;
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_core::crs::Crs;
use projrs_core::metadata::Extent;
use projrs_core::user_input::UserObject;
use projrs_ops::planner::{GridUse, OperationPlanner, PlannerError, SpatialCriterion};

use super::areas::{Prepared, prepare};
use super::candidates::Candidates;
use super::{Choice, PlannedOperation, Transformer, grid_check};
use crate::{Context, Error};

/// Where coordinates will be transformed.
///
/// Create it with [`Self::new`]. If the west is larger than the east, the area
/// crosses the antimeridian.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaOfInterest(Extent);

impl AreaOfInterest {
    /// Creates an area from its limits in degrees.
    ///
    /// # Errors
    /// Returns an error if a limit is not a valid longitude or latitude.
    pub fn new(west: f64, south: f64, east: f64, north: f64) -> Result<Self, Error> {
        Ok(Self(Extent::from_bounds(west, south, east, north)?))
    }

    /// Sets the name of the area.
    #[must_use]
    pub fn with_name(self, name: impl Into<String>) -> Self {
        Self(self.0.with_description(name))
    }

    /// The area as an extent.
    #[must_use]
    pub const fn extent(&self) -> &Extent {
        &self.0
    }
}

/// Options for a [`Transformer`] between two CRSs.
#[derive(Clone, Debug)]
pub struct TransformerBuilder {
    context: Context,
    area: Option<AreaOfInterest>,
    authority: Option<String>,
    accuracy: Option<f64>,
    allow_ballpark: bool,
    only_best: Option<bool>,
    force_over: bool,
}

/// Adds `+type=crs` to a PROJ string that stands for a CRS, as upstream's
/// `pj_add_type_crs_if_needed`.
#[must_use]
pub fn with_crs_type(text: &str) -> String {
    let starts = ["proj=", "+proj=", "+init=", "+title="];
    if starts.iter().any(|start| text.starts_with(start)) && !text.contains("type=crs") {
        format!("{text} +type=crs")
    } else {
        text.to_owned()
    }
}

impl TransformerBuilder {
    pub(super) fn new(context: &Context) -> Self {
        Self {
            context: context.clone(),
            area: None,
            authority: None,
            accuracy: None,
            allow_ballpark: true,
            only_best: None,
            force_over: false,
        }
    }

    /// Sets the area of the coordinates. Operations that cannot be used there
    /// are left out.
    #[must_use]
    pub fn area_of_interest(mut self, area: AreaOfInterest) -> Self {
        self.area = Some(area);
        self
    }

    /// Uses only operations of this authority. `any` means all authorities.
    #[must_use]
    pub fn authority(mut self, authority: impl Into<String>) -> Self {
        self.authority = Some(authority.into());
        self
    }

    /// Leaves out operations that are less accurate than this, in metres.
    #[must_use]
    pub fn desired_accuracy(mut self, metres: f64) -> Self {
        self.accuracy = Some(metres);
        self
    }

    /// Whether to use operations that only guess a change of datum. On by
    /// default.
    #[must_use]
    pub fn allow_ballpark(mut self, allow: bool) -> Self {
        self.allow_ballpark = allow;
        self
    }

    /// Whether only the best operation for a point can be used.
    ///
    /// With `true`, a point fails if a grid for its best operation is missing.
    /// With `false`, operations with missing grids are left out. The default
    /// comes from [`crate::ContextBuilder::only_best_default`].
    #[must_use]
    pub fn only_best(mut self, only_best: bool) -> Self {
        self.only_best = Some(only_best);
        self
    }

    /// Whether longitudes beyond 180° stay as they are, as with `+over`.
    #[must_use]
    pub fn force_over(mut self, force_over: bool) -> Self {
        self.force_over = force_over;
        self
    }

    /// Finds the operations between two CRSs that texts describe.
    ///
    /// # Errors
    /// Returns an error if a text is not a CRS, and as [`Self::between_crs`].
    pub fn between(&self, source: &str, target: &str) -> Result<Transformer, Error> {
        self.context.compute_settings()?;
        let read = |text: &str| {
            let object = self.context.create_from_user_input(&with_crs_type(text))?;
            match object {
                UserObject::Crs(crs) => Ok((crs, None)),
                UserObject::CoordinateMetadata(metadata) => {
                    Ok((metadata.crs().clone(), metadata.epoch()))
                }
                _ => Err(Error::WrongObject {
                    expected: "CRS",
                    text: text.to_owned(),
                }),
            }
        };
        let (source, source_epoch) = read(source)?;
        let (target, target_epoch) = read(target)?;
        self.find([&source, &target], [source_epoch, target_epoch])
    }

    /// Finds the operations between two CRSs.
    ///
    /// # Errors
    /// Returns [`Error::NoOperation`] if nothing fits the options, or another
    /// error if the operations cannot be searched.
    pub fn between_crs(&self, source: &Crs, target: &Crs) -> Result<Transformer, Error> {
        self.find([source, target], [None; 2])
    }

    /// Finds the operations between two CRSs with their epochs.
    ///
    /// If only one of them has an epoch, it is the time of all coordinates.
    ///
    /// # Errors
    /// As [`Self::between_crs`].
    pub fn between_metadata(
        &self,
        source: &CoordinateMetadata,
        target: &CoordinateMetadata,
    ) -> Result<Transformer, Error> {
        let epochs = [source.epoch(), target.epoch()];
        self.find([source.crs(), target.crs()], epochs)
    }

    /// As [`Self::between_crs`], with the epochs of the coordinates of the two
    /// CRSs. Unlike [`Self::between_metadata`], a dynamic CRS may have none.
    ///
    /// # Errors
    /// As [`Self::between_crs`].
    pub fn between_crs_at(
        &self,
        source: (&Crs, Option<f64>),
        target: (&Crs, Option<f64>),
    ) -> Result<Transformer, Error> {
        self.find([source.0, target.0], [source.1, target.1])
    }

    /// The operations between two CRSs as the planner gives them, also those
    /// whose grids are missing. No area of use is checked against a point.
    ///
    /// This says why [`Self::between_crs`] gives no transformer with
    /// [`Self::only_best`].
    ///
    /// # Errors
    /// Returns an error if the operations cannot be searched.
    pub fn planned_operations(
        &self,
        source: &Crs,
        target: &Crs,
    ) -> Result<Vec<Arc<PlannedOperation>>, Error> {
        let catalog = self.catalog()?;
        let crs = [source, target];
        let grid_use = GridUse::KnownAvailable;
        Ok(self.plan(catalog.as_ref(), crs, [None; 2], grid_use)?)
    }

    fn catalog(&self) -> Result<Option<Arc<dyn OperationCatalog>>, Error> {
        match self.context.catalog() {
            Ok(catalog) => Ok(Some(Arc::new(catalog))),
            Err(Error::CatalogUnavailable) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn plan(
        &self,
        catalog: Option<&Arc<dyn OperationCatalog>>,
        [source, target]: [&Crs; 2],
        [source_epoch, target_epoch]: [Option<f64>; 2],
        grid_use: GridUse,
    ) -> Result<Vec<Arc<PlannedOperation>>, PlannerError> {
        let mut planner = OperationPlanner::builder()
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .allow_ballpark(self.allow_ballpark)
            .grid_use(grid_use)
            .grid_available(grid_check(&self.context));
        if let Some(catalog) = catalog {
            planner = planner.catalog(Arc::clone(catalog));
        }
        if let Some(authority) = &self.authority {
            planner = planner.authority(authority);
        }
        if let Some(accuracy) = self.accuracy.filter(|accuracy| *accuracy >= 0.0) {
            planner = planner.desired_accuracy(accuracy);
        }
        if let Some(area) = &self.area {
            planner = planner.area_of_interest(area.0.clone());
        }
        if let Some(epoch) = source_epoch {
            planner = planner.source_epoch(epoch);
        }
        if let Some(epoch) = target_epoch {
            planner = planner.target_epoch(epoch);
        }
        let epoch = match (source_epoch, target_epoch) {
            (Some(epoch), None) | (None, Some(epoch)) => Some(epoch),
            _ => None,
        };
        let operations = planner.build().operations(source, target)?;
        let create = |operation| {
            Arc::new(PlannedOperation::new(
                &self.context,
                operation,
                epoch,
                self.force_over,
            ))
        };
        Ok(operations.into_iter().map(create).collect())
    }

    /// Upstream's `proj_create_crs_to_crs_from_pj`.
    fn find(&self, crs: [&Crs; 2], epochs: [Option<f64>; 2]) -> Result<Transformer, Error> {
        let context = &self.context;
        context.compute_settings()?;
        let catalog = self.catalog()?;
        let catalog = catalog.as_ref();
        let only_best = self
            .only_best
            .unwrap_or_else(|| context.is_only_best_default());
        let has_network = context.uses_network();
        let grid_use = if only_best || has_network {
            GridUse::KnownAvailable
        } else {
            GridUse::DiscardMissing
        };
        let mut operations = self.plan(catalog, crs, epochs, grid_use)?;
        // Areas of use have no coordinates in an engineering CRS.
        let is_engineering = crs.iter().any(|crs| matches!(crs, Crs::Engineering(_)));
        if is_engineering {
            operations.truncate(1);
        }
        let first = operations.first().ok_or(Error::NoOperation)?;
        let is_usable = first.is_usable();
        if operations.len() == 1 {
            if only_best && !is_usable {
                return Err(Error::NoOperation);
            }
            return Ok(Transformer::single(
                context,
                Arc::clone(first),
                self.force_over,
            ));
        }
        let mut prepared = prepare(context, catalog, crs, &operations)?;
        if prepared.is_empty() {
            return Err(Error::NoOperation);
        }
        let is_ballpark =
            |(planned, _): &Prepared| planned.operation().has_ballpark_transformation();
        let has_good_one = prepared
            .iter()
            .any(|one| !is_ballpark(one) && one.0.is_usable());
        // For example NAD27 to NAD83 without any grid: only this search finds the
        // way over WGS 84.
        if only_best
            && !has_network
            && !has_good_one
            && let Ok(others) = self.plan(catalog, crs, epochs, GridUse::DiscardMissing)
        {
            let others = prepare(context, catalog, crs, &others)?;
            if !others.is_empty() {
                prepared.retain(|one| !is_ballpark(one));
                prepared.extend(others);
            }
        }
        let (operations, list): (Vec<_>, Vec<_>) = prepared.into_iter().unzip();
        if let [only] = operations.as_slice() {
            return Ok(Transformer::single(
                context,
                Arc::clone(only),
                self.force_over,
            ));
        }
        Ok(Transformer {
            context: context.clone(),
            operations,
            choice: Choice::Several(Candidates { list, only_best }),
            force_over: self.force_over,
        })
    }
}

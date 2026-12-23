// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! Upstream's `FilterResults`: which operations are kept, in which order.

use std::collections::HashSet;

use projrs_core::conversion::CoordinateOperation;
use projrs_core::metadata::Extent;
use projrs_core::number_format::format_number;
use projrs_core::object::Criterion;

use super::PlannerError;
use super::make::is_null_transformation;
use super::measures::{
    accuracy, extent_of, grid_names, is_conversion, proj_string, proj_writer, pseudo_area, steps,
};
use super::settings::{ExtentUse, GridUse, Settings, SpatialCriterion};
use super::sort::{Facts, sort};

/// What is known about one grid file of an operation.
pub(super) struct Grid {
    pub is_available: bool,
    pub(super) is_known: bool,
}

pub(super) fn grid_state(
    settings: &Settings,
    name: &str,
    consider_known: bool,
) -> Result<Grid, PlannerError> {
    if name == "null" {
        return Ok(Grid {
            is_available: true,
            is_known: true,
        });
    }
    let facts = match &settings.catalog {
        Some(catalog) => catalog.grid_facts(name)?,
        None => None,
    };
    let can_be_had = facts.is_some_and(|facts| {
        !facts.package_name.is_empty() || (!facts.url.is_empty() && facts.open_license)
    });
    // The check comes last, because it can use the network.
    let is_available = (consider_known && can_be_had)
        || settings
            .grid_available
            .as_ref()
            .is_some_and(|check| check(name));
    Ok(Grid {
        is_available,
        is_known: can_be_had || is_available,
    })
}

/// Leaves out the operations with a missing grid, if the settings ask for it.
pub(super) fn without_missing_grids(
    settings: &Settings,
    operations: Vec<CoordinateOperation>,
) -> Result<Vec<CoordinateOperation>, PlannerError> {
    let consider_known = settings.grid_use == GridUse::KnownAvailable;
    if !consider_known && settings.grid_use != GridUse::DiscardMissing {
        return Ok(operations);
    }
    let mut kept = Vec::new();
    'operations: for operation in operations {
        for name in grid_names(&operation) {
            if !grid_state(settings, &name, consider_known)?.is_available {
                continue 'operations;
            }
        }
        kept.push(operation);
    }
    Ok(kept)
}

/// Upstream's `FilterResults`, without its `andSort`.
pub(super) struct Filtered<'a> {
    settings: &'a Settings,
    extents: &'a [Option<Extent>; 2],
    area_of_interest: Option<Extent>,
    /// Whether an operation without grids covers the whole area.
    has_full_cover: bool,
    pub operations: Vec<CoordinateOperation>,
}

/// The number of steps that change something.
fn transformation_steps(operation: &CoordinateOperation) -> usize {
    steps(operation).map_or(1, |steps| {
        steps.iter().filter(|step| !is_conversion(step)).count()
    })
}

/// The size of the part of `extent` that is of interest.
fn relevant_area(
    extent: &Extent,
    area_of_interest: Option<&Extent>,
    extents: &[Option<Extent>; 2],
) -> f64 {
    let part = |other: &Extent| extent.intersection(other);
    if let Some(area) = area_of_interest {
        return pseudo_area(part(area).as_ref());
    }
    match extents {
        [Some(first), Some(second)] => {
            let (x, y) = (part(first), part(second));
            let both = match (&x, &y) {
                (Some(x), Some(y)) => pseudo_area(x.intersection(y).as_ref()),
                _ => 0.0,
            };
            pseudo_area(x.as_ref()) + pseudo_area(y.as_ref()) - both
        }
        [Some(only), None] | [None, Some(only)] => pseudo_area(part(only).as_ref()),
        [None, None] => pseudo_area(Some(extent)),
    }
}

/// Upstream's `hasTooSmallAreas`: whether a few operations each cover less
/// than half of the area.
pub(super) fn has_too_small_areas(
    operations: &[CoordinateOperation],
    settings: &Settings,
    extents: &[Option<Extent>; 2],
) -> bool {
    if operations.is_empty() || operations.len() >= 10 {
        return false;
    }
    let area_of_interest = settings.area_of_interest.as_ref();
    let wanted = match (area_of_interest, extents) {
        (Some(area), _) => pseudo_area(Some(area)),
        (None, [Some(first), Some(second)]) => pseudo_area(first.intersection(second).as_ref()),
        (None, [Some(only), None] | [None, Some(only)]) => pseudo_area(Some(only)),
        (None, [None, None]) => 0.0,
    };
    wanted > 0.0
        && !operations.iter().any(|operation| {
            extent_of(operation).is_some_and(|extent| {
                relevant_area(&extent, area_of_interest, extents) > 0.5 * wanted
            })
        })
}

impl<'a> Filtered<'a> {
    pub fn new(
        settings: &'a Settings,
        extents: &'a [Option<Extent>; 2],
        source: &[CoordinateOperation],
        force_containment: bool,
    ) -> Self {
        let area_of_interest = settings.area_of_interest.clone().or_else(|| {
            let [first, second] = extents;
            match (settings.extent_use, first, second) {
                (ExtentUse::Intersection, Some(a), Some(b)) => a.intersection(b),
                (ExtentUse::Smallest, Some(a), Some(b)) => {
                    Some(if pseudo_area(Some(a)) < pseudo_area(Some(b)) {
                        a.clone()
                    } else {
                        b.clone()
                    })
                }
                (ExtentUse::Smallest, a, b) => a.clone().or_else(|| b.clone()),
                _ => None,
            }
        });
        let mut filtered = Self {
            settings,
            extents,
            area_of_interest,
            has_full_cover: false,
            operations: Vec::new(),
        };
        filtered.filter(source, force_containment);
        filtered
    }

    /// Whether the accuracy and the kind of an operation are acceptable.
    fn is_acceptable(&self, operation: &CoordinateOperation) -> bool {
        let wanted = self.settings.desired_accuracy;
        if wanted != 0.0 {
            let own = accuracy(operation);
            if own < 0.0 || own > wanted {
                return false;
            }
        }
        self.settings.allow_ballpark || !operation.has_ballpark_transformation()
    }

    fn filter(&mut self, source: &[CoordinateOperation], force_containment: bool) {
        let criterion = if force_containment {
            SpatialCriterion::StrictContainment
        } else {
            self.settings.spatial_criterion
        };
        let description = |extent: &Extent| extent.description().map(str::to_owned);
        // An area of interest with a description picks the operations with the
        // same one, if there are any.
        let wanted_description = self
            .settings
            .area_of_interest
            .as_ref()
            .and_then(description)
            .filter(|wanted| {
                source.iter().any(|operation| {
                    extent_of(operation).and_then(|extent| description(&extent))
                        == Some(wanted.clone())
                })
            });
        let mut only_ballpark = true;
        let mut good_without_extent = false;
        let mut good_with_extent = false;
        for operation in source {
            if !self.is_acceptable(operation) {
                continue;
            }
            let is_ballpark = operation.has_ballpark_transformation();
            let needs_extent =
                self.area_of_interest.is_some() || self.settings.extent_use == ExtentUse::Both;
            if needs_extent {
                let Some(extent) = extent_of(operation) else {
                    good_without_extent |= !is_ballpark;
                    continue;
                };
                if self.area_of_interest.is_some()
                    && wanted_description
                        .as_ref()
                        .is_some_and(|wanted| description(&extent).as_ref() != Some(wanted))
                {
                    continue;
                }
                good_with_extent |= !is_ballpark;
                let targets: Vec<&Extent> = match &self.area_of_interest {
                    Some(area) => vec![area],
                    None => self.extents.iter().flatten().collect(),
                };
                let contains = targets.iter().all(|target| extent.contains(target));
                if contains && !is_ballpark && grid_names(operation).is_empty() {
                    self.has_full_cover = true;
                }
                if criterion == SpatialCriterion::StrictContainment && !contains {
                    continue;
                }
                if criterion == SpatialCriterion::PartialIntersection {
                    let meets = match &self.area_of_interest {
                        Some(area) => extent.intersects(area),
                        None => {
                            let [first, second] = self.extents;
                            first.as_ref().is_none_or(|first| extent.intersects(first))
                                && second
                                    .as_ref()
                                    .is_some_and(|second| extent.intersects(second))
                        }
                    };
                    if !meets {
                        continue;
                    }
                }
            }
            only_ballpark &= is_ballpark;
            self.operations.push(operation.clone());
        }
        if (self.operations.is_empty() && !good_with_extent)
            || (only_ballpark && good_without_extent)
        {
            for operation in source {
                if self.is_acceptable(operation) {
                    self.operations.push(operation.clone());
                }
            }
        }
    }

    fn facts(&self, operation: &CoordinateOperation) -> Result<Facts, PlannerError> {
        let area = extent_of(operation).map_or(0.0, |extent| {
            relevant_area(&extent, self.area_of_interest.as_ref(), self.extents)
        });
        let (mut has_grids, mut grids_available, mut grids_known) = (false, true, true);
        if self.settings.catalog.is_some() {
            let consider_known = self.settings.grid_use == GridUse::KnownAvailable;
            for name in grid_names(operation) {
                let grid = grid_state(self.settings, &name, consider_known)?;
                has_grids = true;
                if self.settings.grid_use == GridUse::Sorting && !grid.is_available {
                    grids_available = false;
                }
                grids_known &= grid.is_known;
            }
        }
        let text = proj_string(operation);
        let has_xyz_grid = text
            .as_ref()
            .is_some_and(|text| text.contains("+proj=xyzgridshift"));
        let proj_step_count = text
            .as_ref()
            .filter(|_| !has_xyz_grid)
            .and_then(|text| proj_writer(text))
            .map_or(0, |writer| writer.step_count());
        let name = operation.properties().name().to_owned();
        let crs_name = |crs: Option<&std::sync::Arc<projrs_core::crs::Crs>>| {
            crs.map_or_else(String::new, |crs| crs.properties().name().to_owned())
        };
        Ok(Facts {
            source_name: crs_name(operation.source_crs()),
            target_name: crs_name(operation.target_crs()),
            area,
            accuracy: accuracy(operation),
            is_exportable: text.is_some(),
            has_grids,
            grids_available,
            grids_known,
            step_count: steps(operation).map_or(1, <[_]>::len),
            proj_step_count,
            is_ballpark: operation.has_ballpark_transformation(),
            has_ballpark_vertical: name.contains("ballpark vertical transformation"),
            is_null: is_null_transformation(&name),
            has_xyz_grid,
            name,
        })
    }

    pub fn and_sort(mut self) -> Result<Vec<CoordinateOperation>, PlannerError> {
        let mut items = Vec::with_capacity(self.operations.len());
        for operation in std::mem::take(&mut self.operations) {
            items.push((self.facts(&operation)?, operation));
        }
        self.operations = sort(items);
        self.remove_synthetic_null();
        self.remove_uninteresting();
        self.remove_duplicates();
        self.remove_synthetic_null();
        Ok(self.operations)
    }

    fn remove_synthetic_null(&mut self) {
        if self.has_full_cover
            && self.operations.len() > 1
            && self.operations.last().is_some_and(|last| {
                last.has_ballpark_transformation()
                    || is_null_transformation(last.properties().name())
            })
        {
            self.operations.pop();
        }
    }

    /// Leaves out an operation that has more steps than the one before it and
    /// is no better.
    fn remove_uninteresting(&mut self) {
        let mut kept: Vec<CoordinateOperation> = Vec::new();
        let mut last: Option<(f64, Option<Extent>, usize)> = None;
        for operation in std::mem::take(&mut self.operations) {
            let own_accuracy = accuracy(&operation);
            let extent = extent_of(&operation);
            let step_count = if operation.properties().identifiers().is_empty() {
                transformation_steps(&operation)
            } else {
                1
            };
            if let Some((last_accuracy, last_extent, last_count)) = &last
                && let Some(previous) = kept.last()
            {
                if previous.is_equivalent_to(&operation, Criterion::Strict) {
                    continue;
                }
                let same_extent = match (&extent, last_extent) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a.contains(b) && b.contains(a),
                    _ => false,
                };
                let is_no_better =
                    *last_accuracy >= 0.0 && (own_accuracy >= *last_accuracy || own_accuracy < 0.0);
                if is_no_better && same_extent && step_count > *last_count {
                    continue;
                }
            }
            kept.push(operation);
            last = Some((own_accuracy, extent, step_count));
        }
        self.operations = kept;
    }

    /// Leaves out operations with the PROJ string and area of an earlier one.
    fn remove_duplicates(&mut self) {
        if self.operations.len() <= 1 {
            return;
        }
        let mut seen = HashSet::new();
        self.operations.retain(|operation| {
            let Some(mut key) = proj_string(operation) else {
                return true;
            };
            if let Some(extent) = extent_of(operation)
                && let [area] = extent.geographic_elements()
            {
                for bound in [area.west(), area.south(), area.east(), area.north()] {
                    key.push('-');
                    key.push_str(&format_number(bound));
                }
            }
            seen.insert(key)
        });
    }
}

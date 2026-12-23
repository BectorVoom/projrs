// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The epochs of the coordinates during a search, and the paths that depend on
//! them.
//!
//! Upstream passes two epochs to each `createOperations`. A [`Session`] holds
//! the current pair, and each inner search says which pair it uses.

use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, CatalogError};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::object::Criterion;

use super::compound::{compound_of, is_ballpark, joined_name};
use super::dispatch::{Session, inverted, is_equivalent};
use super::{Operations, PlannerError, arc};

/// The epochs of the source and of the target, as decimal years.
pub(super) type Epochs = [Option<f64>; 2];

const NAD83_CSRS_V7: &str = "NAD83(CSRS)v7";

/// Whether `epoch` is `year`, as upstream compares them.
fn is_year(epoch: f64, year: f64) -> bool {
    (epoch - year).abs() < 1e-10
}

impl Session<'_> {
    /// Runs `search` with other epochs.
    fn with_epochs<T>(&mut self, epochs: Epochs, search: impl FnOnce(&mut Self) -> T) -> T {
        let current = std::mem::replace(&mut self.epochs, epochs);
        let result = search(self);
        self.epochs = current;
        result
    }

    /// Runs `search` with the two epochs exchanged, for a reversed search.
    pub fn swapped<T>(&mut self, search: impl FnOnce(&mut Self) -> T) -> T {
        let [source, target] = self.epochs;
        self.with_epochs([target, source], search)
    }

    /// Runs `search` without epochs, for the parts of upstream that have none.
    pub fn without_epochs<T>(&mut self, search: impl FnOnce(&mut Self) -> T) -> T {
        self.with_epochs([None; 2], search)
    }

    /// The operations between two CRSs whose coordinates have these epochs.
    pub fn create_at(
        &mut self,
        source: &Arc<Crs>,
        source_epoch: Option<f64>,
        target: &Arc<Crs>,
        target_epoch: Option<f64>,
    ) -> Operations {
        self.with_epochs([source_epoch, target_epoch], |session| {
            session.create(source, target)
        })
    }

    /// The operations between two CRSs at the epoch of the source.
    pub fn create_at_source(&mut self, source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        let [epoch, _] = self.epochs;
        self.create_at(source, epoch, target, epoch)
    }

    /// The operations between two CRSs at the epoch of the target.
    pub fn create_at_target(&mut self, source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        let [_, epoch] = self.epochs;
        self.create_at(source, epoch, target, epoch)
    }

    /// The operations between two CRSs, without epochs.
    pub fn create_without_epochs(&mut self, source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        self.create_at(source, None, target, None)
    }

    /// The operations from the target to the source, inverted.
    pub fn reverse(&mut self, source: &Arc<Crs>, target: &Arc<Crs>) -> Operations {
        inverted(self.swapped(|session| session.create(target, source))?)
    }

    /// The two epochs, if both are set and they differ.
    fn changing_epochs(&self) -> Option<(f64, f64)> {
        match self.epochs {
            [Some(source), Some(target)] if source != target => Some((source, target)),
            _ => None,
        }
    }

    /// The epoch, if both are set and they are the same.
    fn fixed_epoch(&self) -> Option<f64> {
        match self.epochs {
            [Some(source), Some(target)] if source == target => Some(source),
            _ => None,
        }
    }

    fn point_motions(&self, crs: &GeodeticCrs) -> Result<Vec<CoordinateOperation>, PlannerError> {
        let Some(catalog) = self.catalog() else {
            return Ok(Vec::new());
        };
        let authority = match self.settings.authority.as_str() {
            "any" => "",
            authority => authority,
        };
        // Upstream always asks for the grid names of PROJ here.
        Ok(catalog.point_motions_for(crs, authority, true)?)
    }

    /// The point motion part of upstream's `createOperationsFromDatabase`.
    /// Returns whether the result is complete.
    pub fn over_point_motions(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        from: &GeodeticCrs,
        to: &GeodeticCrs,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<bool, PlannerError> {
        let Some((from_epoch, to_epoch)) = self.changing_epochs() else {
            return Ok(false);
        };
        let motions = self.point_motions(from)?;
        if motions.is_empty() {
            return Ok(false);
        }
        let others = self.point_motions(to)?;
        if others.len() != motions.len() {
            return Ok(false);
        }
        let mut chains = Vec::new();
        for (motion, other) in motions.iter().zip(&others) {
            if !motion.is_equivalent_to(other, Criterion::Equivalent) {
                return Ok(false);
            }
            let motion = motion.between_epochs(from_epoch, to_epoch);
            // A point motion has the same CRS on both sides.
            let Some(own) = motion.source_crs().cloned() else {
                return Ok(false);
            };
            let mut steps = Vec::new();
            if !is_equivalent(&own, source) {
                steps.extend(self.create_at_source(source, &own)?.into_iter().next());
            }
            steps.push(motion);
            if !is_equivalent(&own, target) {
                steps.extend(self.create_at_target(&own, target)?.into_iter().next());
            }
            chains.push(self.chain(steps)?);
        }
        self.without_epochs(|session| {
            session.geodetic_to_geodetic(source, target, from, to, &mut chains, true)
        })?;
        *results = chains;
        Ok(true)
    }

    /// For a path over a datum between two epochs: the changes of epoch in the
    /// CRS of the source side, or else in the one of the target side.
    pub fn epoch_changes(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
    ) -> Result<(Vec<CoordinateOperation>, Vec<CoordinateOperation>), PlannerError> {
        let mut changes = (Vec::new(), Vec::new());
        if self.changing_epochs().is_none() {
            return Ok(changes);
        }
        let (Crs::Geodetic(from), Crs::Geodetic(to)) = (&**source, &**target) else {
            return Ok(changes);
        };
        if !self.point_motions(from)?.is_empty() {
            changes.0 = self.create(source, source)?;
        } else if !self.point_motions(to)?.is_empty() {
            changes.1 = self.create(target, target)?;
        }
        Ok(changes)
    }

    /// The point motion part of upstream's
    /// `createOperationsCompoundToCompound`, for one geographic CRS on both
    /// sides. Returns whether it found operations.
    pub fn compound_over_point_motion(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        geographic: &Arc<Crs>,
        raised: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<bool, PlannerError> {
        let Crs::Geodetic(crs) = &**geographic else {
            return Ok(false);
        };
        if self.changing_epochs().is_none() || self.point_motions(crs)?.is_empty() {
            return Ok(false);
        }
        let mut firsts = self.create_at_source(source, raised)?;
        let mut motions = self.create(raised, raised)?;
        let mut lasts = self.create_at_target(raised, target)?;
        for list in [&mut firsts, &mut motions, &mut lasts] {
            list.retain(|operation| !is_ballpark(operation));
        }
        self.add_products(results, &[&firsts, &motions, &lasts])?;
        Ok(!results.is_empty())
    }

    /// The CRS of EPSG with this code, or `None` if the catalog does not have
    /// it.
    fn epsg_crs(&self, code: &str) -> Result<Option<Arc<Crs>>, PlannerError> {
        let Some(catalog) = self.catalog() else {
            return Ok(None);
        };
        match catalog.crs(&AuthorityCode::new("EPSG", code)) {
            Ok(crs) => Ok(Some(arc(crs))),
            Err(problem @ CatalogError::Source(_)) => Err(problem.into()),
            Err(_) => Ok(None),
        }
    }

    /// Upstream's special case of `createOperationsCompoundToGeog` for
    /// `NAD83(CSRS)v7 + CGVD2013a` heights at their epoch: it goes over the
    /// realization that the height model was made for. Returns whether it
    /// applies.
    pub fn nad83_compound_to_geographic(
        &mut self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        horizontal: &Arc<Crs>,
        vertical: &Arc<Crs>,
        results: &mut Vec<CoordinateOperation>,
    ) -> Result<bool, PlannerError> {
        let Some(epoch) = self.fixed_epoch() else {
            return Ok(false);
        };
        let (Crs::Geodetic(own), Crs::Geodetic(wanted)) = (&**horizontal, &**target) else {
            return Ok(false);
        };
        let name = own.properties().name();
        if !own.is_geographic()
            || name != NAD83_CSRS_V7
            || wanted.coordinate_system().axes().len() != 3
            || wanted.properties().name() != name
        {
            return Ok(false);
        }
        let height = vertical.properties().name();
        let (flat, raised) = if is_year(epoch, 1997.0) && height == "CGVD2013a(1997) height" {
            ("8240", "8239") // NAD83(CSRS)v3
        } else if is_year(epoch, 2002.0) && height == "CGVD2013a(2002) height" {
            ("8246", "8244") // NAD83(CSRS)v4
        } else {
            return Ok(false);
        };
        let (Some(v7), Some(v7_raised)) = (self.epsg_crs("8255")?, self.epsg_crs("8254")?) else {
            return Ok(false);
        };
        if !is_equivalent(horizontal, &v7) || !is_equivalent(target, &v7_raised) {
            return Ok(false);
        }
        let (Some(flat), Some(raised)) = (self.epsg_crs(flat)?, self.epsg_crs(raised)?) else {
            return Ok(false);
        };
        let parts = vec![flat, Arc::clone(vertical)];
        let compound = compound_of(joined_name(&parts), parts)?;
        match self.create_at(&compound, Some(epoch), &raised, Some(epoch)) {
            Ok(found) => {
                results.extend(Self::with_other_ends(&found, source, target));
                Ok(true)
            }
            Err(problem @ PlannerError::Catalog(_)) => Err(problem),
            // Upstream goes on with the usual paths.
            Err(_) => Ok(false),
        }
    }

    /// Upstream's special case of `createOperationsCompoundToCompound` for
    /// `CGVD28` to `CGVD2013a` heights in `NAD83(CSRS)v7` at one epoch: the
    /// CRS in which the height model is read.
    pub fn nad83_interpolation(
        &self,
        source: &Arc<Crs>,
        target: &Arc<Crs>,
        vertical: &CoordinateOperation,
    ) -> Result<Option<Arc<Crs>>, PlannerError> {
        let Some(epoch) = self.fixed_epoch() else {
            return Ok(None);
        };
        if !is_equivalent(source, target) || source.properties().name() != NAD83_CSRS_V7 {
            return Ok(None);
        }
        let properties = vertical.properties();
        let name = properties.name();
        let applies = (is_year(epoch, 1997.0)
            && name.contains("CGVD28 height to CGVD2013a(1997) height (1)"))
            || (is_year(epoch, 2002.0)
                && name.contains("CGVD28 height to CGVD2013a(2002) height (1)"));
        if !applies {
            return Ok(None);
        }
        Ok(self
            .epsg_crs("8255")?
            .filter(|v7| is_equivalent(source, v7)))
    }
}

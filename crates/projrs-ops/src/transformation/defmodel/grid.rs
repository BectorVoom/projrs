// Upstream: PROJ/src/transformations/defmodel.cpp

//! The grids of a model in files.

use std::sync::Arc;

use projrs_core::{DEG_TO_RAD, TransformError};
use projrs_grids::{Generic, GenericValues, Grid, GridFiles, GridList};

use super::evaluator::{ComponentGrid, ComponentGrids, GridGeometry};
use super::file::{Component, MasterFile};

/// One list of files for each component. A file is opened for the first point that
/// needs it, as upstream does.
#[derive(Debug)]
pub(super) struct FileGrids(Vec<GridList<Generic>>);

impl FileGrids {
    pub(super) fn new(model: &MasterFile, files: &Arc<dyn GridFiles>) -> Self {
        let components = model.components.iter();
        let lists =
            components.map(|component| GridList::deferred(Arc::clone(files), &component.filename));
        Self(lists.collect())
    }
}

impl ComponentGrids for FileGrids {
    fn with_grid<T>(
        &self,
        index: usize,
        component: &Component,
        point: [f64; 2],
        action: impl Fn(&dyn ComponentGrid) -> Result<T, TransformError>,
    ) -> Result<Option<T>, TransformError> {
        // A file name is not a list. Upstream finds no file of such a name.
        let is_list = component.filename.contains(',') || component.filename.starts_with('@');
        let Some(grids) = self.0.get(index).filter(|_| !is_list) else {
            return Err(TransformError::UnusableGrid);
        };
        grids.retry_after_change(|| {
            let found = match grids.find(point[0], point[1]) {
                Ok(Some(found)) => found,
                Ok(None) => return Ok(Ok(None)),
                Err(error) => return Ok(Err(error.into())),
            };
            let result = action(&FileGrid(&found.grid));
            if found.grid.has_changed() {
                return Err(found);
            }
            Ok(result.map(Some))
        })
    }
}

struct FileGrid<'a>(&'a Grid<Generic>);

impl FileGrid<'_> {
    /// The values of the grid. The grid `null` has none that can be used.
    fn values(&self) -> Result<&dyn GenericValues, TransformError> {
        self.0.values().ok_or(TransformError::UnusableGrid)
    }

    /// The samples with the offsets to the east and north.
    fn horizontal(&self, unit: &str) -> Result<[usize; 2], TransformError> {
        let values = self.values()?;
        let count = values.sample_count();
        if count < 2 {
            return Err(TransformError::UnusableGrid);
        }
        let mut east = None;
        let mut north = None;
        let mut is_described = false;
        for sample in 0..count {
            let description = values.description(sample);
            match description {
                "east_offset" => east = Some(sample),
                "north_offset" => north = Some(sample),
                _ => {}
            }
            is_described |= !description.is_empty();
        }
        if is_described && (east.is_none() || north.is_none()) {
            return Err(TransformError::UnusableGrid);
        }
        let samples = [east.unwrap_or(0), north.unwrap_or(1)];
        check_unit(values.unit(samples[0]), unit)?;
        Ok(samples)
    }

    fn vertical(&self) -> Result<usize, TransformError> {
        let values = self.values()?;
        let count = values.sample_count();
        let mut up = match count {
            1 => 0,
            0 | 2 => return Err(TransformError::UnusableGrid),
            _ => 2,
        };
        let mut is_described = false;
        let mut is_found = false;
        for sample in 0..count {
            let description = values.description(sample);
            if description == "vertical_offset" {
                up = sample;
                is_found = true;
            }
            is_described |= !description.is_empty();
        }
        if is_described && !is_found {
            return Err(TransformError::UnusableGrid);
        }
        check_unit(values.unit(up), "metre")?;
        Ok(up)
    }

    fn read(&self, x: usize, y: usize, sample: usize) -> Result<f64, TransformError> {
        Ok(f64::from(self.values()?.value_at(x, y, sample)?))
    }

    fn pair(&self, x: usize, y: usize, unit: &str) -> Result<[f64; 2], TransformError> {
        let [east, north] = self.horizontal(unit)?;
        Ok([self.read(x, y, east)?, self.read(x, y, north)?])
    }
}

fn check_unit(unit: &str, expected: &str) -> Result<(), TransformError> {
    if unit.is_empty() || unit == expected {
        Ok(())
    } else {
        Err(TransformError::UnusableGrid)
    }
}

impl ComponentGrid for FileGrid<'_> {
    fn geometry(&self) -> GridGeometry {
        let extent = self.0.extent();
        GridGeometry {
            origin: [extent.west, extent.south],
            step: [extent.step_x, extent.step_y],
            size: [self.0.width(), self.0.height()],
        }
    }

    fn long_lat_offset(&self, x: usize, y: usize) -> Result<[f64; 2], TransformError> {
        Ok(self
            .pair(x, y, "degree")?
            .map(|degrees| degrees * DEG_TO_RAD))
    }

    fn easting_northing_offset(&self, x: usize, y: usize) -> Result<[f64; 2], TransformError> {
        self.pair(x, y, "metre")
    }

    fn z_offset(&self, x: usize, y: usize) -> Result<f64, TransformError> {
        let up = self.vertical()?;
        self.read(x, y, up)
    }
}

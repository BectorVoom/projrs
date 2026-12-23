// Upstream: PROJ/src/grids.cpp

//! The values of GeoTIFF files as grids of the three kinds.

use std::sync::Arc;

use super::blocks::Blocks;
use crate::GridError;
use crate::grid::{GenericValues, HorizontalValues, Shift, VerticalValues};

/// Shifts of longitude and latitude (`GTiffHGrid`).
pub(super) struct TiffHorizontal {
    pub(super) blocks: Blocks,
    /// The sample of the latitude, then that of the longitude.
    pub(super) samples: [usize; 2],
    /// From the unit of the file to radians.
    pub(super) factor: f64,
    pub(super) is_east_positive: bool,
}

impl HorizontalValues for TiffHorizontal {
    fn shift_at(&self, x: usize, y: usize, _is_east_positive: bool) -> Result<Shift, GridError> {
        let [latitude, longitude] = self.samples;
        let latitude = self.blocks.value_at(x, y, latitude)?;
        let longitude = self.blocks.value_at(x, y, longitude)?;
        let longitude = (f64::from(longitude) * self.factor) as f32;
        Ok(Shift {
            longitude: if self.is_east_positive {
                longitude
            } else {
                -longitude
            },
            latitude: (f64::from(latitude) * self.factor) as f32,
        })
    }

    fn metadata(&self, key: &str) -> &str {
        self.blocks.header.metadata.get(key, None)
    }

    fn has_changed(&self) -> bool {
        self.blocks.has_changed()
    }
}

/// Shifts of the height (`GTiffVGrid`).
pub(super) struct TiffVertical {
    pub(super) blocks: Blocks,
    pub(super) sample: usize,
}

impl VerticalValues for TiffVertical {
    fn value_at(&self, x: usize, y: usize) -> Result<f32, GridError> {
        self.blocks.value_at(x, y, self.sample)
    }

    fn is_missing(&self, value: f32, _multiplier: f64) -> bool {
        self.blocks.header.is_missing(value)
    }

    fn metadata(&self, key: &str) -> &str {
        self.blocks.header.metadata.get(key, None)
    }

    fn has_changed(&self) -> bool {
        self.blocks.has_changed()
    }
}

/// Any values (`GTiffGenericGrid`).
pub(super) struct TiffGeneric {
    pub(super) blocks: Arc<Blocks>,
    /// The first grid of the file, if this one does not say what it is for. It has the
    /// metadata that is missing here.
    pub(super) first: Option<Arc<Blocks>>,
}

impl GenericValues for TiffGeneric {
    fn sample_count(&self) -> usize {
        usize::from(self.blocks.header.samples)
    }

    fn unit(&self, sample: usize) -> &str {
        self.metadata("UNITTYPE", Some(sample))
    }

    fn description(&self, sample: usize) -> &str {
        self.metadata("DESCRIPTION", Some(sample))
    }

    fn purpose(&self) -> &str {
        self.metadata("TYPE", None)
    }

    fn value_at(&self, x: usize, y: usize, sample: usize) -> Result<f32, GridError> {
        self.blocks.value_at(x, y, sample)
    }

    fn values_at(
        &self,
        start: [usize; 2],
        count: [usize; 2],
        samples: &[usize],
        values: &mut Vec<f32>,
    ) -> Result<bool, GridError> {
        self.blocks.values_at(start, count, samples, values)
    }

    fn metadata(&self, key: &str, sample: Option<usize>) -> &str {
        let own = self.blocks.header.metadata.get(key, sample);
        match &self.first {
            Some(first) if own.is_empty() => first.header.metadata.get(key, sample),
            _ => own,
        }
    }

    fn has_changed(&self) -> bool {
        self.blocks.has_changed()
    }
}

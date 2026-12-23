// Upstream: PROJ/src/grids.cpp

//! The values of one image, read in blocks (strips or tiles) through the cache.

use std::sync::Arc;

use super::decode::Coding;
use super::georef::{Header, SampleType};
use super::tiff::{Directory, invalid, tag};
use crate::{BlockCache, BlockKey, GridError, GridFile, read_exact_at};

/// The largest block, as in upstream.
const MAX_BLOCK_BYTES: u64 = 64 * 1024 * 2014;

/// Where the blocks of a file are kept.
#[derive(Clone)]
pub(super) struct Source {
    pub(super) file: Arc<dyn GridFile>,
    pub(super) cache: Arc<BlockCache>,
    /// Number of the file in the cache.
    pub(super) file_number: u64,
}

pub(super) struct Blocks {
    source: Source,
    /// Number of the directory in the file.
    directory: u32,
    pub(super) header: Header,
    coding: Coding,
    is_tiled: bool,
    block_width: usize,
    block_height: usize,
    blocks_per_row: usize,
    /// The number of blocks, of one sample if each has its own.
    block_count: usize,
    offsets: Vec<u64>,
    byte_counts: Vec<u64>,
}

impl Blocks {
    pub(super) fn read(
        source: Source,
        number: u32,
        directory: &Directory<'_>,
    ) -> Result<Self, GridError> {
        let file = directory.reader.file();
        let header = Header::read(directory)?;
        let coding = Coding::read(directory, header.sample_type)?;
        let is_tiled = directory.has(tag::TILE_WIDTH);
        let size = |code, default: usize| {
            let size = directory.number(code)?.unwrap_or(default as u64);
            Ok(usize::try_from(size).unwrap_or(usize::MAX))
        };
        let (block_width, block_height, offsets, byte_counts) = if is_tiled {
            let width = size(tag::TILE_WIDTH, 0)?;
            let height = size(tag::TILE_LENGTH, 0)?;
            (width, height, tag::TILE_OFFSETS, tag::TILE_BYTE_COUNTS)
        } else {
            let height = size(tag::ROWS_PER_STRIP, header.height)?.min(header.height);
            let codes = (tag::STRIP_OFFSETS, tag::STRIP_BYTE_COUNTS);
            (header.width, height, codes.0, codes.1)
        };
        let samples = if header.is_planar { 1 } else { header.samples };
        let bytes = (block_width as u64)
            .saturating_mul(block_height as u64)
            .saturating_mul(u64::from(samples))
            .saturating_mul(header.sample_type.size() as u64);
        if bytes == 0 || bytes > MAX_BLOCK_BYTES {
            return Err(invalid(file, "the size of the blocks is not supported"));
        }
        let missing = || invalid(file, "the blocks are missing");
        let blocks_per_row = header.width.div_ceil(block_width);
        Ok(Self {
            source,
            directory: number,
            coding,
            is_tiled,
            block_width,
            block_height,
            blocks_per_row,
            block_count: blocks_per_row * header.height.div_ceil(block_height),
            offsets: directory.numbers(offsets)?.ok_or_else(missing)?,
            byte_counts: directory.numbers(byte_counts)?.ok_or_else(missing)?,
            header,
        })
    }

    pub(super) fn has_changed(&self) -> bool {
        self.source.file.has_changed()
    }

    /// One value of a node. Row 0 is in the south.
    pub(super) fn value_at(&self, x: usize, y: usize, sample: usize) -> Result<f32, GridError> {
        let header = &self.header;
        if x >= header.width || y >= header.height || sample >= usize::from(header.samples) {
            return Err(GridError::NoSuchNode { x, y });
        }
        let row = self.file_row(y);
        let mut block = row / self.block_height * self.blocks_per_row + x / self.block_width;
        let mut index = x % self.block_width + row % self.block_height * self.block_width;
        if header.is_planar {
            block += sample * self.block_count;
        } else {
            index = index * usize::from(header.samples) + sample;
        }
        let content = self.block(block)?;
        let missing = GridError::NoSuchNode { x, y };
        self.value(&content, index, sample).ok_or(missing)
    }

    /// The row of the file for a row that is counted from the south.
    fn file_row(&self, y: usize) -> usize {
        if self.header.is_bottom_up {
            y
        } else {
            self.header.height - 1 - y
        }
    }

    /// The value at a place of a block.
    fn value(&self, content: &[u8], index: usize, sample: usize) -> Option<f32> {
        let value = match self.header.sample_type {
            SampleType::Int16 => f64::from(i16::from_ne_bytes(number_at(content, index)?)),
            SampleType::UInt16 => f64::from(u16::from_ne_bytes(number_at(content, index)?)),
            SampleType::Int32 => f64::from(i32::from_ne_bytes(number_at(content, index)?)),
            SampleType::UInt32 => f64::from(u32::from_ne_bytes(number_at(content, index)?)),
            SampleType::Float32 => f64::from(f32::from_ne_bytes(number_at(content, index)?)),
            SampleType::Float64 => f64::from_ne_bytes(number_at(content, index)?),
        };
        Some(match self.header.scales.get(sample) {
            Some((offset, scale)) if self.header.no_data != Some(value as f32) => {
                (value * scale + offset) as f32
            }
            _ => value as f32,
        })
    }

    /// The values of a rectangle, as [`crate::GenericValues::values_at`].
    pub(super) fn values_at(
        &self,
        [x, y]: [usize; 2],
        [width, height]: [usize; 2],
        samples: &[usize],
        values: &mut Vec<f32>,
    ) -> Result<bool, GridError> {
        values.clear();
        let (end_x, end_y) = (x.saturating_add(width), y.saturating_add(height));
        if end_x > self.header.width || end_y > self.header.height {
            return Err(GridError::NoSuchNode { x, y });
        }
        if width == 0 || height == 0 {
            return Ok(true);
        }
        let can_have_missing = !self.is_simple(samples)
            || x / 256 != (end_x - 1) / 256
            || self.file_row(y) / 256 != self.file_row(end_y - 1) / 256;
        let mut has_missing = false;
        for y in y..end_y {
            for x in x..end_x {
                for sample in samples {
                    let value = self.value_at(x, y, *sample)?;
                    has_missing |= can_have_missing && self.header.is_missing(value);
                    values.push(value);
                }
            }
        }
        Ok(!has_missing)
    }

    /// Whether upstream copies the values of a rectangle inside one block, without
    /// looking for NaN.
    fn is_simple(&self, samples: &[usize]) -> bool {
        let header = &self.header;
        self.block_width == 256
            && self.block_height == 256
            && !header.is_planar
            && header.samples > 1
            && header.sample_type == SampleType::Float32
            && header.no_data.is_none()
            && header.scales.is_empty()
            && (1..=3).contains(&samples.len())
            && samples.windows(2).all(|pair| pair[1] == pair[0] + 1)
    }

    /// The content of a block. Its numbers are stored as this computer does it.
    fn block(&self, number: usize) -> Result<Arc<[u8]>, GridError> {
        let Source {
            file,
            cache,
            file_number,
        } = &self.source;
        let key = BlockKey {
            file: *file_number,
            grid: self.directory,
            block: number as u64,
        };
        cache.get_or_load(key, || {
            let file = file.as_ref();
            let offset = self.offsets.get(number).copied().unwrap_or(0);
            let count = self.byte_counts.get(number).copied().unwrap_or(0);
            // GDAL leaves out blocks without data, but libtiff does not read such files.
            if count == 0 || count > 2 * MAX_BLOCK_BYTES {
                return Err(invalid(file, "a block is missing or too large"));
            }
            let end = offset.checked_add(count);
            if end.is_none_or(|end| file.size().is_ok_and(|size| end > size)) {
                return Err(GridError::Truncated {
                    name: file.name().to_owned(),
                });
            }
            let mut content = vec![0; count as usize];
            read_exact_at(file, offset, &mut content)?;
            let header = &self.header;
            let stride = if header.is_planar { 1 } else { header.samples };
            let stride = usize::from(stride);
            let row = self.block_width * stride;
            let size = self.rows(number) * row * header.sample_type.size();
            self.coding.decode(file, content, size, row, stride)
        })
    }

    /// The number of rows of a block. The last strip can be shorter, but not a tile.
    fn rows(&self, number: usize) -> usize {
        if self.is_tiled {
            return self.block_height;
        }
        let first = number % self.block_count * self.block_height;
        (self.header.height - first).min(self.block_height)
    }
}

fn number_at<const N: usize>(content: &[u8], index: usize) -> Option<[u8; N]> {
    let start = index.checked_mul(N)?;
    content.get(start..)?.first_chunk().copied()
}

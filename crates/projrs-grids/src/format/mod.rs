// Upstream: PROJ/src/grids.cpp

//! Reading the header of a grid file.

mod ctable2;
#[cfg(feature = "geotiff")]
mod geotiff;
mod gtx;
mod ntv1;
mod ntv2;
mod rows;

use crate::grid::{Generic, Horizontal, Vertical};
use crate::{GridError, GridFile, GridFiles, GridSet};

/// Opens a file with shifts of longitude and latitude.
pub(crate) fn open_horizontal(
    files: &dyn GridFiles,
    name: &str,
) -> Result<GridSet<Horizontal>, GridError> {
    if name == "null" {
        return Ok(GridSet::null());
    }
    let file = files.open(name)?;
    let mut header = [0; 160];
    let count = file.read_at(0, &mut header)?;
    let has = |start: usize, text: &[u8]| header[..count][start.min(count)..].starts_with(text);
    if count >= 160 && has(0, b"HEADER") && has(96, b"W GRID") && has(144, b"TO      NAD83   ") {
        ntv1::open(&file, files.cache())
    } else if has(0, b"CTABLE V2") {
        ctable2::open(&file, files.cache())
    } else if has(0, b"NUM_OREC") && has(48, b"GS_TYPE") {
        ntv2::open(&file, files.cache())
    } else if is_tiff(&header[..count]) {
        open_tiff_horizontal(&file, files.cache())
    } else {
        Err(unknown_format(name))
    }
}

/// Opens a file with shifts of the height.
pub(crate) fn open_vertical(
    files: &dyn GridFiles,
    name: &str,
) -> Result<GridSet<Vertical>, GridError> {
    if name == "null" {
        return Ok(GridSet::null());
    }
    let file = files.open(name)?;
    // GTX files have no mark at the start.
    if file.name().ends_with("gtx") || file.name().ends_with("GTX") {
        return gtx::open(&file, files.cache());
    }
    if starts_as_tiff(file.as_ref())? {
        open_tiff_vertical(&file, files.cache())
    } else {
        Err(unknown_format(name))
    }
}

/// Opens a file with any values.
pub(crate) fn open_generic(
    files: &dyn GridFiles,
    name: &str,
) -> Result<GridSet<Generic>, GridError> {
    if name == "null" {
        return Ok(GridSet::null());
    }
    let file = files.open(name)?;
    if starts_as_tiff(file.as_ref())? {
        open_tiff_generic(&file, files.cache())
    } else {
        Err(unknown_format(name))
    }
}

#[cfg(feature = "geotiff")]
use geotiff::{
    open_generic as open_tiff_generic, open_horizontal as open_tiff_horizontal,
    open_vertical as open_tiff_vertical,
};

#[cfg(not(feature = "geotiff"))]
use without_tiff::{
    open as open_tiff_generic, open as open_tiff_horizontal, open as open_tiff_vertical,
};

#[cfg(not(feature = "geotiff"))]
mod without_tiff {
    use std::sync::Arc;

    use super::unknown_format;
    use crate::grid::GridKind;
    use crate::{BlockCache, GridError, GridFile, GridSet};

    pub(super) fn open<K: GridKind>(
        file: &Arc<dyn GridFile>,
        _cache: &Arc<BlockCache>,
    ) -> Result<GridSet<K>, GridError> {
        Err(unknown_format(file.name()))
    }
}

fn unknown_format(name: &str) -> GridError {
    GridError::UnknownFormat {
        name: name.to_owned(),
    }
}

fn starts_as_tiff(file: &dyn GridFile) -> Result<bool, GridError> {
    let mut header = [0; 4];
    let count = file.read_at(0, &mut header)?;
    Ok(is_tiff(&header[..count]))
}

/// Whether the file starts like a TIFF or `BigTIFF` file of any byte order.
fn is_tiff(header: &[u8]) -> bool {
    matches!(header, [b'I', b'I', ..] | [b'M', b'M', ..])
        && matches!(header.get(2..4), Some([0x2A | 0x2B, 0] | [0, 0x2A | 0x2B]))
}

/// Creates the error for a wrong file.
fn invalid(file: &dyn GridFile, problem: &'static str) -> GridError {
    GridError::Invalid {
        name: file.name().to_owned(),
        problem,
    }
}

/// The bytes at `start`. The header must be long enough.
fn bytes<const N: usize>(header: &[u8], start: usize) -> [u8; N] {
    let mut bytes = [0; N];
    if let Some(source) = header.get(start..start + N) {
        bytes.copy_from_slice(source);
    }
    bytes
}

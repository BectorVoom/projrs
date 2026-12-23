// Upstream: PROJ/src/grids.cpp

//! What one directory says about its grid: size, area, type of the values, metadata.

use std::collections::HashMap;
use std::f64::consts::PI;

use projrs_core::DEG_TO_RAD;

use super::tiff::{Directory, invalid, tag};
use crate::{Extent, GridError};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SampleType {
    Int16,
    UInt16,
    Int32,
    UInt32,
    Float32,
    Float64,
}

impl SampleType {
    /// The number of bytes of one value.
    pub(super) const fn size(self) -> usize {
        match self {
            Self::Int16 | Self::UInt16 => 2,
            Self::Int32 | Self::UInt32 | Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    fn read(directory: &Directory<'_>) -> Result<Self, GridError> {
        let file = directory.reader.file();
        // One number for each sample. libtiff wants them to be equal.
        let common = |code| {
            let numbers = directory.numbers(code)?.unwrap_or_default();
            match numbers.first() {
                Some(first) if numbers.iter().all(|number| number == first) => Ok(*first),
                Some(_) => Err(invalid(file, "the samples have different types")),
                None => Err(invalid(file, "the type of the samples is missing")),
            }
        };
        match (common(tag::SAMPLE_FORMAT)?, common(tag::BITS_PER_SAMPLE)?) {
            (2, 16) => Ok(Self::Int16),
            (1, 16) => Ok(Self::UInt16),
            (2, 32) => Ok(Self::Int32),
            (1, 32) => Ok(Self::UInt32),
            (3, 32) => Ok(Self::Float32),
            (3, 64) => Ok(Self::Float64),
            _ => Err(invalid(file, "the type of the samples is not supported")),
        }
    }
}

/// The description of one grid.
pub(super) struct Header {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) samples: u16,
    pub(super) sample_type: SampleType,
    /// Whether each sample has blocks of its own.
    pub(super) is_planar: bool,
    /// Whether this is an image of its own, not an overview of another one.
    pub(super) is_page: bool,
    pub(super) extent: Extent,
    /// Whether the first row of the file is the southernmost one.
    pub(super) is_bottom_up: bool,
    /// Offset and scale of each sample, or nothing.
    pub(super) scales: Vec<(f64, f64)>,
    pub(super) no_data: Option<f32>,
    pub(super) metadata: Metadata,
}

impl Header {
    pub(super) fn read(directory: &Directory<'_>) -> Result<Self, GridError> {
        let file = directory.reader.file();
        let size = |code| match directory.number(code)? {
            Some(size @ 1..=0x7fff_ffff) => Ok(size as usize),
            _ => Err(invalid(file, "the image size is wrong")),
        };
        let (width, height) = (size(tag::IMAGE_WIDTH)?, size(tag::IMAGE_LENGTH)?);
        let samples = directory.number(tag::SAMPLES_PER_PIXEL)?.unwrap_or(0);
        let samples = u16::try_from(samples).unwrap_or(0);
        if samples == 0 {
            return Err(invalid(file, "the number of samples is wrong"));
        }
        let sample_type = SampleType::read(directory)?;
        let is_planar = match directory.number(tag::PLANAR_CONFIG)? {
            None | Some(1) => false,
            Some(2) => true,
            Some(_) => return Err(invalid(file, "the order of the samples is wrong")),
        };
        if directory.number(tag::PHOTOMETRIC)?.unwrap_or(1) != 1 {
            return Err(invalid(file, "the photometric value is not supported"));
        }
        let (extent, is_bottom_up) = read_extent(directory, width, height)?;
        let text = directory.text(tag::GDAL_METADATA)?.unwrap_or_default();
        let (metadata, scales) = read_metadata(&text, samples);
        let no_data = directory.text(tag::GDAL_NODATA)?;
        let no_data = no_data.and_then(|text| text.trim().parse::<f64>().ok());
        Ok(Self {
            width,
            height,
            samples,
            sample_type,
            is_planar: is_planar && samples > 1,
            is_page: matches!(directory.number(tag::SUBFILE_TYPE)?, None | Some(0 | 2)),
            extent,
            is_bottom_up,
            scales,
            no_data: no_data.map(|value| value as f32),
            metadata,
        })
    }

    /// Whether a value stands for no data.
    pub(super) fn is_missing(&self, value: f32) -> bool {
        self.no_data == Some(value) || value.is_nan()
    }
}

/// Reads the area, and whether the first row is the southernmost one.
fn read_extent(
    directory: &Directory<'_>,
    width: usize,
    height: usize,
) -> Result<(Extent, bool), GridError> {
    const MODEL_TYPE: u64 = 1024;
    const RASTER_TYPE: u64 = 1025;
    let file = directory.reader.file();
    let mut is_geographic = true;
    let mut is_pixel_area = false;
    if let Some(keys) = directory.numbers(tag::GEO_KEYS)? {
        if keys.is_empty() || keys.len() % 4 != 0 {
            return Err(invalid(file, "the GeoKeys are wrong"));
        }
        if keys[0] != 1 {
            return Err(invalid(file, "the GeoTIFF version is not supported"));
        }
        for key in keys.as_chunks::<4>().0.iter().skip(1) {
            match (key[0], key[3]) {
                (MODEL_TYPE, 1) => is_geographic = false,
                (MODEL_TYPE, 2) => {}
                (MODEL_TYPE, _) => {
                    return Err(invalid(file, "the model type is not supported"));
                }
                (RASTER_TYPE, 1) => is_pixel_area = true,
                _ => {}
            }
        }
    }

    let matrix = directory.doubles(tag::GEO_TRANS_MATRIX)?;
    let (mut west, mut north, x_step, y_step);
    if let Some(matrix) = matrix.filter(|matrix| matrix.len() == 16) {
        if matrix[1] != 0.0 || matrix[4] != 0.0 {
            return Err(invalid(file, "rotated grids are not supported"));
        }
        west = matrix[3];
        x_step = matrix[0];
        north = matrix[7];
        // The pixel scale counts southwards.
        y_step = -matrix[5];
    } else {
        let scale = directory.doubles(tag::GEO_PIXEL_SCALE)?;
        let Some([x_scale, y_scale, _]) = scale.as_deref() else {
            return Err(invalid(file, "the pixel scale is missing or wrong"));
        };
        let points = directory.doubles(tag::GEO_TIE_POINTS)?;
        let Some([column, row, _, x, y, _]) = points.as_deref() else {
            return Err(invalid(file, "the tie point is missing or wrong"));
        };
        (x_step, y_step) = (*x_scale, *y_scale);
        west = x - column * x_step;
        north = y + row * y_step;
    }
    if is_pixel_area {
        west += 0.5 * x_step;
        north -= 0.5 * y_step;
    }

    let factor = if is_geographic { DEG_TO_RAD } else { 1.0 };
    let steps = [x_step * factor, y_step.abs() * factor];
    let east = (west + x_step * (width - 1) as f64) * factor;
    let mut south = (north - y_step * (height - 1) as f64) * factor;
    west *= factor;
    north *= factor;
    if y_step < 0.0 {
        std::mem::swap(&mut north, &mut south);
    }
    let is_plausible = !is_geographic
        || (west.abs() <= 4.0 * PI
            && east.abs() <= 4.0 * PI
            && north.abs() <= PI + 1e-5
            && south.abs() <= PI + 1e-5);
    if !(is_plausible && west < east && south < north && steps[0] > 1e-10 && steps[1] > 1e-10) {
        return Err(invalid(file, "the area is wrong"));
    }
    let extent = Extent::new(is_geographic, [west, south, east, north], steps);
    Ok((extent, y_step < 0.0))
}

/// Texts by sample and key. Those of the whole grid have the sample -1.
#[derive(Debug, Default)]
pub(super) struct Metadata(HashMap<i32, HashMap<String, String>>);

impl Metadata {
    /// A text, or an empty one.
    pub(super) fn get(&self, key: &str, sample: Option<usize>) -> &str {
        let sample = sample.map_or(-1, |sample| i32::try_from(sample).unwrap_or(i32::MAX));
        let texts = self.0.get(&sample);
        texts
            .and_then(|texts| texts.get(key))
            .map_or("", |text| text)
    }
}

/// Reads the text that GDAL writes, with upstream's simple rules for XML. Returns offset
/// and scale of each sample, too, or nothing if there are none.
fn read_metadata(text: &str, samples: u16) -> (Metadata, Vec<(f64, f64)>) {
    let mut metadata = Metadata::default();
    let mut scales = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<Item ") {
        let Some((item, after)) = rest[start..].split_once('>') else {
            break;
        };
        let Some((value, after)) = after.split_once('<') else {
            break;
        };
        // `None` inside means that the closing quote is missing.
        let attribute = |name: &str| {
            let (_, value) = item.split_once(name)?;
            Some(value.split_once('"').map(|(value, _)| value))
        };
        let Some(Some(name)) = attribute("name=\"") else {
            break;
        };
        let sample = item.split_once("sample=\"");
        let sample = sample.map_or(-1, |(_, sample)| leading_number(sample));
        let texts = metadata.0.entry(sample).or_default();
        texts.insert(name.to_owned(), value.to_owned());
        match attribute("role=\"") {
            Some(None) => break,
            Some(Some(role @ ("offset" | "scale")))
                if (0..i32::from(samples)).contains(&sample) =>
            {
                scales.resize(usize::from(samples), (0.0, 1.0));
                let (offset, scale) = &mut scales[sample as usize];
                let target = if role == "offset" { offset } else { scale };
                *target = value.trim().parse().unwrap_or(*target);
            }
            _ => {}
        }
        rest = after;
    }
    (metadata, scales)
}

/// The whole number at the start of a text, or 0 (`atoi`).
fn leading_number(text: &str) -> i32 {
    let text = text.trim_start();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let length = digits.bytes().take_while(u8::is_ascii_digit).count();
    let end = text.len() - digits.len() + length;
    text[..end].parse().unwrap_or(0)
}

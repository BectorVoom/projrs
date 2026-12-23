// Upstream: PROJ/src/grids.cpp

//! Decompression of TIFF blocks. Upstream leaves this to libtiff.

use super::georef::SampleType;
use super::tiff::{Directory, invalid, tag};
use crate::{GridError, GridFile};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Compression {
    None,
    Lzw,
    Deflate,
}

/// What was done to the values before compression.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Predictor {
    None,
    /// Each value is the difference to the one before it.
    Horizontal,
    /// The same with bytes, after all first bytes of a row were put together, then all
    /// second ones, and so on.
    FloatingPoint,
}

/// How the blocks of an image are stored.
#[derive(Clone, Copy, Debug)]
pub(super) struct Coding {
    compression: Compression,
    predictor: Predictor,
    is_little: bool,
    sample_type: SampleType,
}

impl Coding {
    pub(super) fn read(
        directory: &Directory<'_>,
        sample_type: SampleType,
    ) -> Result<Self, GridError> {
        let file = directory.reader.file();
        let compression = match directory.number(tag::COMPRESSION)? {
            None | Some(1) => Compression::None,
            Some(5) => Compression::Lzw,
            Some(8 | 32946) => Compression::Deflate,
            Some(_) => return Err(invalid(file, "the compression is not supported")),
        };
        let predictor = match directory.number(tag::PREDICTOR)? {
            // The tag belongs to the compression.
            _ if compression == Compression::None => Predictor::None,
            None | Some(1) => Predictor::None,
            Some(2) => Predictor::Horizontal,
            Some(3) if matches!(sample_type, SampleType::Float32 | SampleType::Float64) => {
                Predictor::FloatingPoint
            }
            Some(_) => return Err(invalid(file, "the predictor is not supported")),
        };
        Ok(Self {
            compression,
            predictor,
            is_little: directory.reader.is_little(),
            sample_type,
        })
    }

    /// Returns the `size` bytes of a block, with numbers as this computer stores them.
    /// `row` is the number of values of a row, and `stride` the distance of two values of
    /// the same sample.
    pub(super) fn decode(
        &self,
        file: &dyn GridFile,
        mut content: Vec<u8>,
        size: usize,
        row: usize,
        stride: usize,
    ) -> Result<Vec<u8>, GridError> {
        let mut decoded = match self.compression {
            Compression::None => {
                content.truncate(size);
                content
            }
            Compression::Lzw => decode_lzw(&content, size),
            Compression::Deflate => decode_deflate(&content, size),
        };
        if decoded.len() != size {
            return Err(invalid(file, "a block is too short or damaged"));
        }
        let value_size = self.sample_type.size();
        if self.predictor == Predictor::FloatingPoint {
            for row in decoded.chunks_exact_mut(row * value_size) {
                for index in stride..row.len() {
                    row[index] = row[index].wrapping_add(row[index - stride]);
                }
                join_bytes(row, value_size);
            }
            return Ok(decoded);
        }
        if self.is_little != cfg!(target_endian = "little") {
            for value in decoded.chunks_exact_mut(value_size) {
                value.reverse();
            }
        }
        if self.predictor == Predictor::Horizontal {
            for row in decoded.chunks_exact_mut(row * value_size) {
                match value_size {
                    2 => add_up(row, stride, |one, other| {
                        let sum = u16::from_ne_bytes(one).wrapping_add(u16::from_ne_bytes(other));
                        sum.to_ne_bytes()
                    }),
                    4 => add_up(row, stride, |one, other| {
                        let sum = u32::from_ne_bytes(one).wrapping_add(u32::from_ne_bytes(other));
                        sum.to_ne_bytes()
                    }),
                    _ => add_up(row, stride, |one, other| {
                        let sum = u64::from_ne_bytes(one).wrapping_add(u64::from_ne_bytes(other));
                        sum.to_ne_bytes()
                    }),
                }
            }
        }
        Ok(decoded)
    }
}

/// Returns at most `size` bytes. A block that is damaged gives fewer. As in libtiff, what
/// follows does not matter.
fn decode_lzw(content: &[u8], size: usize) -> Vec<u8> {
    use weezl::{BitOrder, LzwStatus, decode::Decoder};
    let mut decoder = Decoder::with_tiff_size_switch(BitOrder::Msb, 8);
    let mut decoded = vec![0; size];
    let (mut consumed, mut count) = (0, 0);
    while count < size {
        let result = decoder.decode_bytes(&content[consumed..], &mut decoded[count..]);
        consumed += result.consumed_in;
        count += result.consumed_out;
        let has_progress = result.consumed_in + result.consumed_out > 0;
        if !matches!(result.status, Ok(LzwStatus::Ok)) || !has_progress {
            break;
        }
    }
    decoded.truncate(count);
    decoded
}

/// As [`decode_lzw`].
fn decode_deflate(content: &[u8], size: usize) -> Vec<u8> {
    use flate2::{Decompress, FlushDecompress};
    let mut decoded = vec![0; size];
    let mut decoder = Decompress::new(true);
    // An error leaves the number of bytes too small, unless it comes after the block.
    let _ = decoder.decompress(content, &mut decoded, FlushDecompress::Finish);
    decoded.truncate(usize::try_from(decoder.total_out()).unwrap_or(0));
    decoded
}

/// Adds to each value of a row the one before it of the same sample.
fn add_up<const N: usize>(row: &mut [u8], stride: usize, add: fn([u8; N], [u8; N]) -> [u8; N]) {
    let (values, _) = row.as_chunks_mut::<N>();
    for index in stride..values.len() {
        values[index] = add(values[index], values[index - stride]);
    }
}

/// Puts the bytes of each value together. The row has the highest bytes of all values
/// first, whatever the byte order of the file is.
fn join_bytes(row: &mut [u8], value_size: usize) {
    let planes = row.to_vec();
    let count = row.len() / value_size;
    for (index, value) in row.chunks_exact_mut(value_size).enumerate() {
        for (place, byte) in value.iter_mut().enumerate() {
            let plane = if cfg!(target_endian = "little") {
                value_size - 1 - place
            } else {
                place
            };
            *byte = planes[plane * count + index];
        }
    }
}

// Upstream: PROJ/src/grids.cpp

//! The directories of a TIFF file and the values of their tags. Upstream leaves this to
//! libtiff.

use crate::{GridError, GridFile, read_exact_at};

/// The tags that the reader needs.
pub(super) mod tag {
    pub const SUBFILE_TYPE: u16 = 254;
    pub const IMAGE_WIDTH: u16 = 256;
    pub const IMAGE_LENGTH: u16 = 257;
    pub const BITS_PER_SAMPLE: u16 = 258;
    pub const COMPRESSION: u16 = 259;
    pub const PHOTOMETRIC: u16 = 262;
    pub const STRIP_OFFSETS: u16 = 273;
    pub const SAMPLES_PER_PIXEL: u16 = 277;
    pub const ROWS_PER_STRIP: u16 = 278;
    pub const STRIP_BYTE_COUNTS: u16 = 279;
    pub const PLANAR_CONFIG: u16 = 284;
    pub const PREDICTOR: u16 = 317;
    pub const TILE_WIDTH: u16 = 322;
    pub const TILE_LENGTH: u16 = 323;
    pub const TILE_OFFSETS: u16 = 324;
    pub const TILE_BYTE_COUNTS: u16 = 325;
    pub const SAMPLE_FORMAT: u16 = 339;
    pub const GEO_PIXEL_SCALE: u16 = 33550;
    pub const GEO_TIE_POINTS: u16 = 33922;
    pub const GEO_TRANS_MATRIX: u16 = 34264;
    pub const GEO_KEYS: u16 = 34735;
    pub const GDAL_METADATA: u16 = 42112;
    pub const GDAL_NODATA: u16 = 42113;
}

/// Largest number of bytes of one tag.
const MAX_TAG_BYTES: u64 = 16 * 1024 * 1024;

/// Largest number of tags of a directory, as in libtiff.
const MAX_TAGS: u64 = 65535;

/// The error for a wrong file.
pub(super) fn invalid(file: &dyn GridFile, problem: &'static str) -> GridError {
    GridError::Invalid {
        name: file.name().to_owned(),
        problem,
    }
}

/// Reads the structure of a file.
#[derive(Clone, Copy)]
pub(super) struct Reader<'a> {
    file: &'a dyn GridFile,
    is_little: bool,
    /// Whether offsets have 8 bytes.
    is_big_tiff: bool,
}

impl<'a> Reader<'a> {
    /// Reads the first bytes. Returns the offset of the first directory, too.
    pub(super) fn open(file: &'a dyn GridFile) -> Result<(Self, u64), GridError> {
        let mut start = [0; 16];
        let count = file.read_at(0, &mut start)?;
        let unknown = || GridError::UnknownFormat {
            name: file.name().to_owned(),
        };
        let mut reader = Self {
            file,
            is_little: start.starts_with(b"II"),
            is_big_tiff: false,
        };
        if !reader.is_little && !start.starts_with(b"MM") {
            return Err(unknown());
        }
        match reader.number(&start[2..4]) {
            42 => {}
            43 => reader.is_big_tiff = true,
            _ => return Err(unknown()),
        }
        let (size, offset) = if reader.is_big_tiff {
            if reader.number(&start[4..6]) != 8 || reader.number(&start[6..8]) != 0 {
                return Err(invalid(file, "the BigTIFF header is wrong"));
            }
            (16, reader.number(&start[8..16]))
        } else {
            (8, reader.number(&start[4..8]))
        };
        if count < size {
            return Err(reader.truncated());
        }
        Ok((reader, offset))
    }

    pub(super) const fn file(&self) -> &'a dyn GridFile {
        self.file
    }

    pub(super) const fn is_little(&self) -> bool {
        self.is_little
    }

    fn truncated(&self) -> GridError {
        GridError::Truncated {
            name: self.file.name().to_owned(),
        }
    }

    /// Reads bytes after checking that the file has them, so that a wrong size does not
    /// reserve memory.
    fn bytes(&self, offset: u64, size: u64) -> Result<Vec<u8>, GridError> {
        let end = offset.checked_add(size);
        if end.is_none_or(|end| self.file.size().is_ok_and(|size| end > size)) {
            return Err(self.truncated());
        }
        let mut bytes = vec![0; usize::try_from(size).map_err(|_| self.truncated())?];
        read_exact_at(self.file, offset, &mut bytes)?;
        Ok(bytes)
    }

    /// An unsigned number of up to 8 bytes.
    fn number(&self, bytes: &[u8]) -> u64 {
        let add = |number, byte: &u8| (number << 8) | u64::from(*byte);
        if self.is_little {
            bytes.iter().rev().fold(0, add)
        } else {
            bytes.iter().fold(0, add)
        }
    }

    /// Reads the directory at `offset`.
    pub(super) fn directory(self, offset: u64) -> Result<Directory<'a>, GridError> {
        let (count_size, tag_size, offset_size) = if self.is_big_tiff {
            (8, 20, 8)
        } else {
            (2, 12, 4)
        };
        let count = self.number(&self.bytes(offset, count_size)?);
        if count == 0 || count > MAX_TAGS {
            return Err(invalid(self.file, "a directory has a wrong size"));
        }
        let tags = self.bytes(offset + count_size, count * tag_size)?;
        // As in libtiff, a file may end without the offset of the next directory.
        let next = self.bytes(offset + count_size + count * tag_size, offset_size);
        let next = match next {
            Ok(next) => self.number(&next),
            Err(GridError::Truncated { .. }) => 0,
            Err(error) => return Err(error),
        };
        let value_start = 4 + offset_size as usize;
        let tags = tags.chunks_exact(tag_size as usize).map(|bytes| Tag {
            code: self.number(&bytes[..2]) as u16,
            kind: self.number(&bytes[2..4]) as u16,
            count: self.number(&bytes[4..value_start]),
            value: bytes[value_start..].to_vec(),
        });
        Ok(Directory {
            reader: self,
            tags: tags.collect(),
            next,
        })
    }
}

/// One entry of a directory.
struct Tag {
    code: u16,
    kind: u16,
    count: u64,
    /// The values, or their offset if they need more space.
    value: Vec<u8>,
}

/// The tags of one image.
pub(super) struct Directory<'a> {
    pub(super) reader: Reader<'a>,
    tags: Vec<Tag>,
    /// The offset of the next directory, or 0.
    pub(super) next: u64,
}

impl Directory<'_> {
    pub(super) fn has(&self, code: u16) -> bool {
        self.tags.iter().any(|tag| tag.code == code)
    }

    /// The values of a tag with their size, or `None` without the tag. Tags of a type
    /// that is not in `sizes` do not count, as in libtiff.
    fn values(
        &self,
        code: u16,
        sizes: &[(u16, usize)],
    ) -> Result<Option<(Vec<u8>, usize)>, GridError> {
        let Some(tag) = self.tags.iter().find(|tag| tag.code == code) else {
            return Ok(None);
        };
        let Some((_, size)) = sizes.iter().find(|(kind, _)| *kind == tag.kind) else {
            return Ok(None);
        };
        let total = tag.count.saturating_mul(*size as u64);
        if total > MAX_TAG_BYTES {
            return Err(invalid(self.reader.file, "a tag is too large"));
        }
        let bytes = match tag.value.get(..total as usize) {
            Some(bytes) => bytes.to_vec(),
            None => self.reader.bytes(self.reader.number(&tag.value), total)?,
        };
        Ok(Some((bytes, *size)))
    }

    /// The unsigned numbers of a tag.
    pub(super) fn numbers(&self, code: u16) -> Result<Option<Vec<u64>>, GridError> {
        let values = self.values(code, &[(1, 1), (3, 2), (4, 4), (16, 8)])?;
        Ok(values.map(|(bytes, size)| {
            let numbers = bytes.chunks_exact(size);
            numbers.map(|bytes| self.reader.number(bytes)).collect()
        }))
    }

    /// The only number of a tag, or the first one.
    pub(super) fn number(&self, code: u16) -> Result<Option<u64>, GridError> {
        Ok(self
            .numbers(code)?
            .and_then(|numbers| numbers.first().copied()))
    }

    /// The floating-point numbers of a tag.
    pub(super) fn doubles(&self, code: u16) -> Result<Option<Vec<f64>>, GridError> {
        let values = self.values(code, &[(11, 4), (12, 8)])?;
        Ok(values.map(|(bytes, size)| {
            let numbers = bytes.chunks_exact(size).map(|bytes| {
                let bits = self.reader.number(bytes);
                if size == 4 {
                    f64::from(f32::from_bits(bits as u32))
                } else {
                    f64::from_bits(bits)
                }
            });
            numbers.collect()
        }))
    }

    /// The text of a tag, up to its first zero byte.
    pub(super) fn text(&self, code: u16) -> Result<Option<String>, GridError> {
        Ok(self.values(code, &[(2, 1)])?.map(|(bytes, _)| {
            let text = bytes.split(|byte| *byte == 0).next().unwrap_or_default();
            String::from_utf8_lossy(text).into_owned()
        }))
    }
}

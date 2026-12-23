// Upstream: PROJ/src/grids.cpp

//! GeoTIFF files.

mod blocks;
mod decode;
mod georef;
mod tiff;
mod values;

use std::collections::HashSet;
use std::f64::consts::PI;
use std::sync::Arc;

use blocks::{Blocks, Source};
use tiff::{Directory, Reader, invalid};
use values::{TiffGeneric, TiffHorizontal, TiffVertical};

use crate::grid::{Generic, Grid, Hierarchy, Horizontal, Vertical};
use crate::{BlockCache, Extent, GridError, GridFile, GridKind, GridSet};

/// One image of a file with the name of its grid.
struct Image {
    name: String,
    /// Whether it is the first one, which must be a suitable grid. Others are skipped.
    is_first: bool,
    blocks: Blocks,
}

impl Image {
    fn metadata(&self, key: &str, sample: Option<usize>) -> &str {
        self.blocks.header.metadata.get(key, sample)
    }

    /// The samples whose description is one of `names`, and whether any sample has a
    /// description.
    fn described(&self, names: &[&str]) -> (Option<usize>, bool) {
        let samples = 0..usize::from(self.blocks.header.samples);
        let mut found = None;
        let mut has_any = false;
        for sample in samples {
            let description = self.metadata("DESCRIPTION", Some(sample));
            has_any |= !description.is_empty();
            if names.contains(&description) {
                found = Some(sample);
            }
        }
        (found, has_any)
    }
}

/// The names, size, and area of the grid of an image.
struct Description {
    name: String,
    own_name: String,
    parent_name: String,
    size: [usize; 2],
    extent: Extent,
}

impl Description {
    fn new(image: &Image) -> Self {
        let header = &image.blocks.header;
        Self {
            name: image.name.clone(),
            own_name: image.metadata("grid_name", None).to_owned(),
            parent_name: image.metadata("parent_grid_name", None).to_owned(),
            size: [header.width, header.height],
            extent: header.extent,
        }
    }

    /// Puts the grid into the grids of its file.
    fn add_to<K: GridKind>(self, grids: &mut Hierarchy<K>, values: Box<K::Values>) {
        let grid = Grid::new(self.name, self.size, self.extent, values);
        grids.add(&self.own_name, &self.parent_name, grid);
    }
}

/// Whether an error is about the content of the file, not about reading it.
const fn is_damage(error: &GridError) -> bool {
    matches!(
        error,
        GridError::Invalid { .. } | GridError::Truncated { .. }
    )
}

/// Reads the headers of all images (`GTiffDataset::nextGrid`). As in upstream, a later
/// image that is wrong ends the file without an error.
fn read_images(file: &Arc<dyn GridFile>, cache: &Arc<BlockCache>) -> Result<Vec<Image>, GridError> {
    let source = Source {
        file: Arc::clone(file),
        cache: Arc::clone(cache),
        file_number: cache.next_file(),
    };
    let (reader, offset) = Reader::open(file.as_ref())?;
    let mut offsets = HashSet::from([offset]);
    let mut directory = Some(reader.directory(offset)?);
    let mut images: Vec<Image> = Vec::new();
    while let Some(current) = directory {
        let number = images.len() as u32;
        let blocks = match Blocks::read(source.clone(), number, &current) {
            Err(error) if number > 0 && is_damage(&error) => break,
            blocks => blocks?,
        };
        directory = read_next(reader, &current, &mut offsets)?;
        let mut name = file.name().to_owned();
        let own_name = blocks.header.metadata.get("grid_name", None);
        if !own_name.is_empty() {
            name = format!("{name}, {own_name}");
        }
        if number > 0 || directory.is_some() {
            name = format!("{name} (index {})", number + 1);
        }
        images.push(Image {
            name,
            is_first: number == 0,
            blocks,
        });
    }
    // Overviews have nothing of their own.
    if images
        .first()
        .is_some_and(|first| !first.blocks.header.is_page)
    {
        return Err(invalid(file.as_ref(), "the first image is no grid"));
    }
    images.retain(|image| image.blocks.header.is_page);
    Ok(images)
}

/// The directory after `current`, if there is one that can be read and is new.
fn read_next<'a>(
    reader: Reader<'a>,
    current: &Directory<'a>,
    offsets: &mut HashSet<u64>,
) -> Result<Option<Directory<'a>>, GridError> {
    if current.next == 0 || !offsets.insert(current.next) {
        return Ok(None);
    }
    match reader.directory(current.next) {
        Err(error) if is_damage(&error) => Ok(None),
        directory => directory.map(Some),
    }
}

fn finish<K: GridKind>(file: &dyn GridFile, grids: Hierarchy<K>) -> GridSet<K> {
    GridSet::new(file.name().to_owned(), "gtiff", grids.finish())
}

/// `GTiffHGridShiftSet::open`.
pub(super) fn open_horizontal(
    file: &Arc<dyn GridFile>,
    cache: &Arc<BlockCache>,
) -> Result<GridSet<Horizontal>, GridError> {
    const FROM_ARC_SECONDS: f64 = (PI / 180.0) / 3600.0;
    let wrong = |problem| Err(invalid(file.as_ref(), problem));
    let mut grids = Hierarchy::default();
    // An image without these facts has those of the image before it.
    let mut samples = [0, 1];
    let mut factor = FROM_ARC_SECONDS;
    let mut is_east_positive = true;
    for image in read_images(file, cache)? {
        let count = usize::from(image.blocks.header.samples);
        if count < 2 {
            if image.is_first {
                return wrong("a horizontal grid needs two samples");
            }
            continue;
        }
        let (latitude, has_descriptions) = image.described(&["latitude_offset"]);
        let (longitude, _) = image.described(&["longitude_offset"]);
        match (latitude, longitude) {
            (Some(latitude), Some(longitude)) => samples = [latitude, longitude],
            (None, None) if !has_descriptions => {}
            // For example the accuracy of the shifts.
            (None, None) if !image.is_first => continue,
            _ => return wrong("the shift of longitude or latitude is missing"),
        }
        if samples.iter().any(|sample| *sample >= count) {
            return wrong("a sample is missing");
        }
        if longitude.is_some() {
            match image.metadata("positive_value", longitude) {
                "" => {}
                "west" => is_east_positive = false,
                "east" => is_east_positive = true,
                _ => return wrong("the positive direction is not supported"),
            }
        }
        let [unit, other] = samples.map(|sample| image.metadata("UNITTYPE", Some(sample)));
        if unit != other {
            return wrong("longitude and latitude have different units");
        }
        match unit {
            "" => {}
            "arc-second" | "arc-seconds per year" => factor = FROM_ARC_SECONDS,
            "radian" => factor = 1.0,
            "degree" => factor = PI / 180.0,
            _ => return wrong("the unit is not supported"),
        }
        let description = Description::new(&image);
        let values = TiffHorizontal {
            blocks: image.blocks,
            samples,
            factor,
            is_east_positive,
        };
        description.add_to::<Horizontal>(&mut grids, Box::new(values));
    }
    Ok(finish(file.as_ref(), grids))
}

/// `GTiffVGridShiftSet::open`.
pub(super) fn open_vertical(
    file: &Arc<dyn GridFile>,
    cache: &Arc<BlockCache>,
) -> Result<GridSet<Vertical>, GridError> {
    const DESCRIPTIONS: [&str; 4] = [
        "geoid_undulation",
        "vertical_offset",
        "hydroid_height",
        "ellipsoidal_height_offset",
    ];
    let mut grids = Hierarchy::default();
    // An image without descriptions has the sample of the image before it.
    let mut sample = 0;
    for image in read_images(file, cache)? {
        match image.described(&DESCRIPTIONS) {
            (Some(found), _) => sample = found,
            (None, false) => {}
            (None, true) if !image.is_first => continue,
            (None, true) => return Err(invalid(file.as_ref(), "the file has no heights")),
        }
        if sample >= usize::from(image.blocks.header.samples) {
            return Err(invalid(file.as_ref(), "a sample is missing"));
        }
        let description = Description::new(&image);
        let blocks = image.blocks;
        let values = TiffVertical { blocks, sample };
        description.add_to::<Vertical>(&mut grids, Box::new(values));
    }
    Ok(finish(file.as_ref(), grids))
}

/// `GTiffGenericGridShiftSet::open`.
pub(super) fn open_generic(
    file: &Arc<dyn GridFile>,
    cache: &Arc<BlockCache>,
) -> Result<GridSet<Generic>, GridError> {
    let mut grids = Hierarchy::default();
    let mut first: Option<Arc<Blocks>> = None;
    for image in read_images(file, cache)? {
        let has_purpose = !image.metadata("TYPE", None).is_empty();
        let description = Description::new(&image);
        let blocks = Arc::new(image.blocks);
        let values = TiffGeneric {
            blocks: Arc::clone(&blocks),
            first: first.clone().filter(|first| {
                let purpose = first.header.metadata.get("TYPE", None);
                !has_purpose && !purpose.is_empty()
            }),
        };
        first = first.or(Some(blocks));
        description.add_to::<Generic>(&mut grids, Box::new(values));
    }
    Ok(finish(file.as_ref(), grids))
}

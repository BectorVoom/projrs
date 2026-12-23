//! GeoTIFF grids, ported from `PROJ/test/unit/test_grids.cpp` and the `.tif`
//! files of `PROJ/data/tests`. Expected values come from those files.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::file_system::{Access, FileSystem, StdFileSystem};
use projrs_grids::{
    BlockCache, Generic, GridError, GridFile, GridFiles, GridKind, GridList, Horizontal, LocalFile,
    Vertical,
};

/// Opens the grid files of `PROJ/data/tests`.
#[derive(Clone, Debug, Default)]
struct TestFiles(Arc<BlockCache>);

impl GridFiles for TestFiles {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../PROJ/data")
            .join(name);
        match StdFileSystem.open(&path, Access::Read) {
            Ok(file) => Ok(Arc::new(LocalFile::new(name.to_owned(), file))),
            Err(_) => Err(GridError::NotFound {
                name: name.to_owned(),
            }),
        }
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.0
    }
}

fn files() -> Arc<TestFiles> {
    Arc::new(TestFiles::default())
}

/// Opens a file of one kind, as `GridKind::open` does.
fn open<K: GridKind>(name: &str) -> Result<projrs_grids::GridSet<K>, GridError> {
    K::open(files().as_ref(), name)
}

fn radians(degrees: f64) -> f64 {
    degrees * std::f64::consts::PI / 180.0
}

#[test]
fn horizontal_grid_matches_upstream() {
    let set = open::<Horizontal>("tests/test_hgrid.tif").unwrap();
    assert_eq!(set.format(), "gtiff");
    assert!(set.name().contains("tests/test_hgrid.tif"));
    assert_eq!(set.grids().len(), 1);
    assert!(set.grid_at(radians(-100.0), radians(-100.0)).is_none());
    let grid = set.grid_at(radians(5.5), radians(53.5)).unwrap();
    assert_eq!([grid.width(), grid.height()], [4, 4]);
    assert_eq!(grid.extent().west, radians(4.0));
    let shift = grid.values().unwrap().shift_at(0, 3, false).unwrap();
    assert_eq!(
        shift.longitude,
        (14400.0 / 3600.0 / 180.0 * std::f64::consts::PI) as f32
    );
    assert_eq!(
        shift.latitude,
        (900.0 / 3600.0 / 180.0 * std::f64::consts::PI) as f32
    );
}

#[test]
fn generic_velocity_grid_matches_upstream() {
    let set = open::<Generic>("tests/nkgrf03vel_realigned_extract.tif").unwrap();
    assert!(set.grid_at(radians(-100.0), radians(-100.0)).is_none());
    let grid = set.grid_at(radians(21.3333333), radians(63.0)).unwrap();
    assert_eq!([grid.width(), grid.height()], [5, 5]);
    assert!(grid.extent().is_geographic);
    assert_eq!(grid.extent().west, radians(21.0));
    let values = grid.values().unwrap();
    assert!(values.value_at(0, 0, values.sample_count()).is_err());
    assert_eq!(values.value_at(0, 0, 0).unwrap(), 0.20783891_f32);
    assert_eq!(values.value_at(1, 0, 0).unwrap(), 0.22427036_f32);
    assert_eq!(values.value_at(0, 1, 0).unwrap(), 0.1971802_f32);
    let mut single = Vec::new();
    assert!(values.values_at([0, 0], [1, 1], &[0], &mut single).unwrap());
    assert_eq!(single, [0.20783891_f32]);
    let mut block = Vec::new();
    assert!(
        values
            .values_at([2, 1], [2, 4], &[0, 1, 2], &mut block)
            .unwrap()
    );
    let mut index = 0;
    for y in 1..5 {
        for x in 2..4 {
            for sample in 0..3 {
                assert_eq!(block[index], values.value_at(x, y, sample).unwrap());
                index += 1;
            }
        }
    }
    assert_eq!(
        values.metadata("area_of_use", None),
        "Nordic and Baltic countries"
    );
    assert_eq!(values.metadata("non_existing", None), "");
    assert_eq!(values.metadata("non_existing", Some(1)), "");
    assert_eq!(values.purpose(), "VELOCITY");
}

#[test]
fn tiled_velocity_grid_matches_pointwise_values() {
    let set = open::<Generic>("tests/nkgrf03vel_realigned_extract_tiled_256x256.tif").unwrap();
    let grid = set.grid_at(radians(21.3333333), radians(63.0)).unwrap();
    assert_eq!([grid.width(), grid.height()], [5, 5]);
    let values = grid.values().unwrap();
    assert_eq!(values.value_at(0, 0, 0).unwrap(), 0.20783891_f32);
    assert_eq!(values.value_at(1, 0, 0).unwrap(), 0.22427036_f32);
    assert_eq!(values.value_at(0, 1, 0).unwrap(), 0.1971802_f32);
    let mut block = Vec::new();
    assert!(
        values
            .values_at([2, 1], [2, 4], &[0, 1, 2], &mut block)
            .unwrap()
    );
    let mut index = 0;
    for y in 1..5 {
        for x in 2..4 {
            for sample in 0..3 {
                assert_eq!(block[index], values.value_at(x, y, sample).unwrap());
                index += 1;
            }
        }
    }
    let mut pair = Vec::new();
    assert!(
        values
            .values_at([2, 1], [2, 4], &[0, 1], &mut pair)
            .unwrap()
    );
    let mut index = 0;
    for y in 1..5 {
        for x in 2..4 {
            for sample in 0..2 {
                assert_eq!(pair[index], values.value_at(x, y, sample).unwrap());
                index += 1;
            }
        }
    }
}

#[test]
fn out_of_range_scale_entry_is_ignored() {
    // `GDAL_METADATA` names sample 1 while the grid has one sample; only the
    // scale of sample 0 counts, so the bottom-left pixel 7 becomes 14.
    let set = open::<Generic>("tests/test_gtiff_metadata_sample_out_of_range.tif").unwrap();
    let grid = set.grid_at(radians(0.5), radians(0.5)).unwrap();
    assert_eq!(grid.values().unwrap().sample_count(), 1);
    assert_eq!(grid.values().unwrap().value_at(0, 0, 0).unwrap(), 14.0);
}

#[test]
fn subgrids_are_found_by_their_names() {
    let set = open::<Generic>("tests/test_hgrid_with_subgrid.tif").unwrap();
    let grid = set
        .grid_at(radians(-115.5416667), radians(51.1666667))
        .unwrap();
    assert_eq!([grid.width(), grid.height()], [11, 21]);
    assert_eq!(
        grid.values().unwrap().metadata("grid_name", None),
        "ALbanff"
    );
}

#[test]
fn nested_subgrids_are_found_by_their_extents() {
    let set =
        open::<Generic>("tests/test_hgrid_with_two_level_of_subgrids_no_grid_name.tif").unwrap();
    let grid = set.grid_at(radians(-45.5), radians(22.5)).unwrap();
    assert_eq!([grid.width(), grid.height()], [8, 8]);
}

#[test]
fn projected_grid_keeps_metres() {
    let set = open::<Generic>("tests/test_3d_grid_projected.tif").unwrap();
    assert!(set.grid_at(-1000.0, -1000.0).is_none());
    let grid = set.grid_at(1_500_300.0, 5_400_300.0).unwrap();
    assert_eq!([grid.width(), grid.height()], [2, 2]);
    assert!(!grid.extent().is_geographic);
    assert_eq!(grid.extent().west, 1_500_000.0);
    assert_eq!(grid.extent().east, 1_501_000.0);
    assert_eq!(grid.extent().south, 5_400_000.0);
    assert_eq!(grid.extent().north, 5_401_000.0);
}

/// Vertical grids whose gie blocks read 11.5 at (4.5, 52.5) with multiplier 1.
#[test]
fn vertical_grids_read_eleven_point_five() {
    let names = [
        "tests/test_vgrid_pixelispoint.tif",
        "tests/test_vgrid_pixelisarea.tif",
        "tests/test_vgrid_deflate.tif",
        "tests/test_vgrid_deflate_floatingpointpredictor.tif",
        "tests/test_vgrid_uint16.tif",
        "tests/test_vgrid_uint16_with_scale_offset.tif",
        "tests/test_vgrid_int16.tif",
        "tests/test_vgrid_int32.tif",
        "tests/test_vgrid_uint32.tif",
        "tests/test_vgrid_float64.tif",
        "tests/test_vgrid_with_overview.tif",
        "tests/test_vgrid_in_second_channel.tif",
        "tests/test_vgrid_bigtiff.tif",
        "tests/test_vgrid_bigendian.tif",
        "tests/test_vgrid_bigendian_bigtiff.tif",
        "tests/test_vgrid_bottomup_with_scale.tif",
        "tests/test_vgrid_bottomup_with_matrix.tif",
    ];
    for name in names {
        let shared = files();
        let grids = GridList::<Vertical>::open(shared.clone(), name).unwrap();
        let value = grids.value_at([radians(4.5), radians(52.5)], 1.0).unwrap();
        assert!((value - 11.5).abs() < 1e-6, "{name} gave {value}");
        // Values go through the shared block cache.
        assert!(shared.cache().bytes() > 0);
    }
}

#[test]
fn vertical_grid_with_subgrid_reads_both_levels() {
    let grids = GridList::<Vertical>::open(files(), "tests/test_vgrid_with_subgrid.tif").unwrap();
    let value = grids.value_at([radians(4.5), radians(52.5)], 1.0).unwrap();
    assert!((value - 11.5).abs() < 1e-6);
    let value = grids.value_at([radians(5.5), radians(53.5)], 1.0).unwrap();
    assert!((value - 110.0).abs() < 1e-4);
}

#[test]
fn vertical_nodata_and_hydroid_grids() {
    let grids = GridList::<Vertical>::open(files(), "tests/test_vgrid_nodata.tif").unwrap();
    let value = grids.value_at([radians(4.05), radians(52.1)], 1.0).unwrap();
    assert!((value - 10.0).abs() < 1e-6);
    let grids = GridList::<Vertical>::open(files(), "tests/test_hydroid_height.tif").unwrap();
    let value = grids.value_at([radians(2.0), radians(49.0)], 1.0).unwrap();
    assert!((value - 44.643493652).abs() < 1e-4);
}

#[test]
fn vertical_grids_with_wrong_channels_fail() {
    assert!(open::<Vertical>("tests/test_vgrid_invalid_channel_type.tif").is_err());
    assert!(open::<Vertical>("tests/test_vgrid_unsupported_byte.tif").is_err());
    assert!(open::<Generic>("tests/test_vgrid_unsupported_byte.tif").is_err());
}

#[test]
fn antimeridian_grid_reads_both_sides() {
    let grids = GridList::<Vertical>::open(
        files(),
        "tests/us_noaa_geoid06_ak_subset_at_antimeridian.tif",
    )
    .unwrap();
    // Points and values from `geotiff_grids.gie`; 1 mm is its tolerance.
    for (longitude, expected) in [
        (179.99, -2.2226),
        (-179.99, -2.3488),
        (179.999999, -2.2872),
        (-179.999999, -2.2872),
        (179.8, -0.7011),
        (180.1833333, -3.1933),
        (-179.8166667, -3.1933),
    ] {
        let value = grids
            .value_at([radians(longitude), radians(54.5)], 1.0)
            .unwrap();
        assert!((value - expected).abs() < 0.001, "{longitude} gave {value}");
    }
    for longitude in [179.799, 180.184, -179.816] {
        assert!(
            grids
                .value_at([radians(longitude), radians(54.5)], 1.0)
                .is_err(),
            "{longitude} should be outside"
        );
    }
}

/// Horizontal grids whose gie blocks move (4.5, 52.5) to (5.875, 55.375).
#[test]
fn horizontal_grids_shift_one_point() {
    let names = [
        "tests/test_hgrid.tif",
        "tests/test_hgrid_separate.tif",
        "tests/test_hgrid_strip.tif",
        "tests/test_hgrid_tiled.tif",
        "tests/test_hgrid_tiled_separate.tif",
        "tests/test_hgrid_positive_west.tif",
        "tests/test_hgrid_lon_shift_first.tif",
        "tests/test_hgrid_radian.tif",
        "tests/test_hgrid_degree.tif",
        "tests/test_hgrid_with_overview.tif",
        "tests/test_hgrid_extra_ifd_with_other_info.tif",
    ];
    for name in names {
        let grids = GridList::<Horizontal>::open(files(), name).unwrap();
        let [longitude, latitude] = grids.apply([radians(4.5), radians(52.5)], true).unwrap();
        let (longitude, latitude) = (longitude.to_degrees(), latitude.to_degrees());
        assert!((longitude - 5.875).abs() < 1e-7, "{name} gave {longitude}");
        assert!((latitude - 55.375).abs() < 1e-7, "{name} gave {latitude}");
    }
}

#[test]
fn horizontal_subgrids_shift_two_points() {
    for name in [
        "tests/test_hgrid_with_subgrid.tif",
        "tests/test_hgrid_with_subgrid_no_grid_name.tif",
    ] {
        let grids = GridList::<Horizontal>::open(files(), name).unwrap();
        let [longitude, latitude] = grids
            .apply([radians(-115.5416667), radians(51.1666667)], true)
            .unwrap();
        assert!(
            (longitude.to_degrees() - -115.5427092888).abs() < 1e-7,
            "{name}"
        );
        assert!(
            (latitude.to_degrees() - 51.1666899972).abs() < 1e-7,
            "{name}"
        );
        let [longitude, latitude] = grids
            .apply([radians(-80.5041667), radians(44.5458333)], true)
            .unwrap();
        assert!(
            (longitude.to_degrees() - -80.50401615833).abs() < 1e-7,
            "{name}"
        );
        assert!(
            (latitude.to_degrees() - 44.5458827236).abs() < 1e-7,
            "{name}"
        );
    }
}

/// Reads a file of `PROJ/data/tests` into memory.
fn read_data(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../PROJ/data")
        .join(name);
    std::fs::read(path).unwrap()
}

/// Opens bytes as a grid of one kind.
fn open_bytes<K: GridKind>(
    name: &str,
    content: Vec<u8>,
) -> Result<projrs_grids::GridSet<K>, GridError> {
    let files = Arc::new(MemoryFiles::new(name.to_owned(), content));
    K::open(files.as_ref(), name)
}

/// An in-memory file with its own cache.
#[derive(Debug)]
struct MemoryFiles {
    name: String,
    content: Vec<u8>,
    cache: Arc<BlockCache>,
}

impl MemoryFiles {
    fn new(name: String, content: Vec<u8>) -> Self {
        Self {
            name,
            content,
            cache: Arc::new(BlockCache::new(1 << 20)),
        }
    }
}

impl GridFiles for MemoryFiles {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        use projrs_grids::MemoryFile;
        if name == self.name {
            Ok(Arc::new(MemoryFile::new(
                name.to_owned(),
                self.content.clone(),
            )))
        } else {
            Err(GridError::NotFound {
                name: name.to_owned(),
            })
        }
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.cache
    }
}

/// Finds the inline value of a tag with one short value in the first directory.
fn tag_value_mut(content: &mut [u8], wanted: u16) -> Option<&mut [u8]> {
    let little = content[0] == b'I';
    let get = |bytes: &[u8]| {
        if little {
            u16::from_le_bytes([bytes[0], bytes[1]])
        } else {
            u16::from_be_bytes([bytes[0], bytes[1]])
        }
    };
    let first = u32::from_ne_bytes([content[4], content[5], content[6], content[7]]) as usize;
    let count = get(&content[first..first + 2]) as usize;
    for index in 0..count {
        let at = first + 2 + index * 12;
        if get(&content[at..at + 2]) == wanted {
            return Some(&mut content[at + 8..at + 10]);
        }
    }
    None
}

/// Damaged files fail quickly without a panic or a large allocation.
#[test]
fn damaged_files_are_errors() {
    // Cut off in the middle: the metadata or the values are gone.
    let mut content = read_data("tests/test_hgrid.tif");
    content.truncate(content.len() / 2);
    assert!(open_bytes::<Horizontal>("cut.tif", content).is_err());
    // Cut off in the values: the header reads but the nodes are gone.
    let mut content = read_data("tests/test_hgrid.tif");
    content.truncate(content.len() - 6);
    let set = open_bytes::<Horizontal>("cut.tif", content).unwrap();
    let grid = set.grids().first().unwrap();
    assert!(grid.values().unwrap().shift_at(0, 0, false).is_err());
    // Cut off at the header: no directory can be read.
    let mut content = read_data("tests/test_hgrid.tif");
    content.truncate(30);
    assert!(open_bytes::<Horizontal>("cut.tif", content).is_err());
    // The first directory points to itself. As in libtiff, the file ends there.
    let mut content = read_data("tests/test_hgrid.tif");
    let next = 10 + 17 * 12;
    content[next..next + 4].copy_from_slice(&8_u32.to_le_bytes());
    let set = open_bytes::<Horizontal>("loop.tif", content).unwrap();
    assert_eq!(set.grids().len(), 1);
    // Zero width: no grid fits the extent.
    let mut content = read_data("tests/test_hgrid.tif");
    tag_value_mut(&mut content, 256)
        .unwrap()
        .copy_from_slice(&[0, 0]);
    assert!(open_bytes::<Horizontal>("zero_width.tif", content).is_err());
    // A huge entry count is rejected before any large allocation.
    let mut content = read_data("tests/test_hgrid.tif");
    content[8..10].copy_from_slice(&0xFF_FF_u16.to_le_bytes());
    assert!(open_bytes::<Horizontal>("huge.tif", content).is_err());
    // A tile size of zero is rejected.
    let mut content = read_data("tests/test_hgrid_tiled.tif");
    tag_value_mut(&mut content, 322)
        .unwrap()
        .copy_from_slice(&[0, 0]);
    assert!(open_bytes::<Horizontal>("tile_zero.tif", content).is_err());
    // A truncated strip fails when its values are read.
    let content = read_data("tests/test_vgrid_single_strip_truncated.tif");
    let name = "tests/test_vgrid_single_strip_truncated.tif";
    let truncated = MemoryFiles::new(name.to_owned(), content);
    let files = Arc::new(truncated);
    let grids = GridList::<Vertical>::open(files, name).unwrap();
    assert!(grids.value_at([radians(4.5), radians(52.5)], 1.0).is_err());
}

/// Every `.tif` file of `PROJ/data/tests` opens as a generic grid, with the
/// size read from its header, except the truncated and unsupported ones.
#[test]
fn every_test_file_opens_as_generic() {
    // (name, width, height, samples); expected values read from the headers.
    let names: &[(&str, usize, usize, usize)] = &[
        ("tests/egm96_15_uncompressed_truncated.tif", 1440, 721, 1),
        ("tests/fr_ign_RAGTBT2016.tif", 139, 120, 1),
        ("tests/nkgrf03vel_realigned_extract.tif", 5, 5, 3),
        (
            "tests/nkgrf03vel_realigned_extract_tiled_256x256.tif",
            5,
            5,
            3,
        ),
        ("tests/simple_model_degree_3d_grid.tif", 2, 2, 3),
        ("tests/simple_model_metre_3d_grid.tif", 2, 2, 3),
        ("tests/simple_model_metre_vertical_grid.tif", 2, 2, 1),
        ("tests/simple_model_polar.tif", 4, 3, 3),
        ("tests/simple_model_wrap_east.tif", 2, 2, 1),
        ("tests/simple_model_wrap_west.tif", 2, 2, 1),
        ("tests/subset_of_gr3df97a.tif", 10, 10, 3),
        ("tests/test_3d_grid_projected.tif", 2, 2, 3),
        ("tests/test_gridshift_projected.tif", 8, 5, 2),
        ("tests/test_gtiff_metadata_sample_out_of_range.tif", 3, 3, 1),
        ("tests/test_hgrid.tif", 4, 4, 2),
        ("tests/test_hgrid_degree.tif", 4, 4, 2),
        ("tests/test_hgrid_extra_ifd_with_other_info.tif", 4, 4, 2),
        ("tests/test_hgrid_lon_shift_first.tif", 4, 4, 2),
        ("tests/test_hgrid_positive_west.tif", 4, 4, 2),
        ("tests/test_hgrid_radian.tif", 4, 4, 2),
        ("tests/test_hgrid_separate.tif", 4, 4, 2),
        ("tests/test_hgrid_strip.tif", 4, 4, 2),
        ("tests/test_hgrid_tiled.tif", 360, 180, 2),
        ("tests/test_hgrid_tiled_separate.tif", 360, 180, 2),
        ("tests/test_hgrid_with_overview.tif", 4, 4, 2),
        ("tests/test_hgrid_with_subgrid.tif", 10, 10, 2),
        ("tests/test_hgrid_with_subgrid_no_grid_name.tif", 10, 10, 2),
        (
            "tests/test_hgrid_with_two_level_of_subgrids_no_grid_name.tif",
            10,
            10,
            2,
        ),
        ("tests/test_hydroid_height.tif", 12, 12, 1),
        ("tests/test_vgrid_bigendian.tif", 4, 4, 1),
        ("tests/test_vgrid_bigendian_bigtiff.tif", 4, 4, 1),
        ("tests/test_vgrid_bigtiff.tif", 4, 4, 1),
        ("tests/test_vgrid_bottomup_with_matrix.tif", 4, 4, 1),
        ("tests/test_vgrid_bottomup_with_scale.tif", 4, 4, 1),
        ("tests/test_vgrid_deflate.tif", 4, 4, 1),
        (
            "tests/test_vgrid_deflate_floatingpointpredictor.tif",
            4,
            4,
            1,
        ),
        ("tests/test_vgrid_float64.tif", 4, 4, 1),
        ("tests/test_vgrid_in_second_channel.tif", 4, 4, 2),
        ("tests/test_vgrid_int16.tif", 4, 4, 1),
        ("tests/test_vgrid_int32.tif", 4, 4, 1),
        ("tests/test_vgrid_invalid_channel_type.tif", 4, 4, 1),
        ("tests/test_vgrid_nodata.tif", 4, 4, 1),
        ("tests/test_vgrid_pixelisarea.tif", 4, 4, 1),
        ("tests/test_vgrid_pixelispoint.tif", 4, 4, 1),
        ("tests/test_vgrid_single_strip_truncated.tif", 1440, 721, 1),
        ("tests/test_vgrid_uint16.tif", 4, 4, 1),
        ("tests/test_vgrid_uint16_with_scale_offset.tif", 4, 4, 1),
        ("tests/test_vgrid_uint32.tif", 4, 4, 1),
        (
            "tests/us_noaa_geoid06_ak_subset_at_antimeridian.tif",
            24,
            60,
            1,
        ),
        (
            "tests/us_noaa_nadcon5_nad83_1986_nad83_harn_conus_extract_sanfrancisco.tif",
            5,
            5,
            2,
        ),
        (
            "tests/us_noaa_nadcon5_nad83_2007_nad83_2011_alaska_extract.tif",
            11,
            11,
            2,
        ),
        (
            "tests/us_noaa_nadcon5_nad83_2007_nad83_2011_conus_extract.tif",
            11,
            11,
            3,
        ),
    ];
    // The truncated files open but their data is gone.
    let truncated = [
        "tests/egm96_15_uncompressed_truncated.tif",
        "tests/test_vgrid_single_strip_truncated.tif",
    ];
    for (name, width, height, samples) in names {
        let set = open::<Generic>(name).unwrap();
        let grid = set.grids().first().unwrap();
        assert_eq!(grid.width(), *width, "{name}");
        assert_eq!(grid.height(), *height, "{name}");
        assert_eq!(grid.values().unwrap().sample_count(), *samples, "{name}");
        if truncated.contains(name) {
            assert!(grid.values().unwrap().value_at(0, 0, 0).is_err(), "{name}");
            continue;
        }
        // One node of every other grid reads a finite value through the cache.
        for sample in 0..*samples {
            let value = grid.values().unwrap().value_at(0, 0, sample).unwrap();
            assert!(value.is_finite(), "{name} sample {sample} gave {value}");
        }
    }
}

//! Reading grids from upstream's test files.

// Upstream: PROJ/test/unit/test_grids.cpp

#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod data_files;

use std::sync::Arc;

use data_files::DataFiles;
use projrs_grids::{Extent, Generic, Grid, GridError, GridKind, GridSet, Horizontal, Vertical};

fn open<K: GridKind>(name: &str) -> Result<GridSet<K>, GridError> {
    K::open(&DataFiles::default(), name)
}

/// The grid for a point in degrees.
fn grid_at<K: GridKind>(set: &GridSet<K>, longitude: f64, latitude: f64) -> &Arc<Grid<K>> {
    let place = [longitude, latitude].map(|degrees| degrees / 180.0 * std::f64::consts::PI);
    set.grid_at(place[0], place[1]).unwrap()
}

fn radians(seconds: f64) -> f32 {
    (seconds / 3600.0 / 180.0 * std::f64::consts::PI) as f32
}

/// Checks the grid `null`, which is the same for all kinds.
fn check_null<K: GridKind>() {
    let set = open::<K>("null").unwrap();
    let grid = set.grid_at(0.0, 0.0).unwrap();
    assert!(grid.is_null());
    assert!(!grid.has_changed());
    assert_eq!((grid.width(), grid.height()), (3, 3));
    assert_eq!(*grid.extent(), Extent::world());
    assert_eq!(grid.extent().west, -std::f64::consts::PI);
}

// Upstream: test_grids.cpp GridTest.VerticalShiftGridSet_null
// Upstream: test_grids.cpp GridTest.HorizontalShiftGridSet_null
// Upstream: test_grids.cpp GridTest.GenericShiftGridSet_null
#[test]
fn the_null_grid_covers_the_world() {
    check_null::<Vertical>();
    check_null::<Horizontal>();
    check_null::<Generic>();
}

// Upstream: test_grids.cpp GridTest.VerticalShiftGridSet_gtx
#[test]
fn a_gtx_grid_has_missing_values() {
    assert!(open::<Vertical>("foobar").is_err());
    let set = open::<Vertical>("tests/test_nodata.gtx").unwrap();
    assert!(set.grid_at(-100.0, -100.0).is_none());
    let values = grid_at(&set, 4.15, 52.15).values().unwrap();
    assert!(values.is_missing(-88.8888, 1.0));
}

// Upstream: test_grids.cpp GridTest.HorizontalShiftGridSet_ntv1_oversized_dimensions
#[test]
fn an_ntv1_grid_with_too_many_columns_is_refused() {
    let result = open::<Horizontal>("tests/test_ntv1_grid_dimensions_overflow.dat");
    assert!(matches!(result, Err(GridError::Invalid { .. })));
}

#[cfg(feature = "geotiff")]
mod geotiff {
    use super::*;

    // Upstream: test_grids.cpp GridTest.HorizontalShiftGridSet_gtiff
    #[test]
    fn a_horizontal_grid() {
        let set = open::<Horizontal>("tests/test_hgrid.tif").unwrap();
        assert_eq!(set.format(), "gtiff");
        assert!(set.name().contains("tests/test_hgrid.tif"));
        assert_eq!(set.grids().len(), 1);
        assert!(set.grid_at(-100.0, -100.0).is_none());
        let grid = grid_at(&set, 5.5, 53.5);
        assert_eq!((grid.width(), grid.height()), (4, 4));
        assert_eq!(grid.extent().west, 4.0 / 180.0 * std::f64::consts::PI);
        assert!(!grid.is_null());
        assert!(!grid.has_changed());
        let shift = grid.values().unwrap().shift_at(0, 3, false).unwrap();
        assert_eq!(shift.longitude, radians(14400.0));
        assert_eq!(shift.latitude, radians(900.0));
    }

    // Upstream: test_grids.cpp GridTest.GenericShiftGridSet_gtiff
    // Upstream: test_grids.cpp GridTest.GenericShiftGridSet_gtiff_valuesAt_tiled_optim
    #[test]
    fn a_velocity_grid() {
        assert!(open::<Generic>("foobar").is_err());
        for name in [
            "tests/nkgrf03vel_realigned_extract.tif",
            "tests/nkgrf03vel_realigned_extract_tiled_256x256.tif",
        ] {
            let set = open::<Generic>(name).unwrap();
            assert!(set.grid_at(-100.0, -100.0).is_none());
            let grid = grid_at(&set, 21.333_333_3, 63.0);
            assert_eq!((grid.width(), grid.height()), (5, 5));
            assert!(grid.extent().is_geographic);
            assert_eq!(grid.extent().west, 21.0 / 180.0 * std::f64::consts::PI);
            let values = grid.values().unwrap();
            assert!(values.value_at(0, 0, values.sample_count()).is_err());
            assert_eq!(values.value_at(0, 0, 0).unwrap(), 0.207_838_91);
            assert_eq!(values.value_at(1, 0, 0).unwrap(), 0.224_270_36);
            assert_eq!(values.value_at(0, 1, 0).unwrap(), 0.197_180_2);
            let mut read = Vec::new();
            assert!(values.values_at([0, 0], [1, 1], &[0], &mut read).unwrap());
            assert_eq!(read, [0.207_838_91]);
            for samples in [&[0, 1, 2][..], &[0, 1]] {
                assert!(
                    values
                        .values_at([2, 1], [2, 4], samples, &mut read)
                        .unwrap()
                );
                let mut expected = Vec::new();
                for y in 1..5 {
                    for x in 2..4 {
                        for sample in samples {
                            expected.push(values.value_at(x, y, *sample).unwrap());
                        }
                    }
                }
                assert_eq!(read, expected);
            }
        }
        let set = open::<Generic>("tests/nkgrf03vel_realigned_extract.tif").unwrap();
        let values = grid_at(&set, 21.333_333_3, 63.0).values().unwrap();
        let area = values.metadata("area_of_use", None);
        assert_eq!(area, "Nordic and Baltic countries");
        for sample in [None, Some(1), Some(10)] {
            assert_eq!(values.metadata("non_existing", sample), "");
        }
    }

    // Upstream: test_grids.cpp GridTest.GenericShiftGridSet_gtiff_metadata_sample_out_of_range
    #[test]
    fn metadata_for_a_missing_sample_is_ignored() {
        let name = "tests/test_gtiff_metadata_sample_out_of_range.tif";
        let set = open::<Generic>(name).unwrap();
        let values = grid_at(&set, 0.5, 0.5).values().unwrap();
        assert_eq!(values.sample_count(), 1);
        // The value 7 with the scale 2.
        assert_eq!(values.value_at(0, 0, 0).unwrap(), 14.0);
    }

    // Upstream: test_grids.cpp GridTest.GenericShiftGridSet_gtiff_with_subgrid
    // Upstream: test_grids.cpp GridTest.GenericShiftGridSet_gtiff_with_two_level_of_subgrids_no_grid_name
    #[test]
    fn grids_inside_of_grids() {
        let set = open::<Generic>("tests/test_hgrid_with_subgrid.tif").unwrap();
        assert!(set.grid_at(-100.0, -100.0).is_none());
        let grid = grid_at(&set, -115.541_666_7, 51.166_666_7);
        assert_eq!((grid.width(), grid.height()), (11, 21));
        let name = grid.values().unwrap().metadata("grid_name", None);
        assert_eq!(name, "ALbanff");

        let name = "tests/test_hgrid_with_two_level_of_subgrids_no_grid_name.tif";
        let set = open::<Generic>(name).unwrap();
        assert!(set.grid_at(-100.0, -100.0).is_none());
        let grid = grid_at(&set, -45.5, 22.5);
        assert_eq!((grid.width(), grid.height()), (8, 8));
    }

    // Upstream: test_grids.cpp GridTest.GenericShiftGridSet_gtiff_projected
    #[test]
    fn a_grid_in_metres() {
        let set = open::<Generic>("tests/test_3d_grid_projected.tif").unwrap();
        assert!(set.grid_at(-1000.0, -1000.0).is_none());
        let grid = set.grid_at(1_500_300.0, 5_400_300.0).unwrap();
        assert_eq!((grid.width(), grid.height()), (2, 2));
        let extent = grid.extent();
        assert!(!extent.is_geographic);
        assert_eq!([extent.west, extent.east], [1_500_000.0, 1_501_000.0]);
        assert_eq!([extent.south, extent.north], [5_400_000.0, 5_401_000.0]);
        assert_eq!([extent.step_x, extent.step_y], [1000.0, 1000.0]);
    }
}

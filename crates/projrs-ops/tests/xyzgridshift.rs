//! `xyzgridshift`. The expected values are those of `PROJ/test/gie/geotiff_grids.gie`.

#![allow(clippy::unwrap_used)]

mod grid_files;

use grid_files::TestFiles;
use projrs_core::{Coord, Operation, TransformError};
use projrs_ops::{OperationError, ProjOperation};

fn create(definition: &str) -> Result<ProjOperation, OperationError> {
    ProjOperation::with_resources(definition, &TestFiles::default())
}

#[test]
fn errors_of_the_definition() {
    let code = |definition: &str| create(definition).unwrap_err().upstream_code();
    assert_eq!(code("proj=xyzgridshift"), 1026);
    assert_eq!(code("proj=xyzgridshift grid_ref=other"), 1027);
    assert_eq!(code("proj=xyzgridshift grid_ref grids=null"), 1027);
    assert_eq!(code("proj=xyzgridshift grids=nothing"), 1029);
}

/// The grid `null` has no translation, and an empty list covers no point.
#[test]
fn null_and_empty_lists() {
    let point = Coord::new(4_200_000.0, 170_000.0, 4_780_000.0, 0.0);
    for reference in ["input_crs", "output_crs"] {
        let definition = format!("proj=xyzgridshift grids=null grid_ref={reference}");
        let operation = create(&definition).unwrap();
        assert_eq!(operation.forward(point), Ok(point));
        assert_eq!(operation.inverse(point), Ok(point));
    }
    let operation = create("proj=xyzgridshift grids=@nothing").unwrap();
    assert_eq!(operation.forward(point), Err(TransformError::OutsideGrid));
}

#[test]
fn from_lambert_zone_2_to_lambert_93() {
    let operation = create(
        "proj=pipeline \
         step inv proj=lcc lat_1=46.8 lat_0=46.8 lon_0=0 k_0=0.99987742 x_0=600000 \
              y_0=2200000 ellps=clrk80ign pm=paris \
         step proj=push v_3 \
         step proj=cart ellps=clrk80ign \
         step proj=xyzgridshift grids=tests/subset_of_gr3df97a.tif grid_ref=output_crs \
              ellps=GRS80 \
         step proj=cart ellps=GRS80 inv \
         step proj=pop v_3 \
         step proj=lcc lat_0=46.5 lon_0=3 lat_1=49 lat_2=44 x_0=700000 y_0=6600000 \
              ellps=GRS80",
    )
    .unwrap();
    let start = Coord::new(814_149.529, 1_887_019.768, 0.0, 0.0);
    let result = operation.forward(start).unwrap();
    assert!((result.x - 860_690.804).abs() < 0.001, "{result:?}");
    assert!((result.y - 6_319_036.849).abs() < 0.001, "{result:?}");
    let back = operation.inverse(result).unwrap();
    assert!((back.x - start.x).abs() < 0.001 && (back.y - start.y).abs() < 0.001);
}

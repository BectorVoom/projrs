// Upstream: PROJ/test/unit/test_factory.cpp
// Upstream: PROJ/test/unit/test_coordinates.cpp
// Upstream: PROJ/test/unit/test_c_api.cpp

//! Point motions of a geodetic CRS, and epochs with a catalog.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used, clippy::panic)]

mod proj_db;

use projrs_core::catalog::{AuthorityCode, Catalog, OperationCatalog};
use projrs_core::conversion::{CoordinateOperation, ParameterValue};
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_db::object_builder::ObjectCatalog;

fn motions(
    catalog: &ObjectCatalog<proj_db::Rows>,
    code: &str,
    authority: &str,
    use_proj_grid_names: bool,
) -> Vec<CoordinateOperation> {
    let crs = catalog.geodetic_crs("EPSG", code).unwrap();
    catalog
        .point_motions_for(&crs, authority, use_proj_grid_names)
        .unwrap()
}

fn point_motion(operation: &CoordinateOperation) -> (&str, &str) {
    let CoordinateOperation::PointMotion(motion) = operation else {
        panic!("not a point motion: {operation:?}");
    };
    let code = motion
        .properties()
        .identifiers()
        .first()
        .map(|id| id.code())
        .unwrap_or("");
    let file = match motion.value(1050).or(motion.value(1072)) {
        Some(ParameterValue::FileName(name)) => name.as_str(),
        other => panic!("no velocity grid file: {other:?}"),
    };
    (code, file)
}

// Upstream: test_factory.cpp factory.getPointMotionOperationsFor
#[test]
fn point_motions_of_a_geodetic_crs() {
    for catalog in proj_db::catalogs() {
        // "NAD83(CSRS)v7" has point motions, starting with code 9483.
        let found = motions(&catalog, "8255", "", false);
        assert!(!found.is_empty());
        let (code, file) = point_motion(&found[0]);
        assert_eq!(code, "9483");
        assert!(!file.is_empty());

        // Another authority holds none of them.
        assert!(motions(&catalog, "8255", "PROJ", false).is_empty());

        // The file names of PROJ replace those of the authority.
        let named = motions(&catalog, "8255", "", true);
        assert_eq!(named.len(), found.len());
        let (code, file) = point_motion(&named[0]);
        assert_eq!(code, "9483");
        assert_eq!(file, "ca_nrc_NAD83v70VG.tif");
    }
}

// Upstream: test_c_api.cpp CApi.proj_crs_has_point_motion_operation
#[test]
fn static_crs_with_point_motion_takes_an_epoch() {
    for catalog in proj_db::catalogs() {
        // "NAD27" has no point motions; "NAD83(CSRS)v7" has.
        let crs = catalog.crs(&AuthorityCode::new("EPSG", "4267")).unwrap();
        assert!(!catalog.has_point_motion(&crs).unwrap());
        let crs = catalog.crs(&AuthorityCode::new("EPSG", "8255")).unwrap();
        assert!(catalog.has_point_motion(&crs).unwrap());
    }
}

// A static CRS with point motions takes an epoch in user input and in WKT and
// PROJJSON with a catalog.
#[test]
fn texts_with_a_catalog_take_an_epoch_for_point_motions() {
    use projrs_core::projjson::{ProjJsonExport, ProjJsonObject, ProjJsonReader};
    use projrs_core::user_input::{UserInputReader, UserObject};
    use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

    for catalog in proj_db::catalogs() {
        // With an epoch in user input.
        let UserObject::CoordinateMetadata(metadata) = UserInputReader::new()
            .with_catalog(&catalog)
            .read("EPSG:8255@2010")
            .unwrap()
        else {
            panic!("no coordinate metadata");
        };
        assert_eq!(metadata.epoch(), Some(2010.0));

        let empty = WktOptions::new(WktVersion::Wkt2_2019);
        let wkt = |code: &str| {
            let crs = catalog.crs(&AuthorityCode::new("EPSG", code)).unwrap();
            format!(
                "COORDINATEMETADATA[{},EPOCH[2010.0]]",
                crs.to_wkt(&empty).unwrap()
            )
        };
        // A static CRS with point motions takes an epoch.
        let WktObject::CoordinateMetadata(metadata) = WktReader::new()
            .with_strict(false)
            .with_catalog(&catalog)
            .read(&wkt("8255"))
            .unwrap()
            .value
        else {
            panic!("no coordinate metadata");
        };
        assert_eq!(metadata.epoch(), Some(2010.0));
        // Upstream's strict grammar has no epoch after a static CRS.
        let strict = WktReader::new().with_catalog(&catalog).read(&wkt("8255"));
        assert!(strict.is_err());
        // Without point motions, an epoch stays an error.
        assert!(
            WktReader::new()
                .with_strict(false)
                .with_catalog(&catalog)
                .read(&wkt("4267"))
                .is_err()
        );

        let json = |code: &str| {
            let crs = catalog.crs(&AuthorityCode::new("EPSG", code)).unwrap();
            let options = projrs_core::projjson::ProjJsonOptions::new();
            format!(
                "{{\"type\": \"CoordinateMetadata\", \"crs\": {}, \"coordinateEpoch\": 2010.0}}",
                crs.to_projjson(&options)
            )
        };
        let ProjJsonObject::CoordinateMetadata(metadata) = ProjJsonReader::new()
            .with_catalog(&catalog)
            .read(&json("8255"))
            .unwrap()
            .value
        else {
            panic!("no coordinate metadata");
        };
        assert_eq!(metadata.epoch(), Some(2010.0));
        assert!(
            ProjJsonReader::new()
                .with_catalog(&catalog)
                .read(&json("4267"))
                .is_err()
        );
    }
}

// Upstream: test_coordinates.cpp coordinateMetadata.crs_with_point_motion_operation_and_promote_to_3D
#[test]
fn coordinate_metadata_with_point_motion() {
    for catalog in proj_db::catalogs() {
        let crs = catalog.crs(&AuthorityCode::new("EPSG", "8255")).unwrap();
        assert!(CoordinateMetadata::create_with_epoch(crs.clone(), 2023.5).is_err());
        let has_point_motion = catalog.has_point_motion(&crs).unwrap();
        assert!(has_point_motion);
        let metadata = CoordinateMetadata::create_with_epoch_allowing_point_motion(
            crs,
            2023.5,
            has_point_motion,
        )
        .unwrap();
        assert_eq!(metadata.epoch(), Some(2023.5));
        let high = metadata.promote_to_3d(None, Some(&catalog)).unwrap();
        assert_eq!(high.epoch(), Some(2023.5));

        // "NAD27" has no point motions, so an epoch stays an error.
        let crs = catalog.crs(&AuthorityCode::new("EPSG", "4267")).unwrap();
        assert!(!catalog.has_point_motion(&crs).unwrap());
        assert!(
            CoordinateMetadata::create_with_epoch_allowing_point_motion(crs, 2023.5, false)
                .is_err()
        );
    }
}

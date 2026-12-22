//! Tests for coordinate metadata. The setup follows
//! `PROJ/test/unit/test_coordinates.cpp`.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::CoreError;
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{Crs, GeodeticCrs, VerticalCrs};
use projrs_core::datum::{GeodeticDatum, VerticalDatum};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::projjson::{ProjJsonExport, ProjJsonObject, ProjJsonOptions, ProjJsonReader};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};
use projrs_core::{Outcome, ParseErrorKind};

fn wgs84() -> Crs {
    GeodeticCrs::epsg_4326().into()
}

fn odn_height() -> Crs {
    let datum = VerticalDatum::new(ObjectProperties::new("Ordnance Datum Newlyn"));
    let system = CoordinateSystem::gravity_related_height(UnitOfMeasure::METRE);
    VerticalCrs::new(ObjectProperties::new("ODN height"), datum, system)
        .unwrap()
        .into()
}

fn dynamic_crs() -> Crs {
    let datum = GeodeticDatum::new(
        ObjectProperties::new("test"),
        projrs_core::datum::EllipsoidDefinition::wgs84(),
        projrs_core::datum::PrimeMeridian::greenwich(),
    )
    .with_frame_reference_epoch(Measure::new(2018.5, UnitOfMeasure::YEAR), None);
    GeodeticCrs::new(
        ObjectProperties::new("test"),
        datum,
        CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
    )
    .unwrap()
    .into()
}

fn wkt_options() -> WktOptions {
    WktOptions::new(WktVersion::Wkt2_2019)
}

// Upstream: test_coordinates.cpp coordinateMetadata.static_crs
#[test]
fn static_crs_needs_no_epoch() {
    let metadata = CoordinateMetadata::create(wgs84()).unwrap();
    assert_eq!(metadata.crs(), &wgs84());
    assert_eq!(metadata.epoch(), None);
    assert!(metadata.epoch_decimal_year().is_nan());

    // Upstream tolerates an epoch for `WGS 84`.
    let dated = CoordinateMetadata::create_with_epoch(wgs84(), 2025.0).unwrap();
    assert_eq!(dated.epoch(), Some(2025.0));

    // A static CRS takes no epoch.
    assert_eq!(
        CoordinateMetadata::create_with_epoch(odn_height(), 2025.0).unwrap_err(),
        CoreError::UnexpectedEpoch
    );
}

// Upstream: test_coordinates.cpp coordinateMetadata.static_crs
#[test]
fn static_crs_round_trip() {
    let metadata = CoordinateMetadata::create(wgs84()).unwrap();
    let text = metadata.to_wkt(&wkt_options()).unwrap();
    assert!(text.starts_with("COORDINATEMETADATA["), "{text}");
    assert!(!text.contains("EPOCH"), "{text}");
    let Outcome { value, .. } = WktReader::new().read(&text).unwrap();
    let WktObject::CoordinateMetadata(back) = value else {
        panic!("expected coordinate metadata, got {value:?}");
    };
    // The writer omits nested identifiers, as upstream does.
    assert!(
        back.crs()
            .is_equivalent_to(metadata.crs(), Criterion::Equivalent, None)
    );
    assert_eq!(back.epoch(), None);

    let json = metadata.to_projjson(&ProjJsonOptions::new().with_schema(""));
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["type"], "CoordinateMetadata");
    assert!(value.get("coordinateEpoch").is_none());
    let Outcome { value, .. } = ProjJsonReader::new().read(&json).unwrap();
    let ProjJsonObject::CoordinateMetadata(back) = value else {
        panic!("expected coordinate metadata");
    };
    // The writer omits nested identifiers, as upstream does.
    assert!(
        back.crs()
            .is_equivalent_to(metadata.crs(), Criterion::Equivalent, None)
    );
    assert_eq!(back.epoch(), None);
}

// Upstream: test_coordinates.cpp coordinateMetadata.dynamic_crs
#[test]
fn dynamic_crs_needs_an_epoch() {
    let crs = dynamic_crs();
    assert_eq!(
        CoordinateMetadata::create(crs.clone()).unwrap_err(),
        CoreError::MissingEpoch
    );

    let metadata = CoordinateMetadata::create_with_epoch(crs.clone(), 2023.5).unwrap();
    assert_eq!(metadata.crs(), &crs);
    assert_eq!(metadata.epoch(), Some(2023.5));
    assert!((metadata.epoch_decimal_year() - 2023.5).abs() < 1e-10);
}

// Upstream: test_coordinates.cpp coordinateMetadata.dynamic_crs
#[test]
fn dynamic_crs_round_trip() {
    let metadata = CoordinateMetadata::create_with_epoch(dynamic_crs(), 2023.5).unwrap();
    let text = metadata.to_wkt(&wkt_options()).unwrap();
    assert!(text.contains("EPOCH[2023.5]"), "{text}");
    let Outcome { value, .. } = WktReader::new().read(&text).unwrap();
    let WktObject::CoordinateMetadata(back) = value else {
        panic!("expected coordinate metadata, got {value:?}");
    };
    assert_eq!(back.crs(), metadata.crs());
    assert!((back.epoch_decimal_year() - 2023.5).abs() < 1e-10);

    let json = metadata.to_projjson(&ProjJsonOptions::new().with_schema(""));
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["coordinateEpoch"], 2023.5);
    let Outcome { value, .. } = ProjJsonReader::new().read(&json).unwrap();
    let ProjJsonObject::CoordinateMetadata(back) = value else {
        panic!("expected coordinate metadata");
    };
    assert_eq!(back.crs(), metadata.crs());
    assert!((back.epoch_decimal_year() - 2023.5).abs() < 1e-10);
}

// The second half of upstream's
// coordinateMetadata.crs_with_point_motion_operation_and_promote_to_3D that
// needs no database: a static CRS refuses an epoch and promotes without one.
#[test]
fn static_crs_promotes_to_3d_without_epoch() {
    let datum = GeodeticDatum::epsg_6267();
    let crs: Crs = GeodeticCrs::new(
        ObjectProperties::new("NAD27"),
        datum,
        CoordinateSystem::latitude_longitude(UnitOfMeasure::DEGREE),
    )
    .unwrap()
    .into();
    assert_eq!(
        CoordinateMetadata::create_with_epoch(crs.clone(), 2023.5).unwrap_err(),
        CoreError::UnexpectedEpoch
    );
    let metadata = CoordinateMetadata::create(crs.clone()).unwrap();
    let promoted = metadata.promote_to_3d(None, None).unwrap();
    assert_eq!(promoted.epoch(), None);
    assert_eq!(promoted.crs(), &crs.promote_to_3d(None, None).unwrap());
}

// The epoch travels with the CRS when it is promoted.
#[test]
fn epoch_survives_promotion_to_3d() {
    let metadata = CoordinateMetadata::create_with_epoch(dynamic_crs(), 2023.5).unwrap();
    let promoted = metadata.promote_to_3d(None, None).unwrap();
    assert_eq!(promoted.epoch(), Some(2023.5));
    assert_eq!(
        promoted.crs(),
        &dynamic_crs().promote_to_3d(None, None).unwrap()
    );
}

// Upstream rounds years that are close to a thousandth of a year.
#[test]
fn epochs_near_a_thousandth_are_rounded() {
    let metadata =
        CoordinateMetadata::create_with_epoch(dynamic_crs(), 2023.5000000000005).unwrap();
    assert_eq!(metadata.epoch(), Some(2023.5));
    let kept = CoordinateMetadata::create_with_epoch(dynamic_crs(), 2023.5004).unwrap();
    assert_eq!(kept.epoch(), Some(2023.5004));
}

#[test]
fn coordinate_metadata_needs_wkt2_2019() {
    let metadata = CoordinateMetadata::create(wgs84()).unwrap();
    for version in [
        WktVersion::Wkt2_2015,
        WktVersion::Wkt2_2015Simplified,
        WktVersion::Wkt1Gdal,
        WktVersion::Wkt1Esri,
    ] {
        assert!(metadata.to_wkt(&WktOptions::new(version)).is_err());
    }
}

#[test]
fn broken_wkt_is_an_error() {
    let reader = WktReader::new();
    // No CRS inside.
    assert_eq!(
        reader.read("COORDINATEMETADATA[]").unwrap_err().kind(),
        ParseErrorKind::NotEnoughChildren
    );
    // No CRS keyword inside.
    assert_eq!(
        reader
            .read("COORDINATEMETADATA[FOO[\"x\"]]")
            .unwrap_err()
            .kind(),
        ParseErrorKind::UnexpectedContent
    );
    // An epoch on a static CRS.
    let text = "COORDINATEMETADATA[GEOGCRS[\"x\",DATUM[\"y\",ELLIPSOID[\"z\",1,0]],CS[ellipsoidal,2],AXIS[\"lat\",north],AXIS[\"lon\",east],UNIT[\"degree\",0.0174532925199433]],EPOCH[2025]]";
    assert_eq!(
        reader.read(text).unwrap_err().kind(),
        ParseErrorKind::Object(CoreError::UnexpectedEpoch)
    );
    // An epoch that is not a number.
    let wgs84 = wgs84().to_wkt(&wkt_options()).unwrap();
    let inner = wgs84.strip_suffix(']').unwrap();
    let text = format!("COORDINATEMETADATA[{inner}],EPOCH[soon]]");
    assert!(reader.read(&text).is_err());
}

#[test]
fn broken_projjson_is_an_error() {
    let reader = ProjJsonReader::new();
    // No CRS member.
    let text = r#"{"type": "CoordinateMetadata"}"#;
    assert_eq!(
        reader.read(text).unwrap_err().kind(),
        ParseErrorKind::MissingKey { key: "crs" }
    );
    // An epoch that is not a number.
    let mut json: serde_json::Value = serde_json::from_str(
        &CoordinateMetadata::create(wgs84())
            .unwrap()
            .to_projjson(&ProjJsonOptions::new().with_schema("")),
    )
    .unwrap();
    json["coordinateEpoch"] = serde_json::Value::from("soon");
    assert_eq!(
        reader.read(&json.to_string()).unwrap_err().kind(),
        ParseErrorKind::WrongType {
            key: "coordinateEpoch"
        }
    );
    // A CRS that is not a CRS.
    let text = r#"{"type": "CoordinateMetadata", "crs": {"type": "Ellipsoid", "name": "x", "semi_major_axis": 1, "inverse_flattening": 0}}"#;
    assert_eq!(
        reader.read(text).unwrap_err().kind(),
        ParseErrorKind::UnexpectedContent
    );
}

#[test]
fn unknown_text_is_not_coordinate_metadata() {
    let wkt = wgs84().to_wkt(&wkt_options()).unwrap();
    assert!(matches!(
        WktReader::new().read(&wkt).unwrap().value,
        WktObject::Crs(_)
    ));
    let json = wgs84().to_projjson(&ProjJsonOptions::new().with_schema(""));
    assert!(matches!(
        ProjJsonReader::new().read(&json).unwrap().value,
        ProjJsonObject::Crs(_)
    ));
}

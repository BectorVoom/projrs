//! Point motions: epochs in names, inverses, and text forms.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::CoreError;
use projrs_core::conversion::{
    ConcatenatedOperation, CoordinateOperation, HelmertConvention, OperationMethod,
    ProjBasedOperation, TimeDependentHelmert, Transformation,
};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::{ProjConvention, ProjStringExport, ProjStringOptions};
use projrs_core::projjson::{ProjJsonObject, ProjJsonOptions, ProjJsonReader};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

/// The WKT of a point motion whose name holds both epochs.
const WITH_EPOCHS: &str = "POINTMOTIONOPERATION[\"Canada velocity grid v7 from epoch 2010 to epoch 2002\",\n    SOURCECRS[\n        GEOGCRS[\"NAD83(CSRS)v7\",\n            DATUM[\"North American Datum of 1983 (CSRS) version 7\",\n                ELLIPSOID[\"GRS 1980\",6378137,298.257222101,\n                    LENGTHUNIT[\"metre\",1]]],\n            PRIMEM[\"Greenwich\",0,\n                ANGLEUNIT[\"degree\",0.0174532925199433]],\n            CS[ellipsoidal,3],\n                AXIS[\"geodetic latitude (Lat)\",north,\n                    ORDER[1],\n                    ANGLEUNIT[\"degree\",0.0174532925199433]],\n                AXIS[\"geodetic longitude (Lon)\",east,\n                    ORDER[2],\n                    ANGLEUNIT[\"degree\",0.0174532925199433]],\n                AXIS[\"ellipsoidal height (h)\",up,\n                    ORDER[3],\n                    LENGTHUNIT[\"metre\",1]],\n            ID[\"EPSG\",8254]]],\n    METHOD[\"Point motion by grid (Canada NTv2_Vel)\",\n        ID[\"EPSG\",1070]],\n    PARAMETERFILE[\"Point motion velocity grid file\",\"ca_nrc_NAD83v70VG.tif\"],\n    OPERATIONACCURACY[0.01],\n    ID[\"DERIVED_FROM(EPSG)\",9483],\n    REMARK[\"File initially published with name cvg70.cvb, later renamed to NAD83v70VG.gvb with no change of content.\"]]";

fn point_motion(text: &str) -> CoordinateOperation {
    let outcome = WktReader::new().with_strict(false).read(text).unwrap();
    match outcome.value {
        WktObject::PointMotion(motion) => CoordinateOperation::PointMotion(motion),
        other => panic!("not a point motion: {other:?}"),
    }
}

fn proj_string(operation: &CoordinateOperation) -> String {
    operation.to_proj_string(&ProjStringOptions::new()).unwrap()
}

// Upstream: test_operation.cpp operation.PointMotionOperation_with_epochs
#[test]
fn point_motion_operation_with_epochs() {
    let motion = point_motion(WITH_EPOCHS);
    assert_eq!(
        proj_string(&motion),
        "+proj=pipeline \
         +step +proj=axisswap +order=2,1 \
         +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m \
         +step +proj=cart +ellps=GRS80 \
         +step +proj=set +v_4=2010 +omit_fwd \
         +step +proj=deformation +dt=-8 +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 \
         +step +proj=set +v_4=2002 +omit_inv \
         +step +inv +proj=cart +ellps=GRS80 \
         +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m \
         +step +proj=axisswap +order=2,1"
    );
    let inverse = motion.inverse().unwrap();
    assert_eq!(
        inverse.properties().name(),
        "Canada velocity grid v7 from epoch 2002 to epoch 2010"
    );
    assert_eq!(
        proj_string(&inverse),
        "+proj=pipeline \
         +step +proj=axisswap +order=2,1 \
         +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m \
         +step +proj=cart +ellps=GRS80 \
         +step +proj=set +v_4=2002 +omit_fwd \
         +step +proj=deformation +dt=8 +grids=ca_nrc_NAD83v70VG.tif +ellps=GRS80 \
         +step +proj=set +v_4=2010 +omit_inv \
         +step +inv +proj=cart +ellps=GRS80 \
         +step +proj=unitconvert +xy_in=rad +z_in=m +xy_out=deg +z_out=m \
         +step +proj=axisswap +order=2,1"
    );
}

// Upstream: test_io.cpp wkt_parse.PointMotionOperation
#[test]
fn wkt_parse_point_motion_operation() {
    let text = "POINTMOTIONOPERATION[\"Canada velocity grid v7\",\n    SOURCECRS[\n        GEOGCRS[\"NAD83(CSRS)v7\",\n            DATUM[\"North American Datum of 1983 (CSRS) version 7\",\n                ELLIPSOID[\"GRS 1980\",6378137,298.257222101,\n                    LENGTHUNIT[\"metre\",1]]],\n            PRIMEM[\"Greenwich\",0,\n                ANGLEUNIT[\"degree\",0.0174532925199433]],\n            CS[ellipsoidal,3],\n                AXIS[\"geodetic latitude (Lat)\",north,\n                    ORDER[1],\n                    ANGLEUNIT[\"degree\",0.0174532925199433]],\n                AXIS[\"geodetic longitude (Lon)\",east,\n                    ORDER[2],\n                    ANGLEUNIT[\"degree\",0.0174532925199433]],\n                AXIS[\"ellipsoidal height (h)\",up,\n                    ORDER[3],\n                    LENGTHUNIT[\"metre\",1]],\n            ID[\"EPSG\",8254]]],\n    METHOD[\"Point motion by grid (Canada NTv2_Vel)\",\n        ID[\"EPSG\",1070]],\n    PARAMETERFILE[\"Point motion velocity grid file\",\"foo.tif\"],\n    OPERATIONACCURACY[0.01],\n    USAGE[\n        SCOPE[\"scope\"],\n        AREA[\"area\"],\n        BBOX[38.21,-141.01,86.46,-40.73]],\n    ID[\"DERIVED_FROM(EPSG)\",9483],\n    REMARK[\"remark.\"]]";
    let motion = point_motion(text);
    let options = WktOptions::new(WktVersion::Wkt2_2019);
    assert_eq!(motion.to_wkt(&options).unwrap(), text);
}

/// The epochs of a point motion come from the end of its name.
#[test]
fn point_motion_epochs_come_from_the_name() {
    let motion = point_motion(WITH_EPOCHS);
    assert_eq!(motion.source_epoch(), Some(2010.0));
    assert_eq!(motion.target_epoch(), Some(2002.0));
    assert!(motion.interpolation_crs().is_none());
}

/// A point motion without epochs in its name has none.
#[test]
fn point_motion_without_epochs_in_the_name() {
    let motion = point_motion(&WITH_EPOCHS.replace(" from epoch 2010 to epoch 2002", ""));
    assert_eq!(motion.source_epoch(), None);
    assert_eq!(motion.target_epoch(), None);
    // Without a source epoch, the inverse is a plain copy.
    let inverse = motion.inverse().unwrap();
    assert_eq!(inverse.properties().name(), motion.properties().name());
    assert_eq!(inverse.source_epoch(), None);
}

/// Upstream: `PointMotionOperation::cloneWithEpochs` adds the epochs to the
/// whole name. Other operations only get the epochs.
#[test]
fn between_epochs_names_a_point_motion() {
    let motion = point_motion(WITH_EPOCHS).between_epochs(2020.0, 2030.0);
    assert_eq!(
        motion.properties().name(),
        "Canada velocity grid v7 from epoch 2010 to epoch 2002 from epoch 2020 to epoch 2030"
    );
    assert_eq!(motion.source_epoch(), Some(2020.0));
    assert_eq!(motion.target_epoch(), Some(2030.0));

    let crs = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let plain = CoordinateOperation::Transformation(Transformation::vertcon(
        ObjectProperties::new("plain"),
        crs,
        Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326())),
        "",
    ))
    .between_epochs(2020.0, 2030.0);
    assert_eq!(plain.properties().name(), "plain");
    assert_eq!(plain.source_epoch(), Some(2020.0));
    assert_eq!(plain.target_epoch(), Some(2030.0));
}

/// Normalizing keeps the epochs of the operation.
#[test]
fn normalize_keeps_the_epochs() {
    let operation =
        helmert(GeodeticCrs::epsg_4269(), GeodeticCrs::epsg_4326()).between_epochs(2010.0, 2020.0);
    let normalized = operation.normalize_axis_order().unwrap();
    assert_eq!(normalized.source_epoch(), Some(2010.0));
    assert_eq!(normalized.target_epoch(), Some(2020.0));
}

/// The inverse of an operation swaps its epochs.
#[test]
fn inverse_swaps_the_epochs() {
    let crs = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let forward = CoordinateOperation::Transformation(Transformation::vertcon(
        ObjectProperties::new("plain"),
        crs,
        Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326())),
        "",
    ))
    .between_epochs(2010.0, 2020.0);
    let inverse = forward.inverse().unwrap();
    assert_eq!(inverse.source_epoch(), Some(2020.0));
    assert_eq!(inverse.target_epoch(), Some(2010.0));
}

fn helmert(source: GeodeticCrs, target: GeodeticCrs) -> CoordinateOperation {
    let parameters = TimeDependentHelmert {
        values: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        rates: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7],
        reference_epoch: 2018.5,
    };
    let operation = Transformation::time_dependent_helmert(
        ObjectProperties::new("helmert"),
        Arc::new(Crs::Geodetic(source)),
        Arc::new(Crs::Geodetic(target)),
        HelmertConvention::PositionVector,
        &parameters,
    )
    .unwrap();
    CoordinateOperation::Transformation(operation)
}

/// The PROJ string of a transformation holds its epochs around the shift.
#[test]
fn helmert_proj_string_holds_the_epochs() {
    let text = helmert(GeodeticCrs::epsg_4269(), GeodeticCrs::epsg_4326())
        .between_epochs(2010.0, 2020.0)
        .to_proj_string(&ProjStringOptions::new())
        .unwrap();
    let source_at = text.find("+proj=set +v_4=2010").unwrap();
    let helmert_at = text.find("+proj=helmert").unwrap();
    let target_at = text.find("+proj=set +v_4=2020").unwrap();
    assert!(source_at < helmert_at);
    assert!(helmert_at < target_at);
}

/// The PROJ string of a concatenated operation holds its epochs around the
/// steps.
#[test]
fn concatenated_proj_string_holds_the_epochs() {
    let first = helmert(GeodeticCrs::epsg_4269(), GeodeticCrs::epsg_4326());
    let second = helmert(GeodeticCrs::epsg_4326(), GeodeticCrs::epsg_4269());
    let chain = CoordinateOperation::Concatenated(
        ConcatenatedOperation::new(
            ObjectProperties::new("chain"),
            vec![first, second],
            vec![PositionalAccuracy::new("0.1")],
        )
        .unwrap(),
    )
    .between_epochs(2010.0, 2020.0);
    let text = chain.to_proj_string(&ProjStringOptions::new()).unwrap();
    let source_at = text.find("+proj=set +v_4=2010").unwrap();
    let helmert_at = text.find("+proj=helmert").unwrap();
    let target_at = text.find("+proj=set +v_4=2020").unwrap();
    assert!(source_at < helmert_at);
    assert!(helmert_at < target_at);
}

/// The PROJ string of a PROJ based operation holds its epochs around the steps.
#[test]
fn proj_based_proj_string_holds_the_epochs() {
    use projrs_core::proj_string::ProjStringWriter;

    let crs = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let mut writer = ProjStringWriter::new(&ProjStringOptions::new());
    writer.add_step("axisswap");
    writer.add_value("order", "2,1");
    // Upstream only wraps the steps, not a raw text.
    let operation = CoordinateOperation::ProjBased(
        ProjBasedOperation::from_writer(ObjectProperties::new("based"), writer, crs.clone(), crs)
            .unwrap(),
    )
    .between_epochs(2010.0, 2020.0);
    let text = operation.to_proj_string(&ProjStringOptions::new()).unwrap();
    assert!(text.starts_with("+proj=pipeline +step +proj=set +v_4=2010"));
    assert!(text.contains("+step +proj=set +v_4=2020"));

    // A raw text keeps no epochs.
    let crs = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let raw = CoordinateOperation::ProjBased(
        ProjBasedOperation::new(
            ObjectProperties::new("based"),
            "+proj=pipeline +step +proj=axisswap +order=2,1",
            crs.clone(),
            crs,
        )
        .unwrap(),
    )
    .between_epochs(2010.0, 2020.0);
    assert!(
        raw.to_proj_string(&ProjStringOptions::new())
            .unwrap()
            .find("+proj=set")
            .is_none()
    );
}

/// A point motion without epochs, without a grid, or in an old PROJ string is
/// an error.
#[test]
fn point_motion_export_errors() {
    let plain = "POINTMOTIONOPERATION[\"motion\",\n    SOURCECRS[\n        GEOGCRS[\"NAD83(CSRS)v7\",\n            DATUM[\"North American Datum of 1983 (CSRS) version 7\",\n                ELLIPSOID[\"GRS 1980\",637813721,298.257222101,\n                    LENGTHUNIT[\"metre\",1]]],\n            PRIMEM[\"Greenwich\",0,\n                ANGLEUNIT[\"degree\",0.0174532925199433]],\n            CS[ellipsoidal,2],\n                AXIS[\"geodetic latitude (Lat)\",north,\n                    ORDER[1],\n                    ANGLEUNIT[\"degree\",0.0174532925199433]],\n                AXIS[\"geodetic longitude (Lon)\",east,\n                    ORDER[2],\n                    ANGLEUNIT[\"degree\",0.0174532925199433]]]],\n    METHOD[\"Point motion by grid (Canada NTv2_Vel)\",\n        ID[\"EPSG\",1070]],\n    PARAMETERFILE[\"Point motion velocity grid file\",\"foo.tif\"]]";
    let without_epochs = point_motion(plain);
    assert!(without_epochs.source_epoch().is_none());
    assert!(matches!(
        without_epochs.to_proj_string(&ProjStringOptions::new()),
        Err(CoreError::InvalidOperation { .. })
    ));

    // One epoch does not stand for the other one.
    for (from, to) in [(Some(2010.0), None), (None, Some(2010.0))] {
        let mut half = without_epochs.clone();
        half.set_epochs(from, to);
        assert!(half.to_proj_string(&ProjStringOptions::new()).is_err());
    }

    let crs = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4326()));
    let method = OperationMethod::from_code(1070).unwrap();
    let without_grid = CoordinateOperation::PointMotion(Transformation::new(
        ObjectProperties::new("motion"),
        crs.clone(),
        crs,
        method,
        Vec::new(),
    ))
    .between_epochs(2010.0, 2020.0);
    assert!(matches!(
        without_grid.to_proj_string(&ProjStringOptions::new()),
        Err(CoreError::InvalidOperation { .. })
    ));

    let old = ProjStringOptions::new().with_convention(ProjConvention::Proj4);
    assert!(point_motion(WITH_EPOCHS).to_proj_string(&old).is_err());
}

// Upstream: test_io.cpp json_import.PointMotionOperation
#[test]
fn json_import_point_motion_operation() {
    let text = "{\n  \"$schema\": \"foo\",\n  \"type\": \"PointMotionOperation\",\n  \"name\": \"Canada velocity grid v7\",\n  \"source_crs\": {\n    \"type\": \"GeographicCRS\",\n    \"name\": \"NAD83(CSRS)v7\",\n    \"datum\": {\n      \"type\": \"GeodeticReferenceFrame\",\n      \"name\": \"North American Datum of 1983 (CSRS) version 7\",\n      \"ellipsoid\": {\n        \"name\": \"GRS 1980\",\n        \"semi_major_axis\": 6378137,\n        \"inverse_flattening\": 298.257222101\n      }\n    },\n    \"coordinate_system\": {\n      \"subtype\": \"ellipsoidal\",\n      \"axis\": [\n        {\n          \"name\": \"Geodetic latitude\",\n          \"abbreviation\": \"Lat\",\n          \"direction\": \"north\",\n          \"unit\": \"degree\"\n        },\n        {\n          \"name\": \"Geodetic longitude\",\n          \"abbreviation\": \"Lon\",\n          \"direction\": \"east\",\n          \"unit\": \"degree\"\n        },\n        {\n          \"name\": \"Ellipsoidal height\",\n          \"abbreviation\": \"h\",\n          \"direction\": \"up\",\n          \"unit\": \"metre\"\n        }\n      ]\n    },\n    \"id\": {\n      \"authority\": \"EPSG\",\n      \"code\": 8254\n    }\n  },\n  \"method\": {\n    \"name\": \"Point motion by grid (Canada NTv2_Vel)\",\n    \"id\": {\n      \"authority\": \"EPSG\",\n      \"code\": 1070\n    }\n  },\n  \"parameters\": [\n    {\n      \"name\": \"Point motion velocity grid file\",\n      \"value\": \"foo.tif\"\n    }\n  ],\n  \"accuracy\": \"0.01\",\n  \"scope\": \"scope\",\n  \"area\": \"area\",\n  \"bbox\": {\n    \"south_latitude\": 38.21,\n    \"west_longitude\": -141.01,\n    \"north_latitude\": 86.46,\n    \"east_longitude\": -40.73\n  },\n  \"id\": {\n    \"authority\": \"DERIVED_FROM(EPSG)\",\n    \"code\": 9483\n  },\n  \"remarks\": \"remark.\"\n}";
    let outcome = ProjJsonReader::new().read(text).unwrap();
    let ProjJsonObject::PointMotion(motion) = outcome.value else {
        panic!("not a point motion: {:?}", outcome.value);
    };
    let operation = CoordinateOperation::PointMotion(motion);
    let options = ProjJsonOptions::new().with_schema("foo");
    assert_eq!(operation.to_projjson(&options).unwrap(), text);

    // The other kinds are not written yet, and say so.
    let inverse = CoordinateOperation::Inverse(Box::new(operation));
    assert!(inverse.to_projjson(&options).is_err());
}

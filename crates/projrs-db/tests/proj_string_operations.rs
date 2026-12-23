// Upstream: PROJ/test/unit/test_io.cpp

//! The operations to CRSs from PROJ strings.

#![allow(clippy::unwrap_used)]

mod proj_db;

use std::path::PathBuf;

use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::proj_string::reader::ProjStringReader;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::settings::Settings;
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_core::wkt::WktReader;
use projrs_ops::planner::OperationPlanner;

fn proj(operation: &CoordinateOperation) -> String {
    operation.to_proj_string(&ProjStringOptions::new()).unwrap()
}

#[track_caller]
fn read(text: &str) -> Crs {
    ProjStringReader::new().read(text).unwrap().value
}

/// The PROJ string of the operation from EPSG:4326, with no catalog.
#[track_caller]
fn from_wgs84(text: &str) -> String {
    let source = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let planner = OperationPlanner::builder().build();
    proj(&planner.operations(&source, &read(text)).unwrap()[0])
}

// Upstream: test_io.cpp io.projparse_axisswap_unitconvert_longlat_proj,
// io.projparse_axisswap_unitconvert_proj_axisswap,
// io.projparse_axisswap_unitconvert_proj_unitconvert,
// io.projparse_axisswap_unitconvert_proj_unitconvert_numeric_axisswap,
// io.projparse_cart_unit,
// io.projparse_cart_unit_numeric,
// io.projparse_longlat_axis_enu,
// io.projparse_longlat_axis_neu,
// io.projparse_longlat_axis_swu,
// io.projparse_longlat_unitconvert_deg,
// io.projparse_longlat_unitconvert_grad,
// io.projparse_longlat_unitconvert_rad
#[test]
fn operations_to_pipelines() {
    for (text, expected) in [
        (
            r"+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=grad +xy_out=rad +step +inv +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=lcc +lat_1=49.5 +lat_0=49.5 +lon_0=0 +k_0=0.999877341 +x_0=600000 +y_0=200000 +ellps=clrk80ign +pm=paris",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=lcc +lat_1=49.5 +lat_0=49.5 +lon_0=0 +k_0=0.999877341 +x_0=600000 +y_0=200000 +ellps=clrk80ign +pm=paris",
        ),
        (
            r"+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=axisswap +order=2,1",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=axisswap +order=2,1",
        ),
        (
            r"+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=unitconvert +xy_in=m +xy_out=ft",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=unitconvert +xy_in=m +xy_out=ft",
        ),
        (
            r"+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=unitconvert +xy_in=m +xy_out=2.5 +step +proj=axisswap +order=-2,-1",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=igh +lon_0=0 +x_0=0 +y_0=0 +ellps=GRS80 +step +proj=unitconvert +xy_in=m +xy_out=2.5 +step +proj=axisswap +order=-2,-1",
        ),
        (
            r"+proj=pipeline +step +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=m +z_in=m +xy_out=km +z_out=km",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=m +z_in=m +xy_out=km +z_out=km",
        ),
        (
            r"+proj=pipeline +step +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=m +z_in=m +xy_out=500 +z_out=500",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +z_in=m +xy_out=rad +z_out=m +step +proj=cart +ellps=WGS84 +step +proj=unitconvert +xy_in=m +z_in=m +xy_out=500 +z_out=500",
        ),
        (
            r"+proj=longlat +ellps=GRS80 +axis=enu +type=crs",
            r"+proj=axisswap +order=2,1",
        ),
        (
            r"+proj=longlat +ellps=GRS80 +axis=neu +type=crs",
            r"+proj=noop",
        ),
        (
            r"+proj=longlat +ellps=GRS80 +axis=swu +type=crs",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=axisswap +order=-2,-1",
        ),
        (
            r"+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +xy_out=deg",
            r"+proj=axisswap +order=2,1",
        ),
        (
            r"+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +xy_out=grad",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=unitconvert +xy_in=rad +xy_out=grad",
        ),
        (
            r"+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=unitconvert +xy_in=rad +xy_out=rad",
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad",
        ),
    ] {
        assert_eq!(from_wgs84(text), expected, "{text}");
    }
}

// Upstream: test_io.cpp io.projparse_longlat_complex
#[test]
fn operation_to_a_pipeline_that_stays() {
    let steps = r"+step +proj=longlat +ellps=clrk80ign +pm=paris +step +proj=unitconvert +xy_in=rad +xy_out=grad +step +proj=axisswap +order=2,1";
    assert_eq!(
        from_wgs84(&format!("+type=crs +proj=pipeline {steps}")),
        format!(
            r"+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad {steps}"
        )
    );
}

// Upstream: test_io.cpp io.projparse_longlat_axisswap
#[test]
fn operations_to_swapped_axes() {
    for first in ["1", "-1", "2", "-2"] {
        for second in ["1", "-1", "2", "-2"] {
            let is_pair = first.ends_with('1') != second.ends_with('1');
            if !is_pair || (first == "1" && second == "2") {
                continue;
            }
            let text = format!(
                "+type=crs +proj=pipeline +step +proj=longlat +ellps=GRS80 +step +proj=axisswap \
                 +order={first},{second}"
            );
            let expected = match (first, second) {
                ("2", "1") => "+proj=noop".to_owned(),
                ("2", "-1") => "+proj=axisswap +order=1,-2".to_owned(),
                _ => format!(
                    "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=axisswap \
                     +order={first},{second}"
                ),
            };
            assert_eq!(from_wgs84(&text), expected, "{text}");
        }
    }
}

// Upstream: test_io.cpp io.projparse_ob_tran_longlat
#[test]
fn operations_to_a_rotated_pole() {
    for name in ["longlat", "lonlat", "latlong", "latlon"] {
        let text = format!(
            "+type=crs +proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=ob_tran +o_proj={name} +o_lat_p=52 +o_lon_p=-30 +lon_0=-25 +ellps=WGS84 +step +proj=axisswap +order=2,1"
        );
        assert!(matches!(read(&text), Crs::Geodetic(crs) if crs.base().is_some()));
        assert_eq!(
            from_wgs84(&text),
            format!(
                "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=ob_tran +o_proj={name} +o_lat_p=52 +o_lon_p=-30 +lon_0=-25 +ellps=WGS84 +step +proj=unitconvert +xy_in=rad +xy_out=deg +step +proj=axisswap +order=2,1"
            )
        );
    }
}

/// Settings that find the init files of upstream.
fn upstream_files() -> Settings {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/data");
    let mut settings = Settings::default();
    settings.set_search_paths(vec![data]);
    settings.set_use_proj4_init_rules(Some(true));
    settings
}

// Upstream: test_io.cpp io.projparse_init, the operations
#[test]
fn operations_with_init_codes() {
    let settings = upstream_files();
    let catalog = proj_db::sqlite();
    let reader = UserInputReader::new()
        .with_catalog(&catalog)
        .with_settings(&settings);
    for (text, expected) in [
        (
            "init=ITRF2000:ITRF2005",
            r"+proj=helmert +x=-0.0001 +y=0.0008 +z=0.0058 +s=-0.0004 +dx=0.0002 +dy=-0.0001 +dz=0.0018 +ds=-0.00008 +t_epoch=2000.0 +convention=position_vector",
        ),
        (
            "proj=pipeline step init=epsg:4326 step proj=longlat ellps=WGS84",
            "+proj=pipeline +step +init=epsg:4326 +step +proj=longlat +ellps=WGS84",
        ),
    ] {
        let UserObject::Operation(operation) = reader.read(text).unwrap() else {
            unreachable!("an operation");
        };
        assert_eq!(proj(&operation), expected);
    }
}

// Upstream: test_io.cpp wkt_parse.DerivedGeographicCRS_GDAL_PROJ4_EXSTENSION_hack,
// the operations. The CRS itself is checked in projrs-core.
#[test]
fn operations_with_the_crs_of_an_extension() {
    let wkt = r#"PROJCS["unnamed",   GEOGCS["unknown",       DATUM["unnamed",           SPHEROID["Spheroid",6367470,594.313048347956]],       PRIMEM["Greenwich",0],       UNIT["degree",0.0174532925199433,           AUTHORITY["EPSG","9122"]]],   PROJECTION["Rotated_pole"],       EXTENSION["PROJ4","+proj=ob_tran +o_proj=longlat +lon_0=18 +o_lon_p=0 +o_lat_p=39.25 +a=6367470 +b=6367470 +to_meter=0.0174532925199 +wktext"]]"#;
    let crs = WktReader::new()
        .with_strict(false)
        .read_crs(wkt)
        .unwrap()
        .value;
    let Crs::Geodetic(derived) = &crs else {
        unreachable!("a geodetic CRS");
    };
    let base = Crs::Geodetic(derived.base().unwrap().as_ref().clone());
    let planner = OperationPlanner::builder().build();
    for (source, target, inverse) in [(&base, &crs, ""), (&crs, &base, " +inv")] {
        let operations = planner.operations(source, target).unwrap();
        assert_eq!(
            proj(&operations[0]),
            format!(
                "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step{inverse} \
                 +proj=ob_tran +o_proj=longlat +lon_0=18 +o_lon_p=0 +o_lat_p=39.25 +R=6367470 \
                 +step +proj=unitconvert +xy_in=rad +xy_out=deg"
            )
        );
    }
}

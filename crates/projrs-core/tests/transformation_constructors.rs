// Upstream: PROJ/test/unit/test_operation.cpp

//! Transformations with a known method.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::{
    CoordinateOperation, HelmertConvention, MolodenskyParameters, ParameterValue,
    TimeDependentHelmert, Transformation,
};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::WktReader;

fn shared(crs: GeodeticCrs) -> Arc<Crs> {
    Arc::new(Crs::Geodetic(crs))
}

fn unnamed() -> ObjectProperties {
    ObjectProperties::new("")
}

fn numbers(operation: &Transformation) -> Vec<f64> {
    let values = operation.values().iter();
    values
        .filter_map(|value| value.value.as_measure().map(Measure::value))
        .collect()
}

fn code(operation: &Transformation) -> Option<i32> {
    operation.method().epsg_code()
}

/// The PROJ string and the transformation of the inverse.
fn inverted(operation: Transformation) -> (String, Transformation) {
    let [source, target] = [
        operation.source_crs().clone(),
        operation.target_crs().clone(),
    ];
    let inverse = CoordinateOperation::Transformation(operation)
        .inverse()
        .unwrap();
    let text = inverse.to_proj_string(&ProjStringOptions::new()).unwrap();
    let CoordinateOperation::Transformation(inverse) = inverse else {
        return (text, unknown());
    };
    assert_eq!(
        (inverse.source_crs(), inverse.target_crs()),
        (&target, &source)
    );
    (text, inverse)
}

/// What stands for an inverse that is no transformation.
fn unknown() -> Transformation {
    let crs = shared(GeodeticCrs::epsg_4326());
    Transformation::vertcon(unnamed(), crs.clone(), crs, "")
}

const HELMERT: TimeDependentHelmert = TimeDependentHelmert {
    values: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
    rates: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7],
    reference_epoch: 2018.5,
};

#[test]
fn time_dependent_helmert() {
    use HelmertConvention::{CoordinateFrame, PositionVector, Translation};
    let create = |source, target, convention| {
        let [source, target] = [source, target].map(shared);
        Transformation::time_dependent_helmert(unnamed(), source, target, convention, &HELMERT)
    };
    for (convention, name, codes) in [
        (PositionVector, "position_vector", [1053, 1054, 1055]),
        (CoordinateFrame, "coordinate_frame", [1056, 1057, 1058]),
    ] {
        let flat = create(
            GeodeticCrs::epsg_4269(),
            GeodeticCrs::epsg_4326(),
            convention,
        )
        .unwrap();
        assert_eq!(code(&flat), Some(codes[1]));
        assert_eq!(flat.values().len(), 15);
        assert_eq!(numbers(&flat)[14], 2018.5);
        let (text, _) = inverted(flat);
        let expected = format!(
            "+proj=helmert +x=1 +y=2 +z=3 +rx=4 +ry=5 +rz=6 +s=7 +dx=0.1 +dy=0.2 +dz=0.3 \
             +drx=0.4 +dry=0.5 +drz=0.6 +ds=0.7 +t_epoch=2018.5 +convention={name}"
        );
        assert!(text.contains(&expected), "{text}");
        let high = GeodeticCrs::epsg_4979;
        assert_eq!(
            code(&create(high(), high(), convention).unwrap()),
            Some(codes[2])
        );
        let geocentric = GeodeticCrs::epsg_4978;
        let geocentric = create(geocentric(), geocentric(), convention).unwrap();
        assert_eq!(code(&geocentric), Some(codes[0]));
    }
    let [a, b] = [GeodeticCrs::epsg_4326(), GeodeticCrs::epsg_4269()];
    assert!(create(a, b, Translation).is_err());
}

#[test]
fn molodensky() {
    let parameters = MolodenskyParameters {
        translation: [1.0, 2.0, 3.0],
        semi_major_axis_difference: 4.0,
        flattening_difference: 5.0,
    };
    let ends = || {
        (
            shared(GeodeticCrs::epsg_4326()),
            shared(GeodeticCrs::epsg_4269()),
        )
    };
    let (source, target) = ends();
    let full = Transformation::molodensky(unnamed(), source, target, &parameters);
    let (source, target) = ends();
    let abridged = Transformation::abridged_molodensky(unnamed(), source, target, &parameters);
    for (operation, epsg, option) in [(full, 9604, ""), (abridged, 9605, " +abridged")] {
        assert_eq!(code(&operation), Some(epsg));
        let (text, inverse) = inverted(operation);
        assert_eq!(numbers(&inverse), [-1.0, -2.0, -3.0, -4.0, -5.0]);
        assert_eq!(
            text,
            format!(
                "+proj=pipeline +step +proj=axisswap +order=2,1 +step +proj=unitconvert +xy_in=deg \
                 +xy_out=rad +step +proj=molodensky +ellps=GRS80 +dx=-1 +dy=-2 +dz=-3 +da=-4 \
                 +df=-5{option} +step +proj=unitconvert +xy_in=rad +xy_out=deg +step \
                 +proj=axisswap +order=2,1"
            )
        );
    }
}

#[test]
fn simple_methods() {
    let ends = || {
        (
            shared(GeodeticCrs::epsg_4807()),
            shared(GeodeticCrs::epsg_4326()),
        )
    };
    let (source, target) = ends();
    let degrees = Measure::new(2.5, UnitOfMeasure::DEGREE);
    let rotation = Transformation::longitude_rotation(unnamed(), source, target, degrees);
    assert_eq!(
        (code(&rotation), numbers(&rotation)),
        (Some(9601), vec![2.5])
    );
    assert_eq!(rotation.accuracies()[0].value(), "0");

    let (source, target) = ends();
    let [east, north] = [10.0, 20.0].map(|value| Measure::new(value, UnitOfMeasure::METRE));
    let offsets = Transformation::cartesian_grid_offsets(unnamed(), source, target, east, north);
    assert_eq!(
        (code(&offsets), numbers(&offsets)),
        (Some(9656), vec![10.0, 20.0])
    );

    let (source, target) = ends();
    let vertcon = Transformation::vertcon(unnamed(), source, target, "bla.gtx");
    assert_eq!(code(&vertcon), Some(9658));
    let file = ParameterValue::FileName("bla.gtx".into());
    assert_eq!(vertcon.values()[0].value, file);
}

#[test]
fn heights_with_a_geoid_grid() {
    let height = "VERTCRS[\"height\",VDATUM[\"datum\"],CS[vertical,1],\
                  AXIS[\"up\",up],LENGTHUNIT[\"metre\",1]]";
    let height = Arc::new(WktReader::new().read_crs(height).unwrap().value);
    let ellipsoid = shared(GeodeticCrs::epsg_4979());
    let grid = "us_nga_egm08_25.tif";
    let operation = Transformation::height_to_geographic_3d(unnamed(), height, ellipsoid, grid);
    assert_eq!(
        operation.to_proj_string(&ProjStringOptions::new()).unwrap(),
        "+proj=pipeline \
         +step +proj=axisswap +order=2,1 \
         +step +proj=unitconvert +xy_in=deg +xy_out=rad \
         +step +proj=vgridshift +grids=us_nga_egm08_25.tif +multiplier=1 \
         +step +proj=unitconvert +xy_in=rad +xy_out=deg \
         +step +proj=axisswap +order=2,1"
    );
}

#[test]
fn names_of_methods_and_parameters() {
    use projrs_core::conversion::{OperationMethod, OperationParameter};
    let method = OperationMethod::from_code(9807).unwrap();
    assert_eq!(method.properties().name(), "Transverse Mercator");
    let parameter = OperationParameter::from_code(8805).unwrap();
    let name = parameter.properties().name();
    assert_eq!(name, "Scale factor at natural origin");
    assert!(OperationParameter::from_code(1).is_none());
}
